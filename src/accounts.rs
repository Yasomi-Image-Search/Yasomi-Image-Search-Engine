//! Account-scoped Pinterest operations. No arbitrary public search is inferred.
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
use crate::auth::CredentialVault;
use crate::{CancellationToken, model::EngineError, network};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Serialize, Deserialize)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub token_type: String,
    pub expires_in: u64,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub refresh_token_expires_in: Option<u64>,
}
impl TokenSet {
    pub fn validate(&self) -> Result<(), EngineError> {
        if self.access_token.is_empty()
            || self.access_token.len() > 16_384
            || !self.token_type.eq_ignore_ascii_case("bearer")
            || self.expires_in == 0
            || self
                .refresh_token
                .as_ref()
                .is_some_and(|s| s.is_empty() || s.len() > 16_384)
        {
            return Err(EngineError::Invalid("invalid OAuth token response".into()));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountProfile {
    pub id: String,
    pub username: String,
    pub avatar_url: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
struct SavedSession {
    tokens: TokenSet,
    expires_at: u64,
    service: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub pin_count: Option<u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountPage {
    pub items: Vec<serde_json::Value>,
    pub bookmark: Option<String>,
}

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn account_namespace(username: &str) -> String {
    format!("{:x}", Sha256::digest(username.to_lowercase().as_bytes()))
}
pub fn random_secret() -> String {
    (0..32)
        .map(|_| format!("{:02x}", rand::random::<u8>()))
        .collect()
}

fn service_origin(service: &str) -> Result<url::Url, EngineError> {
    let base = network::public_https(service)?;
    if base.query().is_some() || base.fragment().is_some() || !matches!(base.path(), "" | "/") {
        return Err(EngineError::Invalid(
            "authentication service must be an HTTPS origin".into(),
        ));
    }
    Ok(base)
}

/// Refresh through the trusted confidential service; portable to Android clients.
/// The returned token set must replace the old set atomically in secure storage.
pub async fn refresh_tokens(
    service: &str,
    mut tokens: TokenSet,
    cancel: &CancellationToken,
) -> Result<TokenSet, EngineError> {
    let base = service_origin(service)?;
    let refresh = tokens
        .refresh_token
        .as_deref()
        .ok_or_else(|| EngineError::Invalid("account needs reconnection".into()))?;
    let response = tokio::select! { _=cancel.cancelled()=>return Err(EngineError::Cancelled),r=network::client()?.post(base.join("v1/refresh").expect("relative URL")).json(&serde_json::json!({"refresh_token":refresh})).send()=>r.map_err(EngineError::Network)?};
    if !response.status().is_success() {
        return Err(EngineError::Http(response.status().as_u16()));
    }
    let bytes = network::bounded_bytes(response, 65_536, cancel).await?;
    let mut refreshed: TokenSet = serde_json::from_slice(&bytes)
        .map_err(|_| EngineError::Invalid("invalid OAuth token response".into()))?;
    refreshed.validate()?;
    if refreshed.refresh_token.is_none() {
        refreshed.refresh_token = tokens.refresh_token.take();
    }
    Ok(refreshed)
}

pub struct ConnectTransaction {
    service: String,
    id: String,
    secret: String,
}
impl ConnectTransaction {
    pub async fn start(
        service: &str,
        cancel: &CancellationToken,
    ) -> Result<(Self, String), EngineError> {
        let base = service_origin(service)?;
        let secret = random_secret();
        let challenge = format!("{:x}", Sha256::digest(secret.as_bytes()));
        let response = tokio::select! { _=cancel.cancelled()=>return Err(EngineError::Cancelled),r=network::client()?.post(base.join("v1/start").expect("relative URL")).json(&serde_json::json!({"challenge":challenge})).send()=>r.map_err(EngineError::Network)?};
        if !response.status().is_success() {
            return Err(EngineError::Http(response.status().as_u16()));
        }
        let data: serde_json::Value =
            serde_json::from_slice(&network::bounded_bytes(response, 16_384, cancel).await?)?;
        let id = data["id"]
            .as_str()
            .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
            .ok_or_else(|| EngineError::Invalid("invalid authentication transaction".into()))?
            .to_owned();
        let auth = data["authorization_url"]
            .as_str()
            .ok_or_else(|| EngineError::Invalid("missing authorization URL".into()))?
            .to_owned();
        let auth_url = network::public_https(&auth)?;
        if auth_url.host_str() != Some("www.pinterest.com") || auth_url.path() != "/oauth/" {
            return Err(EngineError::Invalid(
                "invalid Pinterest authorization URL".into(),
            ));
        }
        Ok((
            Self {
                service: base.to_string(),
                id,
                secret,
            },
            auth,
        ))
    }
    pub async fn poll(&self, cancel: &CancellationToken) -> Result<Option<TokenSet>, EngineError> {
        let url = format!("{}v1/result/{}", self.service, self.id);
        let response = tokio::select! { _=cancel.cancelled()=>return Err(EngineError::Cancelled),r=network::client()?.get(url).bearer_auth(&self.secret).send()=>r.map_err(EngineError::Network)?};
        if response.status() == reqwest::StatusCode::ACCEPTED {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(EngineError::Http(response.status().as_u16()));
        }
        let tokens: TokenSet =
            serde_json::from_slice(&network::bounded_bytes(response, 65_536, cancel).await?)
                .map_err(|_| EngineError::Invalid("invalid OAuth token response".into()))?;
        tokens.validate()?;
        Ok(Some(tokens))
    }
    pub fn service(&self) -> &str {
        &self.service
    }
}

pub struct PinterestClient {
    client: reqwest::Client,
    tokens: TokenSet,
}
impl PinterestClient {
    pub fn new(tokens: TokenSet) -> Result<Self, EngineError> {
        tokens.validate()?;
        Ok(Self {
            client: network::client()?,
            tokens,
        })
    }
    async fn get(
        &self,
        path: &str,
        bookmark: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<serde_json::Value, EngineError> {
        let mut url = network::public_https(&format!("https://api.pinterest.com/v5/{path}"))?;
        if let Some(bookmark) = bookmark {
            if bookmark.len() > 2048 {
                return Err(EngineError::Invalid("pagination bookmark too long".into()));
            }
            url.query_pairs_mut()
                .append_pair("bookmark", bookmark)
                .append_pair("page_size", "25");
        }
        let response = tokio::select! { _=cancel.cancelled()=>return Err(EngineError::Cancelled),r=self.client.get(url).bearer_auth(&self.tokens.access_token).send()=>r.map_err(EngineError::Network)?};
        if !response.status().is_success() {
            return Err(EngineError::Http(response.status().as_u16()));
        }
        Ok(serde_json::from_slice(
            &network::bounded_bytes(response, network::MAX_JSON_BYTES, cancel).await?,
        )?)
    }
    pub async fn profile(&self, cancel: &CancellationToken) -> Result<AccountProfile, EngineError> {
        let v = self.get("user_account", None, cancel).await?;
        let username = v["username"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .ok_or_else(|| EngineError::Invalid("Pinterest username missing".into()))?
            .to_owned();
        Ok(AccountProfile {
            id: account_namespace(&username),
            username,
            avatar_url: v["profile_image"]
                .as_str()
                .filter(|s| network::public_https(s).is_ok())
                .map(str::to_owned),
        })
    }
    pub async fn boards(
        &self,
        bookmark: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<AccountPage, EngineError> {
        Self::page(self.get("boards", bookmark, cancel).await?)
    }
    pub async fn pins(
        &self,
        board: Option<&str>,
        bookmark: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<AccountPage, EngineError> {
        let path = match board {
            None => "pins".into(),
            Some(id) => {
                validate_id(id)?;
                format!("boards/{id}/pins")
            }
        };
        Self::page(self.get(&path, bookmark, cancel).await?)
    }
    fn page(v: serde_json::Value) -> Result<AccountPage, EngineError> {
        Ok(AccountPage {
            items: v["items"]
                .as_array()
                .ok_or_else(|| EngineError::Invalid("Pinterest items missing".into()))?
                .clone(),
            bookmark: v["bookmark"].as_str().map(str::to_owned),
        })
    }
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    pub fn save(self, profile: &AccountProfile, service: &str) -> Result<(), EngineError> {
        service_origin(service)?;
        let expires_at = now().saturating_add(self.tokens.expires_in);
        let saved = serde_json::to_string(&SavedSession {
            tokens: self.tokens,
            expires_at,
            service: service.into(),
        })?;
        CredentialVault::set("pinterest", &profile.id, &saved)
    }
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    pub async fn load(account: &str, cancel: &CancellationToken) -> Result<Self, EngineError> {
        // Bounded stripes serialize refresh-token rotation for the same account.
        static LOADS: std::sync::OnceLock<[tokio::sync::Mutex<()>; 32]> =
            std::sync::OnceLock::new();
        let locks = LOADS.get_or_init(|| std::array::from_fn(|_| tokio::sync::Mutex::new(())));
        let index = usize::from(Sha256::digest(account.as_bytes())[0]) % locks.len();
        let _refresh_guard = tokio::select! {
            biased;
            _ = cancel.cancelled() => return Err(EngineError::Cancelled),
            guard = locks[index].lock() => guard,
        };
        let id = account.to_owned();
        let lookup = id.clone();
        let stored =
            tokio::task::spawn_blocking(move || CredentialVault::get("pinterest", &lookup))
                .await
                .map_err(|_| EngineError::Invalid("credential worker stopped".into()))??;
        let mut saved: SavedSession = serde_json::from_str(&stored)
            .map_err(|_| EngineError::Invalid("invalid secure account session".into()))?;
        if saved.expires_at <= now().saturating_add(60) {
            saved.tokens = refresh_tokens(&saved.service, saved.tokens, cancel).await?;
            saved.expires_at = now().saturating_add(saved.tokens.expires_in);
            let encoded = serde_json::to_string(&saved)?;
            let cancellation = cancel.clone();
            tokio::task::spawn_blocking(move || {
                CredentialVault::replace_if_current(
                    "pinterest",
                    &id,
                    &stored,
                    &encoded,
                    &cancellation,
                )
            })
            .await
            .map_err(|_| EngineError::Invalid("credential worker stopped".into()))??;
        }
        if cancel.is_cancelled() {
            return Err(EngineError::Cancelled);
        }
        Self::new(saved.tokens)
    }
}
pub fn validate_id(id: &str) -> Result<(), EngineError> {
    if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(EngineError::Invalid("invalid Pinterest resource ID".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[tokio::test]
    async fn cancelled_session_load_does_not_read_credentials() {
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert!(matches!(
            PinterestClient::load("invalid/account", &cancel).await,
            Err(EngineError::Cancelled)
        ));
    }
    #[test]
    fn account_namespaces_are_isolated() {
        assert_ne!(account_namespace("alice"), account_namespace("bob"));
        assert_eq!(account_namespace("Alice"), account_namespace("alice"));
    }
    #[test]
    fn tokens_validate_without_debug_exposure() {
        let t = TokenSet {
            access_token: "secret".into(),
            refresh_token: None,
            token_type: "bearer".into(),
            expires_in: 3600,
            scope: "pins:read".into(),
            refresh_token_expires_in: None,
        };
        assert!(t.validate().is_ok());
    }
    #[test]
    fn rejects_account_resource_traversal() {
        for id in ["../pins", "1?token=x", "", "a"] {
            assert!(validate_id(id).is_err());
        }
        assert!(validate_id("1234").is_ok());
    }
}
