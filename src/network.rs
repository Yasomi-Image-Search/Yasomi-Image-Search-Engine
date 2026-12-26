use crate::model::EngineError;
use reqwest::{Client, Url};
use std::{
    net::IpAddr,
    time::{Duration, SystemTime},
};
use tokio_util::sync::CancellationToken;

pub const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;

pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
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
                && !(a == 192 && b == 0 && c == 0)
                && !(a == 192 && b == 88 && c == 99)
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            // RFC 6052's well-known NAT64 prefix embeds an IPv4 destination.
            if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                let bytes = v.octets();
                let target = std::net::Ipv4Addr::new(bytes[12], bytes[13], bytes[14], bytes[15]);
                return public_ip(IpAddr::V4(target));
            }
            (s[0] & 0xe000) == 0x2000
                && s[0] != 0x2002
                && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8))
                && !(s[0] == 0x3fff && s[1] < 0x1000)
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

const MEDIA_TIMEOUT: Duration = Duration::from_secs(40);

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
            // Idle limit only: a total limit would abort large downloads on slow links.
            .read_timeout(MEDIA_TIMEOUT)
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
    // Previews hold a decode slot, so unlike downloads they keep a total limit.
    tokio::time::timeout(MEDIA_TIMEOUT, async {
        bounded_bytes(media_response(raw, cancel).await?, max, cancel).await
    })
    .await
    .map_err(|_| EngineError::Invalid("media request timed out".into()))?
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
    json_request(client.get(url), cancel, |_| {}).await
}

/// Retry replayable JSON GETs without dropping caller-supplied authorization.
/// This helper never caches responses and preserves the client's redirect policy.
pub(crate) async fn json_request(
    request: reqwest::RequestBuilder,
    cancel: &CancellationToken,
    mut on_delay: impl FnMut(Duration),
) -> Result<serde_json::Value, EngineError> {
    for attempt in 0..3u32 {
        let next = request
            .try_clone()
            .ok_or_else(|| EngineError::Invalid("JSON request cannot be retried".into()))?;
        let response = tokio::select! { biased; _ = cancel.cancelled() => return Err(EngineError::Cancelled), r = next.send() => r.map_err(EngineError::Network)? };
        let status = response.status();
        if status.as_u16() == 429 || status.is_server_error() {
            let explicit_delay = response
                .headers()
                .get("retry-after")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| retry_after(s, SystemTime::now()));
            let delay = explicit_delay
                .unwrap_or_else(|| Duration::from_secs((1 << attempt) + rand::random_range(0..=1)));
            on_delay(delay);
            // Do not retry sooner than a long Retry-After; surface it to the caller.
            if delay > Duration::from_secs(30) || attempt == 2 {
                if explicit_delay.is_some() || status.as_u16() == 429 {
                    return Err(EngineError::RetryAfter {
                        status: status.as_u16(),
                        retry_after_secs: delay
                            .as_secs()
                            .saturating_add(u64::from(delay.subsec_nanos() != 0)),
                    });
                }
                return Err(EngineError::Http(status.as_u16()));
            }
            tokio::select! { _ = cancel.cancelled() => return Err(EngineError::Cancelled), _ = tokio::time::sleep(delay) => {} }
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

fn retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    if let Ok(seconds) = value.trim().parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    httpdate::parse_http_date(value)
        .ok()
        .map(|deadline| deadline.duration_since(now).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_after_accepts_delta_and_http_date_without_retrying_early() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(retry_after("120", now), Some(Duration::from_secs(120)));
        let date = httpdate::fmt_http_date(now + Duration::from_secs(90));
        assert_eq!(retry_after(&date, now), Some(Duration::from_secs(90)));
        assert_eq!(
            retry_after(&httpdate::fmt_http_date(now - Duration::from_secs(1)), now),
            Some(Duration::ZERO)
        );
        assert!(retry_after("not a deadline", now).is_none());
    }
    #[tokio::test]
    async fn long_http_date_cooldown_does_not_trigger_an_immediate_retry() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let date = httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(120));
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0; 4096];
            let received = socket.read(&mut request).await.unwrap();
            assert!(received > 0, "mock rate-limit server received no request");
            socket.write_all(format!("HTTP/1.1 429 Too Many Requests\r\nRetry-After: {date}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
        });
        let result = json(
            &Client::new(),
            Url::parse(&format!("http://{address}/fixture")).unwrap(),
            &CancellationToken::new(),
        )
        .await;
        assert!(matches!(
            result,
            Err(EngineError::RetryAfter {
                status: 429,
                retry_after_secs: 119..=120
            })
        ));
        server.await.unwrap();
    }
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
            "192.0.0.1",
            "192.88.99.2",
            "192.88.99.255",
            "2001:db8::1",
            "::ffff:127.0.0.1",
            "2002:7f00:1::",
            "fc00::1",
            "3fff::1",
            "3fff:fff:ffff:ffff:ffff:ffff:ffff:ffff",
        ] {
            assert!(!public_ip(raw.parse().unwrap()), "{raw}");
        }
        for raw in ["8.8.8.8", "192.0.43.8", "2606:4700:4700::1111"] {
            assert!(public_ip(raw.parse().unwrap()), "{raw}");
        }
    }

    #[test]
    fn well_known_nat64_allows_only_public_embedded_ipv4_destinations() {
        for raw in ["64:ff9b::808:808", "64:ff9b::c000:2b08"] {
            assert!(public_ip(raw.parse().unwrap()), "{raw}");
            assert!(public_https(&format!("https://[{raw}]/image.jpg")).is_ok());
        }
        for raw in [
            "64:ff9b::",
            "64:ff9b::7f00:1",
            "64:ff9b::a00:1",
            "64:ff9b::ac10:1",
            "64:ff9b::c0a8:1",
            "64:ff9b::a9fe:a9fe",
            "64:ff9b::6440:1",
            "64:ff9b::c612:1",
            "64:ff9b::c000:1",
            "64:ff9b::c000:201",
            "64:ff9b::e000:1",
            "64:ff9b::f000:1",
            "64:ff9b:1::808:808",
        ] {
            assert!(!public_ip(raw.parse().unwrap()), "{raw}");
            assert!(public_https(&format!("https://[{raw}]/image.jpg")).is_err());
        }
    }
}
