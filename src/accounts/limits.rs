//! Limits on repeated requests, counted in the database so every server shares
//! them.

use std::convert::Infallible;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use diesel::prelude::*;
use diesel::upsert::excluded;
use diesel_async::RunQueryDsl;
use ipnet::IpNet;
use jiff::{RoundMode, SignedDuration, Timestamp, TimestampRound, Unit};

use super::codes;
use crate::error::{Error, Result};
use crate::schema::request_counts;
use crate::serve::Web;
use crate::store::Connection;

/// Counts a request against `key`, and refuses it past `max` in the clock hour.
/// Keys name people's addresses, so only their hashes are kept.
pub async fn hourly(conn: &mut Connection, key: &str, max: i32, now: Timestamp) -> Result<()> {
    let hour = SignedDuration::from_hours(1);
    let hours = TimestampRound::new()
        .smallest(Unit::Hour)
        .mode(RoundMode::Trunc);
    let window = now
        .round(hours)
        .map_err(|err| Error::Internal(err.to_string()))?;
    let key = URL_SAFE_NO_PAD.encode(codes::hash(key));
    let count: i32 = diesel::insert_into(request_counts::table)
        .values((
            request_counts::key.eq(key),
            request_counts::window_start.eq(window),
            request_counts::count.eq(1),
        ))
        .on_conflict((request_counts::key, request_counts::window_start))
        .do_update()
        .set(request_counts::count.eq(request_counts::count + excluded(request_counts::count)))
        .returning(request_counts::count)
        .get_result(conn)
        .await?;
    if count > max {
        let left = (window + hour).duration_since(now).as_secs().max(1);
        return Err(Error::TooMany {
            retry_after_seconds: left.unsigned_abs(),
        });
    }
    Ok(())
}

/// Where a request came from, for limits.
pub struct Caller(pub IpAddr);

impl Caller {
    /// People with IPv6 usually hold a whole /64, so it counts as one place.
    pub fn key(&self) -> String {
        match self.0 {
            IpAddr::V4(ip) => ip.to_string(),
            IpAddr::V6(ip) => {
                let prefix = u128::from(ip) & !u128::from(u64::MAX);
                format!("{}/64", Ipv6Addr::from(prefix))
            }
        }
    }
}

impl FromRequestParts<Web> for Caller {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        web: &Web,
    ) -> std::result::Result<Self, Infallible> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or(IpAddr::V6(Ipv6Addr::UNSPECIFIED), |info| info.0.ip());
        Ok(Self(caller(
            peer,
            &parts.headers,
            &web.config.trusted_proxies,
        )))
    }
}

/// Each trusted proxy adds the address it heard from to the end of
/// `X-Forwarded-For`, so the caller is the last one that isn't a proxy.
/// Anything before it was sent by the caller and can't be believed.
fn caller(peer: IpAddr, headers: &HeaderMap, trusted: &[IpNet]) -> IpAddr {
    let is_trusted = |ip: &IpAddr| trusted.iter().any(|net| net.contains(ip));
    let peer = peer.to_canonical();
    if !is_trusted(&peer) {
        return peer;
    }
    let mut nearest = peer;
    for value in headers.get_all("x-forwarded-for").iter().rev() {
        for part in value.to_str().unwrap_or_default().rsplit(',') {
            let Ok(ip) = part.trim().parse::<IpAddr>() else {
                return nearest;
            };
            nearest = ip.to_canonical();
            if !is_trusted(&nearest) {
                return nearest;
            }
        }
    }
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(peer: &str, forwarded: &str) -> String {
        let mut headers = HeaderMap::new();
        if !forwarded.is_empty() {
            headers.insert("x-forwarded-for", forwarded.parse().unwrap());
        }
        let trusted = ["10.0.0.0/8".parse().unwrap()];
        caller(peer.parse().unwrap(), &headers, &trusted).to_string()
    }

    #[test]
    fn only_trusted_proxies_can_name_the_caller() {
        assert_eq!(from("203.0.113.9", "198.51.100.1"), "203.0.113.9");
        assert_eq!(from("10.0.0.2", "198.51.100.1"), "198.51.100.1");
        // The caller wrote the first address; the proxies wrote the rest.
        assert_eq!(
            from("10.0.0.2", "1.1.1.1, 198.51.100.1, 10.0.0.3"),
            "198.51.100.1"
        );
        assert_eq!(from("10.0.0.2", "nonsense"), "10.0.0.2");
        assert_eq!(from("10.0.0.2", ""), "10.0.0.2");
    }

    #[test]
    fn an_ipv6_network_counts_as_one_place() {
        let key = |ip: &str| Caller(ip.parse().unwrap()).key();
        assert_eq!(key("2001:db8:1:2::1"), key("2001:db8:1:2:ffff::9"));
        assert_ne!(key("2001:db8:1:2::1"), key("2001:db8:1:3::1"));
    }
}
