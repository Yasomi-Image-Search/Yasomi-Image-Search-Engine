use super::*;

/// A versioned integration for the explicitly disclosed lemmy.world instance.
/// Federation does not imply that another instance has the same API or terms.
pub fn parse(v: &Value) -> Result<Vec<Media>, EngineError> {
    let rows = v["posts"]
        .as_array()
        .ok_or_else(|| EngineError::Invalid("Lemmy post results missing".into()))?;
    Ok(rows.iter().filter_map(parse_post).collect())
}

fn parse_post(row: &Value) -> Option<Media> {
    let post = &row["post"];
    let community = &row["community"];
    if [post, community]
        .iter()
        .any(|v| v["deleted"] == true || v["removed"] == true)
    {
        return None;
    }
    let original = media_url(post, "url")?;
    let parsed = network::public_https(&original).ok()?;
    let extension = parsed.path().rsplit('.').next()?.to_ascii_lowercase();
    if !matches!(
        extension.as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif"
    ) {
        return None;
    }
    let id = post["id"].as_u64()?.to_string();
    let source =
        media_url(post, "ap_id").unwrap_or_else(|| format!("https://lemmy.world/post/{id}"));
    let mut m = Media::empty(
        "lemmy",
        format!("lemmy.world:{id}"),
        text(post, "name").unwrap_or_else(|| format!("Lemmy post #{id}")),
        source,
    );
    m.original_url = Some(original);
    m.preview_url = media_url(post, "thumbnail_url");
    m.format = Some(extension.clone());
    m.published_at = text(post, "published");
    if extension == "gif" {
        m.media_type = "gif".into();
    }
    m.rating = match (post["nsfw"].as_bool(), community["nsfw"].as_bool()) {
        (Some(true), _) | (_, Some(true)) => ContentRating::Sensitive,
        (Some(false), Some(false)) => ContentRating::Safe,
        _ => ContentRating::Unknown,
    };
    if let Some(name) = text(&row["creator"], "name") {
        m.metadata.insert("posted_by".into(), name.clone().into());
        m.attribution = Some(format!(
            "Posted by {name}. The original image creator and rights may differ; see the original post."
        ));
    }
    if let Some(url) = media_url(&row["creator"], "actor_id") {
        m.metadata.insert("poster_url".into(), url.into());
    }
    if let Some(name) = text(community, "name") {
        m.tags.push(name);
    }
    // Post bodies can quote third-party articles; never copy them into image metadata.
    Some(m)
}
pub fn url(r: &SearchRequest) -> Result<url::Url, EngineError> {
    let mut u = network::public_https("https://lemmy.world/api/v3/search")?;
    u.query_pairs_mut()
        .append_pair("q", &r.query)
        .append_pair("type_", "Posts")
        .append_pair("listing_type", "All")
        .append_pair("sort", "TopAll")
        .append_pair("post_title_only", "true")
        .append_pair("page", &r.page.to_string())
        .append_pair("limit", "24");
    Ok(u)
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let v = network::json(client, url(r)?, c).await?;
    let next = v["posts"]
        .as_array()
        .is_some_and(|p| p.len() == 24)
        .then_some(r.page + 1);
    Ok((parse(&v)?, next))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn query_is_encoded_and_deleted_posts_never_survive() {
        let request = SearchRequest {
            protocol_version: 1,
            query: "moon & stars".into(),
            providers: vec!["lemmy".into()],
            page: 2,
            safe_only: true,
            excluded_tags: vec![],
        };
        let pairs = url(&request)
            .unwrap()
            .query_pairs()
            .into_owned()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(pairs["q"], "moon & stars");
        assert_eq!(pairs["page"], "2");
        assert_eq!(pairs["post_title_only"], "true");
        for field in ["deleted", "removed"] {
            let mut row = serde_json::json!({"post":{"id":1,"url":"https://example.org/a.png"}, "community":{}});
            row["post"][field] = true.into();
            assert!(parse_post(&row).is_none());
            row["post"][field] = false.into();
            row["community"][field] = true.into();
            assert!(parse_post(&row).is_none());
        }
    }
    #[test]
    fn real_fixture_excludes_article_previews_and_does_not_invent_artist() {
        let v = serde_json::from_str(include_str!("../../tests/live-evidence/lemmy.json")).unwrap();
        let m = parse(&v).unwrap();
        assert_eq!(m.len(), 1);
        assert!(m[0].author.is_none());
        assert!(m[0].description.is_none());
        assert!(m[0].metadata.contains_key("posted_by"));
        assert!(!m[0].download_allowed);
        assert_eq!(m[0].rating, ContentRating::Safe);
    }
    #[test]
    fn either_community_or_post_can_restrict_rating_and_unknown_is_not_safe() {
        let row = serde_json::json!({"post":{"id":1,"url":"https://example.org/a.png","nsfw":false},"community":{"nsfw":true}});
        let m = parse(&serde_json::json!({"posts":[row]})).unwrap();
        assert_eq!(m[0].rating, ContentRating::Sensitive);
        let m=parse(&serde_json::json!({"posts":[{"post":{"id":2,"url":"https://example.org/b.png","nsfw":false},"community":{}}]})).unwrap();
        assert_eq!(m[0].rating, ContentRating::Unknown);
    }
}
