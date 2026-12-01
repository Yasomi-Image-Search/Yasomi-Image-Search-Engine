//! Stable JSON boundary shared with generated Flutter Rust Bridge adapters.
use crate::{CancellationToken, Engine, model::SearchRequest, providers};
use std::sync::OnceLock;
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
