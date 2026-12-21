//! Sending email.

use std::sync::{Arc, Mutex};

use lettre::message::Mailbox;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::EmailServer;
use crate::error::{Error, Result};
use lots_types::ErrorCode;

#[derive(Clone, Debug)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Clone)]
pub enum Mailer {
    Smtp {
        transport: Box<AsyncSmtpTransport<Tokio1Executor>>,
        from: Mailbox,
    },
    /// Keeps mail instead of sending it, for tests.
    Outbox(Outbox),
}

#[derive(Clone, Default)]
pub struct Outbox(Arc<Mutex<OutboxState>>);

#[derive(Default)]
struct OutboxState {
    mail: Vec<Mail>,
    broken: bool,
}

impl Outbox {
    pub fn mail(&self) -> Vec<Mail> {
        self.0.lock().expect("outbox").mail.clone()
    }

    /// Makes sending fail, or work again.
    pub fn set_broken(&self, broken: bool) {
        self.0.lock().expect("outbox").broken = broken;
    }
}

impl Mailer {
    pub fn smtp(server: &EmailServer) -> Result<Self> {
        // The address can hold a password, so errors name only the setting.
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(&server.smtp_url)
            .map_err(|_| Error::Internal("LOTS_SMTP_URL is not usable".into()))?
            .timeout(Some(std::time::Duration::from_secs(10)))
            .build();
        let from = server
            .from
            .parse()
            .map_err(|_| Error::Internal("LOTS_MAIL_FROM is not an email address".into()))?;
        Ok(Self::Smtp {
            transport: Box::new(transport),
            from,
        })
    }

    pub async fn send(&self, mail: Mail) -> Result<()> {
        let unavailable = || Error::from(ErrorCode::EmailUnavailable);
        match self {
            Self::Smtp { transport, from } => {
                let to = mail.to.parse().map_err(|_| unavailable())?;
                let message = Message::builder()
                    .from(from.clone())
                    .to(to)
                    .subject(mail.subject)
                    .body(mail.body)
                    .map_err(|_| unavailable())?;
                transport.send(message).await.map_err(|err| {
                    // The server's reply can repeat the address, so it isn't logged.
                    tracing::warn!(
                        permanent = err.is_permanent(),
                        timeout = err.is_timeout(),
                        "an email could not be sent"
                    );
                    unavailable()
                })?;
                Ok(())
            }
            Self::Outbox(outbox) => {
                let mut state = outbox.0.lock().expect("outbox");
                if state.broken {
                    return Err(unavailable());
                }
                state.mail.push(mail);
                Ok(())
            }
        }
    }
}
