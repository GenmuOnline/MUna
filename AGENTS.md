# Working on MUna

This guide applies to the private library. Follow the checks in [README.md](README.md). The host integration has its own review and tests.

## Ownership

- MUna owns the versioned script contract, isolated evaluation and contract tests. Keep it independent of any checkout of mu-server.
- The mu-server adapter lends views of the selected generation. The server owns catalog interpretation, equipment, inventory placement, player identity, persistence and the active revision.
- A rule prepares a candidate. Only the host can publish it. A failed candidate leaves every active class kit unchanged.
- Read [the glossary](GLOSSARY.md) and the [boundary decision](docs/adr/0001-rust-host.md) before changing public vocabulary. Keep game names consistent across scripts, errors, examples and editor completions.

## Adding a script member

1. Start with an operator example and the observable result. Name the object and the phase in which it exists. Use a property for a value, a method for a calculation or request, and a named registration function for a hook.
2. Specify accepted arguments and return values, types, omitted values, ranges, units, lifetime, effects, errors and the first API version. Explain the compatibility impact before changing an existing member.
3. Write a failing public test. Test a valid call, a misspelled name, a value of the wrong type and an expired reference. Cover interrupted evaluation and a rejected reload when applicable.
4. Expose only the required member. Keep Rust internals private. Never retain borrowed views past the callback. Reject conversions that change meaning. The host validates each candidate before publication.
5. Check the reference, typed declarations and executable examples against the same public contract. Prove that unknown catalog keys produce an actionable error. A method that exists in autocomplete must exist at runtime under the same profile.

## Review and delivery

- Keep one problem per pull request. Use English conventional commit titles. Record observed behavior, inference, pending decisions, exact checks and known gaps separately.
- Review lifetime, isolation between modules and worlds, rejected candidates, bounded work and previous-version compatibility before style. Check the server with the integration both enabled and disabled in the consuming repository.
- Use the pinned toolchain and the checks declared by each repository. Report a skipped check and its reason. A test run in a prototype is evidence for that prototype only.
- Keep dependencies and host permissions explicit. Obtain owner approval before expanding them or changing the shared contract incompatibly.
- Use original implementation and examples. Consult the upstream Eluna, ALE and MaNGOS materials for behavior and design ideas. Do not import their source.
