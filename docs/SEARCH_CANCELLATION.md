# Cancelled search replacement

A rapid cancel-and-repeat search must not be rejected solely because the cancelled operation's future has not yet finished unwinding. The cancelled operation must also not remove the replacement's in-flight registration when its own cleanup eventually runs.

The original active-query set could not distinguish these owners. The deterministic regression at `667fbad9b6e2daba0e20ae98e6eb4a728cfe1f92` failed at that exact replacement check on both Windows and Linux in [run 48560017926](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48560017926). It holds the provider's cooldown, polls the first request until registered, cancels it, then polls the identical replacement before resuming the first future. No API request, real timer delay or scheduler timing assumption is required.

The candidate tracks a cancellation-token lease for each active query. A live duplicate remains rejected; a cancelled lease may be replaced. Cleanup removes a query only when the stored lease is the same allocation that the completing operation owns. This prevents a cancelled operation from removing its replacement and opening a third duplicate. Provider spacing, retained Retry-After deadlines, bounded progressive concurrency and result-generation guards remain necessary.

The regression verifies successful registration of the replacement, old-owner cleanup preserving that registration, and final cancellation releasing it. A separate regression verifies that a live identical request is rejected without disturbing its owner. This is request deduplication with cancellation-aware replacement, not shared response coalescing or a promise to undo an HTTP request already delivered to a provider.

The candidate requires full hosted Windows/Linux, audit, release and OS-vault gates before advancing main. Client builds and end-to-end gates must qualify their updated exact Engine pin separately. No production behavior is inferred merely from the failing-regression proof.
