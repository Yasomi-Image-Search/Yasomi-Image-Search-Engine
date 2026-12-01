use super::*;

pub fn parse(v: &Value) -> Result<Vec<Media>, EngineError> {
    if v["responseHeader"]["status"] != 0 {
        return Err(EngineError::Invalid("Internet Archive search error".into()));
    }
    let rows = v["response"]["docs"]
        .as_array()
        .ok_or_else(|| EngineError::Invalid("Internet Archive results missing".into()))?;
    Ok(rows.iter().filter_map(|row|{
        if row["mediatype"]!="image"{return None;}
        let id=text(row,"identifier")?;
        if id.len()>255||!id.chars().all(|c|c.is_ascii_alphanumeric()||matches!(c,'-'|'_'|'.')){return None;}
        let mut m=Media::empty("archive",id.clone(),text(row,"title").unwrap_or_else(||id.clone()),format!("https://archive.org/details/{id}"));
        m.preview_url=Some(format!("https://archive.org/services/img/{id}"));
        m.author=text(row,"creator").or_else(||row["creator"].as_array().map(|a|a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")));
        m.license=text(row,"licenseurl");m.published_at=text(row,"date");
        // An archive item can contain many files. No preview is claimed as an original.
        m.attribution=Some("Internet Archive / original contributor; review item rights and file metadata on the source page.".into());Some(m)
    }).collect())
}
pub fn url(r: &SearchRequest) -> Result<url::Url, EngineError> {
    let mut u = network::public_https("https://archive.org/advancedsearch.php")?;
    u.query_pairs_mut()
        .append_pair("q", &format!("({}) AND mediatype:image", r.query))
        .append_pair("output", "json")
        .append_pair("rows", "24")
        .append_pair("page", &r.page.to_string())
        .append_pair("fl[]", "identifier")
        .append_pair("fl[]", "title")
        .append_pair("fl[]", "creator")
        .append_pair("fl[]", "licenseurl")
        .append_pair("fl[]", "mediatype")
        .append_pair("fl[]", "date");
    Ok(u)
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let v = network::json(client, url(r)?, c).await?;
    let next = v["response"]["numFound"]
        .as_u64()
        .is_some_and(|n| n > r.page as u64 * 24)
        .then_some(r.page + 1);
    Ok((parse(&v)?, next))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_items_and_unsafe_ids_are_rejected() {
        let v = serde_json::json!({"responseHeader":{"status":0},"response":{"docs":[{"identifier":"../escape","mediatype":"image"},{"identifier":"book","mediatype":"texts"},{"identifier":"image-id","mediatype":"image","title":"Public item"}]}});
        let m = parse(&v).unwrap();
        assert_eq!(m.len(), 1);
        assert!(m[0].original_url.is_none());
        assert_eq!(m[0].rating, ContentRating::Unknown);
    }
}
