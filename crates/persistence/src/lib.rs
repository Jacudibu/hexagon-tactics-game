use crate::data::latest::GameMapV1;
use simulation::GameMap;
use std::fmt;
use std::fs;
use std::io::BufReader;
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
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) => {
            log::error!("Encountered Error when trying to open map file: {:?}", e);
            return Err(PersistenceError);
        }
    };

    let reader = BufReader::new(file);

    match ron::de::from_reader::<_, GameMapV1>(reader) {
        Ok(map) => Ok(map.into()),
        Err(e) => {
            log::error!("Encountered Error when parsing map data from disk: {:?}", e);
            Err(PersistenceError)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexx::Hex;
    use hexx::storage::HexagonalMap;
    use simulation::{Id, TileData};

    #[test]
    fn writing_to_a_relative_path_works() {
        let map = GameMap {
            radius: 1,
            tiles: HexagonalMap::new(Hex::ZERO, 1, |_| TileData {
                height: 1,
                surface: Id::from_name("Grass"),
                fluid: None,
            }),
        };
        // Tests run in the crate folder, and `target/` is ignored by git.
        let path = Path::new("target/persistence-tests/relative.map.ron");

        assert_eq!(Ok(()), write_map(&map, path));
        assert_eq!(7, read_map(path).expect("map should load").tiles.len());
    }
}
