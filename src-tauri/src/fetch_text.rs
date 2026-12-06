//! Downloads a web page or text file for the readings feature. Done here, because the page itself may only talk to
//! the sites listed in its Content-Security-Policy.
//!
//! The address comes from a markdown file someone wrote (or a search result), so it is treated as untrusted
//! (OWASP "server-side request forgery"):
//!   - https only, on the standard port, with no user name or password in the address;
//!   - the address is looked up here and refused if it points at the user's own machine or network (loopback,
//!     private, link-local...). The check runs at the moment of connecting, so a site can't answer one thing when
//!     checked and another when used; every redirect is checked the same way, and there are at most 3;
//!   - no proxy (a proxy would do the looking up, past this check);
//!   - text only, at most MAX_BYTES (more is cut off, not an error), and 15 seconds at most.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, CONTENT_TYPE, LOCATION, USER_AGENT};
use serde::Serialize;
use url::{Host, Url};

const MAX_BYTES: usize = 1_000_000;
const MAX_REDIRECTS: usize = 3;
const TIMEOUT: Duration = Duration::from_secs(15);
const NOT_PUBLIC: &str = "That address is not on the public internet.";

#[derive(Serialize, Debug)]
pub struct FetchedText {
    pub text: String,
    /// The address finally reached, after any redirects.
    pub url: String,
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    const BLOCKED: [([u8; 4], u32); 10] = [
        ([0, 0, 0, 0], 8), ([10, 0, 0, 0], 8), ([100, 64, 0, 0], 10), ([127, 0, 0, 0], 8), ([169, 254, 0, 0], 16),
        ([172, 16, 0, 0], 12), ([192, 0, 0, 0], 24), ([192, 168, 0, 0], 16), ([198, 18, 0, 0], 15),
        ([224, 0, 0, 0], 3), // 224 and up: multicast, reserved
    ];
    let bits = u32::from(address);
    !BLOCKED.iter().any(|(network, length)| (bits ^ u32::from(Ipv4Addr::from(*network))) >> (32 - length) == 0)
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    // An IPv4 address written inside an IPv6 one (::ffff:a.b.c.d): judge the IPv4 address.
    if let Some(mapped) = address.to_ipv4_mapped() {
        return is_public_v4(mapped);
    }
    let first = address.segments()[0];
    !(address.is_unspecified()
        || address.is_loopback()
        || first & 0xfe00 == 0xfc00 // unique local
        || first & 0xffc0 == 0xfe80 // link local
        || first & 0xff00 == 0xff00 // multicast
        || address.segments()[..6] == [0x64, 0xff9b, 0, 0, 0, 0]) // IPv4 reached through NAT64
}

fn is_public_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

/// Looks a host name up like the system does, but fails if any address it gives is not public.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            if found.is_empty() || !found.iter().all(|entry| is_public_address(entry.ip())) {
                return Err(NOT_PUBLIC.into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// Fails unless `address` is one this app is willing to download from.
fn check_address(address: &str) -> Result<Url, String> {
    let url = Url::parse(address).map_err(|_| "That is not a web address.")?;
    if url.scheme() != "https" {
        return Err("Only https:// addresses can be used.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Addresses with a user name or password are not allowed.".into());
    }
    if url.port().is_some() {
        return Err("Only the standard port can be used.".into()); // `port()` is None for the standard one
    }
    // An address written as numbers is never looked up, so it is checked here.
    let public = match url.host() {
        Some(Host::Ipv4(address)) => is_public_v4(address),
        Some(Host::Ipv6(address)) => is_public_v6(address),
        Some(Host::Domain(_)) => true,
        None => false,
    };
    if public { Ok(url) } else { Err(NOT_PUBLIC.into()) }
}

fn request_error(error: reqwest::Error) -> String {
    if error.is_timeout() {
        return "The site took too long to answer.".into();
    }
    let mut cause: Option<&dyn std::error::Error> = Some(&error);
    while let Some(current) = cause {
        if current.to_string() == NOT_PUBLIC {
            return NOT_PUBLIC.into();
        }
        cause = current.source();
    }
    "Could not download that page.".into()
}

fn is_text(content_type: &str) -> bool {
    let lower = content_type.to_ascii_lowercase();
    ["text/", "application/xhtml+xml", "application/json"].iter().any(|kind| lower.starts_with(kind))
}

/// Downloads the text of `address`. The error is a message fit to show the user.
pub async fn fetch_text(address: &str) -> Result<FetchedText, String> {
    let mut url = check_address(address)?;
    let client = reqwest::Client::builder()
        .dns_resolver(Arc::new(PublicOnly))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .timeout(TIMEOUT)
        .build()
        .map_err(request_error)?;

    for _ in 0..=MAX_REDIRECTS {
        let mut response = client
            .get(url.clone())
            .header(USER_AGENT, "art-history-study-buddy/1.0")
            .header(ACCEPT, "text/html,text/plain,application/json;q=0.9")
            .send()
            .await
            .map_err(request_error)?;
        let status = response.status();
        let header = |name| response.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or("").to_string();
        let (location, content_type) = (header(LOCATION), header(CONTENT_TYPE));
        if status.is_redirection() && !location.is_empty() {
            let next = url.join(&location).map_err(|_| "That is not a web address.")?;
            url = check_address(next.as_str())?;
            continue;
        }
        if !status.is_success() {
            return Err(format!("The site answered with an error (HTTP {}).", status.as_u16()));
        }
        if !is_text(&content_type) {
            return Err("That address is not a web page or text file.".into());
        }
        let mut body = Vec::new();
        // A connection that drops part-way keeps what has arrived.
        while let Ok(Some(chunk)) = response.chunk().await {
            body.extend_from_slice(&chunk);
            if body.len() >= MAX_BYTES {
                body.truncate(MAX_BYTES);
                break;
            }
        }
        return Ok(FetchedText { text: String::from_utf8_lossy(&body).into_owned(), url: url.into() });
    }
    Err("Too many redirects.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Only addresses that are refused before any request is made, so these never touch the network.

    #[test]
    fn tells_public_addresses_from_private_ones() {
        let public = |text: &str| is_public_address(text.parse().unwrap());
        for address in ["8.8.8.8", "151.101.1.1", "2606:4700:4700::1111", "::ffff:8.8.8.8"] {
            assert!(public(address), "{address}");
        }
        for address in [
            "127.0.0.1", "10.1.2.3", "172.16.0.1", "172.31.255.255", "192.168.1.1", "169.254.169.254", "100.64.0.1",
            "0.0.0.0", "224.0.0.1", "255.255.255.255", "::1", "::", "fe80::1", "fc00::1", "fd12:3456::1",
            "::ffff:127.0.0.1", "::ffff:10.0.0.1", "::ffff:7f00:1", "::ffff:a00:1", "64:ff9b::7f00:1",
        ] {
            assert!(!public(address), "{address}");
        }
    }

    #[test]
    fn refuses_unsafe_addresses() {
        assert!(check_address("https://example.org/page?x=1").is_ok());
        for (address, reason) in [
            ("http://example.org/", "https"),
            ("file:///etc/passwd", "https"),
            ("not a url", "web address"),
            ("https://user:secret@example.org/", "user name"),
            ("https://example.org:8443/", "port"),
            ("https://127.0.0.1/", "public internet"),
            ("https://0x7f.1/", "public internet"),
            ("https://[::1]/", "public internet"),
            ("https://169.254.169.254/latest/meta-data/", "public internet"),
        ] {
            assert!(check_address(address).unwrap_err().contains(reason), "{address}");
        }
    }

    #[tokio::test]
    async fn refuses_a_host_name_that_points_at_this_machine() {
        assert_eq!(fetch_text("https://localhost/").await.unwrap_err(), NOT_PUBLIC);
    }
}
