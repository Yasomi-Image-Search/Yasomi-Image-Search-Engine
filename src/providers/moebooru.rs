use super::*;

pub fn parse(provider: &str, origin: &str, v: &Value) -> Result<Vec<Media>, EngineError> {
    let rows = v
        .as_array()
        .ok_or_else(|| EngineError::Invalid(format!("{provider} posts missing")))?;
    Ok(rows.iter().filter_map(|row|{
        if row.get("status").is_some_and(|s|s!="active"){return None;}
        let id=row["id"].as_u64()?.to_string();let mut m=Media::empty(provider,id.clone(),format!("{provider} #{id}"),format!("{origin}/post/show/{id}"));
        m.preview_url=media_url(row,"preview_url");m.original_url=media_url(row,"file_url");m.width=number(row,"width");m.height=number(row,"height");m.file_size=row["file_size"].as_u64();m.format=text(row,"file_ext");
        if m.format.as_deref()==Some("gif"){m.media_type="gif".into();}
        m.tags=text(row,"tags").map(|s|s.split_whitespace().map(str::to_owned).collect()).unwrap_or_default();
        m.rating=match row["rating"].as_str(){Some("s"|"safe")=>ContentRating::Safe,Some("q"|"questionable")=>ContentRating::Sensitive,Some("e"|"explicit")=>ContentRating::Explicit,_=>ContentRating::Unknown};
        if let Some(source)=media_url(row,"source"){m.metadata.insert("artist_source_url".into(),source.into());}
        if let Some(md5)=text(row,"md5"){m.metadata.insert("provider_md5".into(),md5.into());}
        if let Some(created)=row["created_at"].as_u64(){m.metadata.insert("published_unix_seconds".into(),created.into());}
        m.attribution=Some("Artwork belongs to its credited artist. Consult the provider and original source for attribution and usage rights.".into());
        // Legacy APIs expose uploader names, not a reliably typed artist identity/license.
        Some(m)
    }).collect())
}
pub fn url(origin: &str, r: &SearchRequest) -> Result<url::Url, EngineError> {
    let mut u = network::public_https(&format!("{origin}/post.json"))?;
    let tags = if r.safe_only {
        format!("{} rating:s", r.query)
    } else {
        r.query.clone()
    };
    u.query_pairs_mut()
        .append_pair("tags", &tags)
        .append_pair("page", &r.page.to_string())
        .append_pair("limit", "24");
    Ok(u)
}
pub async fn search(
    client: &reqwest::Client,
    provider: &str,
    origin: &str,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let v = network::json(client, url(origin, r)?, c).await?;
    let next = v
        .as_array()
        .is_some_and(|a| a.len() == 24)
        .then_some(r.page + 1);
    Ok((parse(provider, origin, &v)?, next))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_and_deleted_posts_cannot_be_safe() {
        let rows = serde_json::json!([{"id":1,"rating":"new"},{"id":2,"rating":"s","status":"deleted"},{"id":3,"rating":"s","creator_id":99}]);
        let m = parse("konachan", "https://konachan.com", &rows).unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].rating, ContentRating::Unknown);
        assert!(m[1].author.is_none());
        assert!(!m[1].download_allowed);
    }
}
