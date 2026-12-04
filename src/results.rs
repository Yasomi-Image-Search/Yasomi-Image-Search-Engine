//! Local result presentation keeps every source's attribution and license intact.
use crate::{EngineError, Media, providers};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ordering {
    ProviderOrder,
    LocalRelevance,
    Balanced,
    NewestReportedDate,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Fingerprint {
    pub difference_hash: u64,
    pub mean_rgb: [u8; 3],
    pub aspect_milli: u32,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Evidence {
    pub sha256: Option<String>,
    pub fingerprint: Option<Fingerprint>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultGroup {
    pub representative: Media,
    pub sources: Vec<Media>,
    pub visually_similar: bool,
}

fn may_compare(media: &Media) -> bool {
    matches!(
        media.provider.as_str(),
        "openverse" | "wikimedia" | "artic" | "met"
    ) && media
        .license
        .as_deref()
        .is_some_and(providers::reusable_license)
}
pub fn content_sha256(media: &Media, encoded: &[u8]) -> Result<String, EngineError> {
    if !may_compare(media) {
        return Err(EngineError::Invalid(
            "provider rights do not permit image matching".into(),
        ));
    }
    if encoded.len() > 12 * 1024 * 1024 {
        return Err(EngineError::TooLarge);
    }
    Ok(format!("{:x}", Sha256::digest(encoded)))
}
/// Hash an already decoded, budget-limited thumbnail; never fetch originals for matching.
pub fn fingerprint(
    media: &Media,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<Fingerprint, EngineError> {
    if !may_compare(media) {
        return Err(EngineError::Invalid(
            "provider rights do not permit image matching".into(),
        ));
    }
    if width == 0
        || height == 0
        || u64::from(width) * u64::from(height) > 4_194_304
        || rgba.len() as u64 != u64::from(width) * u64::from(height) * 4
    {
        return Err(EngineError::Invalid(
            "invalid thumbnail dimensions or pixel budget".into(),
        ));
    }
    let mut grays = [[0u16; 9]; 8];
    let mut channels = [0u32; 3];
    for (y, row) in grays.iter_mut().enumerate() {
        for (x, gray) in row.iter_mut().enumerate() {
            let px = ((2 * x + 1) as u64 * u64::from(width) / 18).min(u64::from(width) - 1);
            let py = ((2 * y + 1) as u64 * u64::from(height) / 16).min(u64::from(height) - 1);
            let offset = ((py * u64::from(width) + px) * 4) as usize;
            let p = &rgba[offset..offset + 4];
            // Composite transparent pixels over black, matching the AMOLED preview surface.
            let rgb = [
                u16::from(p[0]) * u16::from(p[3]) / 255,
                u16::from(p[1]) * u16::from(p[3]) / 255,
                u16::from(p[2]) * u16::from(p[3]) / 255,
            ];
            *gray = (rgb[0] * 77 + rgb[1] * 150 + rgb[2] * 29) / 256;
            for i in 0..3 {
                channels[i] += u32::from(rgb[i]);
            }
        }
    }
    let mut hash = 0u64;
    for row in grays {
        for pair in row.windows(2) {
            hash = (hash << 1) | u64::from(pair[0] > pair[1]);
        }
    }
    Ok(Fingerprint {
        difference_hash: hash,
        mean_rgb: channels.map(|v| (v / 72) as u8),
        aspect_milli: (u64::from(width) * 1000 / u64::from(height)) as u32,
    })
}
impl Fingerprint {
    pub fn is_similar(self, other: Self) -> bool {
        let aspect = self.aspect_milli.abs_diff(other.aspect_milli);
        let scale = self.aspect_milli.max(other.aspect_milli);
        (self.difference_hash ^ other.difference_hash).count_ones() <= 6
            && self
                .mean_rgb
                .iter()
                .zip(other.mean_rgb)
                .map(|(a, b)| u32::from(a.abs_diff(b)))
                .sum::<u32>()
                <= 24
            && u64::from(aspect) * 100 <= u64::from(scale) * 2
    }
}
pub fn media_key(m: &Media) -> String {
    format!("{}:{}", m.provider, m.id)
}
fn root(parents: &mut [usize], index: usize) -> usize {
    let mut p = index;
    while parents[p] != p {
        p = parents[p];
    }
    let mut i = index;
    while parents[i] != i {
        let next = parents[i];
        parents[i] = p;
        i = next;
    }
    p
}
fn join(parents: &mut [usize], a: usize, b: usize) {
    let a = root(parents, a);
    let b = root(parents, b);
    parents[a.max(b)] = a.min(b);
}
fn digest_key(value: &str) -> Option<String> {
    (value.len() == 64 && value.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| value.to_ascii_lowercase())
}

pub fn group(
    results: Vec<Media>,
    evidence: &HashMap<String, Evidence>,
    visual_matching: bool,
) -> Result<Vec<ResultGroup>, EngineError> {
    if results.len() > 3000 {
        return Err(EngineError::Invalid("too many results to group".into()));
    }
    let permitted: HashSet<_> = providers::registry()
        .into_iter()
        .filter(|p| p.policy.unified_grid)
        .map(|p| p.id)
        .collect();
    if results
        .iter()
        .any(|m| !permitted.contains(m.provider.as_str()))
    {
        return Err(EngineError::Invalid(
            "provider requires an independent section or is unavailable for aggregation".into(),
        ));
    }
    let mut parents: Vec<_> = (0..results.len()).collect();
    let mut identities = HashMap::new();
    let mut urls = HashMap::new();
    let mut hashes = HashMap::new();
    for (i, m) in results.iter().enumerate() {
        if let Some(previous) = identities.insert(media_key(m), i) {
            join(&mut parents, i, previous);
        }
        if let Some(url) = m
            .original_url
            .as_deref()
            .and_then(|u| crate::network::public_https(u).ok())
        {
            let mut url = url;
            url.set_fragment(None);
            if let Some(previous) = urls.insert(url.to_string(), i) {
                join(&mut parents, i, previous);
            }
        }
        if may_compare(m)
            && let Some(hash) = evidence
                .get(&media_key(m))
                .and_then(|e| e.sha256.as_deref())
                .and_then(digest_key)
            && let Some(previous) = hashes.insert(hash, i)
        {
            join(&mut parents, i, previous);
        }
    }
    let mut visually_similar = vec![false; results.len()];
    if visual_matching {
        for i in 0..results.len() {
            if !may_compare(&results[i]) {
                continue;
            }
            let Some(a) = evidence
                .get(&media_key(&results[i]))
                .and_then(|e| e.fingerprint)
            else {
                continue;
            };
            for j in 0..i {
                if !may_compare(&results[j]) || root(&mut parents, i) == root(&mut parents, j) {
                    continue;
                }
                if evidence
                    .get(&media_key(&results[j]))
                    .and_then(|e| e.fingerprint)
                    .is_some_and(|b| a.is_similar(b))
                {
                    join(&mut parents, i, j);
                    visually_similar[i] = true;
                    visually_similar[j] = true;
                }
            }
        }
    }
    let mut grouped: BTreeMap<usize, ResultGroup> = BTreeMap::new();
    for (i, m) in results.into_iter().enumerate() {
        let key = root(&mut parents, i);
        let g = grouped.entry(key).or_insert_with(|| ResultGroup {
            representative: m.clone(),
            sources: vec![],
            visually_similar: false,
        });
        g.visually_similar |= visually_similar[i];
        g.sources.push(m);
    }
    Ok(grouped.into_values().collect())
}
fn score(media: &Media, query: &str) -> usize {
    let title = media.title.to_lowercase();
    let tags = media.tags.join(" ").replace('_', " ").to_lowercase();
    let description = media.description.as_deref().unwrap_or("").to_lowercase();
    let q = query.trim().to_lowercase();
    let phrase = usize::from(!q.is_empty() && title.contains(&q)) * 100;
    phrase
        + q.split_whitespace()
            .map(|t| {
                usize::from(title.contains(t)) * 20
                    + usize::from(tags.contains(t)) * 10
                    + usize::from(description.contains(t))
            })
            .sum::<usize>()
}
pub fn order(
    groups: &mut Vec<ResultGroup>,
    query: &str,
    mode: Ordering,
    provider_order: &[String],
) -> Result<(), EngineError> {
    let permitted: HashSet<_> = providers::registry()
        .into_iter()
        .filter(|p| p.policy.unified_grid)
        .map(|p| p.id)
        .collect();
    if groups.iter().any(|g| {
        g.sources
            .iter()
            .chain(std::iter::once(&g.representative))
            .any(|m| !permitted.contains(m.provider.as_str()))
    }) {
        return Err(EngineError::Invalid(
            "provider does not permit unified result ordering".into(),
        ));
    }
    if mode == Ordering::ProviderOrder {
        groups.sort_by_key(|g| {
            provider_order
                .iter()
                .position(|p| p == &g.representative.provider)
                .unwrap_or(usize::MAX)
        });
        return Ok(());
    }
    if mode == Ordering::NewestReportedDate {
        groups.sort_by_cached_key(|group| {
            std::cmp::Reverse(
                group
                    .representative
                    .published_at
                    .as_deref()
                    .and_then(crate::filters::calendar_date)
                    .map(str::to_owned),
            )
        });
        return Ok(());
    }
    groups.sort_by_key(|g| std::cmp::Reverse(score(&g.representative, query)));
    if mode == Ordering::LocalRelevance {
        return Ok(());
    }
    let mut buckets: Vec<(String, VecDeque<ResultGroup>)> = provider_order
        .iter()
        .map(|p| (p.clone(), VecDeque::new()))
        .collect();
    for g in groups.drain(..) {
        let provider = &g.representative.provider;
        if let Some((_, items)) = buckets.iter_mut().find(|(p, _)| p == provider) {
            items.push_back(g);
        } else {
            buckets.push((provider.clone(), VecDeque::from([g])));
        }
    }
    loop {
        let mut changed = false;
        for (_, items) in &mut buckets {
            if let Some(g) = items.pop_front() {
                groups.push(g);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn newest_reported_date_orders_known_days_stably_before_unknown_dates() {
        let mut old = media("openverse", "old", "https://example.org/old.jpg");
        old.published_at = Some("2025-01-01T10:00:00Z".into());
        let mut new = media("openverse", "new", "https://example.org/new.jpg");
        new.published_at = Some("2026-01-01T10:00:00Z".into());
        let unknown = media("openverse", "unknown", "https://example.org/unknown.jpg");
        let mut invalid = media("openverse", "invalid", "https://example.org/invalid.jpg");
        invalid.published_at = Some("2026-02-30".into());
        let mut groups = group(vec![unknown, old, new, invalid], &HashMap::new(), false).unwrap();
        order(&mut groups, "", Ordering::NewestReportedDate, &[]).unwrap();
        assert_eq!(
            groups
                .iter()
                .map(|g| g.representative.id.as_str())
                .collect::<Vec<_>>(),
            ["new", "old", "unknown", "invalid"]
        );
    }
    fn media(provider: &str, id: &str, url: &str) -> Media {
        let mut m = Media::empty(
            provider,
            id.into(),
            id.into(),
            format!("https://example.org/{id}"),
        );
        m.original_url = Some(url.into());
        m.license = Some("CC0-1.0".into());
        m
    }
    #[test]
    fn exact_matches_merge_transitively_without_losing_attribution() {
        let mut a = media("openverse", "a", "https://example.org/shared.jpg");
        a.author = Some("First author".into());
        let b = media("wikimedia", "b", "https://example.org/shared.jpg");
        let c = media("met", "c", "https://example.org/other.jpg");
        let mut evidence = HashMap::new();
        for m in [&b, &c] {
            evidence.insert(
                media_key(m),
                Evidence {
                    sha256: Some("ab".repeat(32)),
                    fingerprint: None,
                },
            );
        }
        let groups = group(vec![a, b, c], &evidence, false).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].sources.len(), 3);
        assert_eq!(groups[0].sources[0].author.as_deref(), Some("First author"));
        assert!(!groups[0].visually_similar);
    }
    #[test]
    fn giphy_is_not_merged_or_reordered_with_another_provider() {
        let a = media("giphy", "a", "https://example.org/shared.gif");
        let b = media("openverse", "b", "https://example.org/shared.gif");
        assert!(group(vec![a.clone(), b], &HashMap::new(), true).is_err());
        let mut groups = vec![ResultGroup {
            representative: a.clone(),
            sources: vec![a],
            visually_similar: false,
        }];
        assert!(order(&mut groups, "", Ordering::Balanced, &[]).is_err());
    }
    #[test]
    fn balanced_order_prevents_fast_provider_domination() {
        let results = vec![
            media("openverse", "one", "https://example.org/1"),
            media("openverse", "two", "https://example.org/2"),
            media("met", "three", "https://example.org/3"),
        ];
        let mut groups = group(results, &HashMap::new(), false).unwrap();
        order(
            &mut groups,
            "",
            Ordering::Balanced,
            &["openverse".into(), "met".into()],
        )
        .unwrap();
        assert_eq!(
            groups
                .iter()
                .map(|g| g.representative.provider.as_str())
                .collect::<Vec<_>>(),
            ["openverse", "met", "openverse"]
        );
    }
    #[test]
    fn visual_matching_preserves_sources_and_rejects_different_color() {
        let a = media("openverse", "a", "https://example.org/a");
        let b = media("met", "b", "https://example.org/b");
        let red = [255, 0, 0, 255].repeat(72);
        let blue = [0, 0, 255, 255].repeat(72);
        let hash = fingerprint(&a, 9, 8, &red).unwrap();
        assert!(!hash.is_similar(fingerprint(&b, 9, 8, &blue).unwrap()));
        let evidence = [
            (
                media_key(&a),
                Evidence {
                    sha256: None,
                    fingerprint: Some(hash),
                },
            ),
            (
                media_key(&b),
                Evidence {
                    sha256: None,
                    fingerprint: Some(hash),
                },
            ),
        ]
        .into_iter()
        .collect();
        let grouped = group(vec![a, b], &evidence, true).unwrap();
        assert_eq!(grouped.len(), 1);
        assert!(grouped[0].visually_similar);
        assert_eq!(grouped[0].sources.len(), 2);
    }
    #[test]
    fn matching_rejects_unknown_rights_and_malformed_pixel_buffers() {
        let mut a = media("openverse", "a", "https://example.org/a");
        assert!(fingerprint(&a, 4096, 4096, &[]).is_err());
        assert!(fingerprint(&a, 9, 8, &[0; 4]).is_err());
        a.license = None;
        assert!(fingerprint(&a, 9, 8, &[0; 288]).is_err());
    }
}
