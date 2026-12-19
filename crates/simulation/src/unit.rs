use crate::{Id, Monster, UnitClass, UnitRace, UnitStats};

pub struct Unit {
    pub name: String,
    pub kind: UnitKind,
    pub level: u8,
    pub experience: u8,
    pub current_health: u32,
    pub stats: UnitStats,
}

/// What a unit is made of: a class and race combination, or a monster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Humanoid {
        class: Id<UnitClass>,
        race: Id<UnitRace>,
    },
    Monster(Id<Monster>),
}

impl Unit {
    /// Creates a humanoid unit. Its stats are the sum of the class and race stats.
    #[must_use]
    pub fn new_humanoid(
        name: String,
        class_id: Id<UnitClass>,
        class: &UnitClass,
        race_id: Id<UnitRace>,
        race: &UnitRace,
    ) -> Self {
        let kind = UnitKind::Humanoid {
            class: class_id,
            race: race_id,
        };

        Self::new(name, kind, (class.base_stats + race.base_stats).into())
    }

    /// Creates a monster unit, named after its monster and with the monster's stats.
    #[must_use]
    pub fn new_monster(monster_id: Id<Monster>, monster: &Monster) -> Self {
        Self::new(
            monster.name.clone(),
            UnitKind::Monster(monster_id),
            monster.base_stats.into(),
        )
    }

    fn new(name: String, kind: UnitKind, stats: UnitStats) -> Self {
        Self {
            name,
            kind,
            level: 1,
            experience: 0,
            current_health: stats.max_health,
            stats,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Unit, UnitKind};
    use crate::{BaseStats, Id, Monster, UnitClass, UnitRace, UnitStats};
    use pretty_assertions::assert_eq;

    fn stats(
        health: i32,
        mana: i32,
        movement: i8,
        jump: i8,
        strength: i32,
        speed: i32,
    ) -> BaseStats {
        BaseStats {
            health,
            mana,
            movement,
            jump,
            strength,
            speed,
        }
    }

    fn archer() -> UnitClass {
        UnitClass {
            name: "Archer".to_string(),
            description: String::new(),
            base_stats: stats(1, 2, 3, 4, 5, 6),
        }
    }

    fn hooman() -> UnitRace {
        UnitRace {
            name: "hooman".to_string(),
            description: String::new(),
            base_stats: stats(10, 20, 30, 40, 50, 60),
            names: vec!["Bob".to_string()],
        }
    }

    fn slime() -> Monster {
        Monster {
            name: "Slime".to_string(),
            description: String::new(),
            base_stats: stats(7, 8, 2, 1, 3, 9),
        }
    }

    fn humanoid() -> Unit {
        Unit::new_humanoid(
            "Bob".to_string(),
            Id::from_name("Archer"),
            &archer(),
            Id::from_name("hooman"),
            &hooman(),
        )
    }

    #[test]
    fn humanoid_stats_are_sum_of_class_and_race_stats() {
        let unit = humanoid();

        assert_eq!(UnitStats::from(stats(11, 22, 33, 44, 55, 66)), unit.stats);
    }

    #[test]
    fn humanoid_keeps_name_class_and_race() {
        let unit = humanoid();

        assert_eq!("Bob", unit.name);
        assert_eq!(
            UnitKind::Humanoid {
                class: Id::from_name("Archer"),
                race: Id::from_name("hooman"),
            },
            unit.kind
        );
    }

    #[test]
    fn monster_stats_are_monster_stats() {
        let unit = Unit::new_monster(Id::from_name("Slime"), &slime());

        assert_eq!(UnitStats::from(slime().base_stats), unit.stats);
    }

    #[test]
    fn monster_is_named_after_its_monster() {
        let unit = Unit::new_monster(Id::from_name("Slime"), &slime());

        assert_eq!("Slime", unit.name);
        assert_eq!(UnitKind::Monster(Id::from_name("Slime")), unit.kind);
    }

    #[test]
    fn new_humanoid_starts_at_full_health() {
        let unit = humanoid();

        assert_eq!(unit.stats.max_health, unit.current_health);
    }

    #[test]
    fn new_monster_starts_at_full_health() {
        let unit = Unit::new_monster(Id::from_name("Slime"), &slime());

        assert_eq!(unit.stats.max_health, unit.current_health);
    }

    #[test]
    fn new_unit_starts_at_level_one_without_experience() {
        let unit = humanoid();

        assert_eq!(1, unit.level);
        assert_eq!(0, unit.experience);
    }
}
