//! The only code that knows LiveKit: five requests, and passes for browsers.

use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use lots_core::talk::Sends;
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;
use uuid::Uuid;

use super::Removal;
use crate::config::VoiceServer;
use crate::error::{Error, Result};
use lots_types::VoiceTraffic;

/// How long a pass can be used to come in. LiveKit renews it for those inside.
const PASS_SECONDS: i64 = 60;
/// LOTS closes conversations itself. This is for when it can't.
const EMPTY_SECONDS: u32 = 3600;
const ANSWER_WITHIN: Duration = Duration::from_secs(3);
/// Where it counts its traffic: next to its API, as in `voice/livekit.yaml`.
const COUNTERS_PORT: u16 = 6789;

#[derive(Clone)]
pub struct LiveKit {
    server: VoiceServer,
    client: Client,
}

/// What LiveKit says when it refuses.
#[derive(Deserialize)]
struct Refusal {
    #[serde(default)]
    code: String,
}

impl LiveKit {
    pub fn new(server: VoiceServer) -> Result<Self> {
        let client = Client::builder()
            .timeout(ANSWER_WITHIN)
            .redirect(Policy::none())
            .build()
            .map_err(|_| Error::Internal("could not prepare requests to LiveKit".into()))?;
        Ok(Self { server, client })
    }

    pub fn url(&self) -> String {
        self.server.url.as_str().trim_end_matches('/').into()
    }

    pub async fn open(&self, conversation: &str) -> Result<()> {
        let request = json!({
            "name": conversation,
            "empty_timeout": EMPTY_SECONDS,
            "departure_timeout": EMPTY_SECONDS,
        });
        self.ask("CreateRoom", conversation, request).await?;
        Ok(())
    }

    pub async fn close(&self, conversation: &str) -> Result<()> {
        let request = json!({ "room": conversation });
        self.ask("DeleteRoom", conversation, request).await?;
        Ok(())
    }

    pub async fn allow(&self, conversation: &str, who: Uuid, sends: Sends) -> Result<bool> {
        let request = json!({
            "room": conversation,
            "identity": who,
            "permission": {
                "can_subscribe": true,
                "can_publish": sends.microphone || sends.camera,
                "can_publish_data": false,
                "can_publish_sources": sources(sends),
                // Only for saying that they hear nobody. LOTS has the names.
                "can_update_metadata": true,
                "hidden": !sends.shown,
            },
        });
        self.ask("UpdateParticipant", conversation, request).await
    }

    pub async fn remove(
        &self,
        conversation: &str,
        who: Uuid,
        removal: Removal,
        now: DateTime<Utc>,
    ) -> Result<()> {
        // Whole seconds. A pass from this very second still works, so that someone
        // can turn around at once.
        let before = now.timestamp() + i64::from(removal == Removal::ForGood);
        let request =
            json!({ "room": conversation, "identity": who, "revoke_token_ts": before.to_string() });
        self.ask("RemoveParticipant", conversation, request).await?;
        Ok(())
    }

    /// From its own counters, which only those next to it can read.
    pub async fn traffic(&self) -> Option<VoiceTraffic> {
        let mut address = self.server.api.clone();
        address.set_port(Some(COUNTERS_PORT)).ok()?;
        address.set_path("metrics");
        let answer = self.client.get(address).send().await.ok()?;
        let text = answer.error_for_status().ok()?.text().await.ok()?;
        Some(counted(&text))
    }

    pub fn pass(&self, conversation: &str, who: Uuid, shown: bool, now: DateTime<Utc>) -> String {
        let grants = json!({
            "roomJoin": true,
            "room": conversation,
            "canSubscribe": true,
            "canPublish": false,
            "canPublishData": false,
            "canUpdateOwnMetadata": true,
            "hidden": !shown,
        });
        self.sign(Some(who), grants, now)
    }

    /// Whether what it was about exists.
    async fn ask(&self, what: &str, conversation: &str, request: Value) -> Result<bool> {
        let mut address = self.server.api.clone();
        address.set_path(&format!("twirp/livekit.RoomService/{what}"));
        let grants = json!({ "roomCreate": true, "roomAdmin": true, "room": conversation });
        let pass = self.sign(None, grants, Utc::now());
        let sent = self.client.post(address).bearer_auth(pass).json(&request);
        // The error could have the address in it, which is nobody's business.
        let answer = sent.send().await;
        let answer = answer.map_err(|_| Error::Internal(format!("{what}: LiveKit is away")))?;
        let status = answer.status();
        if status.is_success() {
            return Ok(true);
        }
        let refusal = answer.json::<Refusal>().await;
        let code = refusal.map(|refusal| refusal.code).unwrap_or_default();
        if status == StatusCode::NOT_FOUND && code == "not_found" {
            return Ok(false);
        }
        let why = format!("{what}: LiveKit answered {status} {code}");
        Err(Error::Internal(why))
    }

    /// A JSON web token, signed with the secret that LiveKit knows too.
    fn sign(&self, who: Option<Uuid>, grants: Value, now: DateTime<Utc>) -> String {
        let now = now.timestamp();
        // Without "nbf", which LiveKit would refuse while its clock is behind, such as
        // after a computer slept. It goes by "iat" to refuse passes from before a removal.
        let mut claims = json!({
            "iss": self.server.key,
            "iat": now,
            "exp": now + PASS_SECONDS,
            "video": grants,
        });
        if let Some(who) = who {
            claims["sub"] = json!(who);
        }
        let encode = |part: &[u8]| BASE64_URL_SAFE_NO_PAD.encode(part);
        let header = encode(br#"{"alg":"HS256","typ":"JWT"}"#);
        let signed = format!("{header}.{}", encode(claims.to_string().as_bytes()));
        let mut mac = match Hmac::<Sha256>::new_from_slice(self.server.secret.as_bytes()) {
            Ok(mac) => mac,
            Err(_) => unreachable!("HMAC takes keys of any length"),
        };
        mac.update(signed.as_bytes());
        format!("{signed}.{}", encode(&mac.finalize().into_bytes()))
    }
}

/// The bytes of every packet, sent once or again, in each direction.
fn counted(counters: &str) -> VoiceTraffic {
    let mut traffic = VoiceTraffic {
        received: 0,
        sent: 0,
    };
    for line in counters.lines() {
        let Some(rest) = line.strip_prefix("livekit_packet_bytes{") else {
            continue;
        };
        let Some((labels, value)) = rest.rsplit_once("} ") else {
            continue;
        };
        // Large counts are written like 2.934659e+06.
        let Ok(value) = value.trim().parse::<f64>() else {
            continue;
        };
        let bytes = value.max(0.0) as u64;
        if labels.contains("direction=\"incoming\"") {
            traffic.received += bytes;
        } else if labels.contains("direction=\"outgoing\"") {
            traffic.sent += bytes;
        }
    }
    traffic
}

fn sources(sends: Sends) -> Vec<&'static str> {
    let all = [(sends.microphone, "MICROPHONE"), (sends.camera, "CAMERA")];
    let all = all.into_iter().filter(|(may, _)| *may);
    all.map(|(_, source)| source).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_adds_up_both_directions() {
        let counters = "\
# HELP livekit_packet_bytes
livekit_packet_bytes{country=\"\",direction=\"incoming\",transmission=\"initial\"} 2.934659e+06
livekit_packet_bytes{country=\"\",direction=\"incoming\",transmission=\"retransmit\"} 41
livekit_packet_bytes{country=\"\",direction=\"outgoing\",transmission=\"initial\"} 1200
livekit_fec_bytes{direction=\"incoming\",type=\"received\"} 999
";
        let traffic = counted(counters);
        assert_eq!(traffic.received, 2_934_700);
        assert_eq!(traffic.sent, 1200);
    }
}
