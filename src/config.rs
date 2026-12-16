//! Settings, read from environment variables. `.env.example` lists them.

use std::fmt;
use std::net::SocketAddr;

use ipnet::IpNet;
use url::Url;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub public_url: Url,
    pub listen: SocketAddr,
    pub smtp_url: String,
    pub mail_from: String,
    pub trusted_proxies: Vec<IpNet>,
    pub discord: Option<DiscordApp>,
}

#[derive(Clone)]
pub struct DiscordApp {
    /// Where Discord is. Only tests change it.
    pub url: Url,
    pub client_id: String,
    pub client_secret: String,
}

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
        let smtp_url = required("LOTS_SMTP_URL");
        let mail_from = required("LOTS_MAIL_FROM");

        let public_url = Url::parse(&public).ok().filter(is_site_address);
        if public_url.is_none() && !public.is_empty() {
            problems.push(
                "LOTS_PUBLIC_URL must be an https address with no path (http is allowed only for \
                 this computer)"
                    .into(),
            );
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
        match (public_url, listen) {
            (Some(public_url), Some(listen)) if problems.is_empty() => Ok(Self {
                database_url,
                public_url,
                listen,
                smtp_url,
                mail_from,
                trusted_proxies,
                discord,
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
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    (url.scheme() == "https" || (url.scheme() == "http" && local))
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
}
