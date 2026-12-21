//! Texts describing units, shared by the screens that show them.

use simulation::{Definitions, Unit, UnitClass, UnitKind, UnitRace};

/// The text on a unit's card: its name, what it is and its stats.
pub(crate) fn describe_unit(
    unit: &Unit,
    classes: &Definitions<UnitClass>,
    races: &Definitions<UnitRace>,
) -> String {
    let stats = &unit.stats;
    let kind = describe_kind(unit, classes, races);

    format!(
        "{}\n{kind}\n\nHealth {}\nMana {}\nMovement {}\nJump {}\nStrength {}\nSpeed {}",
        unit.name,
        stats.max_health,
        stats.max_mana,
        stats.movement,
        stats.jump,
        stats.strength,
        stats.speed,
    )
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

#[cfg(test)]
mod tests {
    use super::describe_unit;
    use simulation::{BaseStats, Definitions, Id, Unit, UnitClass, UnitRace, Weapon};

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

    #[test]
    fn unit_description_shows_name_class_race_and_stats() {
        let classes = Definitions::from_iter([(
            Id::from_name("Knight"),
            UnitClass {
                name: "Knight".to_string(),
                description: String::new(),
                base_stats: stats(10, 2),
                starting_weapon: Id::from_name("Sword"),
                starting_skills: Vec::new(),
            },
        )]);
        let races = Definitions::from_iter([(
            Id::from_name("birb"),
            UnitRace {
                name: "birb".to_string(),
                description: String::new(),
                base_stats: stats(5, 3),
                names: Vec::new(),
            },
        )]);
        let weapons = Definitions::from_iter([(
            Id::from_name("Sword"),
            Weapon {
                name: "Sword".to_string(),
                description: String::new(),
                base_stats: stats(0, 0),
                base_attack: 1,
                basic_attack: Id::from_name("Melee Attack"),
            },
        )]);
        let unit = Unit::new_humanoid(
            "Pip".to_string(),
            Id::from_name("Knight"),
            classes.get(Id::from_name("Knight")).unwrap(),
            Id::from_name("birb"),
            races.get(Id::from_name("birb")).unwrap(),
            &weapons,
        )
        .unwrap();

        assert_eq!(
            "Pip\nKnight, birb\n\nHealth 15\nMana 0\nMovement 3\nJump 3\nStrength 0\nSpeed 5",
            describe_unit(&unit, &classes, &races)
        );
    }
}
