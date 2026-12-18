---
name: muna-rules
description: Use when designing MUna starter grants by class, configuring command aliases per world, choosing a reset policy or checking which hooks a world operator can use.
---

# MUna rules

Each module gets one profile. Pick the event first. Resolve names against the generation that will execute it. The host owns permission checks, live changes and persistence.

| Request | Example | What the listener returns |
|---|---|---|
| Add equipment or backpack items by class | [Welcome](../../../examples/welcome.luau) | Zero values. Use `kit:add` with a borrowed definition. |
| Parse a command or alias | [Commands](../../../examples/commands.luau) | Exactly one decision made by this command. A query can reply or deny. |
| Calculate reset cost and progression | [Replace](../../../examples/reset.luau) or [add](../../../examples/cumulative.luau) | Zero values. Set the level once or deny. |

## Starter grants

Use `Module::prepare_kit` with the selected [catalog](../../../src/catalog.rs). For a class that should receive two copies, only one in slot 12, use `kit:add(items.kris, {slot = 12, durability = 0})` followed by `kit:add(items.kris)`. This assumes the host accepts the requested slot and durability. See the [two-ring kit](../../../examples/welcome.luau) for a class guard and two distinct definitions.

| Setting | Typed request |
|---|---|
| `level`, `count` | Integer 0–255, default 0 for level. Count is 1–255, default 1. A fixed slot requires exactly one copy. |
| `slot`, `durability` | Integers 0–255. Omitted or `nil` leaves `None` for host placement or maximum valid durability. Explicit zero means `Some(0)`. |
| `options` | Numeric grades 0–255 for `skill`, `luck`, `additional`, `excellent` or `wing_special`. The host validates actual combinations. |

Inspect the private `Vec<StarterGrant>` including `line` and count copies against the remaining budget for that class. Validate all classes before publishing. A missing item raises an error when accessed. For optional content select the module on the host using the validated catalog. A season label alone cannot establish availability. Current profiles expose no season getter.

## Commands and aliases

In world A set `CommandConfig { aliases: &[("reset", &["rr"])], ..Default::default() }`. In world B set `aliases: &[("reset", &[])]` to clear inherited aliases. Omitting the override inherits the module list. Both worlds retain `/reset` unless disabled. A collision with a reserved or existing name rejects preparation.

Resolve `/rr` with that world's registry. The host authorizes and rate-limits `request.name()` (`reset`) before `execute`. Only a scripted reset filter may use `command:allow()`. Unfiltered native routes return `Allow` directly. The host then validates the native action. An authorized reset and an NPC share one policy and one charge path.

## Example

A world keeps assigned attributes and unspent points. It adds 300 points per reset and doubles that grant for positive VIP tiers. This example is free.

```luau
MUna.on_reset(function(player, reset)
    if player.level < 400 then
        return reset:deny("Necesitás nivel 400.")
    end
    local bonus = if player.vip > 0 then 600 else 300
    reset:set_level(1)
    reset:add_points(bonus)
end)
```

In [the test fixture](../../../tests/world/mod.rs), the VIP character starts with 120 unspent points. Expect `Points::Add(600)`. The host would produce 720 after validating the proposal. Try level 399 for the rejection and VIP 0 for the 300-point branch.

## Checking a rule

Run `cargo run --locked --example listeners` from the crate root for the bundled scripts. For a new policy, add a case beside the [reset tests](../../../tests/reset.rs) using `compile`, `online` and `limits`. Run `cargo test --locked --test reset`. Use `--test commands` for routing and `--test catalog` for grant settings. A standalone Lua interpreter lacks the borrowed views.

## Common mistakes

- `restore_base_stats()` clears the allocated increases. Omit it to keep assignments. `set_points` replaces the free balance. Choose only one points method.
- `set_level` accepts 1–65,535. Cost and points accept integers 0–4,294,967,295. The host checks the final balance and the effective world limits. A second setter for the same change rejects the proposal.
- `return nil` is one value. Use a bare return for no values. A reset denial can use `return reset:deny(reason)`.
- `on_win`, `on_chat` and `on_box_open` are design examples. Check [the current profiles](../../../README.md#probar-los-listeners) before promising a player-visible feature.
