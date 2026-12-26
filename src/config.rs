//! Settings, read from environment variables. `.env.example` lists them.

use std::fmt;
use std::net::SocketAddr;

use ipnet::IpNet;
use url::Url;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    /// How many connections to the database are open at most.
    pub database_connections: usize,
    pub public_url: Url,
    pub listen: SocketAddr,
    pub trusted_proxies: Vec<IpNet>,
    /// How people get in. There is at least one way.
    pub email: Option<EmailServer>,
    pub discord: Option<DiscordApp>,
    /// Whether people can play without signing in.
    pub guests: bool,
    /// Whether a link to a file may lead into a private network, such as this
    /// server's own, and may be http. Only for a server in such a network.
    pub private_links: bool,
    pub voice: Option<VoiceServer>,
    /// What the site calls itself: in titles, on pages, and in emails.
    pub name: String,
}

/// Where links to sign in are sent from.
#[derive(Clone)]
pub struct EmailServer {
    pub smtp_url: String,
    pub from: String,
}

#[derive(Clone)]
pub struct DiscordApp {
    /// Where Discord is. Only tests change it.
    pub url: Url,
    pub client_id: String,
    pub client_secret: String,
}

/// LiveKit, which carries sound and pictures.
#[derive(Clone)]
pub struct VoiceServer {
    /// Where browsers find it.
    pub url: Url,
    /// Where LOTS finds it.
    pub api: Url,
    pub key: String,
    pub secret: String,
}

/// How long the site's name can be.
const NAME_LONGEST: usize = 40;

/// What LiveKit asks for.
const SECRET_SHORTEST: usize = 32;

/// Everything wrong with the settings, by name. Never includes values, which
/// may be secret.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigError(pub Vec<String>);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "check these settings: {}", self.0.join("; "))
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::read(|name| std::env::var(name).ok())
    }

    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |name: &str| {
            get(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let mut problems = Vec::new();
        let mut required = |name: &str| {
            get(name).unwrap_or_else(|| {
                problems.push(format!("{name} is missing"));
                String::new()
            })
        };
        let database_url = required("DATABASE_URL");
        let public = required("LOTS_PUBLIC_URL");

        let public_url = Url::parse(&public).ok().filter(is_site_address);
        if public_url.is_none() && !public.is_empty() {
            problems.push(
                "LOTS_PUBLIC_URL must be an https address with no path (http is allowed only for \
                 this computer)"
                    .into(),
            );
        }
        let name = get("LOTS_NAME").unwrap_or_else(|| "LOTS".into());
        if name.chars().count() > NAME_LONGEST || name.chars().any(char::is_control) {
            problems.push(format!(
                "LOTS_NAME must be at most {NAME_LONGEST} characters, on one line"
            ));
        }
        let connections = get("LOTS_DATABASE_CONNECTIONS").unwrap_or_else(|| "10".into());
        let database_connections = connections.parse().unwrap_or(0);
        if !(1..=1000).contains(&database_connections) {
            problems.push("LOTS_DATABASE_CONNECTIONS must be a number from 1 to 1000".into());
        }
        let listen = get("LOTS_LISTEN").unwrap_or_else(|| "127.0.0.1:4000".into());
        let listen = listen.parse().ok();
        if listen.is_none() {
            problems.push("LOTS_LISTEN must be an address and port".into());
        }
        let mut trusted_proxies = Vec::new();
        for part in get("LOTS_TRUSTED_PROXIES")
            .iter()
            .flat_map(|v| v.split(','))
        {
            match part.trim().parse() {
                Ok(net) => trusted_proxies.push(net),
                Err(_) => {
                    problems.push("LOTS_TRUSTED_PROXIES must be networks such as 10.0.0.0/8".into())
                }
            }
        }
        let email = match (get("LOTS_SMTP_URL"), get("LOTS_MAIL_FROM")) {
            (Some(smtp_url), Some(from)) => Some(EmailServer { smtp_url, from }),
            (None, None) => None,
            _ => {
                problems.push("LOTS_SMTP_URL and LOTS_MAIL_FROM go together".into());
                None
            }
        };
        let discord = match (
            get("LOTS_DISCORD_CLIENT_ID"),
            get("LOTS_DISCORD_CLIENT_SECRET"),
        ) {
            (Some(client_id), Some(client_secret)) => {
                let url = get("LOTS_DISCORD_URL").unwrap_or_else(|| "https://discord.com".into());
                match Url::parse(&url).ok().filter(is_site_address) {
                    Some(url) => Some(DiscordApp {
                        url,
                        client_id,
                        client_secret,
                    }),
                    None => {
                        problems.push("LOTS_DISCORD_URL must be an https address".into());
                        None
                    }
                }
            }
            (None, None) => None,
            _ => {
                problems.push(
                    "LOTS_DISCORD_CLIENT_ID and LOTS_DISCORD_CLIENT_SECRET go together".into(),
                );
                None
            }
        };
        let guests = match get("LOTS_GUESTS").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => {
                problems.push("LOTS_GUESTS must be true or false".into());
                false
            }
        };
        let private_links = match get("LOTS_PRIVATE_LINKS").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => {
                problems.push("LOTS_PRIVATE_LINKS must be true or false".into());
                false
            }
        };
        if email.is_none() && discord.is_none() && !guests {
            problems.push(
                "nobody could get in: set up email (LOTS_SMTP_URL and LOTS_MAIL_FROM), Discord \
                 (LOTS_DISCORD_CLIENT_ID and LOTS_DISCORD_CLIENT_SECRET) or guests \
                 (LOTS_GUESTS=true)"
                    .into(),
            );
        }
        let voice = [
            "LOTS_LIVEKIT_URL",
            "LOTS_LIVEKIT_API",
            "LOTS_LIVEKIT_KEY",
            "LOTS_LIVEKIT_SECRET",
        ];
        let voice = match voice.map(&get) {
            [None, None, None, None] => None,
            [Some(url), Some(api), Some(key), Some(secret)] => {
                let url = Url::parse(&url).ok().filter(is_voice_address);
                if url.is_none() {
                    problems.push(
                        "LOTS_LIVEKIT_URL must be a wss address with no path (ws is allowed only \
                         for this computer)"
                            .into(),
                    );
                }
                let api = Url::parse(&api).ok();
                let api = api.filter(|api| matches!(api.scheme(), "http" | "https"));
                if api.is_none() {
                    problems.push("LOTS_LIVEKIT_API must be an http or https address".into());
                }
                if secret.len() < SECRET_SHORTEST {
                    problems.push(format!(
                        "LOTS_LIVEKIT_SECRET must have at least {SECRET_SHORTEST} characters"
                    ));
                }
                url.zip(api).map(|(url, api)| VoiceServer {
                    url,
                    api,
                    key,
                    secret,
                })
            }
            _ => {
                problems.push(
                    "LOTS_LIVEKIT_URL, LOTS_LIVEKIT_API, LOTS_LIVEKIT_KEY and LOTS_LIVEKIT_SECRET go \
                     together"
                        .into(),
                );
                None
            }
        };
        match (public_url, listen) {
            (Some(public_url), Some(listen)) if problems.is_empty() => Ok(Self {
                database_url,
                database_connections,
                public_url,
                listen,
                trusted_proxies,
                email,
                discord,
                guests,
                private_links,
                voice,
                name,
            }),
            _ => Err(ConfigError(problems)),
        }
    }

    /// Whether cookies can be limited to https.
    pub fn secure(&self) -> bool {
        self.public_url.scheme() == "https"
    }
}

fn is_site_address(url: &Url) -> bool {
    is_address(url, "https", "http")
}

fn is_voice_address(url: &Url) -> bool {
    is_address(url, "wss", "ws")
}

/// An address without a path. Only this computer can do without encryption.
fn is_address(url: &Url, encrypted: &str, open: &str) -> bool {
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    (url.scheme() == encrypted || (url.scheme() == open && local))
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn read(changes: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let mut vars = HashMap::from([
            ("DATABASE_URL", "postgres://u:hunter2@db/lots"),
            ("LOTS_PUBLIC_URL", "https://lots.example"),
            ("LOTS_SMTP_URL", "smtp://mail"),
            ("LOTS_MAIL_FROM", "lots@lots.example"),
        ]);
        vars.extend(changes.iter().copied());
        Config::read(|name| vars.get(name).map(|value| value.to_string()))
    }

    #[test]
    fn complete_settings_are_accepted() {
        let config = read(&[("LOTS_TRUSTED_PROXIES", "10.0.0.0/8, ::1/128")])
            .ok()
            .unwrap();
        assert!(config.secure());
        assert_eq!(config.trusted_proxies.len(), 2);
        assert!(config.discord.is_none());
        assert_eq!(config.name, "LOTS");
    }

    #[test]
    fn the_site_can_have_another_name() {
        let config = read(&[("LOTS_NAME", " Town Hall ")]).ok().unwrap();
        assert_eq!(config.name, "Town Hall");
        let err = read(&[("LOTS_NAME", &"x".repeat(NAME_LONGEST + 1))])
            .err()
            .unwrap()
            .to_string();
        assert!(err.contains("LOTS_NAME"), "{err}");
    }

    #[test]
    fn every_problem_is_named_and_no_value_is_shown() {
        let err = read(&[
            ("DATABASE_URL", " "),
            ("LOTS_PUBLIC_URL", "http://lots.example"),
            ("LOTS_DISCORD_CLIENT_SECRET", "hunter2"),
        ])
        .err()
        .unwrap()
        .to_string();
        assert!(err.contains("DATABASE_URL is missing"), "{err}");
        assert!(err.contains("LOTS_PUBLIC_URL"), "{err}");
        assert!(err.contains("LOTS_DISCORD_CLIENT_ID"), "{err}");
        assert!(!err.contains("hunter2"), "{err}");
    }

    #[test]
    fn there_is_always_a_way_in() {
        let no_email = [("LOTS_SMTP_URL", ""), ("LOTS_MAIL_FROM", "")];
        let discord = [
            ("LOTS_DISCORD_CLIENT_ID", "lots"),
            ("LOTS_DISCORD_CLIENT_SECRET", "hunter2"),
        ];
        let guests = [("LOTS_GUESTS", "true")];
        let ways = |settings: &[&[(&str, &str)]]| {
            let config = read(&settings.concat())?;
            Ok((
                config.email.is_some(),
                config.discord.is_some(),
                config.guests,
            ))
        };
        assert_eq!(ways(&[]), Ok((true, false, false)));
        assert_eq!(ways(&[&guests]), Ok((true, false, true)));
        assert_eq!(ways(&[&no_email, &discord]), Ok((false, true, false)));
        assert_eq!(ways(&[&no_email, &guests]), Ok((false, false, true)));
        let refused = |settings: &[&[(&str, &str)]]| -> String {
            let refused: Result<_, ConfigError> = ways(settings);
            refused.unwrap_err().to_string()
        };
        let err = refused(&[&no_email]);
        assert!(err.contains("nobody could get in"), "{err}");
        let err = refused(&[&no_email, &[("LOTS_GUESTS", "false")]]);
        assert!(err.contains("nobody could get in"), "{err}");
        let err = refused(&[&guests, &no_email[1..]]);
        assert!(err.contains("go together"), "{err}");
        let err = refused(&[&[("LOTS_GUESTS", "maybe")]]);
        assert!(err.contains("LOTS_GUESTS must be"), "{err}");
    }

    #[test]
    fn voice_is_set_up_completely_or_not_at_all() {
        assert!(read(&[]).ok().unwrap().voice.is_none());
        let complete = [
            ("LOTS_LIVEKIT_URL", "wss://voice.lots.example"),
            ("LOTS_LIVEKIT_API", "http://voice:7880"),
            ("LOTS_LIVEKIT_KEY", "lots"),
            ("LOTS_LIVEKIT_SECRET", "hunter2-hunter2-hunter2-hunter2-"),
        ];
        assert!(read(&complete).ok().unwrap().voice.is_some());
        for missing in 0..complete.len() {
            let mut some = complete;
            some[missing].1 = "";
            let err = read(&some).err().unwrap().to_string();
            assert!(err.contains("go together"), "{err}");
        }
        for (wrong, value) in [
            (0, "ws://voice.lots.example"),
            (0, "wss://lots.example/voice"),
            (1, "voice:7880"),
            (3, "hunter2"),
        ] {
            let mut some = complete;
            some[wrong].1 = value;
            let err = read(&some).err().unwrap().to_string();
            assert!(err.contains(some[wrong].0), "{err}");
            assert!(!err.contains("hunter2"), "{err}");
        }
    }
}
