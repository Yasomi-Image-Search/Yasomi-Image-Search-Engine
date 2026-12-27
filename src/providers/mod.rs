//! Provider registry advertises implemented capabilities only.
pub mod archive;
pub mod artic;
pub mod konachan;
pub mod lemmy;
pub mod met;
mod moebooru;
pub mod nasa;
pub mod openverse;
pub mod safebooru;
pub mod wallhaven;
pub mod wikimedia;
pub mod yandere;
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
pub struct ProviderPolicy {
    pub cache_search_thumbnails: bool,
    pub store_public_metadata: bool,
    pub unified_grid: bool,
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
    pub unrated_archive: bool,
    pub note: &'static str,
    pub capabilities: Capabilities,
    pub policy: ProviderPolicy,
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
            "Requires API key",
            "https://www.tumblr.com",
            "Registered application key required; native adapter pending, external browser available",
        ),
        (
            "flickr",
            "Flickr (via Openverse)",
            "Photography",
            "Openly licensed catalog",
            "https://www.flickr.com",
            "Searches Flickr images indexed by Openverse without a Flickr account",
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
            "Requires account",
            "https://danbooru.donmai.us",
            "Official client guidance requests an identifying Danbooru user ID; no account identity configured, external browser only",
        ),
        (
            "gelbooru",
            "Gelbooru",
            "Illustrations",
            "Requires account",
            "https://gelbooru.com",
            "Official DAPI account API key and user ID not configured; native adapter pending",
        ),
        (
            "yandere",
            "Yande.re",
            "Illustrations",
            "Experimental",
            "https://yande.re",
            "Public legacy API search; safe ratings enforced; uploader is not inferred as artist; downloads disabled without license",
        ),
        (
            "konachan",
            "Konachan",
            "Illustrations",
            "Experimental",
            "https://konachan.com",
            "Public legacy API search; safe ratings enforced; original artist sources preserved; downloads disabled without license",
        ),
        (
            "deviantart",
            "DeviantArt",
            "Illustrations",
            "Requires developer approval",
            "https://www.deviantart.com",
            "Registered public OAuth client and S256 PKCE required; native adapter pending",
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
            "Not integrated: approved key, original-order delivery, attribution, ads and measurement compliance required",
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
            "Experimental",
            "https://lemmy.world",
            "lemmy.world API v3 instance; its terms require age 18+; image posts only; unknown rights disable downloads",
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
            "Requires API key",
            "https://wall.alphacoders.com",
            "Alpha Coders v4 account API key required for arbitrary searches; native adapter pending",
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
            "Free public API closed in 2018; no authorized commercial integration configured",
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
            "Smithsonian (via Openverse)",
            "Open media",
            "Openly licensed catalog",
            "https://www.si.edu",
            "Searches indexed images from Air and Space, American Art, and Natural History",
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
            search: supports_native_search(id),
            unrated_archive: is_unrated_archive(id),
            capabilities:Capabilities{
                search:supports_native_search(id),
                pagination:supports_native_search(id),
                trending:false,details:false,tags:indexed_subset(id)||matches!(id,"openverse"|"nasa"|"safebooru"|"wallhaven"|"met"|"yandere"|"konachan"),artist_profiles:false,
                account_authentication:id=="pinterest",account_collections:id=="pinterest",
            },
            policy:ProviderPolicy{
                cache_search_thumbnails:reviewed_public_storage(id),
                store_public_metadata:reviewed_public_storage(id),
                unified_grid:reviewed_public_storage(id),
            },
            aggregation: match id {
                "giphy" => "dedicated_section",
                id if indexed_subset(id) => "indexed_subset",
                _ => "unified",
            },
        },
    )
    .collect()
}

pub(crate) fn indexed_subset(id: &str) -> bool {
    matches!(id, "flickr" | "smithsonian")
}

pub fn is_unrated_archive(id: &str) -> bool {
    matches!(id, "nasa" | "wikimedia" | "archive" | "artic" | "met")
}

fn supports_native_search(id: &str) -> bool {
    indexed_subset(id)
        || matches!(
            id,
            "openverse"
                | "wikimedia"
                | "artic"
                | "nasa"
                | "safebooru"
                | "wallhaven"
                | "archive"
                | "met"
                | "yandere"
                | "konachan"
                | "lemmy"
        )
}

// Enabling search must not implicitly grant aggregation or persistence rights.
fn reviewed_public_storage(id: &str) -> bool {
    indexed_subset(id)
        || matches!(
            id,
            "openverse"
                | "wikimedia"
                | "artic"
                | "nasa"
                | "safebooru"
                | "wallhaven"
                | "archive"
                | "met"
                | "yandere"
                | "konachan"
                | "lemmy"
        )
}

pub fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}
/// Convert an HTML metadata value to the plain text that clients display.
pub(crate) fn html_text(v: &Value, key: &str) -> Option<String> {
    let html = text(v, key)?;
    let mut plain = String::with_capacity(html.len());
    let mut rest = html.as_str();
    while let Some(start) = rest.find('<') {
        plain.push_str(&rest[..start]);
        let tag = &rest[start..];
        let markup = tag[1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!".contains(c));
        match tag.find('>').filter(|_| markup) {
            Some(end) => {
                // Block-level boundaries separate words; inline tags do not.
                let name = tag[1..end]
                    .trim_start_matches('/')
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .next()
                    .unwrap_or("");
                if ["br", "p", "div", "li", "td", "tr"]
                    .iter()
                    .any(|block| name.eq_ignore_ascii_case(block))
                {
                    plain.push(' ');
                }
                rest = &tag[end + 1..];
            }
            None => {
                plain.push('<');
                rest = &tag[1..];
            }
        }
    }
    plain.push_str(rest);
    // Decode the ampersand last so an escaped entity is not decoded twice.
    let plain = plain
        .replace("&nbsp;", " ")
        .replace("&#160;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&amp;", "&");
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    (!plain.is_empty()).then_some(plain)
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
        "flickr" | "smithsonian" => openverse::search_source(client, id, request, cancel).await,
        "nasa" => nasa::search(client, request, cancel).await,
        "artic" => artic::search(client, request, cancel).await,
        "wikimedia" => wikimedia::search(client, request, cancel).await,
        "safebooru" => safebooru::search(client, request, cancel).await,
        "wallhaven" => wallhaven::search(client, request, cancel).await,
        "archive" => archive::search(client, request, cancel).await,
        "met" => met::search(client, request, cancel).await,
        "yandere" => yandere::search(client, request, cancel).await,
        "konachan" => konachan::search(client, request, cancel).await,
        "lemmy" => lemmy::search(client, request, cancel).await,
        _ => Err(EngineError::Unavailable(id.into())),
    }
}
