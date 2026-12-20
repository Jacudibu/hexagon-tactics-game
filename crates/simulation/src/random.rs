use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// The source of every random decision in the game rules.
///
/// Rules take randomness through this trait, so a run is reproducible from its seed
/// and tests can replace it with fixed values.
pub trait Random {
    /// Returns a number in `0..bound`, with every value equally likely.
    ///
    /// # Panics
    /// If `bound` is 0.
    fn below(&mut self, bound: u32) -> u32;

    /// Returns a number in `min..=max`, with every value equally likely.
    ///
    /// # Panics
    /// If `min` is greater than `max`, or the range covers every `u32`.
    fn between(&mut self, min: u32, max: u32) -> u32 {
        assert!(min <= max, "min {min} is greater than max {max}");
        min + self.below(max - min + 1)
    }

    /// Returns one of `items`, with every item equally likely, or `None` if there are none.
    fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            return None;
        }

        let bound = u32::try_from(items.len()).unwrap_or(u32::MAX);
        items.get(self.below(bound) as usize)
    }
}

/// [Random] numbers derived from a `u64` seed.
///
/// Uses [ChaCha8Rng], whose output for a seed stays the same across platforms and versions.
/// Numbers in a range are drawn as `u32`, which `rand` samples the same way on 32 and 64 bit platforms.
#[derive(Debug, Clone)]
pub struct SeededRandom {
    rng: ChaCha8Rng,
}

impl SeededRandom {
    #[must_use]
    pub fn from_seed(seed: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }

    /// Returns a new seed taken from the operating system's randomness.
    #[must_use]
    pub fn seed_from_os() -> u64 {
        rand::random()
    }
}

impl Random for SeededRandom {
    fn below(&mut self, bound: u32) -> u32 {
        self.rng.random_range(0..bound)
    }
}

/// A [Random] for tests, returning the given numbers in order, each wrapped into the requested bound.
#[cfg(test)]
pub(crate) struct FixedRandom {
    values: std::collections::VecDeque<u32>,
}

#[cfg(test)]
impl FixedRandom {
    pub(crate) fn new(values: impl IntoIterator<Item = u32>) -> Self {
        Self {
            values: values.into_iter().collect(),
        }
    }
}

#[cfg(test)]
impl Random for FixedRandom {
    fn below(&mut self, bound: u32) -> u32 {
        let value = self
            .values
            .pop_front()
            .expect("FixedRandom ran out of values");
        value % bound
    }
}

#[cfg(test)]
mod tests {
    use super::{FixedRandom, Random, SeededRandom};
    use pretty_assertions::assert_eq;

    fn draw(random: &mut impl Random, count: usize) -> Vec<u32> {
        (0..count).map(|_| random.below(1000)).collect()
    }

    #[test]
    fn same_seed_produces_same_numbers() {
        let first = draw(&mut SeededRandom::from_seed(42), 20);
        let second = draw(&mut SeededRandom::from_seed(42), 20);

        assert_eq!(first, second);
    }

    #[test]
    fn seeded_numbers_match_recorded_values() {
        // Fails if a dependency update changes what a seed produces, which would change existing runs.
        assert_eq!(
            vec![654, 709, 729, 465, 507],
            draw(&mut SeededRandom::from_seed(0), 5)
        );
    }

    #[test]
    fn different_seeds_produce_different_numbers() {
        let first = draw(&mut SeededRandom::from_seed(1), 20);
        let second = draw(&mut SeededRandom::from_seed(2), 20);

        assert_ne!(first, second);
    }

    #[test]
    fn seeded_numbers_stay_below_bound() {
        let mut random = SeededRandom::from_seed(7);

        for _ in 0..1000 {
            assert!(random.below(3) < 3);
        }
    }

    #[test]
    fn between_includes_both_ends() {
        let mut random = FixedRandom::new([0, 2, 3]);

        assert_eq!(1, random.between(1, 3));
        assert_eq!(3, random.between(1, 3));
        assert_eq!(1, random.between(1, 3));
    }

    #[test]
    fn seeded_between_stays_within_range() {
        let mut random = SeededRandom::from_seed(7);

        for _ in 0..1000 {
            assert!((1..=3).contains(&random.between(1, 3)));
        }
    }

    #[test]
    fn choose_from_empty_slice_returns_none() {
        let mut random = SeededRandom::from_seed(7);

        assert_eq!(None, random.choose::<u8>(&[]));
    }

    #[test]
    fn choose_returns_item_at_drawn_index() {
        let mut random = FixedRandom::new([2, 0]);
        let items = ["a", "b", "c"];

        assert_eq!(Some(&"c"), random.choose(&items));
        assert_eq!(Some(&"a"), random.choose(&items));
    }
}
