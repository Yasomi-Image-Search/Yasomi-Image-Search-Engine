use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("invalid request: {0}")]
    Invalid(String),
    #[error("provider unavailable: {0}")]
    Unavailable(String),
    #[error("network request failed")]
    Network(#[source] reqwest::Error),
    #[error("provider returned HTTP {0}")]
    Http(u16),
    #[error("provider returned HTTP {status}; retry after {retry_after_secs} seconds")]
    RetryAfter { status: u16, retry_after_secs: u64 },
    #[error("response exceeds the configured size limit")]
    TooLarge,
    #[error("invalid provider response: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("operation cancelled")]
    Cancelled,
    #[error("local storage error: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("download {operation} failed: {source}")]
    DownloadIo {
        operation: &'static str,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentRating {
    Safe,
    Sensitive,
    Explicit,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Media {
    pub id: String,
    pub provider: String,
    pub title: String,
    pub description: Option<String>,
    pub author: Option<String>,
    pub author_url: Option<String>,
    pub preview_url: Option<String>,
    pub original_url: Option<String>,
    pub source_url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub format: Option<String>,
    pub media_type: String,
    pub file_size: Option<u64>,
    pub tags: Vec<String>,
    pub rating: ContentRating,
    pub published_at: Option<String>,
    pub license: Option<String>,
    pub attribution: Option<String>,
    pub download_allowed: bool,
    pub metadata: BTreeMap<String, serde_json::Value>,
}
impl Media {
    pub fn aspect_ratio(&self) -> Option<f64> {
        match (self.width, self.height) {
            (Some(w), Some(h)) if h > 0 => Some(w as f64 / h as f64),
            _ => None,
        }
    }
    pub fn empty(provider: &str, id: String, title: String, source_url: String) -> Self {
        Self {
            id,
            provider: provider.into(),
            title,
            source_url,
            description: None,
            author: None,
            author_url: None,
            preview_url: None,
            original_url: None,
            width: None,
            height: None,
            format: None,
            media_type: "image".into(),
            file_size: None,
            tags: vec![],
            rating: ContentRating::Unknown,
            published_at: None,
            license: None,
            attribution: None,
            download_allowed: false,
            metadata: BTreeMap::new(),
        }
    }
}

fn one() -> u32 {
    1
}
fn yes() -> bool {
    true
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchRequest {
    pub protocol_version: u32,
    pub query: String,
    pub providers: Vec<String>,
    #[serde(default = "one")]
    pub page: u32,
    #[serde(default = "yes")]
    pub safe_only: bool,
    #[serde(default)]
    pub excluded_tags: Vec<String>,
}
impl SearchRequest {
    pub fn validate(&self) -> Result<(), EngineError> {
        if self.protocol_version != PROTOCOL_VERSION {
            return Err(EngineError::Invalid("unsupported protocol version".into()));
        }
        if self.query.trim().is_empty() || self.query.len() > 512 {
            return Err(EngineError::Invalid(
                "query must contain 1–512 bytes".into(),
            ));
        }
        if self.providers.is_empty()
            || self.providers.len() > 30
            || self.page == 0
            || self.page > 500
        {
            return Err(EngineError::Invalid("invalid providers or page".into()));
        }
        if self.excluded_tags.len() > 100 || self.excluded_tags.iter().any(|t| t.len() > 128) {
            return Err(EngineError::Invalid("blocklist too large".into()));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderError {
    pub provider: String,
    pub message: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderBatch {
    pub provider: String,
    pub results: Vec<Media>,
    pub error: Option<String>,
    pub next_page: Option<u32>,
}
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SearchResponse {
    pub results: Vec<Media>,
    pub errors: Vec<ProviderError>,
    pub next_pages: BTreeMap<String, u32>,
}
