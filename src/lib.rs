//! Shared native engine. No server, telemetry, browser execution or plaintext tokens.
pub mod api;
pub mod auth;
pub mod download;
pub mod model;
pub mod network;
pub mod providers;
pub mod search;
pub mod storage;
pub use model::*;
pub use search::Engine;
pub use tokio_util::sync::CancellationToken;
