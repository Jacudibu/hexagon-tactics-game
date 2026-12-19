# 0002: Bevy Version

## Context
Bevy ships breaking changes with every release, and third-party crates often need a while to follow. AI models that help with development also have knowledge cutoff dates.

## Decision
- Stay as close to the latest Bevy as feasible.
- Only upgrade to a new Bevy version once all dependencies that build on Bevy have been migrated to it.
- When deciding on the timing, also consider the knowledge cutoff dates of the AI models used in development.
- Not upgrading later remains an option.

## Consequences
- Upgrades can be delayed by the slowest dependency.
- A Bevy release that is newer than commonly used AI model cutoff dates means less reliable AI assistance. This is one factor in the timing of an upgrade, not a rule.
