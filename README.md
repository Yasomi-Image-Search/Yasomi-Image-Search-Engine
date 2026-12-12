# Yasomi Image Search Engine

Native Rust library shared by the Slint desktop and Flutter clients. No local server is required. Project code is GPL-3.0-or-later.

## Current implementation

- Version 1 JSON compatibility contract and strongly typed media, requests and errors.
- Registry of 30 providers with truthful availability and capability flags.
- API adapters for Openverse, NASA Image and Video Library, Art Institute of Chicago, Wikimedia Commons, Safebooru, Wallhaven, Internet Archive, the Metropolitan Museum of Art, Yande.re, Konachan and image posts on lemmy.world (18+ instance terms).
- Progressive provider batches, concurrency limit of four, per-provider request spacing, cancellation, bounded JSON responses, duplicate request rejection and identifier deduplication.
- Safe-only filtering defaults on; **unknown ratings are excluded**. NASA, Art Institute, Wikimedia, Internet Archive and the Met do not provide safe ratings; explicitly enable unrated content to view their results.
- SQLite migrations, local favorites, collections, preferences and bounded private-aware history.
- Source-preserving exact duplicate grouping, optional permitted thumbnail fingerprints, local relevance/balanced ordering, and a configurable expiring LRU thumbnail byte cache. See [integration contract](docs/RESULTS_CACHE.md); client wiring is tracked separately.
- Local filters for known resolution, orientation/aspect ratio, format, media type, reusable license, creator and publication-date metadata, plus newest-reported-date ordering. Unknown values do not satisfy constrained filters; duplicate source attribution is preserved. See [filter contract](docs/FILTERS.md).
- HTTPS URL checks, redirect rejection, bounded media downloads, DNS-pinned public media addresses, create-new destination handling, raster magic validation, cancellation cleanup and SHA-256 receipts.
- Optional confidential Pinterest OAuth service, one-time polling credential proof, token refresh, account-scoped profile/boards/Pins APIs and desktop OS credential-vault access. A live Pinterest connection is **not configured**: an approved app and HTTPS service deployment are required. See [docs/PINTEREST.md](docs/PINTEREST.md). No confidential secret is embedded in clients.

See [PROVIDERS.md](PROVIDERS.md), [docs/CONTRACT.md](docs/CONTRACT.md) and [docs/SECURITY.md](docs/SECURITY.md). Incomplete features are tracked explicitly in [docs/STATUS.md](docs/STATUS.md).

## Build and test

This development run uses GitHub-hosted Actions for all builds, tests, formatting checks and dependency audits. To run the complete Windows/Linux checks without installing or running the toolchain on your PC:

```sh
gh workflow run ci.yml --repo Yasomi-Image-Search/Yasomi-Image-Search-Engine --ref main
gh run list --repo Yasomi-Image-Search/Yasomi-Image-Search-Engine --workflow ci.yml
```

Open the resulting run to inspect its exact revision, jobs and logs. These commands only coordinate the hosted workflow. The optional developer commands below describe the same checks; they are not required on the owner's PC.

The hosted checks include real temporary credential lifecycle tests on Windows and Linux. Linux uses an isolated D-Bus/GNOME Keyring test session and uploads `linux-vault-evidence`; it does not use or alter the owner's desktop keyring. Normal Linux account access needs an available, unlocked compatible Secret Service. No approved live Pinterest login is inferred from these backend tests.

The package declares Rust 1.95 as its minimum; that declaration is not an independently tested minimum-toolchain guarantee. The toolchain step in the exact Engine906 Windows/Linux gate records hosted stable Rust 1.100.1; the guarded dependency resolver explicitly used Cargo 1.99.1. Use the recorded toolchain when reproducing a specific result. A native linker/C++ toolchain is also required: Visual Studio Build Tools on Windows, and pkg-config plus libdbus-1 development packages for Linux Secret Service. SQLite is bundled. Lockfiles pin the resolved dependency graph.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo build --release --all-features --locked
cargo run --bin yasomi -- providers
cargo run --bin yasomi -- openverse moon
cargo run --bin yasomi -- nasa moon --include-unrated
```

Separate opt-in, quota-consuming API smoke test:

```sh
gh workflow run ci.yml --repo Yasomi-Image-Search/Yasomi-Image-Search-Engine --ref main -f live_providers=true
```

This runs once on the hosted Linux job and uploads `live-provider-evidence` with the exact source revision and API test log. It does not retry failures into a passing benchmark, and does not run on ordinary pushes. Provider availability and quota can cause a genuine live failure even when offline tests pass. No API credentials are required by the eleven current public adapters.

Equivalent optional developer command:

```sh
cargo test --test provider_fixtures live_provider_searches -- --ignored --nocapture
```

Recorded fixtures are public metadata retrieved December 1, 2026 for small `moon` searches. Their parser tests are offline tests; they are not a claim that the APIs remain available. Original creator/license metadata remains in the fixture responses.

The engine exports Rust APIs from `yasomi_engine::api`. Each Flutter client supplies its own generated Flutter Rust Bridge wrapper. The optional `flutter` feature pins the shared FRB version. Native clients pin a tested Git revision; sibling path overrides are for local development only.
