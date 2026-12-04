use super::*;
pub fn parse(v: &Value) -> Result<Vec<Media>, EngineError> {
    let rows = v["collection"]["items"]
        .as_array()
        .ok_or_else(|| EngineError::Invalid("NASA collection missing".into()))?;
    Ok(rows.iter().filter_map(|row| {
        let d = row["data"].as_array()?.first()?;
        if d["media_type"] != "image" {return None;}
        let id = text(d,"nasa_id")?;
        let mut source = network::public_https("https://images.nasa.gov/details/").ok()?;
        source.path_segments_mut().ok()?.pop_if_empty().push(&id);
        let mut m = Media::empty("nasa",id,text(d,"title").unwrap_or_else(|| "Untitled".into()),source.to_string());
        m.description = text(d,"description"); m.author = text(d,"photographer");
        if let Some(center) = text(d,"center") { m.metadata.insert("publisher_center".into(),center.into()); }
        if let Some(date) = text(d,"date_created") { m.metadata.insert("creation_date".into(),date.into()); }
        m.preview_url = row["links"].as_array().and_then(|a|a.iter().find(|l|l["rel"]=="preview")).and_then(|l|media_url(l,"href"));
        m.tags = d["keywords"].as_array().map(|a|a.iter().filter_map(|t|t.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        // Asset manifests must be resolved separately; a preview is never claimed to be an original.
        m.attribution = Some("NASA / credited creator. Check source page for third-party rights and usage rules.".into());
        Some(m)
    }).collect())
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let mut url = network::public_https("https://images-api.nasa.gov/search")?;
    url.query_pairs_mut()
        .append_pair("q", &r.query)
        .append_pair("media_type", "image")
        .append_pair("page_size", "24")
        .append_pair("page", &r.page.to_string());
    let v = network::json(client, url, c).await?;
    let next = v["collection"]["links"]
        .as_array()
        .is_some_and(|a| a.iter().any(|l| l["rel"] == "next"))
        .then_some(r.page + 1);
    Ok((parse(&v)?, next))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_is_not_original() {
        let v = serde_json::json!({"collection":{"items":[{"data":[{"nasa_id":"Moon","title":"Moon","media_type":"image","center":"JSC","date_created":"1969-07-20T00:00:00Z"}],"links":[{"rel":"preview","href":"https://images-assets.nasa.gov/moon.jpg"}]}]}});
        let m = parse(&v).unwrap();
        assert!(m[0].original_url.is_none());
        assert_eq!(m[0].rating, ContentRating::Unknown);
        assert!(!m[0].download_allowed);
        assert!(m[0].author.is_none());
        assert!(m[0].published_at.is_none());
        assert_eq!(m[0].metadata["publisher_center"], "JSC");
        assert_eq!(m[0].metadata["creation_date"], "1969-07-20T00:00:00Z");
    }
}
