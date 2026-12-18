---
name: muna-luau-testing
description: Use when testing MUna listeners in the Luau VM, reproducing a rule regression, checking boundaries or investigating a negative test that passes for the wrong reason.
---

# Testing MUna listeners

Use the public entry point with the same source an operator runs. Supply the catalog or character as Rust data. Assert the returned value and the original state separately. The library evaluates proposals without a database.

| Question | Fixture and observable result |
|---|---|
| Was each copy requested correctly? | [Catalog](../../../tests/catalog.rs) uses `run(body, cap)` with a Kris. Compare counts, optional slot, settings, source line and rejection over budget. |
| Does an alias reach the right filter? | [Commands](../../../tests/commands.rs) prepares two registries. Assert `resolve` and `name()` before `execute`, then compare the exact decision. |
| Is a refusal intentional? | [Reset](../../../tests/reset.rs) distinguishes `Ok(Deny(reason))` from `Err(ListenerError)`. Check the next invocation after a failure. |
| Is isolation intact? | [Limits](../../../tests/limits.rs) covers load, callback, memory and deadlines. Check the failure phase for starters. |

## Example

Add this test to `tests/reset.rs` and run `cargo test --locked --test reset threshold_preserves_points`. The [fixture](../../../tests/world/mod.rs) starts with 120 free points. For a deployed rule use `compile(include_str!(...))` with its full module in place of the inline body.

```rust
#[test]
fn threshold_preserves_points() {
    let rule = script(r#"
        if p.level < 400 then return r:deny("Nivel 400") end
        r:set_level(1)
        r:add_points(300)
    "#);
    let mut c = hero();
    c.level = 399;
    assert_eq!(
        rule.reset(online(&c), CLASSES, limits()).unwrap(),
        ResetDecision::Deny("Nivel 400".into())
    );
    c.level = 400;
    let result = rule.reset(online(&c), CLASSES, limits()).unwrap();
    let ResetDecision::Propose(change) = result else {
        panic!("expected an accepted reset");
    };
    assert_eq!(change.level.get(), 1);
    assert_eq!(change.points, Points::Add(300));
    assert_eq!(c, hero());
}
```

## Common mistakes

- For a command callback `function(p,c)`, first verify `local v=p.level return c:reply("ok")` produces `Reply("ok")`. Change only `level` to `levl`. Require `execute` to fail with `unknown property` and the misspelling. A missing reply would fail independently. Use the registry setup in [`decisions_are_scoped_single_and_typed`](../../../tests/commands.rs) and run `cargo test --locked --test commands`.
- A compile error or failed registry preparation cannot prove a callback guard. Assert each stage before testing the next.
- Use fresh `limits()` for independent requests. One absolute deadline shared across unrelated tests can hide the failure under investigation.
