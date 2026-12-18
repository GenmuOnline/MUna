---
name: rust-async-patterns
description: Use when a Tokio host calls synchronous MUna code and a question involves async integration, blocking work, admission limits, cancellation, stale results or shutdown.
---

# Rust async patterns for the host

MUna evaluates a borrowed view synchronously. Tokio belongs in the consuming application. The [library CI](../../../.github/workflows/ci.yml) checks that the crate stays independent. Use `muna-bindings` for callback lifetimes and `muna-luau-performance` to separate VM time from host delay.

## Where work lives

| Situation | Host pattern | Check |
|---|---|---|
| Work arrives faster than it finishes | Bounded `mpsc` or admission permits before dispatch | Exercise a full queue and a closed queue. Bound waiting producers too. |
| A rule needs a worker | Move owned inputs to the worker and borrow the player inside it | Only owned decisions and diagnostics leave the scope. Release world locks before waiting. |
| Caller cancels or times out | Keep the execution permit with the worker. Discard stale responses. | A [started blocking task](https://docs.rs/tokio/1.54.2/tokio/task/fn.spawn_blocking.html) can outlive its waiter. |
| World switches revisions | Keep one consistent snapshot per request | Validate the active revision and session before applying effects. A rejected candidate leaves the old revision active. |
| Shutdown begins | Stop admission and track outstanding tasks | Bound the drain with the host deadline. Account for work that can still finish. |

## Example

A reset request has a deadline. The host includes queueing time in the budget and passes the remaining work the same absolute deadline through [`Limits`](../../../src/module.rs). After `resolve`, the host checks the canonical name. A scripted `Allow` can proceed to the policy. Confirm the result still belongs to the active character before any charge.

This test belongs in a host with Tokio's `rt`, `macros` and `sync` features. It holds a worker at a known point without sleeps.

```rust
#[tokio::test]
async fn cancellation_does_not_release_running_capacity() {
    use std::sync::Arc;
    use tokio::sync::{Semaphore, oneshot};

    let slots = Arc::new(Semaphore::new(1));
    let permit = slots.clone().try_acquire_owned().unwrap();
    let (ready, started) = oneshot::channel();
    let (resume, paused) = oneshot::channel();
    let worker = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        ready.send(()).unwrap();
        paused.blocking_recv().unwrap();
    });
    started.await.unwrap();
    worker.abort();
    assert!(slots.clone().try_acquire_owned().is_err());
    resume.send(()).unwrap();
    worker.await.unwrap();
    assert!(slots.try_acquire_owned().is_ok());
}
```

## Common mistakes

- Wrapping a synchronous call in `async` still occupies the thread polling it. Choose the execution site from measurements and the host's scheduling policy.
- Dropping the waiter does not guarantee the worker stopped. A VM deadline is cooperative. Discard late native results.
- Separate a policy denial, a listener error, a cancelled waiter and a worker failure. Each has different implications for retries. Check pending operations before retrying a charge.
