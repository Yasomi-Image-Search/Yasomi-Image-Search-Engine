use super::*;
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    moebooru::search(client, "yandere", "https://yande.re", r, c).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_live_fixture_preserves_safe_rating_and_source() {
        let v =
            serde_json::from_str(include_str!("../../tests/live-evidence/yandere.json")).unwrap();
        let m = moebooru::parse("yandere", "https://yande.re", &v).unwrap();
        assert_eq!(m.len(), 2);
        assert!(m.iter().all(|m| m.rating == ContentRating::Safe));
        assert!(m[0].metadata.contains_key("artist_source_url"));
        assert!(!m[0].download_allowed);
    }
}
