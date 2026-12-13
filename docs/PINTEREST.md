# Optional Pinterest authentication service

Pinterest requires an approved application and a confidential client secret for authorization-code exchange. Never include that secret in a native application. This optional Rust service exchanges codes and refresh tokens. It is not needed for public searches from other providers and does not create Yasomi accounts.

## Deploy

1. Register and obtain approval for a Pinterest application under your organization. Register the exact HTTPS redirect `https://YOUR_AUTH_HOST/oauth/pinterest/callback`.
2. Build `cargo build --release --locked --features auth-service --bin yasomi-auth-service`.
3. Configure `PINTEREST_CLIENT_ID`, `PINTEREST_CLIENT_SECRET`, and `PINTEREST_REDIRECT_URI` through your service manager's secret facility or a restricted environment file. Do not commit the values. The default listener is `127.0.0.1:8787`; `YASOMI_AUTH_BIND` may select another loopback address/port.
4. Run `yasomi-auth-service` as an unprivileged user behind an HTTPS reverse proxy. It deliberately refuses a non-loopback listener. Configure the reverse proxy to suppress query strings, Authorization headers and bodies from logs; callbacks contain authorization codes and state.
5. Apply an edge request-rate limit and body-size limit, a timeout and TLS renewal monitoring. The in-memory service is a single-instance deployment: restarting loses outstanding logins, and multiple replicas need session affinity or a reviewed shared transaction store.
6. Configure the native client's trusted authentication-service origin. It must be an HTTPS origin with no path/query/fragment. The operator of this service can access exchanged tokens and must be trusted by the user.

Read scopes are `boards:read,pins:read,user_accounts:read`. The implementation currently requests no write scopes. Board creation, Pin saving and deletion are unavailable until a separate explicit write-scope flow and client confirmation UI are implemented. The service does not provide arbitrary Pinterest public search or recommendation feeds.

## Protocol and isolation

The native client generates a random 256-bit polling credential, sends only its SHA-256 challenge in `POST /v1/start`, and opens the returned official Pinterest authorization URL in the external system browser. The service generates independent OAuth state and stores the transaction in memory for up to ten minutes.

The official callback validates the exact registered redirect, state, expiry, duplicate parameters and one-time transaction use before exchanging the code with Pinterest using HTTP Basic authentication and form encoding. The desktop polls `GET /v1/result/{id}` with the private credential in its Authorization header. An authorized result is delivered once, then removed. Token responses are bounded and never logged or stored in a service database. Responses set no-store and no-referrer headers. Transaction count and initiation/refresh rate are bounded.

`POST /v1/refresh` accepts the existing refresh token over HTTPS and performs the confidential exchange. Native clients replace tokens atomically in secure storage. Read operations use account-specific credentials and return profile, boards and accessible Pins; user-specific content must not enter shared search caches, favorites exports or other accounts' views. Desktop vault namespaces are derived from usernames; Android clients use Keystore-backed secure storage through Flutter.

## Verification

Account GETs use the shared bounded JSON retry policy, preserving the bearer header on every retry. HTTP429 and server failures respect delta-seconds and HTTP-date Retry-After, cancellable exponential backoff and jitter; long delays return the existing structured RetryAfter error. One process-local Pinterest gate serializes these reads and retains the remaining cooldown across account/client replacement, including cancellation during a retry delay. The gate stores only a monotonic timestamp and duration, never account identifiers, credentials or response bytes. Its scope is one process, not coordination between separate applications. Cancellation while waiting remains immediate; the caller must keep UI work asynchronous. OAuth token-exchange/refresh POSTs are not automatically replayed by this GET policy.

Program `c5dc8e1caab4ac143f0fc38a6947b89539628049` passed full Windows/Linux [49154245612](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/49154245612). Three account transport regressions cover delta/date cooldown retention across client replacement, cancellation without another request, authorization on a successful short retry, and preservation of the remaining cooldown when a pending retry is cancelled. These use a loopback mock HTTP server; production requests still require the fixed public HTTPS Pinterest API and redirect rejection.

`cargo test --all-features` includes simulated callback-state and polling proof/expiry/replay tests, account namespace isolation, and a local mock Pinterest token server that verifies the confidential form request and refresh grant. Mock success does **not** prove Pinterest app approval, live login, current granted scopes or production deployment. Live end-to-end testing remains blocked by the application's approval, credentials and HTTPS service deployment.
