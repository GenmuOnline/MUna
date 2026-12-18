---
name: muna-bindings
description: Use when changing or reviewing MUna Rust bindings, mlua scoped views, listener registration, generated Luau editor declarations, or a mismatch between runtime behavior and autocomplete.
---

# MUna bindings

Each host entry point lends a specific set of capabilities to a fresh VM. For a script-only change use `muna-rules`. For a binding, start with the failing script and locate both sides of its profile.

## Contract map

All paths start at the crate root.

| Surface | Runtime | Editor | Public tests |
|---|---|---|---|
| Class, definition and kit | `src/catalog.rs`, `src/starter.rs` | `src/starter.d.luau` and `declarations` | `tests/catalog.rs` and `tests/starter.rs` |
| Player fields shared by commands and reset | `src/player.rs`, `View::add_fields` and `Player::lend` | `src/player.d.luau` | `tests/commands.rs` and `tests/reset.rs` with `tests/world/mod.rs` |
| Names, aliases and decisions | `src/commands.rs` | `src/commands.d.luau` and `command_declarations` | `tests/commands.rs` |
| Pending changes and denials | `src/reset.rs` | `src/reset.d.luau` and `reset_declarations` | `tests/reset.rs` |
| VM, scope and budgets | `src/module.rs` and `src/values.rs` | Only expose script-visible members | `tests/limits.rs` and affected profile |

## Example

For `player.stats.command`, compare the optional Rust field, getter and Luau `number?`. The class without command reads `nil`. A misspelling raises an error. Run these checks together from a checkout containing M2.

```sh
cargo test --locked --test commands --test reset --test starter
cargo run --locked --example listeners
```

The [executable host](../../../examples/listeners.rs) shows what a caller must provide. Compare [`decisions_are_scoped_single_and_typed`](../../../tests/commands.rs) and [`failed_callbacks_never_expose_partial_changes`](../../../tests/reset.rs) for the two player profiles. [`starter_declarations_expose_only_kit_objects`](../../../tests/starter.rs) checks that a kit cannot see a player.

## Common mistakes

- A correct type file alone cannot register a getter. Compare the generated profile with a real invocation, including failed writes and invalid receivers. End negative command cases with a valid reply so a missing decision cannot mask a failure.
- An object borrowed through `mlua::Scope` must expire even on error. Check extracted methods and partial proposals. Rust may retain owned decisions, never VM handles.
- A VM memory limit excludes host allocations. Charge a name before expanding repeated aliases. Check deadlines before and after native work.
- After a checkout switch, a missing method can come from a shared Cargo target. Run the checks from each worktree with a distinct `CARGO_TARGET_DIR`, for example `CARGO_TARGET_DIR="$PWD/target/verify" cargo test --locked`. Preserve the existing cache. Compare the compiled paths in the output.
