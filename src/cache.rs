//! Bounded, expiring memory cache. No credentials or private account data belong here.
use crate::{EngineError, network, providers};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Hash, PartialEq, Eq)]
struct Key {
    provider: String,
    url: String,
}
struct Entry {
    bytes: Arc<Vec<u8>>,
    expires: Instant,
    used: u64,
}
pub struct MediaCache {
    entries: HashMap<Key, Entry>,
    budget: usize,
    size: usize,
    clock: u64,
    ttl: Duration,
}

impl MediaCache {
    pub fn new(budget: usize, ttl: Duration) -> Result<Self, EngineError> {
        if budget > 512 * 1024 * 1024 || ttl > Duration::from_secs(86_400) {
            return Err(EngineError::Invalid(
                "cache budget exceeds supported limits".into(),
            ));
        }
        Ok(Self {
            entries: HashMap::new(),
            budget,
            size: 0,
            clock: 0,
            ttl,
        })
    }
    pub fn bytes_used(&self) -> usize {
        self.size
    }
    pub fn permitted(provider: &str, url: &str) -> Result<(), EngineError> {
        Self::key(provider, url).map(|_| ())
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.size = 0;
    }
    fn key(provider: &str, url: &str) -> Result<Key, EngineError> {
        // Only reviewed native public adapters are eligible. GIPHY and account views never are.
        if url.len() > 4096
            || !providers::registry()
                .iter()
                .any(|p| p.id == provider && p.search && p.policy.cache_search_thumbnails)
        {
            return Err(EngineError::Invalid(
                "provider or URL is not eligible for this cache".into(),
            ));
        }
        Ok(Key {
            provider: provider.into(),
            url: network::public_https(url)?.to_string(),
        })
    }
    pub fn get(&mut self, provider: &str, url: &str) -> Option<Arc<Vec<u8>>> {
        self.get_at(provider, url, Instant::now())
    }
    fn get_at(&mut self, provider: &str, url: &str, now: Instant) -> Option<Arc<Vec<u8>>> {
        let key = Self::key(provider, url).ok()?;
        if self.entries.get(&key).is_some_and(|e| e.expires <= now) {
            let removed = self.entries.remove(&key)?;
            self.size -= removed.bytes.len();
            return None;
        }
        self.clock = self.clock.saturating_add(1);
        let e = self.entries.get_mut(&key)?;
        e.used = self.clock;
        Some(e.bytes.clone())
    }
    pub fn insert(
        &mut self,
        provider: &str,
        url: &str,
        bytes: Vec<u8>,
    ) -> Result<bool, EngineError> {
        self.insert_at(provider, url, bytes, Instant::now())
    }
    fn insert_at(
        &mut self,
        provider: &str,
        url: &str,
        bytes: Vec<u8>,
        now: Instant,
    ) -> Result<bool, EngineError> {
        let key = Self::key(provider, url)?;
        if bytes.is_empty() || self.ttl.is_zero() || bytes.len() > self.budget || self.budget == 0 {
            return Ok(false);
        }
        self.expire_at(now);
        if let Some(old) = self.entries.remove(&key) {
            self.size -= old.bytes.len();
        }
        while self.size.saturating_add(bytes.len()) > self.budget || self.entries.len() >= 512 {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some(old) = self.entries.remove(&oldest) {
                self.size -= old.bytes.len();
            }
        }
        self.clock = self.clock.saturating_add(1);
        self.size += bytes.len();
        self.entries.insert(
            key,
            Entry {
                bytes: Arc::new(bytes),
                expires: now + self.ttl,
                used: self.clock,
            },
        );
        Ok(true)
    }
    pub fn expire(&mut self) {
        self.expire_at(Instant::now());
    }
    fn expire_at(&mut self, now: Instant) {
        self.entries.retain(|_, e| e.expires > now);
        self.size = self.entries.values().map(|e| e.bytes.len()).sum();
    }
    pub fn configure(&mut self, budget: usize, ttl: Duration) -> Result<(), EngineError> {
        Self::new(budget, ttl)?;
        // Clearing on configuration changes also honors a shortened retention period immediately.
        self.clear();
        self.budget = budget;
        self.ttl = ttl;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lru_eviction_respects_the_byte_budget() {
        let mut c = MediaCache::new(8, Duration::from_secs(60)).unwrap();
        c.insert("openverse", "https://example.org/a", vec![1; 4])
            .unwrap();
        c.insert("nasa", "https://example.org/b", vec![2; 4])
            .unwrap();
        c.get("openverse", "https://example.org/a").unwrap();
        c.insert("artic", "https://example.org/c", vec![3; 4])
            .unwrap();
        assert!(c.get("nasa", "https://example.org/b").is_none());
        assert_eq!(c.bytes_used(), 8);
        assert_eq!(
            *c.get("openverse", "https://example.org/a").unwrap(),
            vec![1; 4]
        );
    }
    #[test]
    fn ttl_expires_without_sleeping_and_disabling_releases_content() {
        let start = Instant::now();
        let mut c = MediaCache::new(8, Duration::from_secs(5)).unwrap();
        c.insert_at("artic", "https://example.org/a", vec![1; 4], start)
            .unwrap();
        assert!(
            c.get_at(
                "artic",
                "https://example.org/a",
                start + Duration::from_secs(4)
            )
            .is_some()
        );
        assert!(
            c.get_at(
                "artic",
                "https://example.org/a",
                start + Duration::from_secs(5)
            )
            .is_none()
        );
        assert_eq!(c.bytes_used(), 0);
        c.configure(0, Duration::ZERO).unwrap();
        assert!(!c.insert("artic", "https://example.org/a", vec![1]).unwrap());
    }
    #[test]
    fn restricted_and_private_providers_are_never_cached() {
        let mut c = MediaCache::new(1024, Duration::from_secs(5)).unwrap();
        for provider in ["giphy", "pinterest", "unsplash", "unknown"] {
            assert!(
                c.insert(provider, "https://example.org/a", vec![1])
                    .is_err()
            );
        }
        assert!(
            c.insert("openverse", "https://127.0.0.1/a", vec![1])
                .is_err()
        );
    }
}
