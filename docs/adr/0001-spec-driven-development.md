# 0001: Spec-Driven Development

## Context
The project is developed with AI assistance. The repository is the single source of truth, so what the game should be, what was decided and what is planned must be written down there.

## Decision
- Work is specified before it is implemented. The game design document describes what the game should be, ADRs record technical decisions, and issues describe individual pieces of work.
- Issues are drafted up front, before implementation starts, and follow the repository's issue templates.
- Each issue is implemented in its own pull request, one at a time.
- Where applicable, the spec is verified by tests.
- Every pull request needs a human review before it is merged. Merge rules are enforced through GitHub branch protection.
- Specs, decisions and plans live in the repository or its issue tracker, not in chats or other tools.

## Consequences
- Writing specs takes time before any code exists.
- Pull requests stay small and tied to one issue.
- Every change is seen by a human before it lands, whether a human or an AI wrote it.
