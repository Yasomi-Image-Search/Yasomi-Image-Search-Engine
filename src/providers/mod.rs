//! Provider registry advertises implemented capabilities only.
pub mod archive;
pub mod artic;
pub mod met;
pub mod nasa;
pub mod openverse;
pub mod safebooru;
pub mod wallhaven;
pub mod wikimedia;
use crate::{model::*, network};
use serde::Serialize;
use serde_json::Value;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize)]
pub struct Capabilities {
    pub search: bool,
    pub pagination: bool,
    pub trending: bool,
    pub details: bool,
    pub tags: bool,
    pub artist_profiles: bool,
    pub account_authentication: bool,
    pub account_collections: bool,
}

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
    pub capabilities: Capabilities,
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
            "Experimental",
            "https://safebooru.org",
            "Public API search; known safe ratings enforced; downloads disabled without reusable license",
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
            "Experimental",
            "https://wallhaven.cc",
            "Anonymous SFW/sketchy API search; NSFW requires a key and is not enabled; downloads disabled without license",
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
            "Browser only",
            "https://unsplash.com",
            "API guidelines prohibit unofficial clients and wallpaper apps; native integration needs explicit permission",
        ),
        (
            "pexels",
            "Pexels",
            "Photography",
            "Browser only",
            "https://www.pexels.com",
            "API rules prohibit image-library and wallpaper app replication; native integration needs explicit permission",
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
            "Experimental",
            "https://archive.org",
            "Image-item search and preview; unrated content hidden in safe-only mode; original-file downloads not enabled",
        ),
        (
            "met",
            "The Metropolitan Museum of Art",
            "Open media",
            "Experimental",
            "https://www.metmuseum.org",
            "v1.1 paginated search; public-domain objects with images only; unrated content hidden in safe-only mode",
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
            search: matches!(id, "openverse" | "wikimedia" | "artic" | "nasa" | "safebooru" | "wallhaven" | "archive" | "met"),
            capabilities:Capabilities{
                search:matches!(id,"openverse"|"wikimedia"|"artic"|"nasa"|"safebooru"|"wallhaven"|"archive"|"met"),
                pagination:matches!(id,"openverse"|"wikimedia"|"artic"|"nasa"|"safebooru"|"wallhaven"|"archive"|"met"),
                trending:false,details:false,tags:matches!(id,"openverse"|"nasa"|"safebooru"|"wallhaven"|"met"),artist_profiles:false,
                account_authentication:id=="pinterest",account_collections:id=="pinterest",
            },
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

/// Recognized reusable licenses only; a nonempty rights string is not permission.
pub fn reusable_license(license: &str) -> bool {
    let normalized = license.trim().to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "cc0"
            | "cc0-1.0"
            | "pd"
            | "pdm"
            | "public domain"
            | "by"
            | "by-sa"
            | "by-nc"
            | "by-nc-sa"
            | "by-nd"
            | "by-nc-nd"
    ) || [
        "cc by ",
        "cc by-sa ",
        "cc by-nc ",
        "cc by-nc-sa ",
        "cc by-nd ",
        "cc by-nc-nd ",
        "gfdl ",
    ]
    .iter()
    .any(|prefix| {
        normalized.strip_prefix(prefix).is_some_and(|version| {
            matches!(
                version,
                "1.0" | "1.1" | "1.2" | "1.3" | "2.0" | "2.1" | "2.5" | "3.0" | "4.0"
            )
        })
    })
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
        "safebooru" => safebooru::search(client, request, cancel).await,
        "wallhaven" => wallhaven::search(client, request, cancel).await,
        "archive" => archive::search(client, request, cancel).await,
        "met" => met::search(client, request, cancel).await,
        _ => Err(EngineError::Unavailable(id.into())),
    }
}
