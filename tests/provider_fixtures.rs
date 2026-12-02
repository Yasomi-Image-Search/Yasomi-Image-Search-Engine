use yasomi_engine::providers;

#[test]
fn recorded_public_api_responses_parse() {
    let openverse = serde_json::from_str(include_str!("live-evidence/openverse.json")).unwrap();
    let nasa = serde_json::from_str(include_str!("live-evidence/nasa.json")).unwrap();
    let artic = serde_json::from_str(include_str!("live-evidence/artic.json")).unwrap();
    let wikimedia = serde_json::from_str(include_str!("live-evidence/wikimedia.json")).unwrap();
    assert!(!providers::openverse::parse(&openverse).unwrap().is_empty());
    assert!(!providers::nasa::parse(&nasa).unwrap().is_empty());
    assert!(!providers::artic::parse(&artic).unwrap().is_empty());
    assert!(!providers::wikimedia::parse(&wikimedia).unwrap().is_empty());
}

#[tokio::test]
#[ignore = "opt-in real API requests; requires internet and consumes provider quota"]
async fn live_provider_searches() {
    use yasomi_engine::{CancellationToken, Engine, SearchRequest};
    let e = Engine::new().unwrap();
    for (id, query) in [
        ("openverse", "moon"),
        ("nasa", "moon"),
        ("artic", "moon"),
        ("wikimedia", "moon"),
        ("safebooru", "landscape"),
        ("wallhaven", "landscape"),
        ("archive", "moon"),
        ("met", "sunflowers"),
        ("yandere", "landscape"),
        ("konachan", "landscape"),
        ("lemmy", "landscape"),
    ] {
        let r = SearchRequest {
            protocol_version: 1,
            query: query.into(),
            providers: vec![id.into()],
            page: 1,
            safe_only: matches!(
                id,
                "openverse" | "safebooru" | "wallhaven" | "yandere" | "konachan" | "lemmy"
            ),
            excluded_tags: vec![],
        };
        let response = e.search(r, CancellationToken::new()).await.unwrap();
        assert!(response.errors.is_empty(), "{id}: {:?}", response.errors);
        assert!(!response.results.is_empty(), "{id}: empty results");
    }
}
