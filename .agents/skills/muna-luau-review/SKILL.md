---
name: muna-luau-review
description: Use when reviewing a MUna Luau pull request, comparing rule revisions or investigating unexpected changes to grants, permissions, denials, points or cost.
---

# Reviewing Luau changes

Compare both revisions with the same world settings, catalog and character. Identify the intended rule first. A replacement balance can be valid in a redistribution world and a regression in an additive one. Separate library results from effects that require the pending host adapter.

| Changed surface | Questions that expose regressions |
|---|---|
| [Starter kit](../../../tests/catalog.rs) | Do all intended classes and only those classes receive grants? Does a fixed slot have one copy? What happens to the whole batch after an invalid final grant? |
| [Commands](../../../tests/commands.rs) | Do inherited, replaced and cleared aliases still resolve to the authorized canonical name? Does a disabled name lose its aliases? Can a query return a decision that only the reset filter permits? |
| [Reset](../../../tests/reset.rs) | Try one below and at each threshold. Check free points and assigned attributes separately. Test denial, a late error and a second invocation. Does one operation propose only one cost? |
| Shared API | Does the old script still run under its own declarations? Check optional fields on both classes. A public rename can break existing worlds. |

## Example finding

In a hypothetical world whose documented rule grants 300 extra points, a diff replaces `add_points` with `set_points`.

> **High · `reset.luau:8` — Existing free points would be lost.** With 120 unspent points the new rule proposes `Points::Replace(300)`. The expected `Points::Add(300)` would leave 420 after host approval. Restore `reset:add_points(300)` and assert the proposal on a nonzero balance. Keep a separate check for allocated stats.

Report the changed line, severity, reproducible input, observed and expected decisions, player impact, minimal fix and regression check. Prioritize possible loss, unintended access and duplicate effects. If evidence is missing, name the assumption and the check that would resolve it. For a clean diff, state coverage and remaining gaps.

## Common mistakes

- A zero balance masks the difference between addition and replacement. `restore_base_stats()` affects assigned points independently.
- `Allow` only advances the request. Confirm authorization before execution and leave the single commit to the host.
- A runtime error and a policy denial have different recovery paths. Use `muna-luau-testing` for a matched control. Avoid reporting style preferences as defects.
