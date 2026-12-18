# Working on MUna

This guide applies to the private library. Follow the checks in [README.md](README.md). The host integration has its own review and tests.

## Where to start

Read [the guide](docs/README.md) for a task map and [the library reference](README.md) for the supported profiles. Use the [public exports](src/lib.rs), [examples](examples) and [tests](tests) in the current checkout to verify behavior. The [design](docs/specs/muna.md), [plan](docs/specs/planes/2026-12-18-muna.md) and [evidence](docs/specs/evidencia/muna.md) preserve shared decisions, including work planned for the host. Keep operator guides in Spanish. Mark future hooks and untested integrations explicitly.

## Model selection

| Task | Model | Reasoning effort |
|---|---|---|
| Code implementation | The Codex model closest to Claude Sonnet | — |
| Code review | GPT-6.2 Sol | `high` for focused changes, `xhigh` for complex changes |
| Batch reviews and stage closeout | GPT-6.2 Sol | `xhigh` |
| Adversarial review | Claude Opus 5.5 | `high` for focused changes, `xhigh` for complex changes |
| Research and deep analysis | Astra 6.3 | `xhigh` by default, `max` for unusually deep analysis or work that requires fine detail |

Reserve Claude for adversarial reviews and use Opus 5.5 for that stage.

## Review checkpoints

- Use GPT-6.2 Sol at `xhigh` for batch reviews. Review roughly every five tasks and always at the end of the stage. A five-task stage gets one batch review at the end. A ten-task stage gets one halfway through and one at the end. Run `desloppify` at every batch review, including the final one.
- Use GPT-6.2 Sol at `xhigh` for the stage closeout. Review the code, alignment with the approved plan, use of the relevant skills, compliance with `AGENTS.md`, and use of Context7.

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
| Review Tokio integration in the consuming host, including cancellation and backpressure | [rust-async-patterns](.agents/skills/rust-async-patterns/SKILL.md) |
| Implement or refactor Rust code | [rust-best-practices](.agents/skills/rust-best-practices/SKILL.md) |
| Reproduce failures and write Rust tests | [rust-testing](.agents/skills/rust-testing/SKILL.md) |
| Review Rust changes and prioritize findings | [rust-review](.agents/skills/rust-review/SKILL.md) |

Edit skills in `.agents/skills`. Preserve [sources and licenses](.agents/skills/ORIGINS.md). Skills provide guidance. Their examples confer no additional permissions or dependency approvals. Superpowers is optional and installed separately.

## Rust workflow

- For new behavior, start with an operator-visible example and check it against the [design](docs/specs/muna.md) and the [delivery plan](docs/specs/planes/2026-12-18-muna.md). Clarify unresolved game rules with the owner. Preserve the distinction between verified facts, proposals and assumptions.
- Reproduce a bug through a public entry point. Confirm the test fails for the intended reason, make the smallest fix, then refactor while the checks pass. Derive expected outcomes from the contract or independent evidence. Avoid reimplementing the production formula in the assertion.
- Prefer small, private modules and names from the [glossary](GLOSSARY.md). Model mutually exclusive outcomes with enums such as `ResetDecision`. Keep `unsafe` forbidden. Explain why an invariant matters when a short comment helps the reader.
- Decode `mlua::Value` at the boundary. Validate receiver, arity, type, finiteness, integer range and units before conversion. Prefer checked conversions. Preserve the difference between zero, omission, an unknown member and an evaluation failure.
- Return contextual errors for invalid input. Keep module, phase or event and the available source location. Avoid panics on operator input and use `unwrap` or `expect` for test setup only in new code. Keep real player data, credentials and binaries out of fixtures and diagnostics.
- Use the host's validated catalog and capabilities when determining availability. A season number cannot establish that a world supports an item. Take budgets from the host and retain the absolute deadline across related work.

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

Use the [CI workflow](.github/workflows/ci.yml) as the source for required checks. Inspect `cargo tree --locked -e features` when changing features. Keep Tokio, networking, game crates and persistence in the consuming host. Exercise integration builds there when the adapter is available. Never weaken a test or silence a lint to get a green result. Ask the owner before adding a lint exception.

## Review and delivery

- Keep one problem per branch and pull request, including documentation. Use `type/short-kebab-description` and English `type(scope): imperative summary` titles. Target a prerequisite branch only when the changes depend on it. Keep English for code, skills and review descriptions, and Spanish for user communication, plans and operator documentation.
- Explain the problem, cause when known, compatibility impact, exact checks and remaining gaps. Keep the work on a review branch. Merge only at the owner's request after the relevant checks pass.
- Review lifetime, isolation between modules and worlds, rejected candidates, bounded work and previous-version compatibility before style. Check both enabled and disabled integration paths in the consuming repository when applicable.
- Use the pinned toolchain and the checks declared by each repository. Report a skipped check and its reason. A test run in a prototype is evidence for that prototype only.
- Keep dependencies and host permissions explicit. Obtain owner approval before expanding them or changing the shared contract incompatibly.
- Use original implementation and examples. Consult the upstream Eluna, ALE and MaNGOS materials for behavior and design ideas. Do not import their source.
