use crate::{Definitions, Id, Monster, Skill, UnitClass, UnitRace, UnitStats, Weapon};

#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub name: String,
    pub kind: UnitKind,
    pub level: u32,
    /// Experience towards the next level, see [crate::EXPERIENCE_PER_LEVEL].
    pub experience: u32,
    pub current_health: u32,
    /// The unit's own stats. In battle, status effects change them: rules there read
    /// [BattleUnit::stats](crate::BattleUnit::stats) instead.
    pub stats: UnitStats,
    /// The base attack of the unit's weapon, or of the monster itself.
    pub base_attack: u32,
    pub skills: Vec<Id<Skill>>,
}

/// What a unit is made of: a class and race combination wielding a weapon, or a monster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Humanoid {
        class: Id<UnitClass>,
        race: Id<UnitRace>,
        /// For now, a humanoid's weapon is its class's starting weapon and cannot be changed.
        weapon: Id<Weapon>,
    },
    Monster(Id<Monster>),
}

impl Unit {
    /// Creates a humanoid unit wielding its class's starting weapon.
    ///
    /// Its stats are the sum of the class, race and weapon stats.
    /// Its skills are the weapon's basic attack, followed by the class's starting skills.
    ///
    /// Returns `None` if the class's starting weapon is not among `weapons`.
    #[must_use]
    pub fn new_humanoid(
        name: String,
        class_id: Id<UnitClass>,
        class: &UnitClass,
        race_id: Id<UnitRace>,
        race: &UnitRace,
        weapons: &Definitions<Weapon>,
    ) -> Option<Self> {
        let weapon_id = class.starting_weapon;
        let weapon = weapons.get(weapon_id)?;

        let kind = UnitKind::Humanoid {
            class: class_id,
            race: race_id,
            weapon: weapon_id,
        };

        let stats = class.base_stats + race.base_stats + weapon.base_stats;

        let mut skills = vec![weapon.basic_attack];
        skills.extend(class.starting_skills.iter().copied());

        Some(Self::new(
            name,
            kind,
            stats.into(),
            weapon.base_attack,
            skills,
        ))
    }

    /// Creates a monster unit, named after its monster and with the monster's stats and skills.
    #[must_use]
    pub fn new_monster(monster_id: Id<Monster>, monster: &Monster) -> Self {
        Self::new(
            monster.name.clone(),
            UnitKind::Monster(monster_id),
            monster.base_stats.into(),
            monster.base_attack,
            monster.skills.clone(),
        )
    }

    fn new(
        name: String,
        kind: UnitKind,
        stats: UnitStats,
        base_attack: u32,
        skills: Vec<Id<Skill>>,
    ) -> Self {
        Self {
            name,
            kind,
            level: 1,
            experience: 0,
            current_health: stats.max_health,
            stats,
            base_attack,
            skills,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Unit, UnitKind};
    use crate::{
        BaseStats, Definitions, Id, Monster, Skill, StatGrowth, UnitClass, UnitRace, UnitStats,
        Weapon,
    };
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

    fn zero_stats() -> BaseStats {
        stats(0, 0, 0, 0, 0, 0)
    }

    fn archer() -> UnitClass {
        UnitClass {
            name: "Archer".to_string(),
            description: String::new(),
            base_stats: stats(1, 2, 3, 4, 5, 6),
            growth: StatGrowth::default(),
            starting_weapon: Id::from_name("Bow"),
            starting_skills: vec![Id::from_name("Aim")],
        }
    }

    fn hooman() -> UnitRace {
        UnitRace {
            name: "hooman".to_string(),
            description: String::new(),
            base_stats: stats(10, 20, 30, 40, 50, 60),
            growth: StatGrowth::default(),
            names: vec!["Bob".to_string()],
        }
    }

    fn weapons() -> Definitions<Weapon> {
        Definitions::from_iter([(
            Id::from_name("Bow"),
            Weapon {
                name: "Bow".to_string(),
                description: String::new(),
                base_stats: stats(100, 0, 0, 0, 7, 0),
                base_attack: 5,
                basic_attack: Id::<Skill>::from_name("Ranged Attack"),
            },
        )])
    }

    fn slime() -> Monster {
        Monster {
            name: "Slime".to_string(),
            description: String::new(),
            base_stats: stats(7, 8, 2, 1, 3, 9),
            growth: StatGrowth::default(),
            threat: crate::Threat::default(),
            base_attack: 1,
            skills: vec![Id::from_name("Melee Attack")],
        }
    }

    fn humanoid() -> Unit {
        Unit::new_humanoid(
            "Bob".to_string(),
            Id::from_name("Archer"),
            &archer(),
            Id::from_name("hooman"),
            &hooman(),
            &weapons(),
        )
        .unwrap()
    }

    #[test]
    fn humanoid_stats_are_sum_of_class_race_and_weapon_stats() {
        let unit = humanoid();

        assert_eq!(UnitStats::from(stats(111, 22, 33, 44, 62, 66)), unit.stats);
    }

    #[test]
    fn humanoid_keeps_name_class_race_and_weapon() {
        let unit = humanoid();

        assert_eq!("Bob", unit.name);
        assert_eq!(
            UnitKind::Humanoid {
                class: Id::from_name("Archer"),
                race: Id::from_name("hooman"),
                weapon: Id::from_name("Bow"),
            },
            unit.kind
        );
    }

    #[test]
    fn humanoid_takes_base_attack_from_weapon() {
        assert_eq!(5, humanoid().base_attack);
    }

    #[test]
    fn humanoid_skills_are_weapon_basic_attack_then_class_skills() {
        assert_eq!(
            vec![Id::from_name("Ranged Attack"), Id::from_name("Aim")],
            humanoid().skills
        );
    }

    #[test]
    fn humanoid_without_known_starting_weapon_is_not_created() {
        let class = UnitClass {
            starting_weapon: Id::from_name("Unknown"),
            base_stats: zero_stats(),
            growth: StatGrowth::default(),
            ..archer()
        };

        let unit = Unit::new_humanoid(
            "Bob".to_string(),
            Id::from_name("Archer"),
            &class,
            Id::from_name("hooman"),
            &hooman(),
            &weapons(),
        );

        assert!(unit.is_none());
    }

    #[test]
    fn monster_stats_are_monster_stats() {
        let unit = Unit::new_monster(Id::from_name("Slime"), &slime());

        assert_eq!(UnitStats::from(slime().base_stats), unit.stats);
    }

    #[test]
    fn monster_takes_skills_and_base_attack_from_monster() {
        let unit = Unit::new_monster(Id::from_name("Slime"), &slime());

        assert_eq!(1, unit.base_attack);
        assert_eq!(vec![Id::from_name("Melee Attack")], unit.skills);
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
