# Verification and outstanding work

Current implementation is an initial working engine, not the complete ecosystem specification.

## Provider evidence

On 2026-12-01, direct public `moon` requests to Openverse, NASA, Art Institute and Wikimedia returned HTTP 200. Exact small public metadata responses are in `tests/live-evidence`. Rust parser and native HTTP smoke test results are recorded below after execution; HTTP 200 alone does not establish client integration.

## Outstanding engine features

- Remaining 26 native provider adapters and per-provider current terms reviews.
- Pinterest confidential auth service, approved credentials, secure account sessions, refresh and account actions.
- Perceptual hashing and cross-provider duplicate-source grouping.
- Cache expiration/eviction and a persistent download queue with resume/retry/history.
- Comprehensive provider filter capabilities and search autocomplete.
- GIF/WebP animation decoding budgets and playback controls in clients.
- Signed update metadata consumption, complete backup/restore and collection cover media.
- Extended fuzzing, rate-limit clock tests, malformed/deep response budgets and platform security review.

No unavailable capability should be advertised as complete.

## Executed on Windows, 2026-12-01

- Rust 1.99.1 / MSVC.
- `cargo test --workspace --locked`: 21 unit tests and one recorded-response integration test passed; opt-in live test ignored by default.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `cargo test --test provider_fixtures live_provider_searches -- --ignored --nocapture`: passed against all four public APIs in 3.89 seconds. This is measured test duration, not a client benchmark.
- Initial native Openverse smoke failed HTTP 401 because page size 24 exceeded the anonymous limit. Corrected to 20 and reran successfully.
- Reqwest 0.12.28 uses explicit WebPKI roots to avoid Android JNI trust-store initialization requirements.

Release, Linux and Android execution remain separately unverified at this revision.
