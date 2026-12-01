//! Optional confidential OAuth relay; deploy behind HTTPS with request-log redaction.
//! Transactions are bounded, short-lived, single-use and held only in memory.
use crate::{CancellationToken, accounts::TokenSet, auth::OAuthTransaction, network};
use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Path, RawQuery, State},
    http::{HeaderMap, StatusCode, header},
    middleware,
    response::Response,
    routing::{get, post},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

pub struct ServiceConfig {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
}
struct Transaction {
    created: Instant,
    challenge: String,
    oauth: Option<OAuthTransaction>,
    tokens: Option<TokenSet>,
    failed: bool,
}
struct Limits {
    clients: HashMap<IpAddr, (Instant, u32)>,
}
struct Service {
    config: ServiceConfig,
    client: reqwest::Client,
    transactions: Mutex<HashMap<String, Transaction>>,
    limits: Mutex<Limits>,
    token_endpoint: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    challenge: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Refresh {
    refresh_token: String,
}
type Shared = Arc<Service>;
type Failure = (StatusCode, &'static str);

pub fn router(config: ServiceConfig) -> Result<Router, crate::EngineError> {
    OAuthTransaction::pinterest(&config.client_id, &config.redirect_uri)?;
    if url::Url::parse(&config.redirect_uri)
        .map_err(|_| crate::EngineError::Invalid("invalid redirect".into()))?
        .path()
        != "/oauth/pinterest/callback"
    {
        return Err(crate::EngineError::Invalid(
            "redirect must use /oauth/pinterest/callback".into(),
        ));
    }
    if config.client_secret.is_empty() {
        return Err(crate::EngineError::Invalid(
            "missing confidential Pinterest secret".into(),
        ));
    }
    let service = Arc::new(Service {
        config,
        client: network::client()?,
        token_endpoint: "https://api.pinterest.com/v5/oauth/token".into(),
        transactions: Mutex::new(HashMap::new()),
        limits: Mutex::new(Limits {
            clients: HashMap::new(),
        }),
    });
    Ok(Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/v1/start", post(start))
        .route("/v1/result/{id}", get(result))
        .route("/v1/refresh", post(refresh))
        .route("/oauth/pinterest/callback", get(callback))
        .layer(DefaultBodyLimit::max(32_768))
        .layer(middleware::map_response(
            |mut response: Response| async move {
                response.headers_mut().insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static("no-store"),
                );
                response.headers_mut().insert(
                    header::REFERRER_POLICY,
                    header::HeaderValue::from_static("no-referrer"),
                );
                response.headers_mut().insert(
                    header::X_CONTENT_TYPE_OPTIONS,
                    header::HeaderValue::from_static("nosniff"),
                );
                response
            },
        ))
        .with_state(service))
}
async fn limit(service: &Shared, ip: IpAddr, max: u32) -> Result<(), Failure> {
    let mut limits = service.limits.lock().await;
    limits
        .clients
        .retain(|_, (created, _)| created.elapsed() < Duration::from_secs(60));
    if limits.clients.len() >= 1024 && !limits.clients.contains_key(&ip) {
        return Err((StatusCode::TOO_MANY_REQUESTS, "Try again later"));
    }
    let (_, count) = limits.clients.entry(ip).or_insert((Instant::now(), 0));
    *count += 1;
    if *count > max {
        return Err((StatusCode::TOO_MANY_REQUESTS, "Try again later"));
    }
    Ok(())
}
async fn start(
    State(service): State<Shared>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(request): Json<Start>,
) -> Result<Json<serde_json::Value>, Failure> {
    limit(&service, addr.ip(), 15).await?;
    if request.challenge.len() != 64 || !request.challenge.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err((StatusCode::BAD_REQUEST, "Invalid client challenge"));
    }
    let (oauth, authorization) =
        OAuthTransaction::pinterest(&service.config.client_id, &service.config.redirect_uri)
            .map_err(|_| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Authentication service is not configured",
                )
            })?;
    // The state is random and returned only in the browser's authorization URL.
    let id = authorization
        .query_pairs()
        .find(|(k, _)| k == "state")
        .expect("OAuth state")
        .1
        .into_owned();
    let mut transactions = service.transactions.lock().await;
    transactions.retain(|_, t| t.created.elapsed() < Duration::from_secs(600));
    if transactions.len() >= 1024 {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Authentication service is busy",
        ));
    }
    transactions.insert(
        id.clone(),
        Transaction {
            created: Instant::now(),
            challenge: request.challenge,
            oauth: Some(oauth),
            tokens: None,
            failed: false,
        },
    );
    Ok(Json(
        serde_json::json!({"id":id,"authorization_url":authorization.as_str()}),
    ))
}
async fn result(
    State(service): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<(StatusCode, Json<serde_json::Value>), Failure> {
    let secret = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or((StatusCode::UNAUTHORIZED, "Invalid transaction credential"))?;
    let challenge = format!("{:x}", Sha256::digest(secret.as_bytes()));
    let mut transactions = service.transactions.lock().await;
    let t = transactions.get_mut(&id).ok_or((
        StatusCode::NOT_FOUND,
        "Transaction expired or already consumed",
    ))?;
    if t.created.elapsed() >= Duration::from_secs(600) {
        transactions.remove(&id);
        return Err((StatusCode::GONE, "Transaction expired"));
    }
    if !constant_eq(challenge.as_bytes(), t.challenge.as_bytes()) {
        return Err((StatusCode::UNAUTHORIZED, "Invalid transaction credential"));
    }
    if t.failed {
        transactions.remove(&id);
        return Err((
            StatusCode::BAD_GATEWAY,
            "Pinterest authorization failed; reconnect",
        ));
    }
    if let Some(tokens) = t.tokens.take() {
        transactions.remove(&id);
        return Ok((
            StatusCode::OK,
            Json(
                serde_json::to_value(tokens)
                    .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Invalid token response"))?,
            ),
        ));
    }
    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({"status":"pending"})),
    ))
}
async fn callback(
    State(service): State<Shared>,
    RawQuery(query): RawQuery,
) -> Result<&'static str, Failure> {
    let query = query.ok_or((StatusCode::BAD_REQUEST, "Missing authorization parameters"))?;
    if query.len() > 8192 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Authorization parameters too large",
        ));
    }
    let mut callback = url::Url::parse(&service.config.redirect_uri).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Invalid service configuration",
        )
    })?;
    callback.set_query(Some(&query));
    let id = callback
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.into_owned())
        .ok_or((StatusCode::BAD_REQUEST, "Missing authorization state"))?;
    let oauth = {
        let mut transactions = service.transactions.lock().await;
        let t = transactions
            .get_mut(&id)
            .ok_or((StatusCode::BAD_REQUEST, "Unknown authorization transaction"))?;
        t.oauth.take().ok_or((
            StatusCode::BAD_REQUEST,
            "Authorization transaction already used",
        ))?
    };
    let code = match oauth.validate(callback.as_str()) {
        Ok(c) => c,
        Err(_) => {
            if let Some(t) = service.transactions.lock().await.get_mut(&id) {
                t.failed = true;
            }
            return Err((StatusCode::BAD_REQUEST, "Authorization validation failed"));
        }
    };
    let exchanged = exchange(
        &service,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &service.config.redirect_uri),
        ],
    )
    .await;
    let mut transactions = service.transactions.lock().await;
    if let Some(t) = transactions.get_mut(&id) {
        match exchanged {
            Ok(tokens) => t.tokens = Some(tokens),
            Err(_) => {
                t.failed = true;
                return Err((StatusCode::BAD_GATEWAY, "Pinterest token exchange failed"));
            }
        }
    }
    Ok("Pinterest authorization completed. Return to Yasomi. You may close this browser tab.")
}
async fn exchange(service: &Shared, form: &[(&str, &str)]) -> Result<TokenSet, Failure> {
    let response = service
        .client
        .post(&service.token_endpoint)
        .basic_auth(
            &service.config.client_id,
            Some(&service.config.client_secret),
        )
        .form(form)
        .send()
        .await
        .map_err(|_| (StatusCode::BAD_GATEWAY, "Pinterest token request failed"))?;
    if !response.status().is_success() {
        return Err((StatusCode::BAD_GATEWAY, "Pinterest rejected token request"));
    }
    let bytes = network::bounded_bytes(response, 65_536, &CancellationToken::new())
        .await
        .map_err(|_| (StatusCode::BAD_GATEWAY, "Invalid token response"))?;
    let tokens: TokenSet = serde_json::from_slice(&bytes)
        .map_err(|_| (StatusCode::BAD_GATEWAY, "Invalid token response"))?;
    tokens
        .validate()
        .map_err(|_| (StatusCode::BAD_GATEWAY, "Invalid token response"))?;
    Ok(tokens)
}
async fn refresh(
    State(service): State<Shared>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(request): Json<Refresh>,
) -> Result<Json<TokenSet>, Failure> {
    limit(&service, addr.ip(), 30).await?;
    if request.refresh_token.len() > 16_384 || request.refresh_token.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Invalid refresh token"));
    }
    Ok(Json(
        exchange(
            &service,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &request.refresh_token),
            ],
        )
        .await?,
    ))
}
pub fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::random_secret;

    fn service() -> Shared {
        Arc::new(Service {
            config: ServiceConfig {
                client_id: "123".into(),
                client_secret: "test-only".into(),
                redirect_uri: "https://auth.example.org/oauth/pinterest/callback".into(),
            },
            client: network::client().unwrap(),
            token_endpoint: "https://api.pinterest.com/v5/oauth/token".into(),
            transactions: Mutex::new(HashMap::new()),
            limits: Mutex::new(Limits {
                clients: HashMap::new(),
            }),
        })
    }
    fn headers(secret: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(
            header::AUTHORIZATION,
            format!("Bearer {secret}").parse().unwrap(),
        );
        h
    }

    #[tokio::test]
    async fn result_requires_client_proof_and_is_single_use() {
        let service = service();
        let secret = random_secret();
        let challenge = format!("{:x}", Sha256::digest(secret.as_bytes()));
        let Json(started) = start(
            State(service.clone()),
            ConnectInfo("127.0.0.1:1000".parse().unwrap()),
            Json(Start { challenge }),
        )
        .await
        .unwrap();
        let id = started["id"].as_str().unwrap().to_owned();
        assert_eq!(
            result(
                State(service.clone()),
                Path(id.clone()),
                headers(&random_secret())
            )
            .await
            .unwrap_err()
            .0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            result(State(service.clone()), Path(id.clone()), headers(&secret))
                .await
                .unwrap()
                .0,
            StatusCode::ACCEPTED
        );
        service
            .transactions
            .lock()
            .await
            .get_mut(&id)
            .unwrap()
            .tokens = Some(TokenSet {
            access_token: "test-only".into(),
            refresh_token: Some("test-refresh".into()),
            token_type: "bearer".into(),
            expires_in: 3600,
            scope: "pins:read".into(),
            refresh_token_expires_in: None,
        });
        let (status, Json(delivered)) =
            result(State(service.clone()), Path(id.clone()), headers(&secret))
                .await
                .unwrap();
        assert_eq!(status, StatusCode::OK);
        assert_eq!(delivered["access_token"], "test-only");
        assert_eq!(
            result(State(service.clone()), Path(id), headers(&secret))
                .await
                .unwrap_err()
                .0,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn expired_transaction_is_removed_and_cannot_leak_tokens() {
        let service = service();
        let secret = random_secret();
        let challenge = format!("{:x}", Sha256::digest(secret.as_bytes()));
        service.transactions.lock().await.insert(
            "expired".into(),
            Transaction {
                created: Instant::now() - Duration::from_secs(601),
                challenge,
                oauth: None,
                tokens: None,
                failed: false,
            },
        );
        assert_eq!(
            result(
                State(service.clone()),
                Path("expired".into()),
                headers(&secret)
            )
            .await
            .unwrap_err()
            .0,
            StatusCode::GONE
        );
        assert!(service.transactions.lock().await.is_empty());
    }

    #[tokio::test]
    async fn rate_limit_bounds_transaction_creation() {
        let service = service();
        let ip = "127.0.0.1".parse().unwrap();
        for _ in 0..15 {
            assert!(limit(&service, ip, 15).await.is_ok());
        }
        assert_eq!(
            limit(&service, ip, 15).await.unwrap_err().0,
            StatusCode::TOO_MANY_REQUESTS
        );
    }

    #[tokio::test]
    async fn callback_unknown_state_does_not_exchange_tokens() {
        let service = service();
        assert_eq!(
            callback(
                State(service),
                RawQuery(Some("code=test&state=unknown".into()))
            )
            .await
            .unwrap_err()
            .0,
            StatusCode::BAD_REQUEST
        );
    }
    #[test]
    fn secrets_are_random_and_comparison_rejects_mismatch() {
        let a = random_secret();
        let b = random_secret();
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
        assert!(constant_eq(a.as_bytes(), a.as_bytes()));
        assert!(!constant_eq(a.as_bytes(), b.as_bytes()));
        assert!(!constant_eq(a.as_bytes(), b"short"));
    }
    #[test]
    fn service_rejects_bad_redirect() {
        assert!(
            router(ServiceConfig {
                client_id: "123".into(),
                client_secret: "test-only".into(),
                redirect_uri: "http://localhost/callback".into()
            })
            .is_err()
        );
    }

    #[tokio::test]
    async fn confidential_exchange_and_refresh_use_official_form_contract() {
        use axum::extract::Form;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mock=Router::new().route("/token",post(|headers:HeaderMap,Form(fields):Form<HashMap<String,String>>|async move{
            assert_eq!(headers[header::AUTHORIZATION],"Basic MTIzOnRlc3Qtb25seQ==");
            match fields["grant_type"].as_str(){"authorization_code"=>{assert_eq!(fields["code"],"test-code");assert_eq!(fields["redirect_uri"],"https://auth.example.org/oauth/pinterest/callback");},"refresh_token"=>assert_eq!(fields["refresh_token"],"test-refresh"),_=>panic!("unexpected grant")};
            Json(serde_json::json!({"access_token":"test-access","token_type":"bearer","expires_in":3600,"refresh_token":"test-refresh","scope":"pins:read"}))
        }));
        let task = tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() });
        let s = Service {
            config: ServiceConfig {
                client_id: "123".into(),
                client_secret: "test-only".into(),
                redirect_uri: "https://auth.example.org/oauth/pinterest/callback".into(),
            },
            client: reqwest::Client::new(),
            transactions: Mutex::new(HashMap::new()),
            limits: Mutex::new(Limits {
                clients: HashMap::new(),
            }),
            token_endpoint: format!("http://{address}/token"),
        };
        let s = Arc::new(s);
        let token = exchange(
            &s,
            &[
                ("grant_type", "authorization_code"),
                ("code", "test-code"),
                ("redirect_uri", &s.config.redirect_uri),
            ],
        )
        .await
        .unwrap();
        assert_eq!(token.access_token, "test-access");
        let Json(token) = refresh(
            State(s),
            ConnectInfo("127.0.0.1:1000".parse().unwrap()),
            Json(Refresh {
                refresh_token: "test-refresh".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(token.access_token, "test-access");
        task.abort();
    }
}
