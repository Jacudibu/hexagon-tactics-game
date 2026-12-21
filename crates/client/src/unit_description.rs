//! Texts describing units, shared by the screens that show them.

use simulation::{Definitions, Skill, Unit, UnitClass, UnitKind, UnitRace, UnitStats, Weapon};

/// The text on a unit's card: its name, what it is and its stats.
pub(crate) fn describe_unit(
    unit: &Unit,
    classes: &Definitions<UnitClass>,
    races: &Definitions<UnitRace>,
) -> String {
    let stats = &unit.stats;
    let kind = describe_kind(unit, classes, races);
    let stats = describe_stats(stats, &stats.max_health.to_string());

    format!("{}\n{kind}\n\n{stats}", unit.name)
}

/// What a unit is: its class and race, or that it is a monster.
pub(crate) fn describe_kind(
    unit: &Unit,
    classes: &Definitions<UnitClass>,
    races: &Definitions<UnitRace>,
) -> String {
    match unit.kind {
        UnitKind::Humanoid { class, race, .. } => {
            let class = classes.get(class).map_or("?", |class| class.name.as_str());
            let race = races.get(race).map_or("?", |race| race.name.as_str());
            format!("{class}, {race}")
        }
        UnitKind::Monster(_) => "Monster".to_string(),
    }
}

/// A unit's stats in battle, with its current and maximum health.
pub(crate) fn describe_battle_stats(unit: &Unit) -> String {
    let health = format!("{}/{}", unit.current_health, unit.stats.max_health);
    describe_stats(&unit.stats, &health)
}

fn describe_stats(stats: &UnitStats, health: &str) -> String {
    format!(
        "Health {health}\nMana {}\nMovement {}\nJump {}\nStrength {}\nSpeed {}",
        stats.max_mana, stats.movement, stats.jump, stats.strength, stats.speed,
    )
}

/// What a unit attacks with: its weapon, or a monster's own base attack, and its skills.
pub(crate) fn describe_attacks(
    unit: &Unit,
    weapons: &Definitions<Weapon>,
    skills: &Definitions<Skill>,
) -> String {
    let attack = match unit.kind {
        UnitKind::Humanoid { weapon, .. } => {
            let weapon = weapons
                .get(weapon)
                .map_or("?", |weapon| weapon.name.as_str());
            format!("Weapon\n{weapon}, base attack {}", unit.base_attack)
        }
        UnitKind::Monster(_) => format!("Base attack {}", unit.base_attack),
    };

    let skills: Vec<String> = unit
        .skills
        .iter()
        .map(|id| {
            skills.get(*id).map_or_else(
                || "?".to_string(),
                |skill| {
                    format!(
                        "{}, {} AP, {}",
                        skill.name,
                        skill.ap_cost,
                        describe_range(skill.min_range, skill.max_range)
                    )
                },
            )
        })
        .collect();

    format!("{attack}\n\nSkills\n{}", skills.join("\n"))
}

fn describe_range(min: u8, max: u8) -> String {
    if min == max {
        format!("range {min}")
    } else {
        format!("range {min} to {max}")
    }
}

#[cfg(test)]
mod tests {
    use super::{describe_attacks, describe_battle_stats, describe_unit};
    use simulation::{
        BaseStats, Definitions, Id, Monster, Skill, TargetShape, Unit, UnitClass, UnitRace, Weapon,
    };

    fn stats(health: i32, speed: i32) -> BaseStats {
        BaseStats {
            health,
            mana: 0,
            movement: 1,
            jump: 1,
            strength: 0,
            speed,
        }
    }

    fn classes() -> Definitions<UnitClass> {
        Definitions::from_iter([(
            Id::from_name("Mage"),
            UnitClass {
                name: "Mage".to_string(),
                description: String::new(),
                base_stats: stats(10, 2),
                starting_weapon: Id::from_name("Staff"),
                starting_skills: vec![Id::from_name("Fireball")],
            },
        )])
    }

    fn races() -> Definitions<UnitRace> {
        Definitions::from_iter([(
            Id::from_name("birb"),
            UnitRace {
                name: "birb".to_string(),
                description: String::new(),
                base_stats: stats(5, 3),
                names: Vec::new(),
            },
        )])
    }

    fn weapons() -> Definitions<Weapon> {
        Definitions::from_iter([(
            Id::from_name("Staff"),
            Weapon {
                name: "Staff".to_string(),
                description: String::new(),
                base_stats: stats(0, 0),
                base_attack: 5,
                basic_attack: Id::from_name("Melee Attack"),
            },
        )])
    }

    fn skill(name: &str, min_range: u8, max_range: u8) -> (Id<Skill>, Skill) {
        (
            Id::from_name(name),
            Skill {
                name: name.to_string(),
                description: String::new(),
                ap_cost: 2,
                min_range,
                max_range,
                can_target_enemies: true,
                can_target_allies: false,
                can_target_self: false,
                target_shape: TargetShape::Tile,
                damage_percent: 100,
            },
        )
    }

    fn skills() -> Definitions<Skill> {
        Definitions::from_iter([skill("Melee Attack", 1, 1), skill("Fireball", 1, 3)])
    }

    fn mage() -> Unit {
        let classes = classes();
        let races = races();
        Unit::new_humanoid(
            "Pip".to_string(),
            Id::from_name("Mage"),
            classes.get(Id::from_name("Mage")).unwrap(),
            Id::from_name("birb"),
            races.get(Id::from_name("birb")).unwrap(),
            &weapons(),
        )
        .unwrap()
    }

    fn slime() -> Unit {
        Unit::new_monster(
            Id::from_name("Slime"),
            &Monster {
                name: "Slime".to_string(),
                description: String::new(),
                base_stats: stats(1, 1),
                base_attack: 1,
                skills: vec![Id::from_name("Melee Attack")],
            },
        )
    }

    #[test]
    fn unit_description_shows_name_class_race_and_stats() {
        assert_eq!(
            "Pip\nMage, birb\n\nHealth 15\nMana 0\nMovement 3\nJump 3\nStrength 0\nSpeed 5",
            describe_unit(&mage(), &classes(), &races())
        );
    }

    #[test]
    fn battle_stats_show_current_and_max_health() {
        let mut unit = mage();
        unit.current_health = 7;

        assert_eq!(
            "Health 7/15\nMana 0\nMovement 3\nJump 3\nStrength 0\nSpeed 5",
            describe_battle_stats(&unit)
        );
    }

    #[test]
    fn attacks_of_a_humanoid_show_weapon_and_skills_with_ap_cost_and_range() {
        assert_eq!(
            "Weapon\nStaff, base attack 5\n\nSkills\nMelee Attack, 2 AP, range 1\nFireball, 2 AP, range 1 to 3",
            describe_attacks(&mage(), &weapons(), &skills())
        );
    }

    #[test]
    fn attacks_of_a_monster_show_its_base_attack_and_skills() {
        assert_eq!(
            "Base attack 1\n\nSkills\nMelee Attack, 2 AP, range 1",
            describe_attacks(&slime(), &weapons(), &skills())
        );
    }
}
