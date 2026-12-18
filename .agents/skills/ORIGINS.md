# Skill sources

## MUna references

The six `muna-*` skills and the measurement probe were written for this library. The following projects informed the examples and review criteria. Their code, editor settings, engine services and tool permissions are outside this distribution.

| Local skill | Design references | Application here |
|---|---|---|
| [muna-luau](muna-luau/SKILL.md) | [LuumenLabs core](https://github.com/luumenlabs/luau-skills/blob/6550b6b4c36390b759b4a9ee04783a343c5883e2/skills/luau/luau-core/SKILL.md), [types](https://github.com/luumenlabs/luau-skills/blob/6550b6b4c36390b759b4a9ee04783a343c5883e2/skills/luau/luau-types/SKILL.md) and [Nevermore strict typing](https://github.com/Quenty/NevermoreEngine/blob/0a4956cb18d9bc6146f850bdf396c35a90d11c55/tools/nevermore-claude/skills/nevermore-strict-typing-luau/SKILL.md) | Narrow optional fields with the generated profile and verify the actual VM globals. |
| [muna-luau-testing](muna-luau-testing/SKILL.md) | [EL4CTEO testing](https://github.com/EL4CTEO/roblox-skills/blob/726361be30971bc58076b9fc0d3b71b089c1e54c/skills/roblox-testing/SKILL.md) and [Nevermore tests](https://github.com/Quenty/NevermoreEngine/blob/0a4956cb18d9bc6146f850bdf396c35a90d11c55/tools/nevermore-claude/skills/nevermore-unit-test-luau/SKILL.md) | Supply host fixtures and isolate the reason a real callback fails. |
| [muna-luau-review](muna-luau-review/SKILL.md) | [Nevermore review](https://github.com/Quenty/NevermoreEngine/blob/0a4956cb18d9bc6146f850bdf396c35a90d11c55/tools/nevermore-claude/skills/nevermore-code-review-luau/SKILL.md) | Trace the changed line to an observable decision and check previous callers. |
| [muna-luau-performance](muna-luau-performance/SKILL.md) | [LuumenLabs performance](https://github.com/luumenlabs/luau-skills/blob/6550b6b4c36390b759b4a9ee04783a343c5883e2/skills/luau/luau-performance/SKILL.md) | Measure the command filter and reset proposal separately under fixed inputs. |
| [muna-rules](muna-rules/SKILL.md) | [Mindrally Lua](https://github.com/Mindrally/skills/blob/7682ca77710e0971eab4e0ae5dddfa281aea0ba5/lua/SKILL.md) and [EL4CTEO Luau](https://github.com/EL4CTEO/roblox-skills/blob/726361be30971bc58076b9fc0d3b71b089c1e54c/skills/roblox-luau/SKILL.md) | Use local helpers and explicit defaults within each isolated profile. |
| [muna-bindings](muna-bindings/SKILL.md) | [Cataclysm-BN reference](https://github.com/cataclysmbn/Cataclysm-BN/blob/19eca3e0b167965676bbb0137e1470dc56e92cc1/.agents/skills/lua-binding-reference/SKILL.md) and [adding bindings](https://github.com/cataclysmbn/Cataclysm-BN/blob/19eca3e0b167965676bbb0137e1470dc56e92cc1/.agents/skills/add-lua-binding-simple/SKILL.md) | Keep the Rust member, documentation, declarations and test cases together. |

## Rust skills

The original three Rust skills come from the [mu-server skill collection at c5859e5](https://github.com/GenmuOnline/mu-server/tree/c5859e547ea173eb3ae1357dbda32844ee096f0f/.agents/skills). Markdown trailing whitespace was trimmed. The included MIT licenses cover those directories.

| Skill | Upstream | Adaptation inherited from mu-server |
|---|---|---|
| [rust-best-practices](rust-best-practices/SKILL.md) | [Apollo GraphQL](https://github.com/apollographql/skills) · [MIT](rust-best-practices/LICENSE) | Removed the tool permission field. Includes all nine reference chapters. |
| [rust-testing](rust-testing/SKILL.md) | [ECC](https://github.com/affaan-m/ecc) · [MIT](rust-testing/LICENSE) | No changes to the recommendations. |
| [rust-review](rust-review/SKILL.md) | [BeautifulRust](https://github.com/morganlinton/BeautifulRust) · [MIT](rust-review/LICENSE) | Omits the upstream lint configuration and requirements for exhaustive API documentation, specific rustdoc headings and `#[non_exhaustive]`. |

The fourth skill, [rust-async-patterns](rust-async-patterns/SKILL.md), adapts the [mu-server copy at df951b8](https://github.com/GenmuOnline/mu-server/tree/df951b8c5a31d66314b473a77d6d12a5f23bee3b/.agents/skills/rust-async-patterns) of [wshobson/agents](https://github.com/wshobson/agents). Its [MIT license](rust-async-patterns/LICENSE) is preserved with trailing whitespace trimmed. The local reference limits discovery to host integration, replaces the dependency quick start and broad examples with a cancellation test, and omits the general reference collection. MUna remains synchronous. The Rust workflow in `AGENTS.md` adapts the [server's collaboration guide](https://github.com/GenmuOnline/mu-server/blob/df951b8c5a31d66314b473a77d6d12a5f23bee3b/AGENTS.md) to this crate.

When refreshing a copy, review changes to instructions, tool permissions, dependencies and examples. Keep each license and record the exact source revision. Claude Code uses relative links to these directories. The optional Superpowers plugin is separate.
