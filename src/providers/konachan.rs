use super::*;
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    moebooru::search(client, "konachan", "https://konachan.com", r, c).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_live_fixture_uses_thumbnails_instead_of_originals() {
        let v =
            serde_json::from_str(include_str!("../../tests/live-evidence/konachan.json")).unwrap();
        let m = moebooru::parse("konachan", "https://konachan.com", &v).unwrap();
        assert_eq!(m.len(), 2);
        assert!(m.iter().all(|m| m.rating == ContentRating::Safe));
        assert_ne!(m[0].preview_url, m[0].original_url);
        assert!(!m[0].download_allowed);
    }
}
