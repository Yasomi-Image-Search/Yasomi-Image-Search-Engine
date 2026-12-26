use super::*;

const FLICKR_SOURCES: &[&str] = &["flickr"];
const SMITHSONIAN_SOURCES: &[&str] = &[
    "smithsonian_air_and_space_museum",
    "smithsonian_american_art_museum",
    "smithsonian_national_museum_of_natural_history",
];

fn sources(provider: &str) -> Option<&'static [&'static str]> {
    match provider {
        "flickr" => Some(FLICKR_SOURCES),
        "smithsonian" => Some(SMITHSONIAN_SOURCES),
        _ => None,
    }
}

pub fn parse(v: &Value) -> Result<Vec<Media>, EngineError> {
    parse_source(v, "openverse")
}

fn parse_source(v: &Value, provider: &str) -> Result<Vec<Media>, EngineError> {
    let rows = v["results"]
        .as_array()
        .ok_or_else(|| EngineError::Invalid("Openverse results missing".into()))?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            if let Some(allowed) = sources(provider)
                && !allowed.contains(&row["source"].as_str()?)
            {
                return None;
            }
            let id = text(row, "id")?;
            let source = media_url(row, "foreign_landing_url")?;
            let mut m = Media::empty(
                provider,
                id,
                text(row, "title").unwrap_or_else(|| "Untitled".into()),
                source,
            );
            m.author = text(row, "creator");
            m.author_url = media_url(row, "creator_url");
            m.preview_url = media_url(row, "thumbnail");
            m.original_url = media_url(row, "url");
            m.width = number(row, "width");
            m.height = number(row, "height");
            m.format = text(row, "filetype");
            m.file_size = row["filesize"].as_u64();
            m.license = text(row, "license");
            if let Some(u) = media_url(row, "license_url") {
                m.metadata.insert("license_url".into(), u.into());
            }
            m.attribution = text(row, "attribution");
            m.tags = row["tags"]
                .as_array()
                .map(|a| a.iter().filter_map(|t| text(t, "name")).collect())
                .unwrap_or_default();
            m.rating = match row["mature"].as_bool() {
                Some(false) => ContentRating::Safe,
                Some(true) => ContentRating::Sensitive,
                None => ContentRating::Unknown,
            };
            // Downloads are reviewed per provider; the indexed subsets are not admitted.
            m.download_allowed = !indexed_subset(provider)
                && m.original_url.is_some()
                && m.license.as_deref().is_some_and(reusable_license);
            Some(m)
        })
        .collect())
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    search_source(client, "openverse", r, c).await
}

pub(super) async fn search_source(
    client: &reqwest::Client,
    provider: &str,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let mut url = network::public_https("https://api.openverse.org/v1/images/")?;
    url.query_pairs_mut()
        .append_pair("q", &r.query)
        .append_pair("page", &r.page.to_string())
        .append_pair("page_size", "20")
        .append_pair("mature", if r.safe_only { "false" } else { "true" });
    if let Some(sources) = sources(provider) {
        url.query_pairs_mut()
            .append_pair("source", &sources.join(","));
    }
    let v = network::json(client, url, c).await?;
    let next = if v["page_count"]
        .as_u64()
        .is_some_and(|pages| pages > r.page as u64)
    {
        Some(r.page + 1)
    } else {
        None
    };
    Ok((parse_source(&v, provider)?, next))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reported_format_and_size_are_preserved_without_guessing_from_url() {
        let response = serde_json::json!({"results":[{"id":"a","foreign_landing_url":"https://example.org/a","filetype":"jpg","filesize":1234},{"id":"b","foreign_landing_url":"https://example.org/b","url":"https://example.org/looks-like.png"}]});
        let media = parse(&response).unwrap();
        assert_eq!(media[0].format.as_deref(), Some("jpg"));
        assert_eq!(media[0].file_size, Some(1234));
        assert!(media[1].format.is_none());
    }
    #[test]
    fn missing_rating_stays_unknown() {
        let v = serde_json::json!({"results":[{"id":"a","title":"Flower","foreign_landing_url":"https://example.org/a","url":"https://example.org/a.jpg","license":"cc0"}]});
        let m = parse(&v).unwrap();
        assert_eq!(m[0].rating, ContentRating::Unknown);
        assert!(m[0].download_allowed);
    }
    #[test]
    fn invalid_shape_rejected() {
        assert!(parse(&serde_json::json!({"error":"oops"})).is_err());
    }
    #[test]
    fn unknown_rights_do_not_authorize_downloads() {
        let v = serde_json::json!({"results":[{"id":"a","foreign_landing_url":"https://example.org/a","url":"https://example.org/a.jpg","license":"all rights reserved"}]});
        assert!(!parse(&v).unwrap()[0].download_allowed);
    }

    #[test]
    fn indexed_search_keeps_only_the_requested_source_and_preserves_credit() {
        let response = serde_json::json!({"results": [
            {"id":"a","source":"flickr","foreign_landing_url":"https://www.flickr.com/photos/example/1","url":"https://example.org/a.jpg","creator":"Creator","license":"by"},
            {"id":"b","source":"wikimedia","foreign_landing_url":"https://commons.wikimedia.org/example"}
        ]});
        let media = parse_source(&response, "flickr").unwrap();
        assert_eq!(media.len(), 1);
        assert_eq!(media[0].provider, "flickr");
        assert_eq!(media[0].author.as_deref(), Some("Creator"));
        assert_eq!(media[0].license.as_deref(), Some("by"));
        assert!(!media[0].download_allowed);
        assert_eq!(parse(&response).unwrap().len(), 2);
    }
}
