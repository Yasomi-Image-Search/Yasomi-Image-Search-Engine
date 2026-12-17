# Verification and outstanding work

The implemented shared Engine and public-provider controls do not establish completion of the full ecosystem specification. Client features, current-source packages and matched measurements remain separate gates.

## Current hosted checkpoint, 2026-12-17

The final client Engine pin is program `a22a441418cd8b27371f9e2d1c976ee7eb963c04`. Full hosted checks passed on Windows and Linux with 79 and 81 unit tests respectively, one recorded-response integration test per operating system, real OS-vault checks, release builds, dependency audits, and exact comparison of the native provider registry with all 30 documented entries. Its Wallhaven search admission spacing uses the documented per-minute limit. [Engine program checks](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/49542362814)

The opt-in hosted Linux live-provider step on that same program passed all eleven public adapters in 8.29 seconds on 2026-12-17. Each adapter returned at least one normalized result and no provider errors for its recorded query. This measures the test duration under a single hosted network condition. Rated providers used safe-only requests and unrated archival providers used the explicit unrated option. [Run and artifact](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50033241044) · [Recorded queries and exact source](live-provider-evidence.json)

## Earlier hosted checkpoint, 2026-12-13

All further builds, tests, formatters, GUI runs and benchmarks use hosted GitHub Actions. Local source edits and lightweight Git/Actions coordination are permitted. The historical local results below do not change that policy.

Program `c5dc8e1caab4ac143f0fc38a6947b89539628049` passed full [49154245612](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/49154245612) and was normally fast-forwarded to main: 78 Windows/80 Linux unit tests, one recorded-response integration test per platform, explicit real OS-vault lifecycle tests, strict Clippy, formatting, release builds, dependency audits and secret scanning. The account GET path now preserves Retry-After headers, authorization on retries and cancellable provider cooldowns across client/account replacement. No dependencies or bridge API shapes changed. See [the account transport scope and regressions](PINTEREST.md).

Program and lock source `90681c3527c982270c5d6ba9aed0256562ef2100` passed the complete [48635758691](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48635758691) Windows/Linux gate: 75 Windows and 77 Linux unit tests, one recorded-response integration test on each platform, explicit real OS-vault lifecycle tests, strict Clippy, formatting, release builds, dependency audits and secret scanning. The log records hosted stable Rust 1.100.1; the separate structural lock resolver used Cargo 1.99.1. The declared minimum compiler version is not a separately verified result.

That source includes cancellation-owned search replacement, Android exclusive publication, atomic optional Store collection writes, and the reviewed Serde/core/derive 1.0.230 triplet. [Serde curation](SERDE_CURATION.md) records exact checksums and the zero-unrelated-change resolver guard. The optional `Store::add_to_collection` transaction was independently qualified at `007b4e4876491e552479abbf9918be749d5d712e` in [48565211379](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48565211379): failure to link an invalid collection cannot overwrite an existing favorite or create a new favorite; a valid collection commits both records. Current graphical clients use their own storage controllers, so this library regression is not presented as client persistence proof.

The earlier documentation-only follow-ups did not require changing Engine906 pins. The new account program fix requires clients to qualify an updated exact pin to c5dc8e1; documentation-only follow-ups to that program do not require another repin. Exact application gates, final centralized packages, complete platform dependency notices and matched measurements remain separate requirements in the [ecosystem ledger](https://github.com/Yasomi-Image-Search/.github/blob/main/REQUIREMENTS.md).

### Android publication qualification

The Android publication program revision `dd3ecfc06cf04bad169537f0826d68cd5ac923e3` and documentation checkpoint `cef445d451e3362efc70e9391c04b9e3b953814e` passed complete hosted Engine checks in runs [48144761217](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48144761217) and [48365303972](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48365303972). Windows passed 72 unit tests; Linux passed 74, including the exclusive-rename primitive tests. Each platform also passed the recorded-response integration test and its explicit real OS-vault regression. Release, audit and secret gates passed. Live APIs are a separate opt-in check.

The Android x86_64 diagnostic workflow is now fully green at Mobile `622f2f2` in [run 48365046153](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Mobile-Dart/actions/runs/48365046153). This covers the actual emulator's permitted download, no-overwrite duplicate check, pre-start cancellation, real Keystore, gallery/FileProvider and persistence workflow. The previous diagnostic isolated EACCES to hard-link publication; the candidate uses exclusive rename on Android. Mobile `b31194397d441b9a419dd0fa62a8b1917bedac01` subsequently passed full three-ABI universal/split APK and App Bundle builds plus the same emulator checks in [48368592734](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Mobile-Dart/actions/runs/48368592734). The tested publication program is now on Engine main at documentation checkpoint `a9917b8`. See [exact evidence and filesystem requirements](ANDROID_PUBLICATION.md). Current-source client packages and matched benchmarks remain independent gates.

### Search cancellation ownership

A deterministic rapid cancel-and-repeat regression failed on both hosted platforms in [48560017926](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48560017926). Program source `9b0b30f9457572479a0bfeba0f0d50bbcf5fec0c` replaces the active-query set with cancellation-token leases: live duplicates stay rejected, cancelled operations can be replaced, and old cleanup cannot remove the replacement. [Its source-specific checks](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48560678406) and [ownership/reproduction details](SEARCH_CANCELLATION.md) are separate from the earlier Android publication qualification. Updated client pins require their own exact-source gates; this change adds no dependencies or API fields.
### Earlier main checkpoints

Engine main `18737bf` passed full Windows/Linux, audit, secret and temporary Windows vault gates in [run 47867785258](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/47867785258): 68 unit tests plus one recorded-response integration test passed. The patched JSON parser addresses the December 6 advisories; JSON presentation also identifies canonical filter-qualified sources while retaining all attribution records. A follow-up branch replaces withdrawn pin-project-lite 0.2.18 with 0.2.19, prevents cancellation immediately before download publication, and tests preservation of damaged/newer databases and malformed privacy state. Those dependency/download/storage follow-ups subsequently passed at program `2fd98de` in [48063696471](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48063696471); the later checks above cover the newer publication implementation.

Client GUI behavior, final package lifecycle and equivalent client benchmarks remain independent gates. Approved account/provider credentials and production signing are still unavailable; no live Pinterest or production release claim is made. See [SECURITY.md](SECURITY.md) for precise dependency and threat-model evidence.

The earlier opt-in hosted Linux live-provider step at exact source `bf6ae7d887e7beea44c539b640a3a5e20a756800` passed all eleven public adapters in 17.03 seconds on 2026-12-14. That source had the same program and lock as the C5 client pin, including the shared HTTP helper change. [Earlier hosted check](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/49343681300)

Main `e4a02bb` also passed complete Windows/Linux/release/audit/secret checks in run 48129396574. Its test-only change enables the existing credential lifecycle regression on Linux, and the isolated real GNOME Keyring/Secret Service test passed. The `linux-vault-evidence` log proves exactly one test executed; a zero-test match cannot pass the helper. At that earlier checkpoint, client program pin `2fd98de` remained unchanged because those changes affected tests, CI and documentation; newer publication and cancellation revisions are described above. macOS vault execution and approved live account access are still unverified.

## Provider evidence

On 2026-12-01, direct public `moon` requests to Openverse, NASA, Art Institute and Wikimedia returned HTTP 200. Exact small public metadata responses are in `tests/live-evidence`. Rust parser and native HTTP smoke test results are recorded below after execution; HTTP 200 alone does not establish client integration.

## Open access and ecosystem integration checks

- Remaining 19 native providers have documented credential/access/terms restrictions; native adapters remain disabled.
- Pinterest approved credentials, live confidential-service deployment, write-scope escalation and account write actions. Read-only service/client APIs and mocked refresh verification are implemented.
- Client integration/QA for the engine's exact duplicate-source groups, optional permitted thumbnail fingerprints and balanced/local relevance ordering.
- Client integration/QA for shared cache configuration, expiry and eviction. Download queues/history currently belong to clients; crash-safe resume is still pending.
- Comprehensive provider filter capabilities and search autocomplete.
- GIF/WebP animation decoding budgets and playback controls in clients.
- Signed update metadata consumption, complete backup/restore and collection cover media.
- Extended fuzzing, rate-limit clock tests, malformed/deep response budgets and platform security review.

No unavailable capability should be advertised as complete.

## Executed on Windows, 2026-12-01

- Rust 1.99.1 / MSVC.
- `cargo test --workspace --all-features --locked`: 39 unit tests and one recorded-response integration test passed after the eight-provider and atomic-download changes; the opt-in live test is ignored by default.
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`: passed for the account service and patched SQLite revision.
- `cargo test --test provider_fixtures live_provider_searches -- --ignored --nocapture`: passed against all four public APIs in 3.89 seconds. This is measured test duration, not a client benchmark.
- Initial native Openverse smoke failed HTTP 401 because page size 24 exceeded the anonymous limit. Corrected to 20 and reran successfully.
- Reqwest 0.12.28 uses explicit WebPKI roots to avoid Android JNI trust-store initialization requirements.

## Expanded providers

On 2026-12-01, native Rust smoke searches passed against all eight adapters in 6.21 seconds: Openverse, NASA, Art Institute, Wikimedia, Safebooru, Wallhaven, Internet Archive and the Met. Queries were `moon`, `landscape` or `sunflowers`, selected explicitly in the opt-in test. This is measured test duration, not a client benchmark.

Safebooru recognizes only documented safe/general ratings as safe. Wallhaven uses SFW purity by default and never requests key-protected NSFW data. Both retain creator source links and disable downloads because their responses do not establish reusable licenses. Internet Archive supplies item previews only, not guessed originals. Met uses the current v1.1 offset API and separately validates public-domain status and actual image availability for each object; the remote `hasImages` filter alone is insufficient.

Initial Linux CI compiled and passed deterministic tests but failed the bundled SQLite vulnerability audit. The engine now uses patched rusqlite 0.43 / libsqlite3-sys 0.40, and local RustSec audit reports zero vulnerabilities plus three upstream maintenance warnings. Patched Windows and Linux CI both passed at `484d21d` in run [46724202812](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/46724202812). The later eight-provider changes need their own CI run; client/platform execution remains separately tracked.

Pexels and Unsplash remain external-browser providers because their current official API guidelines prohibit replicating image-library/unofficial-client or wallpaper-app experiences. A generic API key does not establish permission for Yasomi's use case. Explicit provider permission is required before enabling a native adapter.

## 2026-12-02 library checkpoint

- Eight-provider revision `3cc01b7` passed Windows and Linux CI plus secret scanning in [run 46726440063](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/46726440063).
- Added source-preserving exact/perceptual grouping, local/balanced ordering and bounded expiring public-thumbnail caching. Existing JSON search contract is unchanged.
- `cargo test --workspace --all-features --locked`: 49 unit tests + 1 recorded-response integration test passed; live API test remains opt-in. Strict Clippy passed.
- These new library APIs still require client integration and native workflow verification. No client feature claim is inferred from a library test.

## Rate-limit follow-up

The engine now parses both seconds and HTTP-date `Retry-After` values, avoids early retries and retains a provider cooldown across later searches. Waiting does not hold the provider gate lock and remains cancellable. Unrepresentable cooldowns disable that engine instance's provider instead of overflowing or retrying early. A local mock HTTP server verifies the long-date response without contacting a live provider.

## 2026-12-02 additional providers

Final local regression check after provider-policy enforcement: `cargo test --workspace --all-features --locked` passed 56 unit tests plus one recorded-response integration test; strict Clippy passed. Policies for public metadata storage, thumbnail caching and aggregation are explicit and independent of adapter availability. Private account records, GIPHY, KLIPY and unknown providers are rejected by public favorites/cache/aggregation APIs.

Yande.re and Konachan read-only public API adapters now enforce their documented legacy ratings and preserve original source links without inferring artist ownership or reusable licenses. Native smoke searches passed against all ten implemented providers in 7.10 seconds. Rated-provider test requests use safe-only filtering; unrated archival providers use an explicit unrated test option. New adapter/rate-limit/persistence changes need their own CI run.

## Lemmy and completed provider review

All 30 provider decisions now have official references in [PROVIDER_TERMS.md](PROVIDER_TERMS.md). This completes the access review, not the disabled integrations. Current KLIPY requirements include original order/composition, delivery tracking and advertising; its native adapter stays disabled until those requirements can be met with approved access.

The explicit lemmy.world API v3 adapter searches direct image posts, excludes deleted/removed records and article preview thumbnails, preserves uploader attribution separately from unknown original authorship, and never infers reusable rights. Safe-only results require both post and community to explicitly be non-NSFW. Other instances are not implicitly supported; lemmy.world terms require users to be 18+.

The opt-in native smoke test passed against all eleven adapters in 6.90 seconds on 2026-12-02. This measures test duration, not a client benchmark. The full deterministic suite passed 59 unit tests plus one recorded-response integration test; strict Clippy passed. Local mock HTTP tests require sandbox network permission; without it, their connections fail. Pushed predecessor `4f19411` passed Windows, Linux and secret-scan CI in [run 46964766187](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/46964766187); the new Lemmy revision needs its own CI result.

## Credential lifecycle follow-up, 2026-12-03

Lemmy revision `d756193` passed Windows/Linux/secret-scan CI in run 46967158939, and reserved-address hardening `2932eaf` passed run 46968011891. A later account lifecycle review found and fixed late-refresh credential resurrection and concurrent refresh-token rotation within one process. `cargo test --workspace --all-features --locked` passed 60 unit tests plus one fixture test, with live API and actual OS-vault tests opt-in. Strict Clippy passed. The opt-in real Windows Credential Manager test passed (temporary test secrets cleaned up); Windows CI now explicitly runs it. Client lifecycle coordination and independent process coordination remain separate concerns; see [SECURITY.md](SECURITY.md).

## Metadata filters checkpoint, 2026-12-04

Local normalized metadata filters and newest-reported-calendar-date ordering are implemented in the library. They preserve all duplicate sources, reject missing constrained metadata, validate calendar dates and keep creation dates separate from publication dates. See [FILTERS.md](FILTERS.md). Client control wiring and graphical workflow verification remain separate work; a library test does not establish a working UI filter.

The final local regression run passed 67 unit tests plus one recorded-response integration test; strict Clippy and formatting passed. The actual Windows vault regression remains separately opt-in. Native live searches passed against all eleven adapters in 12.42 seconds after requesting Wikimedia MIME/upload metadata and correcting provider field normalization. This is measured test duration, not a benchmark. No new key-backed adapters or authorized-account claims are inferred.
