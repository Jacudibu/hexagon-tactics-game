use serde::{Deserialize, Serialize};
use std::fmt::{Debug, Formatter};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

const HASH_P: u64 = 53;
const HASH_M: u64 = 1_000_000_009;

/// Identifies a definition of type `T`, such as a [crate::TileSurfaceData], by a hash of its name.
///
/// The hash and the serialized format match the ids map files were written with,
/// so existing files keep loading.
#[derive(Serialize, Deserialize)]
#[serde(bound = "")]
pub struct Id<T> {
    value: u64,

    #[serde(skip)]
    _phantom: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    #[must_use]
    pub const fn from_name(name: &str) -> Self {
        let bytes = name.as_bytes();
        let mut value = 0;
        let mut p_pow = 1;
        let mut index = 0;

        while index < bytes.len() {
            value = (value + (bytes[index] as u64 + 1) * p_pow) % HASH_M;
            p_pow = (p_pow * HASH_P) % HASH_M;
            index += 1;
        }

        Self::from_raw(value)
    }

    #[must_use]
    pub const fn from_raw(value: u64) -> Self {
        Self {
            value,
            _phantom: PhantomData,
        }
    }

    #[must_use]
    pub const fn raw(&self) -> u64 {
        self.value
    }
}

impl<T> Debug for Id<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Id").field("value", &self.value).finish()
    }
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T> Eq for Id<T> {}

impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Id<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.value.cmp(&other.value)
    }
}

impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::Id;
    use pretty_assertions::assert_eq;

    struct Thing;

    #[test]
    fn hash_matches_existing_map_files() {
        // "Grass" as stored in assets/maps/test.map.ron
        assert_eq!(932846977, Id::<Thing>::from_name("Grass").raw());
    }

    #[test]
    fn empty_name_hashes_to_zero() {
        assert_eq!(0, Id::<Thing>::from_name("").raw());
    }

    #[test]
    fn serialized_format_matches_existing_map_files() {
        let id = Id::<Thing>::from_name("Grass");

        // Format as stored in assets/maps/test.map.ron
        let deserialized: Id<Thing> = ron::from_str("(\n    value: 932846977,\n)").unwrap();
        assert_eq!(id, deserialized);

        let round_trip: Id<Thing> = ron::from_str(&ron::to_string(&id).unwrap()).unwrap();
        assert_eq!(id, round_trip);
    }
}
