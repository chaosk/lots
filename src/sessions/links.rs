//! Files fetched from a link that someone pastes. Unless the server is set up
//! for a private network, only https links to public addresses are asked, so
//! that a link can't reach this server's own network. Each address a name has
//! is checked where the connection is made, so a name can't change its answer
//! between a check and the request.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode};
use url::Url;

/// Long enough for a slow host, short enough that nobody wonders.
const WAIT: Duration = Duration::from_secs(10);
const MOST_REDIRECTS: usize = 3;

/// Why a link gave no file, in words for the person who pasted it.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused(pub String);

impl Refused {
    fn new(why: impl Into<String>) -> Self {
        Self(why.into())
    }
}

/// The text behind a link, at most `most` bytes of it.
pub async fn fetch(link: &str, most: usize, private: bool) -> Result<String, Refused> {
    let url = usable(link, private)?;
    // Looked up first only to say what is wrong. `Addresses` is what keeps the
    // request out of private networks.
    if let Some(url::Host::Domain(name)) = url.host()
        && !private
    {
        let found = tokio::net::lookup_host((name, 0))
            .await
            .map_err(|_| Refused::new("There is no site with the name in that link."))?;
        let mut found = found.peekable();
        if found.peek().is_some() && !found.any(|address| public(address.ip())) {
            return Err(private_network());
        }
    }
    let client = Client::builder()
        .timeout(WAIT)
        .dns_resolver(Arc::new(Addresses { private }))
        .redirect(Policy::custom(move |attempt| {
            if attempt.previous().len() >= MOST_REDIRECTS {
                attempt.error("it sends you on too often")
            } else if let Err(Refused(why)) = allowed(attempt.url(), private) {
                attempt.error(why)
            } else {
                attempt.follow()
            }
        }))
        .user_agent(concat!("LOTS/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| Refused::new("This server can't fetch links right now."))?;
    let mut answer = client
        .get(url)
        .header(
            reqwest::header::ACCEPT,
            "application/json, text/plain;q=0.9, */*;q=0.1",
        )
        .send()
        .await
        .map_err(|err| Refused::new(failed(&err)))?;
    match answer.status() {
        status if status.is_success() => {}
        StatusCode::NOT_FOUND | StatusCode::GONE => {
            return Err(Refused::new("Nothing is at that link."));
        }
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            return Err(Refused::new(
                "That link isn't public. Make the file public, or download it and import it from your device.",
            ));
        }
        status => {
            return Err(Refused::new(format!(
                "The site at that link answered with an error ({}).",
                status.as_u16()
            )));
        }
    }
    let too_big = || Refused::new(format!("The file at that link is over {} KB.", most / 1024));
    if answer
        .content_length()
        .is_some_and(|length| length > most as u64)
    {
        return Err(too_big());
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer
        .chunk()
        .await
        .map_err(|err| Refused::new(failed(&err)))?
    {
        if body.len() + chunk.len() > most {
            return Err(too_big());
        }
        body.extend_from_slice(&chunk);
    }
    let text =
        String::from_utf8(body).map_err(|_| Refused::new("The file at that link isn't text."))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if text.trim_start().starts_with('<') {
        return Err(Refused::new(
            "That link leads to a web page, not to the file. Use the link to the file itself, often called raw.",
        ));
    }
    Ok(text.to_string())
}

/// The link to ask, if it may be asked. A file on GitHub's site is asked for
/// as the file itself, which is what people tend to copy.
fn usable(link: &str, private: bool) -> Result<Url, Refused> {
    let mut url = Url::parse(link.trim())
        .map_err(|_| Refused::new("That isn't a link. It should start with https://"))?;
    if url.host_str() == Some("github.com") {
        let parts: Vec<String> = url
            .path_segments()
            .map(|parts| parts.map(str::to_string).collect())
            .unwrap_or_default();
        if let [owner, repository, blob, rest @ ..] = parts.as_slice()
            && blob == "blob"
            && !rest.is_empty()
        {
            let path = format!("/{owner}/{repository}/{}", rest.join("/"));
            url = Url::parse(&format!("https://raw.githubusercontent.com{path}"))
                .map_err(|_| Refused::new("That isn't a link to a file."))?;
        }
    }
    allowed(&url, private)?;
    Ok(url)
}

/// Whether a link, or one that a site sends on to, may be asked.
fn allowed(url: &Url, private: bool) -> Result<(), Refused> {
    match url.scheme() {
        "https" => {}
        "http" if private => {}
        _ => return Err(Refused::new("Only https:// links can be used.")),
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Refused::new("A link with a password in it can't be used."));
    }
    let literal = match url.host() {
        Some(url::Host::Ipv4(ip)) => Some(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => Some(IpAddr::V6(ip)),
        Some(url::Host::Domain(_)) => None,
        None => return Err(Refused::new("That link has no site in it.")),
    };
    // Names are checked as they are looked up, in `Addresses`.
    if literal.is_some_and(|ip| !private && !public(ip)) {
        return Err(private_network());
    }
    Ok(())
}

fn private_network() -> Refused {
    Refused::new("That link leads into a private network, which this server doesn't fetch from.")
}

/// What went wrong on the way, without anything from the error itself, which
/// could tell what is inside a private network.
fn failed(err: &reqwest::Error) -> &'static str {
    if err.is_timeout() {
        "The site at that link didn't answer in time."
    } else if err.is_redirect() {
        "That link sends you on somewhere this server doesn't fetch from."
    } else if err.is_connect() {
        "The site at that link can't be reached from this server."
    } else {
        "The file at that link couldn't be fetched."
    }
}

/// Looks up a name, keeping only the addresses that may be asked.
struct Addresses {
    private: bool,
}

impl Resolve for Addresses {
    fn resolve(&self, name: Name) -> Resolving {
        let private = self.private;
        Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0)).await?;
            let usable: Vec<SocketAddr> = found
                .filter(|address| private || public(address.ip()))
                .collect();
            if usable.is_empty() {
                return Err(private_network().0.into());
            }
            Ok(Box::new(usable.into_iter()) as Addrs)
        })
    }
}

/// Whether anyone on the internet could reach this address, as far as its
/// number tells.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || a == 0
        // Shared by internet providers, behind their own address.
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        // For testing networks.
        || (a == 198 && (18..20).contains(&b))
        // Reserved, broadcast included.
        || a >= 240)
}

fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return public_v4(v4);
    }
    let first = ip.segments()[0];
    // 64:ff9b::/96 carries an IPv4 address.
    if ip.segments()[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        let [.., a, b, c, d] = ip.octets();
        return public_v4(Ipv4Addr::new(a, b, c, d));
    }
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        // Unique local.
        || (first & 0xfe00) == 0xfc00
        // Link local.
        || (first & 0xffc0) == 0xfe80
        // Documentation.
        || (first == 0x2001 && ip.segments()[1] == 0x0db8)
        // The old IPv4-compatible addresses.
        || ip.segments()[..6] == [0; 6])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_can_be_asked() {
        let private = [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.9",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2001:db8::1",
        ];
        for ip in private {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "1.1.1.1",
            "140.82.112.3",
            "2606:4700::1111",
            "64:ff9b::101:101",
        ] {
            assert!(public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn a_link_must_be_https_and_lead_to_a_public_site() {
        let refused = |link: &str| usable(link, false).unwrap_err().0;
        assert!(refused("http://example.com/a.json").contains("https"));
        assert!(refused("ftp://example.com/a.json").contains("https"));
        assert!(refused("file:///etc/passwd").contains("https"));
        assert!(refused("a.json").contains("isn't a link"));
        assert!(refused("https://127.0.0.1/a.json").contains("private network"));
        assert!(refused("https://[::1]/a.json").contains("private network"));
        assert!(refused("https://user:secret@example.com/a.json").contains("password"));
        assert!(usable("https://example.com/a.json", false).is_ok());
        // A server in a private network may ask its neighbours.
        assert!(usable("http://127.0.0.1:4000/a.json", true).is_ok());
    }

    #[test]
    fn a_file_on_githubs_site_is_asked_for_as_itself() {
        let link = "https://github.com/someone/scripts/blob/main/night/rock.json";
        assert_eq!(
            usable(link, false).unwrap().as_str(),
            "https://raw.githubusercontent.com/someone/scripts/main/night/rock.json"
        );
        let other = "https://github.com/someone/scripts";
        assert_eq!(usable(other, false).unwrap().as_str(), other);
    }
}
