# 0003: Project Structure

## Context
The game is singleplayer first, but should be built so that multiplayer could be added later without too much work. The code needs a clear separation between the game rules and their presentation, without crates that add no value of their own.

## Decision
- `apps/game` is the executable. It parses command line arguments and builds the Bevy app.
- `client` is the one Bevy crate for rendering, user input, UI and the map editor.
- All library crates live directly in `crates/`.
- User input follows one pattern: a command message comes in, and a result message goes out once the command has been applied. Presentation reacts to the result message, not to the command.
- Messages are defined next to the code that handles them. There is no separate crate for messages.

## Consequences
- The command and result message pattern keeps a clear seam for multiplayer.
- Nothing enforces the boundary between applying commands and presenting results inside `client`; it relies on the message pattern being followed.
