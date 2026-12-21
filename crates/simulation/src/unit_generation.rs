use crate::{Definitions, Id, Random, Unit, UnitClass, UnitRace, Weapon};
use std::fmt::{Display, Formatter};

/// The definitions randomly generated humanoid units are made from.
#[derive(Debug, Clone, Copy)]
pub struct UnitDefinitions<'a> {
    pub classes: &'a Definitions<UnitClass>,
    pub races: &'a Definitions<UnitRace>,
    pub weapons: &'a Definitions<Weapon>,
}

/// Why no unit could be generated. Each case means the data files are incomplete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitGenerationError {
    NoClasses,
    NoRaces,
    /// The race has no names to give its units.
    NoNames(Id<UnitRace>),
    /// The class's starting weapon is not among the weapon definitions.
    UnknownStartingWeapon(Id<UnitClass>),
}

impl Display for UnitGenerationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoClasses => write!(f, "no unit classes are defined"),
            Self::NoRaces => write!(f, "no unit races are defined"),
            Self::NoNames(race) => write!(f, "race {race:?} has no names"),
            Self::UnknownStartingWeapon(class) => {
                write!(f, "the starting weapon of class {class:?} is not defined")
            }
        }
    }
}

impl std::error::Error for UnitGenerationError {}

/// Generates a humanoid unit with a random class, a random race and a random name from its race's list.
///
/// Every class and every race is equally likely.
pub fn generate_unit(
    random: &mut impl Random,
    definitions: UnitDefinitions,
) -> Result<Unit, UnitGenerationError> {
    let class_id = *random
        .choose(&sorted_ids(definitions.classes))
        .ok_or(UnitGenerationError::NoClasses)?;
    let race_id = *random
        .choose(&sorted_ids(definitions.races))
        .ok_or(UnitGenerationError::NoRaces)?;

    // Both ids were just taken from the definitions, so they exist.
    let class = definitions.classes.get(class_id).expect("class exists");
    let race = definitions.races.get(race_id).expect("race exists");

    let name = random
        .choose(&race.names)
        .ok_or(UnitGenerationError::NoNames(race_id))?
        .clone();

    Unit::new_humanoid(name, class_id, class, race_id, race, definitions.weapons)
        .ok_or(UnitGenerationError::UnknownStartingWeapon(class_id))
}

/// The ids of all definitions in a fixed order.
///
/// [Definitions] iterate in an order that changes between program runs,
/// which would make the same seed produce different units.
pub(crate) fn sorted_ids<T>(definitions: &Definitions<T>) -> Vec<Id<T>> {
    let mut ids: Vec<Id<T>> = definitions.iter().map(|(id, _)| id).collect();
    ids.sort();
    ids
}

#[cfg(test)]
pub(crate) mod test_fixtures {
    use crate::{BaseStats, Definitions, Id, StatGrowth, UnitClass, UnitRace, Weapon};

    fn stats(value: i32) -> BaseStats {
        BaseStats {
            health: value,
            mana: value,
            movement: 1,
            jump: 1,
            strength: value,
            speed: value,
        }
    }

    /// Every stat grows by 0 to `max`.
    fn growth(max: i32) -> StatGrowth {
        StatGrowth {
            min: BaseStats::default(),
            max: BaseStats {
                health: max,
                mana: max,
                movement: max as i8,
                jump: max as i8,
                strength: max,
                speed: max,
            },
        }
    }

    /// A class whose units grow by 0 to 1 per stat.
    pub(crate) fn class(name: &str) -> UnitClass {
        UnitClass {
            name: name.to_string(),
            description: String::new(),
            base_stats: stats(1),
            growth: growth(1),
            starting_weapon: Id::from_name("Sword"),
            starting_skills: Vec::new(),
        }
    }

    /// A race whose units grow by 0 to 2 per stat.
    pub(crate) fn race(name: &str, names: &[&str]) -> UnitRace {
        UnitRace {
            name: name.to_string(),
            description: String::new(),
            base_stats: stats(2),
            growth: growth(2),
            names: names.iter().map(ToString::to_string).collect(),
        }
    }

    /// Definitions the tests generate units from.
    pub(crate) struct TestDefinitions {
        pub(crate) classes: Definitions<UnitClass>,
        pub(crate) races: Definitions<UnitRace>,
        pub(crate) weapons: Definitions<Weapon>,
    }

    impl TestDefinitions {
        pub(crate) fn new(classes: &[&str], races: &[(&str, &[&str])]) -> Self {
            Self {
                classes: classes
                    .iter()
                    .map(|name| (Id::from_name(name), class(name)))
                    .collect(),
                races: races
                    .iter()
                    .map(|(name, names)| (Id::from_name(name), race(name, names)))
                    .collect(),
                weapons: Definitions::from_iter([(
                    Id::from_name("Sword"),
                    Weapon {
                        name: "Sword".to_string(),
                        description: String::new(),
                        base_stats: stats(3),
                        base_attack: 4,
                        basic_attack: Id::from_name("Melee Attack"),
                    },
                )]),
            }
        }

        /// Three classes and two races with several names each.
        pub(crate) fn varied() -> Self {
            Self::new(
                &["Archer", "Knight", "Mage"],
                &[
                    ("hooman", &["Alex", "Bob", "Carla"]),
                    ("birb", &["Tweety", "Pip", "Kiwi"]),
                ],
            )
        }

        pub(crate) fn as_unit_definitions(&self) -> super::UnitDefinitions<'_> {
            super::UnitDefinitions {
                classes: &self.classes,
                races: &self.races,
                weapons: &self.weapons,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_fixtures::TestDefinitions;
    use super::{UnitGenerationError, generate_unit};
    use crate::random::FixedRandom;
    use crate::{Id, UnitClass, UnitKind, UnitRace};
    use pretty_assertions::assert_eq;

    fn sorted<T>(names: &[&str]) -> Vec<Id<T>> {
        let mut ids: Vec<Id<T>> = names.iter().map(|name| Id::from_name(name)).collect();
        ids.sort();
        ids
    }

    #[test]
    fn generated_unit_has_drawn_class_race_and_name() {
        let definitions = TestDefinitions::varied();
        let classes: Vec<Id<UnitClass>> = sorted(&["Archer", "Knight", "Mage"]);
        let races: Vec<Id<UnitRace>> = sorted(&["hooman", "birb"]);
        let race_names = &definitions.races.get(races[1]).unwrap().names;

        let mut random = FixedRandom::new([2, 1, 1]);
        let unit = generate_unit(&mut random, definitions.as_unit_definitions()).unwrap();

        assert_eq!(race_names[1], unit.name);
        assert_eq!(
            UnitKind::Humanoid {
                class: classes[2],
                race: races[1],
                weapon: Id::from_name("Sword"),
            },
            unit.kind
        );
    }

    #[test]
    fn generated_unit_has_stats_of_class_race_and_weapon() {
        let definitions = TestDefinitions::varied();

        let mut random = FixedRandom::new([0, 0, 0]);
        let unit = generate_unit(&mut random, definitions.as_unit_definitions()).unwrap();

        // Class 1, race 2 and weapon 3.
        assert_eq!(6, unit.stats.max_health);
    }

    #[test]
    fn no_unit_without_classes() {
        let definitions = TestDefinitions::new(&[], &[("hooman", &["Alex"])]);

        let result = generate_unit(
            &mut FixedRandom::new([0, 0, 0]),
            definitions.as_unit_definitions(),
        );

        assert_eq!(Some(UnitGenerationError::NoClasses), result.err());
    }

    #[test]
    fn no_unit_without_races() {
        let definitions = TestDefinitions::new(&["Archer"], &[]);

        let result = generate_unit(
            &mut FixedRandom::new([0, 0, 0]),
            definitions.as_unit_definitions(),
        );

        assert_eq!(Some(UnitGenerationError::NoRaces), result.err());
    }

    #[test]
    fn no_unit_when_race_has_no_names() {
        let definitions = TestDefinitions::new(&["Archer"], &[("hooman", &[])]);

        let result = generate_unit(
            &mut FixedRandom::new([0, 0, 0]),
            definitions.as_unit_definitions(),
        );

        assert_eq!(
            Some(UnitGenerationError::NoNames(Id::from_name("hooman"))),
            result.err()
        );
    }

    #[test]
    fn no_unit_when_starting_weapon_is_unknown() {
        let mut definitions = TestDefinitions::new(&["Archer"], &[("hooman", &["Alex"])]);
        definitions.weapons = Default::default();

        let result = generate_unit(
            &mut FixedRandom::new([0, 0, 0]),
            definitions.as_unit_definitions(),
        );

        assert_eq!(
            Some(UnitGenerationError::UnknownStartingWeapon(Id::from_name(
                "Archer"
            ))),
            result.err()
        );
    }
}
