//! OAuth transaction validation. Confidential Pinterest secrets belong on a service.
use crate::{model::EngineError, network::public_https};
use std::time::{Duration, Instant};
use url::Url;

pub struct OAuthTransaction {
    state: String,
    redirect: Url,
    created: Instant,
}
impl OAuthTransaction {
    pub fn pinterest(
        client_id: &str,
        registered_redirect: &str,
    ) -> Result<(Self, Url), EngineError> {
        if client_id.is_empty() || !client_id.chars().all(|c| c.is_ascii_digit()) {
            return Err(EngineError::Invalid("invalid Pinterest client ID".into()));
        }
        let redirect = public_https(registered_redirect)?;
        if redirect.query().is_some() || redirect.fragment().is_some() {
            return Err(EngineError::Invalid(
                "redirect must not contain query or fragment".into(),
            ));
        }
        let state = (0..32)
            .map(|_| format!("{:02x}", rand::random::<u8>()))
            .collect::<String>();
        let mut auth = Url::parse("https://www.pinterest.com/oauth/").expect("constant URL");
        auth.query_pairs_mut()
            .append_pair("client_id", client_id)
            .append_pair("redirect_uri", redirect.as_str())
            .append_pair("response_type", "code")
            .append_pair("scope", "boards:read,pins:read,user_accounts:read")
            .append_pair("state", &state);
        Ok((
            Self {
                state,
                redirect,
                created: Instant::now(),
            },
            auth,
        ))
    }
    /// Consumes the transaction, making callback validation single-use.
    pub fn validate(self, callback: &str) -> Result<String, EngineError> {
        let url = Url::parse(callback)
            .map_err(|_| EngineError::Invalid("invalid OAuth callback".into()))?;
        if self.created.elapsed() > Duration::from_secs(600)
            || url.fragment().is_some()
            || url.origin() != self.redirect.origin()
            || url.path() != self.redirect.path()
            || url.username() != self.redirect.username()
            || url.password().is_some()
        {
            return Err(EngineError::Invalid(
                "OAuth redirect mismatch or expired transaction".into(),
            ));
        }
        let pairs: Vec<_> = url.query_pairs().collect();
        let states: Vec<_> = pairs.iter().filter(|(k, _)| k == "state").collect();
        let codes: Vec<_> = pairs.iter().filter(|(k, _)| k == "code").collect();
        if states.len() != 1 || codes.len() != 1 || pairs.iter().any(|(k, _)| k == "error") {
            return Err(EngineError::Invalid(
                "invalid OAuth callback parameters".into(),
            ));
        }
        let supplied = states[0].1.as_bytes();
        let expected = self.state.as_bytes();
        let different = supplied.len() != expected.len()
            || supplied
                .iter()
                .zip(expected)
                .fold(0u8, |d, (a, b)| d | (a ^ b))
                != 0;
        if different || codes[0].1.is_empty() || codes[0].1.len() > 2048 {
            return Err(EngineError::Invalid(
                "OAuth state mismatch or invalid code".into(),
            ));
        }
        Ok(codes[0].1.to_string())
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
use keyring::Entry as VaultEntry;
#[cfg(target_os = "linux")]
use keyring_core::Entry as VaultEntry;

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn open_entry(service: &str, account: &str) -> keyring::Result<VaultEntry> {
    VaultEntry::new(service, account)
}
#[cfg(target_os = "linux")]
fn open_entry(service: &str, account: &str) -> keyring_core::Result<VaultEntry> {
    use keyring_core::api::CredentialStoreApi;
    dbus_secret_service_keyring_store::Store::new()?.build(service, account, None)
}

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
pub struct CredentialVault;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
impl CredentialVault {
    fn lock() -> Result<std::sync::MutexGuard<'static, ()>, EngineError> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock()
            .map_err(|_| EngineError::Invalid("credential storage unavailable".into()))
    }

    fn entry(provider: &str, account: &str) -> Result<VaultEntry, EngineError> {
        if [provider, account].iter().any(|s| {
            s.is_empty()
                || s.len() > 128
                || !s
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        }) {
            return Err(EngineError::Invalid("invalid credential namespace".into()));
        }
        open_entry(&format!("Yasomi/{provider}"), account)
            .map_err(|_| EngineError::Invalid("secure credential storage unavailable".into()))
    }
    pub fn set(provider: &str, account: &str, secret: &str) -> Result<(), EngineError> {
        let _guard = Self::lock()?;
        if secret.is_empty() || secret.len() > 131_072 {
            return Err(EngineError::Invalid("invalid credential size".into()));
        }
        Self::entry(provider, account)?
            .set_password(secret)
            .map_err(|_| EngineError::Invalid("credential write failed".into()))
    }
    pub fn get(provider: &str, account: &str) -> Result<String, EngineError> {
        let _guard = Self::lock()?;
        Self::entry(provider, account)?
            .get_password()
            .map_err(|_| EngineError::Invalid("credential unavailable".into()))
    }
    pub fn remove(provider: &str, account: &str) -> Result<(), EngineError> {
        let _guard = Self::lock()?;
        Self::entry(provider, account)?
            .delete_credential()
            .map_err(|_| EngineError::Invalid("credential removal failed".into()))
    }

    /// A late refresh must not restore a disconnected or replaced session.
    /// All calls run on credential workers; the lock never spans network requests.
    pub fn replace_if_current(
        provider: &str,
        account: &str,
        expected: &str,
        secret: &str,
        cancel: &crate::CancellationToken,
    ) -> Result<(), EngineError> {
        let _guard = Self::lock()?;
        if cancel.is_cancelled() {
            return Err(EngineError::Cancelled);
        }
        if secret.is_empty() || secret.len() > 131_072 {
            return Err(EngineError::Invalid("invalid credential size".into()));
        }
        let entry = Self::entry(provider, account)?;
        let current = entry
            .get_password()
            .map_err(|_| EngineError::Invalid("account disconnected or unavailable".into()))?;
        if current != expected {
            return Err(EngineError::Invalid("account session changed".into()));
        }
        entry
            .set_password(secret)
            .map_err(|_| EngineError::Invalid("credential write failed".into()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[test]
    #[ignore = "opt-in real OS credential-vault round trip with temporary test secrets"]
    fn credential_refresh_cannot_restore_removed_or_replace_newer_session() {
        let account = format!("test-{:032x}", rand::random::<u128>());
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = CredentialVault::remove("vault-test", &self.0);
            }
        }
        let _cleanup = Cleanup(account.clone());
        // Earlier releases also stored a `target` attribute; those logins must stay readable.
        #[cfg(target_os = "linux")]
        {
            use keyring_core::api::CredentialStoreApi;
            let target = std::collections::HashMap::from([("target", "default")]);
            dbus_secret_service_keyring_store::Store::new()
                .unwrap()
                .build("Yasomi/vault-test", &account, Some(&target))
                .unwrap()
                .set_password("earlier-release-session")
                .unwrap();
            assert_eq!(
                CredentialVault::get("vault-test", &account).unwrap(),
                "earlier-release-session"
            );
        }
        let cancel = crate::CancellationToken::new();
        CredentialVault::set("vault-test", &account, "old-test-session").unwrap();
        let results = std::thread::scope(|scope| {
            let first = scope.spawn(|| {
                CredentialVault::replace_if_current(
                    "vault-test",
                    &account,
                    "old-test-session",
                    "first-test-session",
                    &cancel,
                )
            });
            let second = scope.spawn(|| {
                CredentialVault::replace_if_current(
                    "vault-test",
                    &account,
                    "old-test-session",
                    "second-test-session",
                    &cancel,
                )
            });
            [
                first.join().unwrap().is_ok(),
                second.join().unwrap().is_ok(),
            ]
        });
        assert_eq!(results.into_iter().filter(|ok| *ok).count(), 1);
        let current = CredentialVault::get("vault-test", &account).unwrap();
        cancel.cancel();
        assert!(matches!(
            CredentialVault::replace_if_current(
                "vault-test",
                &account,
                &current,
                "cancelled-test-session",
                &cancel
            ),
            Err(EngineError::Cancelled)
        ));
        assert_eq!(
            CredentialVault::get("vault-test", &account).unwrap(),
            current
        );
        CredentialVault::remove("vault-test", &account).unwrap();
        assert!(
            CredentialVault::replace_if_current(
                "vault-test",
                &account,
                &current,
                "late-test-session",
                &crate::CancellationToken::new()
            )
            .is_err()
        );
        assert!(CredentialVault::get("vault-test", &account).is_err());
    }
    #[test]
    fn validates_state_and_redirect() {
        let (t, u) =
            OAuthTransaction::pinterest("123", "https://auth.example.org/callback").unwrap();
        let state = u
            .query_pairs()
            .find(|(k, _)| k == "state")
            .unwrap()
            .1
            .into_owned();
        assert_eq!(
            t.validate(&format!(
                "https://auth.example.org/callback?code=ok&state={state}"
            ))
            .unwrap(),
            "ok"
        );
    }
    #[test]
    fn rejects_bad_state_and_duplicate_code() {
        let (t, _) =
            OAuthTransaction::pinterest("123", "https://auth.example.org/callback").unwrap();
        assert!(
            t.validate("https://auth.example.org/callback?code=ok&state=bad")
                .is_err()
        );
        let (t, u) =
            OAuthTransaction::pinterest("123", "https://auth.example.org/callback").unwrap();
        let state = u
            .query_pairs()
            .find(|(k, _)| k == "state")
            .unwrap()
            .1
            .into_owned();
        assert!(
            t.validate(&format!(
                "https://auth.example.org/callback?code=a&code=b&state={state}"
            ))
            .is_err()
        );
    }
    #[test]
    fn rejects_redirect_confusion() {
        let (t, _) =
            OAuthTransaction::pinterest("123", "https://auth.example.org/callback").unwrap();
        assert!(
            t.validate("https://evil.example.org/callback?code=a&state=b")
                .is_err()
        );
    }
}
