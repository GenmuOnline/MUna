# Working on MUna

This guide applies to the private library. Follow the checks in [README.md](README.md). The host integration has its own review and tests.

## Where to start

Read [the guide](docs/README.md) for a task map and [the library reference](README.md) for the supported profiles. Use the [public exports](src/lib.rs), [examples](examples) and [tests](tests) in the current checkout to verify behavior. The [design](docs/specs/muna.md), [plan](docs/specs/planes/2026-12-18-muna.md) and [evidence](docs/specs/evidencia/muna.md) preserve shared decisions, including work planned for the host. Keep operator guides in Spanish. Mark future hooks and untested integrations explicitly.

## Skills

Choose the relevant skill for the task. Codex reads `.agents/skills`. Claude Code imports this file through `CLAUDE.md` and uses relative links in `.claude/skills`. Invoke a skill by name, for example `$muna-rules` in Codex or `/muna-rules` in Claude Code. If a checkout lacks symlink support, read the linked `SKILL.md` below directly.

| Task | Skill |
|---|---|
| Design starter kits, per-world aliases, command filters or reset policies | [muna-rules](.agents/skills/muna-rules/SKILL.md) |
| Change scoped Rust views, catalog methods, listeners or editor declarations | [muna-bindings](.agents/skills/muna-bindings/SKILL.md) |
| Adapt Lua to Luau, diagnose unavailable globals or refine optional types | [muna-luau](.agents/skills/muna-luau/SKILL.md) |
| Test Luau policies through Rust or isolate a misleading failure | [muna-luau-testing](.agents/skills/muna-luau-testing/SKILL.md) |
| Review a Luau diff for changed behavior, scope or compatibility | [muna-luau-review](.agents/skills/muna-luau-review/SKILL.md) |
| Investigate Luau latency, timeouts or memory pressure | [muna-luau-performance](.agents/skills/muna-luau-performance/SKILL.md) |
| Implement or refactor Rust code | [rust-best-practices](.agents/skills/rust-best-practices/SKILL.md) |
| Reproduce failures and write Rust tests | [rust-testing](.agents/skills/rust-testing/SKILL.md) |
| Review Rust changes and prioritize findings | [rust-review](.agents/skills/rust-review/SKILL.md) |

Edit skills in `.agents/skills`. Preserve [sources and licenses](.agents/skills/ORIGINS.md). Skills provide guidance. Their examples confer no additional permissions or dependency approvals. Superpowers is optional and installed separately.

## Ownership

- MUna owns the versioned script contract, isolated evaluation and contract tests. Keep it independent of any checkout of mu-server.
- The mu-server adapter lends views of the selected generation. The server owns catalog interpretation, equipment, inventory placement, player identity, persistence and the active revision.
- A rule prepares a candidate. Only the host can publish it. A failed candidate leaves every active class kit unchanged.
- Read [the glossary](GLOSSARY.md) and the [boundary decision](docs/adr/0001-rust-host.md) before changing public vocabulary. Keep game names consistent across scripts, errors, examples and editor completions.

## Profiles

- `muna::API` versions the original starter contract. Keep `Module::run` and `Module::prepare_kit` limited to starter capabilities.
- Resolve aliases per world. The host checks permissions on `request.name()` before `request.execute`. An allowed command can route to the same reset policy as an NPC.
- A reset returns a denial or a proposed change. The host validates the proposal and owns the single charge and commit. A failed evaluation must discard every partial change.

## Adding a script member

1. Start with an operator example and the observable result. Name the object and the phase in which it exists. Use a property for a value, a method for a calculation or request, and a named registration function for a hook.
2. Specify accepted arguments and return values, types, omitted values, ranges, units, lifetime, effects, errors and the first API version. Explain the compatibility impact before changing an existing member.
3. Write a failing public test. Test a valid call, a misspelled name, a value of the wrong type and an expired reference. Cover interrupted evaluation and a rejected reload when applicable.
4. Expose only the required member. Keep Rust internals private. Never retain borrowed views past the callback. Reject conversions that change meaning. The host validates each candidate before publication.
5. Check the reference, typed declarations and executable examples against the same public contract. Prove that unknown catalog keys produce an actionable error. A method that exists in autocomplete must exist at runtime under the same profile.

## Verification

Run the [Rust checks](README.md#verificación) and exercise changed listeners with `cargo run --locked --example listeners`. When editing the guides or skills, run `python3 tools/check_guides.py` on a checkout with symlinks. This offline check covers local inline links, skill names and imports. Verify the affected examples and actual skill discovery separately.

## Review and delivery

- Keep one problem per pull request. Use English conventional commit titles. Record observed behavior, inference, pending decisions, exact checks and known gaps separately.
- Review lifetime, isolation between modules and worlds, rejected candidates, bounded work and previous-version compatibility before style. Check the server with the integration both enabled and disabled in the consuming repository.
- Use the pinned toolchain and the checks declared by each repository. Report a skipped check and its reason. A test run in a prototype is evidence for that prototype only.
- Keep dependencies and host permissions explicit. Obtain owner approval before expanding them or changing the shared contract incompatibly.
- Use original implementation and examples. Consult the upstream Eluna, ALE and MaNGOS materials for behavior and design ideas. Do not import their source.
