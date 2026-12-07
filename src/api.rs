//! Stable JSON boundary shared with generated Flutter Rust Bridge adapters.
use crate::{CancellationToken, Engine, model::SearchRequest, providers};
use std::{
    sync::{Mutex, OnceLock},
    time::Duration,
};

fn media_cache() -> &'static Mutex<crate::cache::MediaCache> {
    static CACHE: OnceLock<Mutex<crate::cache::MediaCache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(
            crate::cache::MediaCache::new(32 * 1024 * 1024, Duration::from_secs(300))
                .expect("fixed cache budget"),
        )
    })
}
pub fn configure_media_cache(budget_bytes: usize, ttl_seconds: u64) -> Result<(), String> {
    media_cache()
        .lock()
        .map_err(|_| "media cache unavailable".to_owned())?
        .configure(budget_bytes, Duration::from_secs(ttl_seconds))
        .map_err(|e| e.to_string())
}
pub fn clear_media_cache() -> Result<(), String> {
    media_cache()
        .lock()
        .map_err(|_| "media cache unavailable".to_owned())?
        .clear();
    Ok(())
}
pub async fn cached_media_bytes(
    provider: String,
    url: String,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    if max_bytes == 0 || max_bytes > 12 * 1024 * 1024 {
        return Err("invalid thumbnail byte limit".into());
    }
    crate::cache::MediaCache::permitted(&provider, &url).map_err(|e| e.to_string())?;
    if let Some(bytes) = media_cache()
        .lock()
        .map_err(|_| "media cache unavailable".to_owned())?
        .get(&provider, &url)
    {
        if bytes.len() > max_bytes {
            return Err("cached image exceeds byte limit".into());
        }
        return Ok((*bytes).clone());
    }
    let bytes = crate::network::media_bytes(&url, max_bytes, &CancellationToken::new())
        .await
        .map_err(|e| e.to_string())?;
    media_cache()
        .lock()
        .map_err(|_| "media cache unavailable".to_owned())?
        .insert(&provider, &url, bytes.clone())
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Presentation {
    results: Vec<crate::Media>,
    #[serde(default)]
    query: String,
    ordering: crate::results::Ordering,
    #[serde(default)]
    provider_order: Vec<String>,
    #[serde(default)]
    evidence: std::collections::HashMap<String, crate::results::Evidence>,
    #[serde(default)]
    visual_matching: bool,
    #[serde(default)]
    filters: crate::filters::MetadataFilters,
}
#[derive(serde::Serialize)]
struct PresentedGroup<'a> {
    #[serde(flatten)]
    group: &'a crate::results::ResultGroup,
    matching_source_keys: Vec<String>,
}
/// Local post-processing; callers should execute this CPU work on a worker thread.
pub fn present_results_json(request: String) -> Result<String, String> {
    if request.len() > 8 * 1024 * 1024 {
        return Err("presentation request too large".into());
    }
    let r: Presentation =
        serde_json::from_str(&request).map_err(|_| "invalid presentation request".to_owned())?;
    if r.query.len() > 512 || r.provider_order.len() > 30 || r.evidence.len() > 3000 {
        return Err("presentation options exceed supported limits".into());
    }
    let mut groups = crate::results::group(r.results, &r.evidence, r.visual_matching)
        .map_err(|e| e.to_string())?;
    r.filters.apply(&mut groups).map_err(|e| e.to_string())?;
    crate::results::order(&mut groups, &r.query, r.ordering, &r.provider_order)
        .map_err(|e| e.to_string())?;
    let presented: Vec<_> = groups
        .iter()
        .map(|group| PresentedGroup {
            group,
            matching_source_keys: group
                .sources
                .iter()
                .filter(|source| r.filters.matches(source))
                .map(crate::results::media_key)
                .collect(),
        })
        .collect();
    serde_json::to_string(&presented).map_err(|e| e.to_string())
}
pub fn providers_json() -> String {
    serde_json::to_string(&providers::registry()).expect("serializable static provider registry")
}
pub async fn search_json(request: String) -> Result<String, String> {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    if request.len() > 32_768 {
        return Err("request too large".into());
    }
    let request: SearchRequest = serde_json::from_str(&request).map_err(|e| e.to_string())?;
    let engine = match ENGINE.get() {
        Some(e) => e,
        None => {
            let e = Engine::new().map_err(|e| e.to_string())?;
            let _ = ENGINE.set(e);
            ENGINE.get().expect("engine initialized")
        }
    };
    let response = engine
        .search(request, CancellationToken::new())
        .await
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&response).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presentation_contract_keeps_duplicate_source_metadata() {
        let mut a = crate::Media::empty(
            "openverse",
            "a".into(),
            "Moon".into(),
            "https://example.org/source-a".into(),
        );
        a.original_url = Some("https://example.org/moon.jpg".into());
        let mut b = a.clone();
        b.provider = "wikimedia".into();
        b.id = "b".into();
        b.source_url = "https://example.org/source-b".into();
        b.author = Some("Original creator".into());
        b.width = Some(1920);
        b.height = Some(1080);
        let mut request = serde_json::json!({"results":[a,b],"query":"moon","ordering":"balanced","provider_order":["openverse","wikimedia"]});
        let groups: Vec<crate::results::ResultGroup> =
            serde_json::from_str(&present_results_json(request.to_string()).unwrap()).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].sources.len(), 2);
        let unfiltered: serde_json::Value =
            serde_json::from_str(&present_results_json(request.to_string()).unwrap()).unwrap();
        assert_eq!(
            unfiltered[0]["matching_source_keys"],
            serde_json::json!(["openverse:a", "wikimedia:b"])
        );
        assert_eq!(
            groups[0].sources[1].author.as_deref(),
            Some("Original creator")
        );
        request["filters"] = serde_json::json!({"min_width":1000,"orientation":"landscape"});
        let filtered: Vec<crate::results::ResultGroup> =
            serde_json::from_str(&present_results_json(request.to_string()).unwrap()).unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].sources.len(), 2);
        assert_eq!(filtered[0].representative.id, "b");
        let filtered_json: serde_json::Value =
            serde_json::from_str(&present_results_json(request.to_string()).unwrap()).unwrap();
        assert_eq!(
            filtered_json[0]["matching_source_keys"],
            serde_json::json!(["wikimedia:b"])
        );
        assert_eq!(filtered_json[0]["sources"].as_array().unwrap().len(), 2);
        request["filters"] = serde_json::json!({"min_aspect":2,"max_aspect":1});
        assert!(present_results_json(request.to_string()).is_err());
    }
    #[tokio::test]
    async fn private_and_restricted_media_cannot_reach_the_public_cache() {
        for provider in ["pinterest", "giphy", "unknown"] {
            assert!(
                cached_media_bytes(
                    provider.into(),
                    "https://example.org/image.jpg".into(),
                    1024
                )
                .await
                .is_err()
            );
        }
    }
}
