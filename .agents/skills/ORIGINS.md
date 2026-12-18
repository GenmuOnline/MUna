# Skill sources

`muna-rules` and `muna-bindings` were written for this private library. The three Rust skills come from the [mu-server skill collection at c5859e5](https://github.com/GenmuOnline/mu-server/tree/c5859e547ea173eb3ae1357dbda32844ee096f0f/.agents/skills). Markdown trailing whitespace was trimmed. The included MIT licenses cover those directories.

| Skill | Upstream | Adaptation inherited from mu-server |
|---|---|---|
| [rust-best-practices](rust-best-practices/SKILL.md) | [Apollo GraphQL](https://github.com/apollographql/skills) · [MIT](rust-best-practices/LICENSE) | Removed the tool permission field. Includes all nine reference chapters. |
| [rust-testing](rust-testing/SKILL.md) | [ECC](https://github.com/affaan-m/ecc) · [MIT](rust-testing/LICENSE) | No changes to the recommendations. |
| [rust-review](rust-review/SKILL.md) | [BeautifulRust](https://github.com/morganlinton/BeautifulRust) · [MIT](rust-review/LICENSE) | Omits the upstream lint configuration and requirements for exhaustive API documentation, specific rustdoc headings and `#[non_exhaustive]`. |

When refreshing a copy, review changes to instructions, tool permissions, dependencies and examples. Keep each license and record the exact source revision. Claude Code uses relative links to these directories. The optional Superpowers plugin is separate.
