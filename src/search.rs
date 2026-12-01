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

#[derive(Clone)]
pub struct Engine {
    client: reqwest::Client,
    gates: Arc<HashMap<String, AsyncMutex<Instant>>>,
    active: Arc<Mutex<HashSet<String>>>,
}
impl Engine {
    pub fn new() -> Result<Self, EngineError> {
        Ok(Self {
            client: network::client()?,
            gates: Arc::new(
                providers::registry()
                    .into_iter()
                    .map(|p| (p.id.into(), AsyncMutex::new(Instant::now())))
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
        let key = format!("{id}:{}:{}:{}", r.query, r.page, r.safe_only);
        {
            let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
            if !active.insert(key.clone()) {
                return Err(EngineError::Invalid(
                    "identical search already running".into(),
                ));
            }
        }
        struct Guard {
            active: Arc<Mutex<HashSet<String>>>,
            key: String,
        }
        impl Drop for Guard {
            fn drop(&mut self) {
                self.active
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&self.key);
            }
        }
        let _guard = Guard {
            active: self.active.clone(),
            key,
        };
        let gate = self
            .gates
            .get(id)
            .ok_or_else(|| EngineError::Unavailable(id.into()))?;
        {
            let mut next = tokio::select! { _=c.cancelled()=>return Err(EngineError::Cancelled), g=gate.lock()=>g };
            tokio::select! { _=c.cancelled()=>return Err(EngineError::Cancelled), _=tokio::time::sleep_until(*next)=>{} }
            *next = Instant::now() + Duration::from_secs(1);
        }
        providers::search(&self.client, id, r, c).await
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
        (!r.safe_only || m.rating == ContentRating::Safe)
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
