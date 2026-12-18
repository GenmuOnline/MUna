---
name: muna-luau-performance
description: Use when MUna listeners are slow, /rr latency spikes, aliases consume excessive memory, VM limits expire, or a Luau optimization needs measurement.
---

# Measuring listener costs

Identify the phase that grew. A prepared module retains compiled code. Each scripted evaluation still creates a fresh VM. Keep measurements outside Luau.

| Boundary | What it includes |
|---|---|
| Revision preparation | Time `Module::compile`, `CommandRegistry::prepare` and `prepare_kit` separately. Count modules, effective names and copies per class. |
| Routing | `resolve` looks up the alias. Time session checks and queueing on the host separately. |
| Command execution | A scripted `execute` reloads registrations, checks the manifest and invokes the filter. An unfiltered native route skips that VM. |
| Reset evaluation | `Module::reset` evaluates its own module. Host validation, persistence and sending results happen outside it. |

## Example

Run this [local probe](measure.rs) from the crate root with the pinned toolchain. It checks the bundled `/rr` result, warms up 20 times and measures 1,000 sequential authorized requests with one fixed character. Each request shares the [fixture's](../../../tests/world/mod.rs) three-second deadline across its two calls. Each state has a 4 MiB budget. These are test inputs.

```sh
cargo build --locked --release --target-dir target
rustc --edition=2024 -O .agents/skills/muna-luau-performance/measure.rs \
    --extern muna=target/release/libmuna.rlib -L dependency=target/release/deps \
    -o target/measure-muna
./target/measure-muna
```

Compare repeated baseline and candidate runs with the same build flags, hardware, inputs and limits. Report p50 and p99 per call with the revision and sample count. The probe stops on a changed decision or error. A claim about 3,000 players requires a separate concurrent host workload with arrival rate, queue delay, failure count and end-to-end latency. Avoid adding percentiles from separate stages.

## Common mistakes

- The VM cap excludes compiler and Rust allocations. Inspect host memory separately, including name bytes charged while [decoding aliases](../../../src/commands.rs).
- Interrupts are cooperative. Native work can finish after the deadline. Preserve late-result rejection and the previous revision. Never reuse a borrowed view across calls.
- `cargo test --locked --test limits --test commands --test reset` verifies limits and recovery. Use the probe for timing. Change one measured cost at a time.
