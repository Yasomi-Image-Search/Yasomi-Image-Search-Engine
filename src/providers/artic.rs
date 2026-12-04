use super::*;
pub fn parse(v: &Value) -> Result<Vec<Media>, EngineError> {
    let rows = v["data"]
        .as_array()
        .ok_or_else(|| EngineError::Invalid("Art Institute data missing".into()))?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            if row["is_public_domain"] != true {
                return None;
            }
            let id = row["id"].as_u64()?.to_string();
            let image = text(row, "image_id")?;
            if !image.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                return None;
            }
            let mut m = Media::empty(
                "artic",
                id.clone(),
                text(row, "title").unwrap_or_else(|| "Untitled".into()),
                format!("https://www.artic.edu/artworks/{id}"),
            );
            m.author = text(row, "artist_display");
            m.preview_url = Some(format!(
                "https://www.artic.edu/iiif/2/{image}/full/400,/0/default.jpg"
            ));
            m.original_url = Some(format!(
                "https://www.artic.edu/iiif/2/{image}/full/1686,/0/default.jpg"
            ));
            m.license = Some("CC0-1.0".into());
            m.format = Some("jpg".into());
            m.attribution =
                Some("Art Institute of Chicago; artist attribution on source page".into());
            m.download_allowed = true;
            if let Some(date) = text(row, "date_display") {
                m.metadata.insert("artwork_date".into(), date.into());
            }
            Some(m)
        })
        .collect())
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let mut u = network::public_https("https://api.artic.edu/api/v1/artworks/search")?;
    u.query_pairs_mut()
        .append_pair("q", &r.query)
        .append_pair("page", &r.page.to_string())
        .append_pair("limit", "24")
        .append_pair("query[term][is_public_domain]", "true")
        .append_pair(
            "fields",
            "id,title,artist_display,image_id,is_public_domain,date_display",
        );
    let v = network::json(client, u, c).await?;
    let next = v["pagination"]["total_pages"]
        .as_u64()
        .is_some_and(|n| n > r.page as u64)
        .then_some(r.page + 1);
    Ok((parse(&v)?, next))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excludes_copyrighted() {
        let v = serde_json::json!({"data":[{"id":1,"is_public_domain":false,"image_id":"ab"},{"id":2,"is_public_domain":true,"image_id":"abcd-12","date_display":"1884-86"}]});
        let m = parse(&v).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].id, "2");
        assert_eq!(m[0].metadata["artwork_date"], "1884-86");
        assert!(m[0].published_at.is_none());
        assert_eq!(m[0].format.as_deref(), Some("jpg"));
    }
}
