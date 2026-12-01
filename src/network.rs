use crate::model::EngineError;
use reqwest::{Client, Url};
use std::{net::IpAddr, time::Duration};
use tokio_util::sync::CancellationToken;

pub const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;

pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, _, _] = v.octets();
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_unspecified()
                && !v.is_broadcast()
                && !v.is_multicast()
                && !v.is_documentation()
                && a != 0
                && a < 224
                && !(a == 100 && (64..=127).contains(&b))
                && !(a == 198 && (18..=19).contains(&b))
                && !(a == 192 && b == 0)
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            (s[0] & 0xe000) == 0x2000
                && s[0] != 0x2002
                && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8))
        }
    }
}

/// Reject userinfo, local addresses and non-TLS URLs before external operations.
pub fn public_https(raw: &str) -> Result<Url, EngineError> {
    let url = Url::parse(raw).map_err(|_| EngineError::Invalid("invalid URL".into()))?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some_and(|p| p != 443)
    {
        return Err(EngineError::Invalid(
            "URL must use public HTTPS without credentials".into(),
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| EngineError::Invalid("missing URL host".into()))?;
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        if !public_ip(ip) {
            return Err(EngineError::Invalid("non-public IP address".into()));
        }
        return Ok(url);
    }
    if !host.contains('.')
        || host.ends_with(".local")
        || host.ends_with(".localhost")
        || host.ends_with('.')
    {
        return Err(EngineError::Invalid("local hosts are forbidden".into()));
    }
    Ok(url)
}

pub fn client() -> Result<Client, EngineError> {
    Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Yasomi-Image-Search/0.1 (+https://github.com/Yasomi-Image-Search)")
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(25))
        .pool_max_idle_per_host(2)
        .build()
        .map_err(EngineError::Network)
}

/// Fetch remote media with public DNS pinning on every redirect hop.
/// No provider credentials or cookies are sent to media hosts.
pub async fn media_response(
    raw: &str,
    cancel: &CancellationToken,
) -> Result<reqwest::Response, EngineError> {
    let mut url = public_https(raw)?;
    for hop in 0..=4 {
        let host = url
            .host_str()
            .ok_or_else(|| EngineError::Invalid("missing media host".into()))?;
        let addresses: Vec<_> = tokio::select! {
            _=cancel.cancelled()=>return Err(EngineError::Cancelled),
            r=tokio::time::timeout(Duration::from_secs(8),tokio::net::lookup_host((host,443)))=>r.map_err(|_|EngineError::Invalid("media DNS lookup timed out".into()))??.collect(),
        };
        if addresses.is_empty() || addresses.iter().any(|a| !public_ip(a.ip())) {
            return Err(EngineError::Invalid(
                "media host resolves to a non-public address".into(),
            ));
        }
        let client = Client::builder()
            .https_only(true)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(host, &addresses)
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(40))
            .user_agent("Yasomi-Image-Search/0.1 (+https://github.com/Yasomi-Image-Search)")
            .build()
            .map_err(EngineError::Network)?;
        let response = tokio::select! { _=cancel.cancelled()=>return Err(EngineError::Cancelled),r=client.get(url.clone()).send()=>r.map_err(EngineError::Network)? };
        if response.status().is_redirection() {
            if hop == 4 {
                return Err(EngineError::Invalid("too many media redirects".into()));
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|h| h.to_str().ok())
                .ok_or_else(|| EngineError::Invalid("invalid media redirect".into()))?;
            url = public_https(
                url.join(location)
                    .map_err(|_| EngineError::Invalid("invalid media redirect URL".into()))?
                    .as_str(),
            )?;
            continue;
        }
        if !response.status().is_success() {
            return Err(EngineError::Http(response.status().as_u16()));
        }
        return Ok(response);
    }
    unreachable!()
}

pub async fn media_bytes(
    raw: &str,
    max: usize,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, EngineError> {
    if max == 0 || max > 100 * 1024 * 1024 {
        return Err(EngineError::Invalid("invalid media byte budget".into()));
    }
    bounded_bytes(media_response(raw, cancel).await?, max, cancel).await
}

pub async fn bounded_bytes(
    mut response: reqwest::Response,
    max: usize,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, EngineError> {
    if response.content_length().is_some_and(|n| n > max as u64) {
        return Err(EngineError::TooLarge);
    }
    let mut bytes = Vec::new();
    loop {
        let chunk = tokio::select! { biased; _ = cancel.cancelled() => return Err(EngineError::Cancelled), c = response.chunk() => c.map_err(EngineError::Network)? };
        let Some(chunk) = chunk else {
            break;
        };
        if bytes.len().saturating_add(chunk.len()) > max {
            return Err(EngineError::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub async fn json(
    client: &Client,
    url: Url,
    cancel: &CancellationToken,
) -> Result<serde_json::Value, EngineError> {
    for attempt in 0..3u32 {
        let response = tokio::select! { biased; _ = cancel.cancelled() => return Err(EngineError::Cancelled), r = client.get(url.clone()).send() => r.map_err(EngineError::Network)? };
        let status = response.status();
        if (status.as_u16() == 429 || status.is_server_error()) && attempt < 2 {
            let delay = response
                .headers()
                .get("retry-after")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or((1 << attempt) + rand::random_range(0..=1));
            // Do not retry sooner than a long Retry-After; surface it to the caller.
            if delay > 30 {
                return Err(EngineError::Http(status.as_u16()));
            }
            tokio::select! { _ = cancel.cancelled() => return Err(EngineError::Cancelled), _ = tokio::time::sleep(Duration::from_secs(delay)) => {} }
            continue;
        }
        if !status.is_success() {
            return Err(EngineError::Http(status.as_u16()));
        }
        return Ok(serde_json::from_slice(
            &bounded_bytes(response, MAX_JSON_BYTES, cancel).await?,
        )?);
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unsafe_urls() {
        for u in [
            "file:///etc/passwd",
            "http://example.org",
            "https://127.0.0.1/a",
            "https://169.254.169.254/",
            "https://[::1]/",
            "https://x.local/",
            "https://user:pass@example.org/",
        ] {
            assert!(public_https(u).is_err(), "{u}");
        }
        assert!(public_https("https://images.nasa.gov/a.jpg").is_ok());
    }

    #[test]
    fn public_addresses_exclude_transition_and_reserved_ranges() {
        for raw in [
            "100.64.0.1",
            "198.18.1.1",
            "192.0.2.1",
            "2001:db8::1",
            "::ffff:127.0.0.1",
            "2002:7f00:1::",
            "fc00::1",
        ] {
            assert!(!public_ip(raw.parse().unwrap()), "{raw}");
        }
        for raw in ["8.8.8.8", "2606:4700:4700::1111"] {
            assert!(public_ip(raw.parse().unwrap()), "{raw}");
        }
    }
}
