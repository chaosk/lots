//! The cookies LOTS sets: secret codes that page scripts can't read.

use axum::http::{HeaderMap, HeaderValue, header};

use crate::config::Config;

/// `__Host-` makes browsers insist on https and on this exact site.
fn full_name(config: &Config, name: &str) -> String {
    let prefix = if config.secure() { "__Host-" } else { "" };
    format!("{prefix}lots_{name}")
}

pub fn read<'a>(headers: &'a HeaderMap, config: &Config, name: &str) -> Option<&'a str> {
    let wanted = full_name(config, name);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == wanted)
        .map(|(_, code)| code)
}

/// No seconds removes it.
pub fn write(config: &Config, name: &str, code: &str, seconds: i64) -> HeaderValue {
    let secure = if config.secure() { "; Secure" } else { "" };
    let name = full_name(config, name);
    format!("{name}={code}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}")
        .parse()
        .expect("codes are plain text")
}
