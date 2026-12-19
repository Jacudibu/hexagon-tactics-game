use crate::data::latest::{GameMapV1, MAP_FORMAT_VERSION};
use serde::Deserialize;
use simulation::GameMap;
use std::fmt;
use std::fs;
use std::path::Path;

mod data;
mod latest_conversion;

/// Trait to migrate data to newer versions.
///
/// If every version implements this for the version prior to it, we can migrate save data sequentially without losing any of it.
pub trait MigrateFrom<LastVersion> {
    fn migrate(last_version: &mut LastVersion) -> Self;
}

/// Returned when reading or writing persistent data failed.
///
/// The cause is logged where it happens, so this error carries no further details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersistenceError;

impl fmt::Display for PersistenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("failed to read or write persistent data, see the log for details")
    }
}

impl std::error::Error for PersistenceError {}

/// Store the provided `map` at the specified `path` of the file system.
///
/// In case of an error, the underlying error response will be logged and a [`PersistenceError`] will be returned.
pub fn write_map(map: &GameMap, path: &Path) -> Result<(), PersistenceError> {
    let map = GameMapV1::from(map);
    let ron_config = ron::ser::PrettyConfig::new();

    let file_content = match ron::ser::to_string_pretty(&map, ron_config) {
        Ok(content) => content,
        Err(e) => {
            log::error!(
                "Encountered error when trying to stringify map data: {:?}",
                e
            );
            return Err(PersistenceError);
        }
    };

    let Some(parent_folder) = path.parent() else {
        log::error!("Provided path did not contain a parent directory: {path:?}");
        return Err(PersistenceError);
    };

    if let Err(e) = fs::create_dir_all(parent_folder) {
        log::error!("Encountered Error when creating folder structure: {:?}", e);
        return Err(PersistenceError);
    }

    if let Err(e) = fs::write(path, file_content) {
        log::error!("Encountered Error when writing map data to disk: {:?}", e);
        return Err(PersistenceError);
    }

    Ok(())
}

/// Read the map stored at the specified `path` of the file system.
///
/// In case of an error, the underlying error response will be logged and a [`PersistenceError`] will be returned.
pub fn read_map(path: &Path) -> Result<GameMap, PersistenceError> {
    let file_content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(e) => {
            log::error!("Encountered Error when trying to read map file: {:?}", e);
            return Err(PersistenceError);
        }
    };

    parse_map(&file_content)
}

/// Only the format version of a map file, read before the rest of it.
#[derive(Deserialize)]
struct MapFormatVersion {
    version: u32,
}

/// Parse the contents of a map file.
fn parse_map(file_content: &str) -> Result<GameMap, PersistenceError> {
    match ron::de::from_str::<MapFormatVersion>(file_content) {
        Ok(MapFormatVersion { version }) if version == MAP_FORMAT_VERSION => {}
        Ok(MapFormatVersion { version }) => {
            log::error!(
                "Map file has the unsupported format version {version}, expected {MAP_FORMAT_VERSION}"
            );
            return Err(PersistenceError);
        }
        Err(e) => {
            log::error!("Unable to read the format version of the map file: {:?}", e);
            return Err(PersistenceError);
        }
    }

    let map = match ron::de::from_str::<GameMapV1>(file_content) {
        Ok(map) => map,
        Err(e) => {
            log::error!("Encountered Error when parsing map data from disk: {:?}", e);
            return Err(PersistenceError);
        }
    };

    match GameMap::try_from(map) {
        Ok(map) => Ok(map),
        Err(e) => {
            log::error!(
                "Map file marks a tile as a spawn position for both sides in one set: {:?}",
                e.0
            );
            Err(PersistenceError)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexx::Hex;
    use hexx::storage::HexagonalMap;
    use simulation::{Id, SpawnTiles, TileData};

    #[must_use]
    fn map(radius: u8, spawn_positions: Vec<SpawnTiles>) -> GameMap {
        GameMap {
            radius,
            tiles: HexagonalMap::new(Hex::ZERO, radius as u32, |_| TileData {
                height: 1,
                surface: Id::from_name("Grass"),
                fluid: None,
            }),
            spawn_positions,
        }
    }

    /// The contents of a valid map file, with its version line replaced by `version_line`.
    #[must_use]
    fn file_with_version_line(version_line: &str) -> String {
        let map = GameMapV1::from(&map(1, vec![SpawnTiles::default()]));
        let content = ron::ser::to_string_pretty(&map, ron::ser::PrettyConfig::new()).unwrap();
        let expected = format!("version: {MAP_FORMAT_VERSION},");
        assert!(content.contains(&expected));
        content.replace(&expected, version_line)
    }

    #[test]
    fn writing_to_a_relative_path_works() {
        let map = map(1, Vec::new());
        // Tests run in the crate folder, and `target/` is ignored by git.
        let path = Path::new("target/persistence-tests/relative.map.ron");

        assert_eq!(Ok(()), write_map(&map, path));
        assert_eq!(7, read_map(path).expect("map should load").tiles.len());
    }

    #[test]
    fn spawn_positions_survive_a_save_and_load_round_trip() {
        let spawn_positions = vec![
            SpawnTiles::new(
                vec![Hex::new(0, 0), Hex::new(1, 0)],
                vec![Hex::new(-1, 0), Hex::new(0, 1)],
            )
            .unwrap(),
            SpawnTiles::default(),
            // Different sets may share tiles.
            SpawnTiles::new(vec![Hex::new(-1, 0)], vec![Hex::new(0, 0)]).unwrap(),
        ];
        let path = Path::new("target/persistence-tests/spawn_positions.map.ron");

        assert_eq!(Ok(()), write_map(&map(2, spawn_positions.clone()), path));
        let loaded = read_map(path).expect("map should load");

        assert_eq!(spawn_positions, loaded.spawn_positions);
    }

    #[test]
    fn a_valid_map_file_parses() {
        assert!(
            parse_map(&file_with_version_line(&format!(
                "version: {MAP_FORMAT_VERSION},"
            )))
            .is_ok()
        );
    }

    #[test]
    fn loading_a_map_file_without_a_version_fails() {
        assert!(parse_map(&file_with_version_line("")).is_err());
    }

    #[test]
    fn loading_a_map_file_with_an_unknown_version_fails() {
        assert!(parse_map(&file_with_version_line("version: 0,")).is_err());
        assert!(parse_map(&file_with_version_line("version: 2,")).is_err());
    }

    #[test]
    fn loading_a_tile_on_both_sides_of_a_set_fails() {
        let mut map = GameMapV1::from(&map(1, vec![SpawnTiles::default()]));
        map.spawn_positions[0].player.push(Hex::ZERO);
        map.spawn_positions[0].enemy.push(Hex::ZERO);
        let content = ron::ser::to_string(&map).unwrap();

        assert!(parse_map(&content).is_err());
    }
}
