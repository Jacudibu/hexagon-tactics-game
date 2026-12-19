use crate::data::latest::GameMapV1;
use std::fs;
use std::io::BufReader;
use std::path::Path;
use types::GameMap;

mod data;
mod latest_conversion;

/// Trait to migrate data to newer versions.
///
/// If every version implements this for the version prior to it, we can migrate save data sequentially without losing any of it.
pub trait MigrateFrom<LastVersion> {
    fn migrate(last_version: &mut LastVersion) -> Self;
}

/// Store the provided `map` at the specified `path` of the file system.
///
/// In case of an error, the underlying error response will be logged and an empty error will be returned.
pub fn write_map(map: &GameMap, path: &Path) -> Result<(), ()> {
    let map = GameMapV1::from(map);
    let ron_config = ron::ser::PrettyConfig::new();

    let file_content = match ron::ser::to_string_pretty(&map, ron_config) {
        Ok(content) => content,
        Err(e) => {
            log::error!(
                "Encountered error when trying to stringify map data: {:?}",
                e
            );
            return Err(());
        }
    };

    let Some(parent_folder) = path.parent() else {
        log::error!("Provided path did not contain a parent directory: {path:?}");
        return Err(());
    };

    if let Err(e) = fs::create_dir_all(parent_folder) {
        log::error!("Encountered Error when creating folder structure: {:?}", e);
        return Err(());
    }

    if let Err(e) = fs::write(path.join(path), file_content) {
        log::error!("Encountered Error when writing map data to disk: {:?}", e);
        return Err(());
    }

    Ok(())
}

/// Read the map stored at the specified `path` of the file system.
///
/// In case of an error, the underlying error response will be logged and an empty error will be returned.
pub fn read_map(path: &Path) -> Result<GameMap, ()> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) => {
            log::error!("Encountered Error when trying to open map file: {:?}", e);
            return Err(());
        }
    };

    let reader = BufReader::new(file);

    match ron::de::from_reader::<_, GameMapV1>(reader) {
        Ok(map) => Ok(map.into()),
        Err(e) => {
            log::error!("Encountered Error when parsing map data from disk: {:?}", e);
            Err(())
        }
    }
}
