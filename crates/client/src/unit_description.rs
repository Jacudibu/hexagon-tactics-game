//! Texts describing units, shared by the screens that show them.

use simulation::{
    BattleUnit, Definitions, EXPERIENCE_PER_LEVEL, LevelUp, Skill, StatusEffect, Unit, UnitClass,
    UnitKind, UnitRace, UnitStats, Weapon,
};

/// The text on a unit's card: its name, what it is, its level and its stats.
pub(crate) fn describe_unit(
    unit: &Unit,
    classes: &Definitions<UnitClass>,
    races: &Definitions<UnitRace>,
) -> String {
    let stats = &unit.stats;
    let kind = describe_kind(unit, classes, races);
    let level = describe_level(unit.level, unit.experience);
    let stats = describe_stats(stats, &stats.max_health.to_string());

    format!("{}\n{kind}\n{level}\n\n{stats}", unit.name)
}

/// A unit's level and its experience towards the next one.
pub(crate) fn describe_level(level: u32, experience: u32) -> String {
    format!("Level {level}, {experience}/{EXPERIENCE_PER_LEVEL} experience")
}

/// How much a unit's stats grew with a level-up, three stats to a line. Stats that did not grow are left
/// out.
pub(crate) fn describe_level_up(level_up: &LevelUp) -> String {
    let increases = level_up.stat_increases;
    let stats = [
        ("Health", increases.health),
        ("Mana", increases.mana),
        ("Movement", increases.movement.into()),
        ("Jump", increases.jump.into()),
        ("Strength", increases.strength),
        ("Speed", increases.speed),
    ];
    let grown: Vec<String> = stats
        .iter()
        .filter(|(_, increase)| *increase != 0)
        .map(|(name, increase)| format!("{name} {increase:+}"))
        .collect();
    if grown.is_empty() {
        return "No stat increases".to_string();
    }
    let lines: Vec<String> = grown.chunks(3).map(|line| line.join(", ")).collect();
    lines.join("\n")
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

/// A unit's stats in battle, changed by its status effects, with its current and maximum health.
pub(crate) fn describe_battle_stats(unit: &BattleUnit) -> String {
    let stats = unit.stats();
    let health = format!("{}/{}", unit.unit.current_health, stats.max_health);
    describe_stats(&stats, &health)
}

/// A unit's active status effects, each with the turns and charges it has left, or `None` if it has
/// none.
pub(crate) fn describe_status_effects(
    unit: &BattleUnit,
    status_effects: &Definitions<StatusEffect>,
) -> Option<String> {
    if unit.status_effects().is_empty() {
        return None;
    }
    let lines: Vec<String> = unit
        .status_effects()
        .iter()
        .map(|effect| {
            let name = status_effects
                .get(effect.status_effect)
                .map_or("?", |definition| definition.name.as_str());
            let charges = plural(effect.charges.into(), "charge", "charges");
            match effect.turns_left {
                Some(turns) => {
                    let turns = plural(turns.into(), "turn", "turns");
                    format!("{name}: {turns} left, {charges}")
                }
                None => format!("{name}: {charges}"),
            }
        })
        .collect();
    Some(format!("Status effects\n{}", lines.join("\n")))
}

fn plural(count: u32, one: &str, many: &str) -> String {
    if count == 1 {
        format!("{count} {one}")
    } else {
        format!("{count} {many}")
    }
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
    use super::{
        describe_attacks, describe_battle_stats, describe_level, describe_level_up,
        describe_status_effects, describe_unit,
    };
    use simulation::{
        BaseStats, Battle, Definitions, Hex, HexagonalMap, Id, LevelUp, Monster, Skill,
        SkillDefinitions, SkillEffect, SpawnTiles, StatGrowth, StatusEffect, TargetShape, TileData,
        Unit, UnitClass, UnitRace, Weapon,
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
                growth: StatGrowth::default(),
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
                growth: StatGrowth::default(),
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
                effects: vec![SkillEffect::Damage { percent: 100 }],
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
                growth: StatGrowth::default(),
                threat: simulation::Threat::default(),
                base_attack: 1,
                skills: vec![Id::from_name("Melee Attack")],
            },
        )
    }

    #[test]
    fn unit_description_shows_name_class_race_and_stats() {
        assert_eq!(
            "Pip\nMage, birb\nLevel 1, 0/100 experience\n\nHealth 15\nMana 0\nMovement 3\nJump 3\nStrength 0\nSpeed 5",
            describe_unit(&mage(), &classes(), &races())
        );
    }

    #[test]
    fn level_shows_the_experience_towards_the_next_level() {
        assert_eq!("Level 3, 20/100 experience", describe_level(3, 20));
    }

    #[test]
    fn level_up_lists_the_stats_that_grew() {
        let level_up = LevelUp {
            level: 4,
            stat_increases: BaseStats {
                health: 2,
                speed: 1,
                ..BaseStats::default()
            },
        };

        assert_eq!("Health +2, Speed +1", describe_level_up(&level_up));
    }

    #[test]
    fn level_up_without_growth_says_so() {
        let level_up = LevelUp {
            level: 2,
            stat_increases: BaseStats::default(),
        };

        assert_eq!("No stat increases", describe_level_up(&level_up));
    }

    #[test]
    fn level_up_puts_three_stats_on_a_line() {
        let level_up = LevelUp {
            level: 2,
            stat_increases: BaseStats {
                health: 1,
                mana: 2,
                movement: 3,
                jump: 1,
                strength: 2,
                speed: 3,
            },
        };

        assert_eq!(
            "Health +1, Mana +2, Movement +3\nJump +1, Strength +2, Speed +3",
            describe_level_up(&level_up)
        );
    }

    /// The squad unit `unit` in a started battle, which knows [haste], with a slime far away.
    fn battle_with(unit: Unit) -> Battle {
        let mut map = battle_map();
        // The one slime stands on one of these.
        let enemy_tiles = vec![Hex::new(0, 3), Hex::new(1, 2), Hex::new(-1, 3)];
        map.spawn_positions = vec![SpawnTiles::new(vec![Hex::new(0, 0)], enemy_tiles).unwrap()];
        let slime = Id::from_name("Slime");
        let monsters = Definitions::from_iter([(
            slime,
            Monster {
                name: "Slime".to_string(),
                description: String::new(),
                base_stats: stats(1, 1),
                growth: StatGrowth::default(),
                threat: simulation::Threat {
                    base: 1,
                    per_level: 0,
                },
                base_attack: 1,
                skills: Vec::new(),
            },
        )]);
        let encounters = Definitions::from_iter([(
            Id::from_name("Slime"),
            simulation::Encounter {
                name: "Slime".to_string(),
                description: String::new(),
                min_budget: 0,
                max_budget: None,
                max_level_spread: 0,
                enemies: vec![simulation::EncounterEnemy {
                    monster: slime,
                    min_count: 1,
                    max_count: 1,
                }],
            },
        )]);
        let mut unit = unit;
        unit.skills.push(Id::from_name("Haste"));
        let mut battle = Battle::start(
            &map,
            &[unit],
            simulation::FIRST_BATTLE_THREAT_BUDGET,
            simulation::EnemyDefinitions {
                encounters: &encounters,
                monsters: &monsters,
            },
            &mut simulation::SeededRandom::from_seed(1),
        )
        .unwrap();
        let (squad_unit, _) = battle.unplaced_squad_units().next().unwrap();
        battle.place(squad_unit, Hex::new(0, 0)).unwrap();
        battle.start_turns().unwrap();
        battle
    }

    /// A self buff doubling speed for 2 turns, and focus, which has 2 charges and no time limit.
    fn haste() -> (Definitions<Skill>, Definitions<StatusEffect>) {
        let effect = |name: &str, speed, charges| {
            (
                Id::from_name(name),
                StatusEffect {
                    name: name.to_string(),
                    description: String::new(),
                    modifiers: simulation::Modifiers {
                        percent: BaseStats {
                            speed,
                            ..BaseStats::default()
                        },
                        ..simulation::Modifiers::default()
                    },
                    charges,
                    consumed_by: Vec::new(),
                    broken_by: Vec::new(),
                },
            )
        };
        let (id, mut skill) = skill("Haste", 0, 0);
        skill.can_target_self = true;
        skill.can_target_enemies = false;
        skill.effects = vec![
            SkillEffect::ApplyStatusEffect {
                status_effect: Id::from_name("Haste"),
                duration: Some(2),
            },
            SkillEffect::ApplyStatusEffect {
                status_effect: Id::from_name("Focus"),
                duration: None,
            },
        ];
        (
            Definitions::from_iter([(id, skill)]),
            Definitions::from_iter([effect("Haste", 100, 1), effect("Focus", 0, 2)]),
        )
    }

    /// The squad unit of [battle_with] `unit` after using haste.
    fn hasted(unit: Unit) -> (Battle, Definitions<StatusEffect>) {
        let mut battle = battle_with(unit);
        let (skills, status_effects) = haste();
        let active = battle.active_turn().unwrap().unit;
        battle
            .use_skill(
                &battle_map(),
                active,
                Id::from_name("Haste"),
                SkillDefinitions {
                    skills: &skills,
                    status_effects: &status_effects,
                },
                Hex::new(0, 0),
            )
            .unwrap();
        (battle, status_effects)
    }

    fn battle_map() -> simulation::GameMap {
        simulation::GameMap {
            radius: 3,
            tiles: HexagonalMap::new(Hex::ZERO, 3, |_| TileData {
                height: 1,
                surface: Id::from_name("Grass"),
                fluid: None,
            }),
            spawn_positions: Vec::new(),
        }
    }

    fn squad_unit(battle: &Battle) -> &simulation::BattleUnit {
        battle
            .units()
            .find(|(_, unit)| unit.team == simulation::TeamId::Player)
            .unwrap()
            .1
    }

    #[test]
    fn battle_stats_show_current_and_max_health() {
        let mut unit = mage();
        unit.current_health = 7;
        let battle = battle_with(unit);

        assert_eq!(
            "Health 7/15\nMana 0\nMovement 3\nJump 3\nStrength 0\nSpeed 5",
            describe_battle_stats(squad_unit(&battle))
        );
    }

    #[test]
    fn battle_stats_include_status_effects() {
        let (battle, _) = hasted(mage());

        assert_eq!(
            "Health 15/15\nMana 0\nMovement 3\nJump 3\nStrength 0\nSpeed 10",
            describe_battle_stats(squad_unit(&battle))
        );
    }

    #[test]
    fn status_effects_show_their_turns_and_charges_left() {
        let (battle, status_effects) = hasted(mage());

        assert_eq!(
            Some("Status effects\nHaste: 2 turns left, 1 charge\nFocus: 2 charges".to_string()),
            describe_status_effects(squad_unit(&battle), &status_effects)
        );
    }

    #[test]
    fn a_unit_without_status_effects_shows_none() {
        let battle = battle_with(mage());

        assert_eq!(
            None,
            describe_status_effects(squad_unit(&battle), &haste().1)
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
