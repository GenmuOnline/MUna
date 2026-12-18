---
name: muna-rules
description: Use when writing or debugging a MUna Luau starter kit, command, alias, or reset policy, or when a world operator asks whether a hook works in the current library.
---

# MUna rules

Each module gets one profile. Pick the event first. Resolve names against the generation that will execute it. The host owns permission checks, live changes and persistence.

| Request | Example | What the listener returns |
|---|---|---|
| Add equipment or backpack items by class | [Welcome](../../../examples/welcome.luau) | Zero values. Use `kit:add` with a borrowed definition. |
| Parse a command or alias | [Commands](../../../examples/commands.luau) | Exactly one decision made by this command. A query can reply or deny. |
| Calculate reset cost and progression | [Replace](../../../examples/reset.luau) or [add](../../../examples/cumulative.luau) | Zero values. Set the level once or deny. |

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
- `/rr` resolves to `reset`. Override `CommandConfig.aliases` per world. Omission inherits the list and an empty list clears it. The NPC and authorized command should call the same reset policy. Never charge in both paths.
- `return nil` is one value. Use a bare return for no values. A reset denial can use `return reset:deny(reason)`.
- `on_win`, `on_chat` and `on_box_open` are design examples. Check [the current profiles](../../../README.md#probar-los-listeners) before promising a player-visible feature.
