//! The live connection between a browser and a session.

use std::time::Duration;

use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code};
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use lots_types::ErrorCode;
use lots_types::sessions::{Said, Told, closed};
use tokio::time::{Instant, timeout};

use super::live::{Connection, Out, Viewer};
use crate::accounts::devices::SignedIn;
use crate::accounts::origin;
use crate::error::Result;
use crate::serve::Web;

/// Far more than any command needs. A copy of the board is the largest.
const LARGEST_MESSAGE: usize = 64 * 1024;
/// How many messages may come at once, and how soon there can be another.
const BURST: u32 = 30;
const ANOTHER_AFTER: Duration = Duration::from_millis(100);
const PING_EVERY: Duration = Duration::from_secs(10);
/// A browser that stays silent this long is gone, even if nobody said so.
const SILENCE: Duration = Duration::from_secs(25);
const SEND_WITHIN: Duration = Duration::from_secs(10);

pub async fn open(
    State(web): State<Web>,
    person: SignedIn,
    Path(id): Path<String>,
    headers: HeaderMap,
    upgrade: std::result::Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Result<Response> {
    // Other sites' pages can open sockets here too, and bring the cookie.
    if !origin::is_own(&web.config, &headers) {
        return Err(ErrorCode::WrongOrigin.into());
    }
    let upgrade = upgrade.map_err(|_| ErrorCode::InvalidRequest)?;
    let viewer = Viewer {
        account: person.account.id,
        device: person.device,
    };
    // Whether they are in this session, its own task looks.
    let id = id.parse().map_err(|_| ErrorCode::NotFound)?;
    let connection = web.sessions.join(&web, id, viewer).await?;
    // A whole frame is read before its message is measured.
    Ok(upgrade
        .max_message_size(LARGEST_MESSAGE)
        .max_frame_size(LARGEST_MESSAGE)
        .on_upgrade(move |socket| talk(web, socket, connection)))
}

async fn talk(web: Web, mut socket: WebSocket, mut connection: Connection) {
    let code = exchange(&web, &mut socket, &mut connection).await;
    // Leave the session before waiting for the browser.
    drop(connection);
    let Some(code) = code else {
        return;
    };
    let frame = CloseFrame {
        code,
        reason: "".into(),
    };
    if send(&mut socket, Message::Close(Some(frame))).await {
        // Until the browser has read that, it must not look like a failure.
        let _ = timeout(Duration::from_secs(2), async {
            while let Some(Ok(_)) = socket.recv().await {}
        })
        .await;
    }
}

/// Passes messages on until one side ends it. Gives the code to close with, if
/// the browser is still there.
async fn exchange(web: &Web, socket: &mut WebSocket, connection: &mut Connection) -> Option<u16> {
    let mut ping = tokio::time::interval(PING_EVERY);
    let mut heard = Instant::now();
    let mut pace = Pace::new();
    loop {
        tokio::select! {
            out = connection.out.recv() => match out {
                Some(Out::Text(text)) => {
                    if !send(socket, Message::text(text)).await {
                        return None;
                    }
                }
                Some(Out::Close(code)) => return Some(code),
                None => return Some(closed::RECONNECT),
            },
            message = socket.recv() => {
                heard = Instant::now();
                match message {
                    Some(Ok(Message::Text(text))) => {
                        pace.wait().await;
                        match serde_json::from_str(&text) {
                            Ok(Said::Asked(asked)) => connection.ask(asked).await,
                            Ok(Said::Chat(message)) => connection.say(message).await,
                            Ok(Said::Voice(said)) => connection.voice(said),
                            Ok(Said::Ping { ping }) => {
                                let now = web.clock.now().as_millisecond();
                                let pong = serde_json::to_string(&Told::Pong { ping, now }).ok()?;
                                if !send(socket, Message::text(pong)).await {
                                    return None;
                                }
                            }
                            Err(_) => return Some(close_code::POLICY),
                        }
                    }
                    Some(Ok(Message::Binary(_))) => return Some(close_code::POLICY),
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    Some(Ok(Message::Close(_)) | Err(_)) | None => return None,
                }
            },
            _ = ping.tick() => {
                if heard.elapsed() > SILENCE || !send(socket, Message::Ping(Vec::new().into())).await {
                    return None;
                }
            }
        }
    }
}

/// Slows down a browser that says too much.
struct Pace {
    left: u32,
    since: Instant,
}

impl Pace {
    fn new() -> Self {
        Self {
            left: BURST,
            since: Instant::now(),
        }
    }

    async fn wait(&mut self) {
        while self.since.elapsed() >= ANOTHER_AFTER && self.left < BURST {
            self.since += ANOTHER_AFTER;
            self.left += 1;
        }
        if self.left == BURST {
            self.since = Instant::now();
        }
        if self.left == 0 {
            tokio::time::sleep_until(self.since + ANOTHER_AFTER).await;
            self.since = Instant::now();
        } else {
            self.left -= 1;
        }
    }
}

async fn send(socket: &mut WebSocket, message: Message) -> bool {
    matches!(timeout(SEND_WITHIN, socket.send(message)).await, Ok(Ok(())))
}
