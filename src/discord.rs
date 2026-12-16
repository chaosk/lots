//! Asking Discord who someone is. LOTS asks for nothing else, and forgets
//! Discord's tokens at once.

use std::time::Duration;

use lots_types::ErrorCode;
use reqwest::redirect::Policy;
use reqwest::{Client, Response};
use serde::Deserialize;
use url::Url;

use crate::config::DiscordApp;
use crate::error::{Error, Result};

#[derive(Clone)]
pub struct Discord {
    app: DiscordApp,
    client: Client,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct User {
    id: String,
}

impl Discord {
    pub fn new(app: DiscordApp) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(Policy::none())
            .build()
            .map_err(|_| Error::Internal("could not prepare requests to Discord".into()))?;
        Ok(Self { app, client })
    }

    /// Discord's page that asks the person to approve.
    pub fn approval_page(&self, state: &str, back: &str) -> String {
        let mut page = self.address("oauth2/authorize");
        page.query_pairs_mut()
            .append_pair("client_id", &self.app.client_id)
            .append_pair("response_type", "code")
            .append_pair("scope", "identify")
            .append_pair("redirect_uri", back)
            .append_pair("state", state);
        page.into()
    }

    /// The Discord ID of whoever approved.
    pub async fn who_approved(&self, code: &str, back: &str) -> Result<String> {
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", back),
            ("client_id", &self.app.client_id),
            ("client_secret", &self.app.client_secret),
        ];
        let token = self.client.post(self.address("api/oauth2/token"));
        let token: Token = read("token", token.form(&form).send().await).await?;
        let user = self.client.get(self.address("api/v10/users/@me"));
        let user = user.bearer_auth(&token.access_token).send().await;
        let user: User = read("user", user).await?;
        if user.id.is_empty() || !user.id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(unavailable("user", "an unusable ID"));
        }
        Ok(user.id)
    }

    fn address(&self, path: &str) -> Url {
        self.app.url.join(path).expect("a fixed path")
    }
}

async fn read<T: serde::de::DeserializeOwned>(
    what: &str,
    answer: reqwest::Result<Response>,
) -> Result<T> {
    let answer = answer.map_err(|err| unavailable(what, reason(&err)))?;
    if !answer.status().is_success() {
        return Err(unavailable(what, answer.status().as_str()));
    }
    answer
        .json()
        .await
        .map_err(|err| unavailable(what, reason(&err)))
}

fn reason(err: &reqwest::Error) -> &'static str {
    if err.is_timeout() {
        "no answer in time"
    } else if err.is_connect() {
        "no connection"
    } else {
        "an unreadable answer"
    }
}

/// What Discord sent isn't logged, because it can name a person or hold a
/// secret.
fn unavailable(what: &str, why: &str) -> Error {
    tracing::warn!("asking Discord for a {what} failed: {why}");
    ErrorCode::DiscordUnavailable.into()
}
