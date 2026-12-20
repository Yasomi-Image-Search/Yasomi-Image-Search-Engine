use crate::{model::*, network, providers};
use futures_util::{StreamExt, stream};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{Mutex as AsyncMutex, mpsc},
    time::Instant,
};
use tokio_util::sync::CancellationToken;

fn search_spacing(provider: &str) -> Duration {
    match provider {
        // The published API limit is 45 calls/minute, before server-directed backoff.
        "wallhaven" => Duration::from_millis(1400),
        // All searches through the anonymous Openverse API share this interval.
        "openverse" => Duration::from_millis(3100),
        _ => Duration::from_secs(1),
    }
}

fn search_gate(provider: &str) -> &str {
    if providers::indexed_subset(provider) {
        "openverse"
    } else {
        provider
    }
}

#[derive(Clone)]
pub struct Engine {
    client: reqwest::Client,
    gates: Arc<HashMap<String, AsyncMutex<Option<Instant>>>>,
    active: Arc<Mutex<HashMap<String, Arc<CancellationToken>>>>,
}
impl Engine {
    pub fn new() -> Result<Self, EngineError> {
        Ok(Self {
            client: network::client()?,
            gates: Arc::new(
                providers::registry()
                    .into_iter()
                    .filter(|p| !providers::indexed_subset(p.id))
                    .map(|p| (p.id.into(), AsyncMutex::new(Some(Instant::now()))))
                    .collect(),
            ),
            active: Arc::default(),
        })
    }
    /// Each provider publishes independently; receiver drop cancels outstanding work.
    pub fn search_progressive(
        &self,
        request: SearchRequest,
        cancel: CancellationToken,
    ) -> Result<mpsc::Receiver<ProviderBatch>, EngineError> {
        request.validate()?;
        let registry = providers::registry();
        if request
            .providers
            .iter()
            .any(|id| !registry.iter().any(|p| p.id == id))
        {
            return Err(EngineError::Invalid("unknown provider".into()));
        }
        let (tx, rx) = mpsc::channel(8);
        let engine = self.clone();
        tokio::spawn(async move {
            let mut ids = HashSet::new();
            let selected: Vec<_> = request
                .providers
                .iter()
                .filter(|id| ids.insert((*id).clone()))
                .cloned()
                .collect();
            stream::iter(selected).for_each_concurrent(4, |id| {
                let tx=tx.clone();let request=request.clone();let cancel=cancel.clone();let engine=engine.clone();
                async move {
                    let result=tokio::select! { biased; _=tx.closed()=>return, _=cancel.cancelled()=>return, r=engine.one(&id,&request,&cancel)=>r };
                    let batch=match result {
                        Ok((mut results,next_page))=>{filter(&mut results,&request);ProviderBatch{provider:id,results,next_page,error:None}},
                        Err(EngineError::Cancelled)=>return,
                        Err(e)=>ProviderBatch{provider:id,results:vec![],next_page:None,error:Some(e.to_string())},
                    };
                    tokio::select! { _=cancel.cancelled()=>{}, _=tx.send(batch)=>{} }
                }
            }).await;
        });
        Ok(rx)
    }
    async fn one(
        &self,
        id: &str,
        r: &SearchRequest,
        c: &CancellationToken,
    ) -> Result<(Vec<Media>, Option<u32>), EngineError> {
        if c.is_cancelled() {
            return Err(EngineError::Cancelled);
        }
        let key = format!("{id}:{}:{}:{}", r.query, r.page, r.safe_only);
        let lease = Arc::new(c.clone());
        {
            let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
            if active.get(&key).is_some_and(|token| !token.is_cancelled()) {
                return Err(EngineError::Invalid(
                    "identical search already running".into(),
                ));
            }
            active.insert(key.clone(), lease.clone());
        }
        struct Guard {
            active: Arc<Mutex<HashMap<String, Arc<CancellationToken>>>>,
            key: String,
            lease: Arc<CancellationToken>,
        }
        impl Drop for Guard {
            fn drop(&mut self) {
                let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
                // A cancelled operation must not remove its replacement's lease.
                if active
                    .get(&self.key)
                    .is_some_and(|token| Arc::ptr_eq(token, &self.lease))
                {
                    active.remove(&self.key);
                }
            }
        }
        let _guard = Guard {
            active: self.active.clone(),
            key,
            lease,
        };
        let upstream = search_gate(id);
        let gate = self
            .gates
            .get(upstream)
            .ok_or_else(|| EngineError::Unavailable(id.into()))?;
        loop {
            let mut next = tokio::select! { _=c.cancelled()=>return Err(EngineError::Cancelled), g=gate.lock()=>g };
            let Some(allowed) = *next else {
                return Err(EngineError::Unavailable("provider requested an unrepresentable cooldown; restart the engine before retrying".into()));
            };
            if allowed <= Instant::now() {
                *next = Some(Instant::now() + search_spacing(upstream));
                break;
            }
            drop(next);
            tokio::select! { _=c.cancelled()=>return Err(EngineError::Cancelled), _=tokio::time::sleep_until(allowed)=>{} }
        }
        let result = providers::search(&self.client, id, r, c).await;
        if let Err(EngineError::RetryAfter {
            retry_after_secs, ..
        }) = &result
        {
            self.cooldown(id, *retry_after_secs).await;
        }
        result
    }
    async fn cooldown(&self, id: &str, seconds: u64) {
        if let Some(gate) = self.gates.get(search_gate(id)) {
            let mut next = gate.lock().await;
            let deadline = Instant::now().checked_add(Duration::from_secs(seconds));
            *next = match (*next, deadline) {
                (Some(a), Some(b)) => Some(a.max(b)),
                _ => None,
            };
        }
    }
    pub async fn search(
        &self,
        request: SearchRequest,
        cancel: CancellationToken,
    ) -> Result<SearchResponse, EngineError> {
        let mut rx = self.search_progressive(request, cancel.clone())?;
        let mut response = SearchResponse::default();
        let mut seen = HashSet::new();
        loop {
            let batch = tokio::select! {biased; _=cancel.cancelled()=>return Err(EngineError::Cancelled), b=rx.recv()=>b};
            let Some(batch) = batch else {
                break;
            };
            if let Some(message) = batch.error {
                response.errors.push(ProviderError {
                    provider: batch.provider.clone(),
                    message,
                });
            }
            if let Some(next) = batch.next_page {
                response.next_pages.insert(batch.provider, next);
            }
            for m in batch.results {
                if seen.insert((m.provider.clone(), m.id.clone())) {
                    response.results.push(m);
                }
            }
        }
        Ok(response)
    }
}
pub fn filter(results: &mut Vec<Media>, r: &SearchRequest) {
    let excluded: HashSet<_> = r.excluded_tags.iter().map(|s| s.to_lowercase()).collect();
    results.retain(|m| {
        (m.rating == ContentRating::Safe
            || (!r.safe_only
                && (!providers::is_unrated_archive(&m.provider)
                    || m.rating == ContentRating::Unknown)))
            && !m.tags.iter().any(|t| excluded.contains(&t.to_lowercase()))
            && network::public_https(&m.source_url).is_ok()
    });
    let mut ids = HashSet::new();
    results.retain(|m| ids.insert(m.id.clone()));
    results.truncate(100);
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opting_into_unrated_archives_never_enables_mature_archive_results() {
        let mut request = request();
        request.safe_only = false;
        let mut items = [ContentRating::Unknown, ContentRating::Sensitive, ContentRating::Explicit]
            .into_iter()
            .enumerate()
            .map(|(index, rating)| {
                let mut item = Media::empty(
                    "nasa",
                    index.to_string(),
                    "Moon".into(),
                    "https://example.org/moon".into(),
                );
                item.rating = rating;
                item
            })
            .collect();
        filter(&mut items, &request);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].rating, ContentRating::Unknown);
    }
    #[test]
    fn wallhaven_admission_spacing_stays_below_published_minute_limit() {
        let minute = Duration::from_secs(60).as_millis();
        let requests = 1 + minute / search_spacing("wallhaven").as_millis();
        assert!(
            requests <= 45,
            "search admissions exceeded the published rate"
        );
    }
    #[tokio::test]
    async fn provider_cooldown_survives_later_requests_and_can_be_cancelled() {
        let engine = Engine::new().unwrap();
        engine.cooldown("nasa", 120).await;
        let allowed = engine.gates["nasa"].lock().await.unwrap();
        assert!(allowed.duration_since(Instant::now()) >= Duration::from_secs(119));
        let cancel = CancellationToken::new();
        let task = tokio::spawn({
            let e = engine.clone();
            let c = cancel.clone();
            async move { e.one("nasa", &request(), &c).await }
        });
        cancel.cancel();
        assert!(matches!(task.await.unwrap(), Err(EngineError::Cancelled)));
        engine.cooldown("nasa", u64::MAX).await;
        assert!(engine.gates["nasa"].lock().await.is_none());
    }
    #[tokio::test]
    async fn indexed_scopes_share_the_openverse_cooldown() {
        let engine = Engine::new().unwrap();
        engine.cooldown("flickr", 120).await;
        let request = request();
        for id in ["openverse", "smithsonian"] {
            let cancel = CancellationToken::new();
            let mut search = std::pin::pin!(engine.one(id, &request, &cancel));
            assert!(futures_util::poll!(search.as_mut()).is_pending());
            cancel.cancel();
            assert!(matches!(search.await, Err(EngineError::Cancelled)));
        }
    }

    #[tokio::test]
    async fn cancelled_search_can_be_replaced_before_its_future_is_dropped() {
        let engine = Engine::new().unwrap();
        engine.cooldown("nasa", 120).await;
        let request = request();
        let old_cancel = CancellationToken::new();
        let next_cancel = CancellationToken::new();
        let mut old = std::pin::pin!(engine.one("nasa", &request, &old_cancel));
        assert!(futures_util::poll!(old.as_mut()).is_pending());
        old_cancel.cancel();
        let mut next = std::pin::pin!(engine.one("nasa", &request, &next_cancel));
        assert!(futures_util::poll!(next.as_mut()).is_pending());
        assert!(matches!(old.await, Err(EngineError::Cancelled)));
        assert_eq!(engine.active.lock().unwrap().len(), 1);
        next_cancel.cancel();
        assert!(matches!(next.await, Err(EngineError::Cancelled)));
        assert!(engine.active.lock().unwrap().is_empty());
    }
    #[tokio::test]
    async fn live_identical_search_is_rejected_without_removing_its_owner() {
        let engine = Engine::new().unwrap();
        engine.cooldown("nasa", 120).await;
        let request = request();
        let cancel = CancellationToken::new();
        let other_cancel = CancellationToken::new();
        let mut owner = std::pin::pin!(engine.one("nasa", &request, &cancel));
        assert!(futures_util::poll!(owner.as_mut()).is_pending());
        let mut duplicate = std::pin::pin!(engine.one("nasa", &request, &other_cancel));
        assert!(matches!(
            futures_util::poll!(duplicate.as_mut()),
            std::task::Poll::Ready(Err(EngineError::Invalid(message)))
                if message == "identical search already running"
        ));
        assert_eq!(engine.active.lock().unwrap().len(), 1);
        cancel.cancel();
        assert!(matches!(owner.await, Err(EngineError::Cancelled)));
        assert!(engine.active.lock().unwrap().is_empty());
    }
    fn request() -> SearchRequest {
        SearchRequest {
            protocol_version: 1,
            query: "moon".into(),
            providers: vec!["nasa".into()],
            page: 1,
            safe_only: true,
            excluded_tags: vec![],
        }
    }
    #[test]
    fn unknown_is_never_safe() {
        let mut m = vec![Media::empty(
            "nasa",
            "x".into(),
            "x".into(),
            "https://images.nasa.gov/x".into(),
        )];
        filter(&mut m, &request());
        assert!(m.is_empty());
    }
    #[test]
    fn blocks_tags_case_insensitively() {
        let mut m = Media::empty(
            "openverse",
            "x".into(),
            "x".into(),
            "https://example.org/x".into(),
        );
        m.rating = ContentRating::Safe;
        m.tags = vec!["BLOCK".into()];
        let mut r = request();
        r.excluded_tags = vec!["block".into()];
        let mut rows = vec![m];
        filter(&mut rows, &r);
        assert!(rows.is_empty());
    }
    #[tokio::test]
    async fn cancellation_returns_error() {
        let e = Engine::new().unwrap();
        let c = CancellationToken::new();
        c.cancel();
        assert!(matches!(
            e.search(request(), c).await,
            Err(EngineError::Cancelled)
        ));
    }
    #[tokio::test]
    async fn unsupported_provider_is_isolated() {
        let e = Engine::new().unwrap();
        let mut r = request();
        r.providers = vec!["pinterest".into(), "giphy".into()];
        let result = e.search(r, CancellationToken::new()).await.unwrap();
        assert_eq!(result.errors.len(), 2);
    }
    #[test]
    fn incompatible_contract_rejected() {
        let mut r = request();
        r.protocol_version = 2;
        assert!(r.validate().is_err());
        r.protocol_version = 1;
        r.page = 0;
        assert!(r.validate().is_err());
    }
}
