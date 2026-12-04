# Result presentation and thumbnail cache

These library APIs are independent of provider HTTP search. Clients must wire them into their visible controls and verify that integration before advertising the behavior in a client release.

## Source-preserving grouping

`results::group(results, evidence, visual_matching)` returns groups with `representative`, the complete `sources` list and `visually_similar`. It matches provider/ID identity, exact original-media URLs and verified-content SHA-256 evidence. Source pages alone are not duplicate keys because a post or archive item can contain different images. Every grouped source retains its creator, license, attribution, tags, source page and original URL.

For explicitly enabled perceptual comparison, `results::fingerprint` samples an already decoded thumbnail's RGBA pixels with a 4-megapixel input ceiling. It combines a difference hash, mean color and aspect ratio to avoid obvious cross-color/aspect collisions. `results::content_sha256` accepts at most 12 MiB of encoded data. Both require a recognized reusable license from Openverse, Wikimedia, Art Institute or the Met. Neither method downloads full-resolution images. Similarity is a heuristic, not evidence that two works have identical authorship or bytes. Such groups must be labeled **Visually similar** and retain all source links.

`results::order` supports provider order, local relevance, a balanced round-robin order and newest reported calendar date. Local relevance scores query matches in title, tags and description; it is not a provider-supplied relevance score. Balanced mode applies that local order within provider buckets, then alternates providers. Newest-reported-date mode orders known representative publication dates by day and keeps unknown dates last. GIPHY media is rejected by both grouping and ordering; any future authorized GIPHY adapter must retain an independent, unmodified section.

The JSON boundary is `api::present_results_json`. Its request has `results` (complete normalized media objects), `ordering` (`provider_order`, `local_relevance`, `balanced`, `newest_reported_date`), optional `query`, `provider_order`, `evidence` keyed by `provider:id`, `visual_matching` (default false), and optional `filters` as documented in [FILTERS.md](FILTERS.md). Filtering happens after grouping and before ordering, preserving every source. It returns an array of complete result groups. Input is limited to 8 MiB / 3,000 results; run this CPU work on a worker thread. The existing protocol-v1 search request and response remain unchanged.

## Bounded public thumbnail cache

Provider policy is independent of adapter availability: enabling a future search adapter does not automatically grant caching, public metadata storage or aggregation permission. Private account records and restricted providers such as GIPHY and KLIPY are excluded.

`api::cached_media_bytes(provider, url, max_bytes)` uses the shared DNS-pinned, HTTPS-redirect-validated media loader, with at most 12 MiB per thumbnail. The default cache retains at most 32 MiB of encoded content for five minutes. It has a separate 512-entry ceiling and 4,096-byte URL limit to bound key/entry overhead. Cache byte accounting describes retained encoded content; decoded client images and clones held by callers have their own memory budgets.

`api::configure_media_cache(budget_bytes, ttl_seconds)` changes retention and immediately clears previous entries. Zero budget or zero TTL disables retention. Maximum content budget is 512 MiB and maximum retention is 24 hours. `api::clear_media_cache` releases the cache's references. Typed `cache::MediaCache` also supports explicit expiry and least-recently-used eviction.

Only reviewed native public-search providers are eligible. Pinterest/private account views, GIPHY, unsupported providers and nonpublic URLs are rejected before a fetch can occur. The cache is memory-only, is never exported in preferences/backups and stores no credentials. Concurrent requests for the same uncached thumbnail are not yet coalesced; clients should retain their viewport/request concurrency guards.

Tests cover expiry without wall-clock sleeps, LRU content-budget eviction, disabling retention, provider/URL restrictions, transitive exact grouping, complete attribution preservation, balanced ordering, visual similarity labels and malformed pixel budgets. Network/provider liveness is verified separately.
