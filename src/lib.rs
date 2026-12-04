//! Shared native engine. No server, telemetry, browser execution or plaintext tokens.
pub mod accounts;
pub mod api;
pub mod auth;
#[cfg(feature = "auth-service")]
pub mod auth_service;
pub mod cache;
pub mod download;
pub mod filters;
pub mod model;
pub mod network;
pub mod providers;
pub mod results;
pub mod search;
pub mod storage;
pub use model::*;
pub use search::Engine;
pub use tokio_util::sync::CancellationToken;
