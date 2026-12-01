use super::*;

pub fn parse(v: &Value) -> Result<Vec<Media>, EngineError> {
    let rows = v["data"]
        .as_array()
        .ok_or_else(|| EngineError::Invalid("Wallhaven results missing".into()))?;
    Ok(rows.iter().filter_map(|row|{
        let id=text(row,"id")?;let mut m=Media::empty("wallhaven",id.clone(),format!("Wallhaven #{id}"),media_url(row,"url")?);
        m.preview_url=media_url(&row["thumbs"],"large");m.original_url=media_url(row,"path");m.width=number(row,"dimension_x");m.height=number(row,"dimension_y");m.file_size=row["file_size"].as_u64();m.format=text(row,"file_type");m.published_at=text(row,"created_at");
        m.rating=match row["purity"].as_str(){Some("sfw")=>ContentRating::Safe,Some("sketchy")=>ContentRating::Sensitive,Some("nsfw")=>ContentRating::Explicit,_=>ContentRating::Unknown};
        if let Some(u)=media_url(row,"source"){m.metadata.insert("artist_source_url".into(),u.into());}
        m.tags=row["tags"].as_array().map(|a|a.iter().filter_map(|t|text(t,"name")).collect()).unwrap_or_default();
        m.attribution=Some("Artwork belongs to its credited creator. Consult Wallhaven and original source for usage rights.".into());Some(m)
    }).collect())
}
pub fn url(r: &SearchRequest) -> Result<url::Url, EngineError> {
    let mut u = network::public_https("https://wallhaven.cc/api/v1/search")?;
    u.query_pairs_mut()
        .append_pair("q", &r.query)
        .append_pair("page", &r.page.to_string())
        .append_pair("purity", if r.safe_only { "100" } else { "110" });
    Ok(u)
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let v = network::json(client, url(r)?, c).await?;
    let next = v["meta"]["last_page"]
        .as_u64()
        .is_some_and(|n| n > r.page as u64)
        .then_some(r.page + 1);
    Ok((parse(&v)?, next))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_fixture_has_dimensions_and_safe_rating() {
        let v =
            serde_json::from_str(include_str!("../../tests/live-evidence/wallhaven.json")).unwrap();
        let m = parse(&v).unwrap();
        assert_eq!(m.len(), 24);
        assert!(m.iter().all(|m| m.rating == ContentRating::Safe));
        assert!(m[0].width.is_some());
        assert!(!m[0].download_allowed);
    }
}
