# Agent instructions

## General
- Never make assumptions. Always ask for clarification if something is unclear.

## Code
- Read [docs/architecture.md](docs/architecture.md) before changing code. It describes the crates, the command and result messages, the battle system order and the test helpers.
- Bevy changes a lot between versions, and remembered APIs are often outdated. Follow the patterns already in this codebase and the docs of the Bevy version in use.

### Bevy pitfalls
- A `resource_changed` run condition panics when the resource is missing, even inside a set that checks `resource_exists`. Use `resource_exists_and_changed`.
- UI text spawned later under a parent doesn't pick up the parent's font or colour. Give each text group its own `InheritableFont` and `InheritableThemeTextColor`.

## Documentation
- Write TBD for values that are not decided. Never fill gaps with assumed numbers.
- A TBD that a piece of work depends on must be settled in the relevant chapter of `docs/gdd/` by the time that work's pull request is merged.
