# 0003: Project Structure

## Context
The workspace was split into `client`, `server` and a `shared/protocol` crate to prepare for networked multiplayer. Multiplayer is no longer planned, so that split adds crates without adding value: the server only applied tile changes from the map editor, and both sides ran in the same Bevy app and shared one game map.

The separation that matters is between the game rules and their presentation. `simulation` already exists for the rules, so a separate authoritative server crate is redundant.

## Decision
- One Bevy crate, `frontend`, holds rendering, user input, UI and the map editor. It replaces `client` and `server`.
- The `protocol` crate is removed. Messages are defined next to the code that handles them.
- The `shared/` folder is removed and all library crates live directly in `crates/`.
- User input follows the same pattern as before: a command message comes in, and a result message goes out once the command has been applied. Presentation reacts to the result message, not to the command.
- `simulation`, `types`, `data` and `persistence` keep their roles. How independent the rules should be from Bevy is a separate decision.

## Consequences
- Fewer crates, and no messages registered twice.
- The command and result message pattern keeps a clear seam, should multiplayer be reconsidered.
- Nothing enforces the boundary between applying commands and presenting results inside `frontend`; it relies on the message pattern being followed.
