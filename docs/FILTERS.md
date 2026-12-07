# Local metadata filters

`filters::MetadataFilters` filters already-fetched normalized results. These are local result predicates, not claims that a provider supports matching server query parameters. Provider pagination must continue independently: an empty filtered page does not mean the provider has no next page. Counts describe the fetched selection, not the complete remote catalog.

Native clients call `filters.apply(&mut groups)` after `results::group` and before ordering. The optional `filters` object in `api::present_results_json` applies the same operation. Omitted filters preserve the existing presentation contract; unknown filter fields and unsupported values fail validation.

```json
{
  "min_width": 1000,
  "min_height": 600,
  "orientation": "landscape",
  "min_aspect": 1.5,
  "max_aspect": 2.0,
  "formats": ["jpg", "png"],
  "media_types": ["image"],
  "reusable_only": true,
  "author_contains": "Jane",
  "published_from": "2026-01-01",
  "published_until": "2026-12-31"
}
```

Dimensions are optional integers from 1 to 100,000 pixels. Orientation is `portrait`, `landscape` or `square`; square means equal reported pixel dimensions. Aspect bounds are finite width/height ratios from 0.001 to 1000 and must be ordered. Missing dimensions cannot satisfy an orientation/aspect filter, and missing width/height cannot satisfy the corresponding minimum.

Format values are up to 16 short alphanumeric extensions, compared without case. `jpeg` and `jpg` are equivalent, and reported `image/jpeg` MIME values are normalized for comparison. Missing format is excluded when a format constraint is active; a URL extension is not invented as a trusted response field. Media types compare the engine's normalized `image`, `gif`, `sticker` or `video` value. Clients must offer only the media types actually supported by their enabled providers; this filter does not add video or sticker adapters.

Reusable-only requires a recognized reusable license. It does not grant ownership, bypass provider download policy or remove attribution obligations. Creator matching is a case-insensitive substring of the reported author field; uploader identities are not inferred as original creators. Unknown license or creator values cannot satisfy these constraints.

Publication bounds are inclusive `YYYY-MM-DD` dates with real calendar/leap-year validation. They compare the calendar date reported in a known `published_at` field; no time zone conversion or creation-to-publication conversion is inferred. Missing or malformed publication dates cannot satisfy a date range. `ordering: "newest_reported_date"` sorts the representative's known calendar dates newest first, keeping unknown dates last and preserving input order for ties. This is day-level ordering, not a claim of exact cross-provider upload chronology.

All active criteria must match one source in a duplicate group. Matching criteria across unrelated source records does not qualify the group. A matching source becomes the representative when necessary, while every original source's metadata, license and attribution remain in `sources`. Filtering never permits private, GIPHY or other restricted records to bypass grouping/storage policy.

Each JSON presentation group also includes `matching_source_keys`, the complete `provider:id` keys of sources satisfying all active filters. With no constraints, all source keys are included. Provider tabs, grouped views and side-by-side sections must use these eligible sources for their visible cards while preserving the full `sources` list for attribution and explicit source navigation. Clients using older responses without this additive field must keep the qualifying representative when filters are active, rather than promote an unchecked alternate source. The native Rust `ResultGroup` shape is unchanged.

Parser follow-up preserves Openverse's reported format/size and Wikimedia's reported MIME/upload-version timestamp. Art Institute `date_display` and Met `objectDate` describe artwork creation, not publication; they are retained as `metadata.artwork_date`. NASA's `date_created` is retained as `metadata.creation_date`, and its publishing center as `metadata.publisher_center`; a center is not inferred as the photographer. Unknown publication dates and original creators remain null. Art Institute IIIF output format is explicitly JPEG.

Deterministic tests cover absent metadata, zero dimensions, ratio validation, MIME/extension aliases, all-source preservation, representative selection and the JSON presentation boundary. Client controls and native workflow verification are tracked independently from library test success.
