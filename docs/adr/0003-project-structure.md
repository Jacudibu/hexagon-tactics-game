# 0003: Project Structure

## Context
The game is singleplayer first, but should be built so that multiplayer could be added later without too much work. The code needs a clear separation between the game rules and their presentation, without crates that add no value of their own.

## Decision
- `apps/game` is the executable. It parses command line arguments and builds the Bevy app.
- `client` is the one Bevy crate for rendering, user input, UI and the map editor. It also loads the data files from disk.
- `simulation` holds the game rules and the plain data they work on: game state, ids and the definitions of things such as tile surfaces and fluids.
- `persistence` saves and loads game data, and migrates older save formats to the latest one.
- All library crates live directly in `crates/`.
- User input follows one pattern: a command message comes in, and a result message goes out once the command has been applied. Presentation reacts to the result message, not to the command.
- Messages are defined next to the code that handles them. There is no separate crate for messages.

### Rules and Bevy
- `simulation` does not depend on Bevy. An optional `bevy` feature only adds derives, so its types can be used as resources or components without wrappers.
- Rules are plain functions over plain data and can be tested without a Bevy app.
- What things do is described in the data files and handed to the rules as definitions, not hardcoded. How things look, such as materials, is part of the same data files, but stays in `client`.
- hexx is used for hexagonal math in all crates. It does not depend on Bevy, and each crate only enables the hexx features it needs.

## Consequences
- The command and result message pattern keeps a clear seam for multiplayer.
- Nothing enforces the boundary between applying commands and presenting results inside `client`; it relies on the message pattern being followed.
- The compiler keeps rendering and Bevy out of the rules.
- The data files are read in `client` and split into definitions for the rules and looks for the presentation.
