# Engine compatibility contract

Engine 0.1.0 uses protocol version **1**. Clients must send `protocol_version: 1`; unknown protocol versions and unknown request fields fail validation. A breaking JSON change requires a new protocol version. Keep optional unknown media information null rather than guessing values.

`api::providers_json()` returns a JSON array with `id`, `name`, `category`, `status`, `homepage`, `search`, `aggregation`, `note`, `capabilities` and `policy`. Capability flags identify implemented operations. Policy independently specifies `cache_search_thumbnails`, `store_public_metadata` and `unified_grid`; enabling a future adapter must not implicitly grant these permissions. Only `search: true` providers have native search adapters. Credential labels do not imply an implemented adapter.

`api::search_json(request)` asynchronously accepts:

```json
{"protocol_version":1,"query":"moon","providers":["openverse"],"page":1,"safe_only":true,"excluded_tags":[]}
```

It returns `results`, `errors: [{provider,message}]` and `next_pages: {provider: next_page}`. Each result includes `provider`, `id`, `title`, nullable `description`, `author`, `author_url`, `preview_url`, `original_url`, dimensions, format, file size, publication date, license and attribution, plus `source_url`, `media_type`, `tags`, `rating`, `download_allowed` and `metadata`.

Native clients should reuse `Engine` and consume `search_progressive` to render each `ProviderBatch` promptly. Cancel previous requests on query changes and use a generation identifier to discard already queued stale UI updates. A dropped receiver also stops in-flight searches. JSON search aggregates the final response; Flutter generation guards suppress stale UI updates, but per-provider incremental rendering needs a bridge stream adapter.

Pagination is provider independent: request the returned page for that provider only. A filtered page can be empty while still offering a next page. Do not equate an empty filtered page with exhaustion. Metadata can include markup and must always be rendered as inert text.

Optional metadata filters in the presentation API operate on already-fetched groups, preserve all source attribution and reject unknown constrained values. They do not alter protocol-v1 search requests or claim provider-side filters. See [FILTERS.md](FILTERS.md) for exact fields and bounds.

JSON presentation groups include additive `matching_source_keys` (`provider:id` strings) for choosing filter-qualified cards in provider sections. Every source remains in `sources` for attribution; alternate source metadata is not necessarily filter-qualified. Unfiltered responses list every source key. Older consumers may ignore this field; native Rust `ResultGroup` is unchanged.

Do not persist GIPHY media or mix its results into a unified grid. Its native integration is disabled. Credentials never cross the JSON result contract. Native secure-vault calls must run on background workers.
