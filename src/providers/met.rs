use super::*;
use futures_util::{StreamExt, TryStreamExt, stream};

pub fn parse_object(v: &Value) -> Result<Option<Media>, EngineError> {
    let id = v["objectID"]
        .as_u64()
        .ok_or_else(|| EngineError::Invalid("Met object ID missing".into()))?
        .to_string();
    if v["isPublicDomain"] != true {
        return Ok(None);
    }
    let Some(preview) = media_url(v, "primaryImageSmall") else {
        return Ok(None);
    };
    let mut m = Media::empty(
        "met",
        id.clone(),
        text(v, "title").unwrap_or_else(|| format!("Met object #{id}")),
        media_url(v, "objectURL")
            .unwrap_or_else(|| format!("https://www.metmuseum.org/art/collection/search/{id}")),
    );
    m.preview_url = Some(preview);
    m.original_url = media_url(v, "primaryImage");
    m.author = text(v, "artistDisplayName");
    m.author_url = media_url(v, "artistWikidata_URL");
    if let Some(date) = text(v, "objectDate") {
        m.metadata.insert("artwork_date".into(), date.into());
    }
    m.license = Some("CC0-1.0".into());
    m.attribution = text(v, "creditLine");
    m.download_allowed = m.original_url.is_some();
    m.tags = v["tags"]
        .as_array()
        .map(|a| a.iter().filter_map(|t| text(t, "term")).collect())
        .unwrap_or_default();
    let additional: Vec<_> = v["additionalImages"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter(|s| network::public_https(s).is_ok())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if !additional.is_empty() {
        m.metadata.insert(
            "additional_images".into(),
            serde_json::to_value(additional)?,
        );
    }
    Ok(Some(m))
}
/// The search index can list withdrawn objects; one 404 must not fail the page.
fn listed_object(response: Result<Value, EngineError>) -> Result<Option<Media>, EngineError> {
    match response {
        Err(EngineError::Http(404)) => Ok(None),
        response => parse_object(&response?),
    }
}
pub fn url(r: &SearchRequest) -> Result<url::Url, EngineError> {
    let mut u =
        network::public_https("https://collectionapi.metmuseum.org/public/collection/v1.1/search")?;
    u.query_pairs_mut()
        .append_pair("q", &r.query)
        .append_pair("hasImages", "true")
        .append_pair("offset", &((r.page - 1) * 24).to_string())
        .append_pair("limit", "24");
    Ok(u)
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let v = network::json(client, url(r)?, c).await?;
    let total = v["total"]
        .as_u64()
        .ok_or_else(|| EngineError::Invalid("Met result total missing".into()))?;
    if total == 0 {
        return Ok((vec![], None));
    }
    let ids = v["objectIDs"]
        .as_array()
        .ok_or_else(|| EngineError::Invalid("Met object IDs missing".into()))?;
    let ids: Vec<u64> = ids
        .iter()
        .take(24)
        .map(|id| {
            id.as_u64()
                .ok_or_else(|| EngineError::Invalid("invalid Met object ID".into()))
        })
        .collect::<Result<_, _>>()?;
    let items: Vec<_> = stream::iter(ids)
        .map(|id| async move {
            let u = network::public_https(&format!(
                "https://collectionapi.metmuseum.org/public/collection/v1/objects/{id}"
            ))?;
            listed_object(network::json(client, u, c).await)
        })
        .buffered(4)
        .try_collect()
        .await?;
    let next = (total > r.page as u64 * 24 && r.page as u64 * 24 < 10_000).then_some(r.page + 1);
    Ok((items.into_iter().flatten().collect(), next))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copyrighted_object_is_not_downloadable() {
        let v = serde_json::from_str(include_str!("../../tests/live-evidence/met-object.json"))
            .unwrap();
        assert!(parse_object(&v).unwrap().is_none());
    }
    #[test]
    fn withdrawn_object_is_skipped_but_other_failures_surface() {
        assert!(
            listed_object(Err(EngineError::Http(404)))
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            listed_object(Err(EngineError::Http(503))),
            Err(EngineError::Http(503))
        ));
    }
    #[test]
    fn public_domain_stays_unrated() {
        let v = serde_json::json!({"objectID":1,"isPublicDomain":true,"primaryImageSmall":"https://images.metmuseum.org/a.jpg","primaryImage":"https://images.metmuseum.org/b.jpg","objectDate":"1888"});
        let m = parse_object(&v).unwrap().unwrap();
        assert_eq!(m.rating, ContentRating::Unknown);
        assert_eq!(m.license.as_deref(), Some("CC0-1.0"));
        assert!(m.download_allowed);
        assert!(m.published_at.is_none());
        assert_eq!(m.metadata["artwork_date"], "1888");
    }
}
