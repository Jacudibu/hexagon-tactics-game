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
│   └── game              -- entrypoint for the game executable.
├── assets
├── crates
│   ├── client            -- bevy-based game: rendering, user input, UI, the map editor and loading data files.
│   ├── persistence       -- saving & loading game data, and migrating older save formats.
│   └── simulation        -- game rules and the plain data they work on. Does not depend on Bevy.
└── docs
    ├── adr               -- architecture decision records.
    ├── gdd               -- game design document.
    └── architecture.md   -- how the code is put together today.
```

See [docs/adr/0003-project-structure.md](docs/adr/0003-project-structure.md) for why it is structured this way, and [docs/architecture.md](docs/architecture.md) for how the code works.

## Building and running

### Prerequisites
- The latest stable Rust toolchain, with `clippy` and `rustfmt`. Bevy requires a recent Rust version, so update with `rustup update` if the build complains about it.
- [Git LFS](https://git-lfs.com/): images and sounds are stored with it. After cloning, run `git lfs pull` if the files in `assets/sprites` and `assets/textures` aren't real images.
- On Linux, the system libraries Bevy needs:
  ```
  sudo apt-get install pkg-config libwayland-dev libxkbcommon-dev libasound2-dev libudev-dev
  ```
  For other systems, see [Bevy's setup guide](https://bevy.org/learn/quick-start/getting-started/setup/).

### Running the game
```
cargo run -p game
```

### Checks
CI runs these on every pull request, and they all have to pass:
```
cargo fmt --all --check
cargo clippy --no-deps --all-targets --locked -- -D warnings
cargo test --workspace --locked -- --include-ignored
```
