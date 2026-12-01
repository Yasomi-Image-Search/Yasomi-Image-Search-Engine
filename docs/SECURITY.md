# Threat model and security assumptions

Provider APIs, metadata, media URLs, downloaded bytes and deep links are untrusted. Attackers can supply malformed JSON, enormous payloads, private-address URLs, HTML disguised as images, traversal names and forged OAuth callbacks.

Controls implemented include bounded JSON and download sizes, TLS-only requests, no automatic HTTP redirects, URL/userinfo/local-host rejection, public DNS address validation and address pinning for downloads, filename/device checks, create-new files, supported raster signatures, cancellation cleanup, SQL parameters, unknown-rating exclusion, single-use OAuth transactions with random state/expiry/exact redirect matching, and desktop OS credential storage.

Trust assumptions: the operating system, TLS trust store, installed application binaries, local data-directory permissions and provider API authorities are trusted. Metadata rights and license statements originate with providers and may be incorrect. Users must review original source terms. Credentials must never enter logs, SQLite, preferences exports, issue reports or commits.

Known limitations requiring further security work:

- JSON API requests use fixed trusted provider hosts. Shared `network::media_bytes` validates and pins public DNS addresses for each HTTPS redirect; clients must enforce decoding budgets too. Media fetching deliberately bypasses HTTP proxy settings to preserve address pinning.
- Download signature checks are not a complete decoder sandbox; decoded dimension and animation budgets must be enforced by each client.
- The destination directory is assumed to be user-controlled, not concurrently replaced by a hostile local account.
- Android credential handling belongs in Keystore-backed client storage; the desktop keyring API is deliberately absent on Android.
- Pinterest OAuth completion, refresh, account session isolation and a deployed confidential service are not yet implemented.
- Perceptual deduplication, disk cache policy, signed update checking and network proxy configuration need implementation and review.

There is no telemetry, remote script execution, embedded login browser or requirement for a Yasomi account. External provider requests reveal queries and network metadata to their operators. Releases must include dependency/SBOM review and real platform validation before being labeled production-ready.
