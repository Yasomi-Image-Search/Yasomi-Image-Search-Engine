use super::*;

pub fn parse(v: &Value) -> Result<Vec<Media>, EngineError> {
    let rows = v
        .as_array()
        .ok_or_else(|| EngineError::Invalid("Safebooru posts missing".into()))?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            if row.get("status").is_some_and(|s| s != "active") {
                return None;
            }
            let id = row["id"].as_u64()?.to_string();
            let mut m = Media::empty(
                "safebooru",
                id.clone(),
                format!("Safebooru #{id}"),
                format!("https://safebooru.org/index.php?page=post&s=view&id={id}"),
            );
            m.preview_url = media_url(row, "sample_url").or_else(|| media_url(row, "preview_url"));
            m.original_url = media_url(row, "file_url");
            m.width = number(row, "width");
            m.height = number(row, "height");
            m.tags = text(row, "tags")
                .map(|s| s.split_whitespace().map(str::to_owned).collect())
                .unwrap_or_default();
            m.rating = match row["rating"].as_str() {
                Some("general" | "safe" | "s" | "g") => ContentRating::Safe,
                Some("questionable" | "q" | "sensitive") => ContentRating::Sensitive,
                Some("explicit" | "e") => ContentRating::Explicit,
                _ => ContentRating::Unknown,
            };
            if let Some(u) = media_url(row, "source") {
                m.metadata.insert("artist_source_url".into(), u.into());
            }
            if let Some(hash) = text(row, "hash") {
                m.metadata.insert("provider_hash".into(), hash.into());
            }
            if let Some(file) = text(row, "image") {
                m.format = file.rsplit('.').next().map(str::to_lowercase);
                if matches!(m.format.as_deref(), Some("gif")) {
                    m.media_type = "gif".into();
                }
            }
            m.attribution = Some(
                "Artwork belongs to its credited creator. See original source link on Safebooru."
                    .into(),
            );
            // The API does not provide a reusable image license or artist identity.
            Some(m)
        })
        .collect())
}
pub fn url(r: &SearchRequest) -> Result<url::Url, EngineError> {
    let mut u = network::public_https("https://safebooru.org/index.php")?;
    u.query_pairs_mut()
        .append_pair("page", "dapi")
        .append_pair("s", "post")
        .append_pair("q", "index")
        .append_pair("json", "1")
        .append_pair("limit", "24")
        .append_pair("pid", &(r.page - 1).to_string())
        .append_pair("tags", &r.query);
    Ok(u)
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let v = network::json(client, url(r)?, c).await?;
    let rows = parse(&v)?;
    let next = (v.as_array().is_some_and(|a| a.len() == 24) && r.page < 500).then_some(r.page + 1);
    Ok((rows, next))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_fixture_preserves_ratings_and_artist_source() {
        let v =
            serde_json::from_str(include_str!("../../tests/live-evidence/safebooru.json")).unwrap();
        let m = parse(&v).unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].rating, ContentRating::Safe);
        assert!(m[0].metadata.contains_key("artist_source_url"));
        assert!(m[0].author.is_none());
        assert!(!m[0].download_allowed);
    }
    #[test]
    fn unknown_and_deleted_are_not_safe() {
        let v = serde_json::json!([{"id":1,"rating":"new-rating"},{"id":2,"status":"deleted","rating":"general"}]);
        let m = parse(&v).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].rating, ContentRating::Unknown);
    }
}
