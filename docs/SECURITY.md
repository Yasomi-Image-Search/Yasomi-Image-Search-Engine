# Threat model and security assumptions

## JSON dependency update, 2026-12-07

The minimum `serde_json` version is 1.0.157, addressing [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html) and [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html). The lockfile was resolved on a hosted GitHub Actions runner in run 47865558530; only that package's version and registry checksum changed. Full hosted platform and audit checks must pass for the resulting commit before distribution. Older functional checkpoints are not evidence that these newer advisories passed.

Revision `18737bf` passed full hosted Windows/Linux checks, dependency audits, secret scanning and the real temporary Windows credential lifecycle regression in [run 47867785258](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/47867785258). The unit suite passed 68 tests, plus one recorded-response integration test; live APIs were not rerun by this deterministic check.

## Withdrawn pin projection release, 2026-12-08

The engine lockfile also moves `pin-project-lite` 0.2.18 to 0.2.19, resolved on hosted Actions in run 48063084921. Only its version and checksum changed. [Upstream's release notes](https://github.com/taiki-e/pin-project-lite/releases/tag/v0.2.19) describe corrected Drop/PinnedDrop parsing checks; its changelog marks 0.2.17 and 0.2.18 as withdrawn for the corrected bug. This informational audit warning was not a reason to ignore the upstream fix. Full checks for this new lockfile remain a separate required gate. Existing transitive Secret Service maintenance warnings are disclosed rather than suppressed.

Provider APIs, metadata, media URLs, downloaded bytes and deep links are untrusted. Attackers can supply malformed JSON, enormous payloads, private-address URLs, HTML disguised as images, traversal names and forged OAuth callbacks.

Controls implemented include bounded JSON and download sizes, TLS-only requests, no automatic HTTP redirects, URL/userinfo/local-host rejection, public DNS address validation and address pinning for downloads, filename/device checks, create-new files, supported raster signatures, cancellation cleanup, SQL parameters, unknown-rating exclusion, single-use OAuth transactions with random state/expiry/exact redirect matching, and desktop OS credential storage.

Trust assumptions: the operating system, TLS trust store, installed application binaries, local data-directory permissions and provider API authorities are trusted. Metadata rights and license statements originate with providers and may be incorrect. Users must review original source terms. Credentials must never enter logs, SQLite, preferences exports, issue reports or commits.

Known limitations requiring further security work:

- JSON API requests use fixed trusted provider hosts. Shared `network::media_bytes` validates and pins public DNS addresses for each HTTPS redirect; clients must enforce decoding budgets too. Media fetching deliberately bypasses HTTP proxy settings to preserve address pinning.
- Download signature checks are not a complete decoder sandbox; decoded dimension and animation budgets must be enforced by each client.
- The destination directory is assumed to be user-controlled, not concurrently replaced by a hostile local account.
- Android credential handling belongs in Keystore-backed client storage; the desktop keyring API is deliberately absent on Android.
- Pinterest's optional confidential OAuth service, refresh and account-scoped APIs have deterministic mock/security tests. Approved-app live login and production deployment remain unverified. Keep private result views memory-only and use client generation guards on account switches.
- Optional perceptual matching is restricted to recognized reusable rights; it is heuristic, preserves all sources and is not proof of identity. The bounded thumbnail cache is in memory only and uses explicit per-provider policy. There is no engine disk media cache. Client update checking uses the separately pinned Installer verification core; production trust provisioning and live signed releases remain unavailable. Configurable network proxies are not implemented.

There is no telemetry, remote script execution, embedded login browser or requirement for a Yasomi account. External provider requests reveal queries and network metadata to their operators. Releases must include dependency/SBOM review and real platform validation before being labeled production-ready.

Downloads require both a supported provider policy and a recognized reusable license. Unknown rights strings do not grant permission. Validated bytes are written to a random staging file and published atomically without replacing an existing destination. Desktop publication requires same-directory hard links (for example NTFS or ext4). Android uses a same-directory exclusive rename with `RENAME_NOREPLACE`; unsupported kernels or filesystems return an error rather than use an unsafe overwriting fallback. See [Android publication evidence and qualification limits](ANDROID_PUBLICATION.md). A crash may leave a hidden `.yasomi-*.part` staging file, but cannot publish an incomplete image under the final filename.

Public-address checks deliberately reject private, documentation, transition and reserved ranges rather than treating every non-private address as globally routable. The 2026-12-02 review added the newer IPv6 documentation prefix `3fff::/20` and deprecated IPv4 relay range `192.88.99.0/24`, with regression coverage. Review the [IANA IPv6](https://www.iana.org/assignments/iana-ipv6-special-registry/) and [IPv4 special-purpose registries](https://www.iana.org/assignments/iana-ipv4-special-registry/) when updating this policy; some special anycast ranges are conservatively excluded too.

The well-known NAT64 prefix `64:ff9b::/96` is an explicit exception: [RFC 6052](https://www.rfc-editor.org/rfc/rfc6052.html#section-3.1) permits it for globally reachable embedded IPv4 destinations. The address gate applies the complete IPv4 policy to that embedded destination, so translated loopback, private, link-local, shared, documentation and reserved targets remain blocked. Network-specific/local-use translation prefixes remain rejected. The IPv4 special-purpose `192.0.0.0/24` exclusion does not reject the unrelated remainder of `192.0.0.0/16`.

This changes address classification for carrier DNS64/NAT64 compatibility; it does not provision a translator, change TLS/proxy/redirect rules or prove end-to-end operation on a physical IPv6-only carrier. Hosted regression cases exercise public and prohibited translated targets through both address and HTTPS URL validation.

## Credential lifecycle review, 2026-12-03

Follow-up, 2026-12-08: [hosted run 48129396574](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48129396574) passed the same real credential lifecycle regression on Linux using GNOME Keyring over an isolated D-Bus session. The helper creates an encrypted temporary test keyring with a random password, runs exactly one test, then stops its daemon and removes its owned temporary directory. The test verifies a single concurrent replacement winner, cancellation preservation, removal and rejected late replacement, and verifies the test entry is absent. Windows, Linux, release, audit and secret gates all passed at `e4a02bb`; production credential methods did not change. This proves that Linux backend path, not macOS, every Secret Service implementation, live Pinterest access or cross-process compare-and-swap. No daemon or test was run on the owner's PC.

A late refresh previously could restore an OS-vault entry after disconnect. Native session loads now serialize refresh-token rotation through bounded asynchronous lock stripes, and refresh persistence compares the original session under the same process-local credential lock used by removal. A removed, replaced or cancelled session cannot be refreshed back into storage by that operation. Credential I/O stays on workers; no credential lock spans network access.

The opt-in Windows Credential Manager test uses a unique temporary namespace and test-only secrets. It passed real concurrent conditional replacement (exactly one writer wins), cancellation preservation, removal and late-refresh rejection, then verified the entry was absent. The Windows CI job runs this test too; Linux/macOS vault round trips are not inferred from Windows success. The deterministic cancellation test runs on every desktop platform.

Client connect/disconnect and refreshed-session writes must also serialize their own lifecycle and suppress stale results; a UI generation check alone does not prevent a late credential write. Clients with incompatible secure-session formats must use separate vault namespaces. These in-process guards are not an operating-system-wide compare-and-swap between separate application processes. Concurrent copies of one client require additional process coordination; the OS and local account remain trusted boundaries.
