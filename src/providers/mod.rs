//! Provider registry advertises implemented capabilities only.
pub mod artic;
pub mod nasa;
pub mod openverse;
pub mod wikimedia;
use crate::{model::*, network};
use serde::Serialize;
use serde_json::Value;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize)]
pub struct ProviderInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub status: &'static str,
    pub homepage: &'static str,
    pub search: bool,
    pub aggregation: &'static str,
    pub note: &'static str,
}
pub fn registry() -> Vec<ProviderInfo> {
    [
        (
            "pinterest",
            "Pinterest",
            "Inspiration",
            "Requires developer approval",
            "https://www.pinterest.com",
            "Approved OAuth app and separate confidential authentication service required",
        ),
        (
            "tumblr",
            "Tumblr",
            "Inspiration",
            "Browser only",
            "https://www.tumblr.com",
            "API integration pending approved credentials and terms review",
        ),
        (
            "flickr",
            "Flickr",
            "Photography",
            "Requires API key",
            "https://www.flickr.com",
            "API integration pending credentials",
        ),
        (
            "pixiv",
            "Pixiv",
            "Illustrations",
            "Browser only",
            "https://www.pixiv.net",
            "No unapproved private API or session-cookie access",
        ),
        (
            "safebooru",
            "Safebooru",
            "Illustrations",
            "Browser only",
            "https://safebooru.org",
            "API implementation pending verified terms and fixtures",
        ),
        (
            "danbooru",
            "Danbooru",
            "Illustrations",
            "Browser only",
            "https://danbooru.donmai.us",
            "API implementation pending terms and rating mapping",
        ),
        (
            "gelbooru",
            "Gelbooru",
            "Illustrations",
            "Browser only",
            "https://gelbooru.com",
            "API implementation pending authorized access",
        ),
        (
            "yandere",
            "Yande.re",
            "Illustrations",
            "Browser only",
            "https://yande.re",
            "API implementation pending terms and rating mapping",
        ),
        (
            "konachan",
            "Konachan",
            "Illustrations",
            "Browser only",
            "https://konachan.com",
            "API implementation pending terms and rating mapping",
        ),
        (
            "deviantart",
            "DeviantArt",
            "Illustrations",
            "Requires developer approval",
            "https://www.deviantart.com",
            "OAuth application required; adapter not yet implemented",
        ),
        (
            "artstation",
            "ArtStation",
            "Illustrations",
            "Browser only",
            "https://www.artstation.com",
            "Use external browser; no anti-bot bypass",
        ),
        (
            "giphy",
            "GIPHY",
            "GIFs",
            "Requires API key",
            "https://giphy.com",
            "Not integrated: requires approved client-side requests and dedicated grid",
        ),
        (
            "klipy",
            "KLIPY",
            "GIFs",
            "Requires API key",
            "https://klipy.com",
            "Not integrated: developer key and attribution compliance required",
        ),
        (
            "tenor",
            "Tenor",
            "GIFs",
            "Browser only",
            "https://tenor.com",
            "API discontinued June 30, 2026; external website only",
        ),
        (
            "imgur",
            "Imgur",
            "Community",
            "Requires developer approval",
            "https://imgur.com",
            "Approved API application needed; adapter pending",
        ),
        (
            "reddit",
            "Reddit",
            "Community",
            "Requires developer approval",
            "https://www.reddit.com",
            "Authorized API access required; adapter pending",
        ),
        (
            "lemmy",
            "Lemmy",
            "Community",
            "Browser only",
            "https://join-lemmy.org",
            "Instance selection and moderation policy pending",
        ),
        (
            "wallhaven",
            "Wallhaven",
            "Wallpapers",
            "Browser only",
            "https://wallhaven.cc",
            "API adapter pending verified terms",
        ),
        (
            "wallpaperabyss",
            "Wallpaper Abyss",
            "Wallpapers",
            "Browser only",
            "https://wall.alphacoders.com",
            "Approved API access not configured",
        ),
        (
            "unsplash",
            "Unsplash",
            "Photography",
            "Requires API key",
            "https://unsplash.com",
            "Approval, hotlinking and download tracking required; adapter pending",
        ),
        (
            "pexels",
            "Pexels",
            "Photography",
            "Requires API key",
            "https://www.pexels.com",
            "API integration pending credentials",
        ),
        (
            "pixabay",
            "Pixabay",
            "Photography",
            "Requires API key",
            "https://pixabay.com",
            "API integration pending credentials",
        ),
        (
            "500px",
            "500px",
            "Photography",
            "Browser only",
            "https://500px.com",
            "No authorized current API configured",
        ),
        (
            "openverse",
            "Openverse",
            "Open media",
            "Experimental",
            "https://openverse.org",
            "Anonymous API, conservative safe filter; preserve source attribution",
        ),
        (
            "wikimedia",
            "Wikimedia Commons",
            "Open media",
            "Experimental",
            "https://commons.wikimedia.org",
            "No content rating: hidden in safe-only mode; per-file license required",
        ),
        (
            "archive",
            "Internet Archive",
            "Open media",
            "Browser only",
            "https://archive.org",
            "Adapter pending rights and item-file normalization",
        ),
        (
            "met",
            "The Metropolitan Museum of Art",
            "Open media",
            "Browser only",
            "https://www.metmuseum.org",
            "v1.1 API migration verified; adapter pending",
        ),
        (
            "artic",
            "Art Institute of Chicago",
            "Open media",
            "Experimental",
            "https://www.artic.edu",
            "Public-domain images only; unrated images hidden by safe-only mode",
        ),
        (
            "smithsonian",
            "Smithsonian Open Access",
            "Open media",
            "Requires API key",
            "https://www.si.edu",
            "API key required; adapter pending",
        ),
        (
            "nasa",
            "NASA Image and Video Library",
            "Open media",
            "Experimental",
            "https://images.nasa.gov",
            "Unrated images hidden by safe-only mode; source usage rules apply",
        ),
    ]
    .into_iter()
    .map(
        |(id, name, category, status, homepage, note)| ProviderInfo {
            id,
            name,
            category,
            status,
            homepage,
            note,
            search: matches!(id, "openverse" | "wikimedia" | "artic" | "nasa"),
            aggregation: if id == "giphy" {
                "dedicated_section"
            } else {
                "unified"
            },
        },
    )
    .collect()
}

pub fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}
pub fn number(v: &Value, key: &str) -> Option<u32> {
    v.get(key)?.as_u64()?.try_into().ok()
}
pub fn media_url(v: &Value, key: &str) -> Option<String> {
    text(v, key).filter(|s| network::public_https(s).is_ok())
}

pub async fn search(
    client: &reqwest::Client,
    id: &str,
    request: &SearchRequest,
    cancel: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    match id {
        "openverse" => openverse::search(client, request, cancel).await,
        "nasa" => nasa::search(client, request, cancel).await,
        "artic" => artic::search(client, request, cancel).await,
        "wikimedia" => wikimedia::search(client, request, cancel).await,
        _ => Err(EngineError::Unavailable(id.into())),
    }
}
