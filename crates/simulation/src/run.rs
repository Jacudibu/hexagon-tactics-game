use crate::{Random, SeededRandom, Unit, UnitDefinitions, UnitGenerationError, generate_unit};
use std::fmt::{Display, Formatter};

/// How many units an offer holds.
pub const OFFER_SIZE: usize = 3;

/// How many units the squad holds once it has been picked at the start of a run.
pub const STARTING_SQUAD_SIZE: usize = 3;

/// One Expedition, from assembling the squad onwards.
///
/// Every random decision of the run is drawn from its [SeededRandom],
/// so a run started with the same seed plays out the same way.
#[derive(Debug)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct Run {
    seed: u64,
    random: SeededRandom,
    squad: Vec<Unit>,
    /// The units the player can currently pick from. `None` once the squad is full.
    offer: Option<Vec<Unit>>,
}

impl Run {
    /// Starts a run with an empty squad and a first offer.
    pub fn start(seed: u64, definitions: UnitDefinitions) -> Result<Self, UnitGenerationError> {
        let mut random = SeededRandom::from_seed(seed);
        let offer = generate_offer(&mut random, definitions)?;

        Ok(Self {
            seed,
            random,
            squad: Vec::new(),
            offer: Some(offer),
        })
    }

    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The run's source of randomness, for everything that happens later in the run.
    pub fn random_mut(&mut self) -> &mut SeededRandom {
        &mut self.random
    }

    #[must_use]
    pub fn squad(&self) -> &[Unit] {
        &self.squad
    }

    /// The units the player can currently pick from, or `None` once the squad is full.
    #[must_use]
    pub fn offer(&self) -> Option<&[Unit]> {
        self.offer.as_deref()
    }

    #[must_use]
    pub fn is_squad_full(&self) -> bool {
        self.squad.len() >= STARTING_SQUAD_SIZE
    }

    /// Adds the offered unit at `index` to the squad and replaces the offer with new units,
    /// or removes it once the squad is full. A pick cannot be undone.
    ///
    /// Nothing changes if the pick fails.
    pub fn pick(&mut self, index: usize, definitions: UnitDefinitions) -> Result<(), PickError> {
        let Some(offer) = &self.offer else {
            return Err(PickError::NoOffer);
        };
        if index >= offer.len() {
            return Err(PickError::NotOffered { index });
        }

        let squad_full_after_pick = self.squad.len() + 1 >= STARTING_SQUAD_SIZE;
        let next_offer = if squad_full_after_pick {
            None
        } else {
            Some(generate_offer(&mut self.random, definitions).map_err(PickError::Generation)?)
        };

        let mut offer = std::mem::replace(&mut self.offer, next_offer).unwrap_or_default();
        self.squad.push(offer.swap_remove(index));
        Ok(())
    }
}

/// Why a unit could not be picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickError {
    /// The squad is full, so nothing is offered.
    NoOffer,
    /// The offer has no unit at this index.
    NotOffered { index: usize },
    /// The next offer could not be generated.
    Generation(UnitGenerationError),
}

impl Display for PickError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoOffer => write!(f, "no units are offered"),
            Self::NotOffered { index } => write!(f, "no unit is offered at index {index}"),
            Self::Generation(error) => write!(f, "the next offer could not be generated: {error}"),
        }
    }
}

impl std::error::Error for PickError {}

/// Generates [OFFER_SIZE] random units.
///
/// Units are independent of each other, so an offer may contain the same class and race twice,
/// and its units may share names with each other or with the squad.
fn generate_offer(
    random: &mut impl Random,
    definitions: UnitDefinitions,
) -> Result<Vec<Unit>, UnitGenerationError> {
    (0..OFFER_SIZE)
        .map(|_| generate_unit(random, definitions))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{OFFER_SIZE, PickError, Run, STARTING_SQUAD_SIZE, generate_offer};
    use crate::random::FixedRandom;
    use crate::unit_generation::test_fixtures::TestDefinitions;
    use pretty_assertions::assert_eq;

    fn start(seed: u64, definitions: &TestDefinitions) -> Run {
        Run::start(seed, definitions.as_unit_definitions()).unwrap()
    }

    fn names(run: &Run) -> Vec<String> {
        run.offer()
            .unwrap()
            .iter()
            .map(|unit| unit.name.clone())
            .collect()
    }

    #[test]
    fn same_seed_produces_same_offers() {
        let definitions = TestDefinitions::varied();
        let mut first = start(1234, &definitions);
        let mut second = start(1234, &definitions);

        for _ in 0..STARTING_SQUAD_SIZE - 1 {
            assert_eq!(first.offer(), second.offer());
            first.pick(0, definitions.as_unit_definitions()).unwrap();
            second.pick(0, definitions.as_unit_definitions()).unwrap();
        }
        assert_eq!(first.offer(), second.offer());
    }

    #[test]
    fn different_seeds_produce_different_offers() {
        let definitions = TestDefinitions::varied();

        // Not guaranteed for every pair of seeds, but for these.
        let first = start(1, &definitions);
        let second = start(2, &definitions);

        assert_ne!(first.offer(), second.offer());
    }

    #[test]
    fn run_keeps_its_seed() {
        let definitions = TestDefinitions::varied();

        assert_eq!(99, start(99, &definitions).seed());
    }

    #[test]
    fn run_starts_with_empty_squad_and_full_offer() {
        let definitions = TestDefinitions::varied();
        let run = start(5, &definitions);

        assert!(run.squad().is_empty());
        assert_eq!(OFFER_SIZE, run.offer().unwrap().len());
    }

    #[test]
    fn picking_a_unit_adds_it_to_the_squad_and_creates_a_new_offer() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);
        let picked = run.offer().unwrap()[1].clone();
        let old_offer = run.offer().unwrap().to_vec();

        run.pick(1, definitions.as_unit_definitions()).unwrap();

        assert_eq!(vec![picked], run.squad());
        assert_eq!(OFFER_SIZE, run.offer().unwrap().len());
        assert_ne!(old_offer, run.offer().unwrap());
    }

    #[test]
    fn no_offer_is_made_once_the_squad_is_full() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);

        for _ in 0..STARTING_SQUAD_SIZE {
            run.pick(0, definitions.as_unit_definitions()).unwrap();
        }

        assert!(run.is_squad_full());
        assert_eq!(STARTING_SQUAD_SIZE, run.squad().len());
        assert_eq!(None, run.offer());
    }

    #[test]
    fn picking_from_a_full_squad_is_rejected() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);
        for _ in 0..STARTING_SQUAD_SIZE {
            run.pick(0, definitions.as_unit_definitions()).unwrap();
        }

        let result = run.pick(0, definitions.as_unit_definitions());

        assert_eq!(Err(PickError::NoOffer), result);
        assert_eq!(STARTING_SQUAD_SIZE, run.squad().len());
    }

    #[test]
    fn picking_outside_the_offer_changes_nothing() {
        let definitions = TestDefinitions::varied();
        let mut run = start(5, &definitions);
        let offer = names(&run);

        let result = run.pick(OFFER_SIZE, definitions.as_unit_definitions());

        assert_eq!(Err(PickError::NotOffered { index: OFFER_SIZE }), result);
        assert!(run.squad().is_empty());
        assert_eq!(offer, names(&run));
    }

    #[test]
    fn offer_may_contain_the_same_class_race_and_name_twice() {
        let definitions = TestDefinitions::varied();
        let mut random = FixedRandom::new([0; 3 * OFFER_SIZE]);

        let offer = generate_offer(&mut random, definitions.as_unit_definitions()).unwrap();

        assert_eq!(offer[0], offer[1]);
        assert_eq!(offer[1], offer[2]);
    }
}
