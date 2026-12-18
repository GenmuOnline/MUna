---
name: muna-bindings
description: Use when changing or reviewing MUna Rust bindings, mlua scoped views, generation catalogs, member registration, generated Luau editor declarations, or a mismatch between runtime behavior and autocomplete.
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

## Trace a member

Record the operator example, receiver, profile, units, range, absence, lifetime, errors and first contract version in the [public reference](../../../README.md). Update the [glossary](../../../GLOSSARY.md) for new terms. A package version is independent of `muna::API`.

- **Value.** [`Stats::command`](../../../src/player.rs) holds `Option<u32>` in attribute points. `Player::lend` borrows the stats, `View::add_fields` exposes the view and `Stats::add_fields` registers `command` via `add_field_method_get`. Match `read command: number?` in [the shared types](../../../src/player.d.luau). Use [`hero()`](../../../tests/world/mod.rs) for the Dark Lord. Try `Some(0)`, then set the class to `fairy_elf` and command to `None` (`nil`). Test a typo (error) and a rejected write. Keep players out of starter declarations.
- **Calculation.** [`Definition::add_methods`](../../../src/catalog.rs) registers `required_strength` with `add_method`. Check the receiver and exactly one integer upgrade level (0–255). `ItemDefinition` delegates the calculation and supported levels to the host. Match `self` and the numeric result in [the kit types](../../../src/starter.d.luau). [The Kris fixture](../../../tests/catalog.rs) returns 35 at +3 and rejects +2. Those are fixture choices.

## Generation and lifetime checks

Run one module with two host catalogs. Supply a definition only in the first. Check the matching generated keys, successful grant, and error on access in the second. The [sealed table](../../../src/values.rs) treats unknown keys as errors. Keep helpers out of the item namespace. Even `has` can be an item key. An item definition alone cannot establish that a client supports a slot or operation.

Try `items.kris` with durability 20 in one fixture and 44 in another. Each evaluation should read its own value. Pass both definitions to one `prepare_kit` call and expect `Phase::Starter` with a duplicate-key error. Retry the original catalog and check for 20 again. Validate keys before generating types because `declarations` folds duplicate names.

Exercise [adapter rejection and expired references](../../../tests/starter.rs), [late native work](../../../tests/limits.rs) and [interruption followed by a clean invocation](../../../tests/reset.rs). The host must discard a rejected replacement and keep the previous revision. Test actual reload in the consuming adapter when available.

## Verification

```sh
cargo test --locked --test commands --test reset --test starter --test catalog --test limits
cargo run --locked --example listeners
```

The [executable host](../../../examples/listeners.rs) shows what a caller must provide. Compare [`decisions_are_scoped_single_and_typed`](../../../tests/commands.rs) and [`failed_callbacks_never_expose_partial_changes`](../../../tests/reset.rs) for the two player profiles. [`starter_declarations_expose_only_kit_objects`](../../../tests/starter.rs) checks that a kit cannot see a player.

### When a script runs but editor types fail

Generate a fresh [profile for the bundled scripts](../../../docs/README.md#elegir-el-perfil-del-editor). For `Unknown type 'Player'` or `'PlayerCommand'`, check that the editor loaded the command definitions alone. Both aliases must use `export type` to be visible outside the definition file. A reference inside `declare MUna` alone only proves the name resolved there. Verify `player.level` and `command:reply` in a typed callback. Run `cargo test --locked --test editor` for exports and `python3 tools/check_editor.py` for the same profile analysis as CI. If a script runs but completion fails, check generated aliases and editor configuration before changing a runtime getter.

## Common mistakes

- A correct type file alone cannot register a getter. Compare the generated profile with a real invocation, including failed writes and invalid receivers. End negative command cases with a valid reply so a missing decision cannot mask a failure.
- An object borrowed through `mlua::Scope` must expire even on error. Check extracted methods and partial proposals. Rust may retain owned decisions, never VM handles.
- A VM memory limit excludes host allocations. Charge a name before expanding repeated aliases. Check deadlines before and after native work.
- After a checkout switch, a missing method can come from a shared Cargo target. Run the checks from each worktree with a distinct `CARGO_TARGET_DIR`, for example `CARGO_TARGET_DIR="$PWD/target/verify" cargo test --locked`. Preserve the existing cache. Compare the compiled paths in the output.
