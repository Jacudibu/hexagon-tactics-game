[![License: GNU GPL 3](https://img.shields.io/badge/License-GPL_3-lightgrey.svg)](https://www.gnu.org/licenses/gpl-3.0.html)

# Everything is heavily WIP.

File, Folder and crate structure may change on a whim.
Core functionality and used external crates might be ripped out and replaced at any moment.

In short, this is mostly a playground to try things out and by no means an attempt to ever arrive at a finished,
commercial product.

## Project Structure

```
root
├── apps
│   └── game              -- entrypoint for the game executable. Parses command line args.
├── assets
├── crates
│   ├── client            -- bevy-based game: rendering, user input, UI and the map editor.
│   ├── data              -- defines types for static game data which may be loaded from disk.
│   ├── persistence       -- saving & loading game session data to and from persistent memory.
│   ├── simulation        -- deterministic game rules engine for local number crunching like pathfinding and damage calculation.
│   └── types             -- Shared structs used across the project. Dumb data only.
└── docs
    ├── adr               -- architecture decision records.
    └── gdd               -- game design document.
```

User input follows a command/result pattern: a command message comes in, and a result message goes out once it has
been applied. See [docs/adr/0003-project-structure.md](docs/adr/0003-project-structure.md).
