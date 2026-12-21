//! Loads the data files from disk.
//!
//! What things do is handed to the rules as [simulation::Definitions].
//! Visuals, such as materials, stay here.

use bevy::app::App;
use bevy::prelude::{AppExtStates, Plugin};
use leafwing_manifest::plugin::{ManifestPlugin, RegisterManifest};

mod encounter;
mod fluid;
mod manifests;
mod monster;
mod skill;
mod status_effect;
mod tile_surface;
mod unit_class;
mod unit_race;
mod unit_visuals;
mod weapon;

use leafwing_manifest::asset_state::SimpleAssetState;

pub use encounter::EncounterManifest;
pub use fluid::{FluidDataManifest, FluidVisuals};
pub use manifests::{AllDataManifests, UnitDataManifests};
pub use monster::MonsterManifest;
pub use skill::SkillManifest;
pub use status_effect::StatusEffectManifest;
pub use tile_surface::{TileSurfaceDataManifest, TileSurfaceVisuals};
pub use unit_class::UnitClassManifest;
pub use unit_race::UnitRaceManifest;
pub use unit_visuals::{SpriteVisuals, UnitVisuals};
pub use weapon::WeaponManifest;

pub struct DataPlugin;
impl Plugin for DataPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<SimpleAssetState>();
        app.add_plugins(ManifestPlugin::<SimpleAssetState>::default());
        app.register_manifest::<SkillManifest>("data/skills.ron");
        app.register_manifest::<StatusEffectManifest>("data/status_effects.ron");
        app.register_manifest::<WeaponManifest>("data/weapons.ron");
        app.register_manifest::<UnitClassManifest>("data/classes.ron");
        app.register_manifest::<UnitRaceManifest>("data/races.ron");
        app.register_manifest::<MonsterManifest>("data/monsters.ron");
        app.register_manifest::<EncounterManifest>("data/encounters.ron");
        app.register_manifest::<TileSurfaceDataManifest>("data/tile_surfaces.ron");
        app.register_manifest::<FluidDataManifest>("data/fluids.ron");
    }
}

#[cfg(test)]
mod tests {
    use super::DataPlugin;
    use bevy::log::LogPlugin;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;

    #[test]
    fn plugin_smoke_test() {
        let mut app = App::default();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            LogPlugin::default(),
            StatesPlugin,
        ));
        app.add_plugins(DataPlugin);

        app.update();
    }

    use super::{
        EncounterManifest, MonsterManifest, SkillManifest, StatusEffectManifest, UnitClassManifest,
        UnitRaceManifest, WeaponManifest,
    };
    use leafwing_manifest::manifest::Manifest;
    use simulation::{Id, Unit, UnitKind};

    /// A world with what converting the manifests needs to load sprites.
    fn asset_world() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            ImagePlugin::default(),
        ));
        app.init_asset::<crate::sprite_material::SpriteMaterial>();
        app
    }

    /// Reads a file from `assets/data` and converts it the same way the game does.
    fn load<M: Manifest>(file_name: &str) -> M {
        let path = format!(
            "{}/../../assets/data/{file_name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
        let raw: M::RawManifest =
            ron::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
        M::from_raw_manifest(raw, asset_world().world_mut())
            .unwrap_or_else(|error| panic!("{path}: {error:?}"))
    }

    struct UnitData {
        skills: SkillManifest,
        status_effects: StatusEffectManifest,
        weapons: WeaponManifest,
        classes: UnitClassManifest,
        races: UnitRaceManifest,
        monsters: MonsterManifest,
    }

    fn load_unit_data() -> UnitData {
        UnitData {
            skills: load("skills.ron"),
            status_effects: load("status_effects.ron"),
            weapons: load("weapons.ron"),
            classes: load("classes.ron"),
            races: load("races.ron"),
            monsters: load("monsters.ron"),
        }
    }

    fn humanoid(data: &UnitData, class: &str) -> Unit {
        let class_id = Id::from_name(class);
        let race_id = Id::from_name("hooman");
        Unit::new_humanoid(
            "Test".to_string(),
            class_id,
            data.classes.definitions.get(class_id).unwrap(),
            race_id,
            data.races.definitions.get(race_id).unwrap(),
            &data.weapons.definitions,
        )
        .unwrap()
    }

    fn skills(names: &[&str]) -> Vec<Id<simulation::Skill>> {
        names.iter().map(|name| Id::from_name(name)).collect()
    }

    fn weapon_of(unit: &Unit) -> Id<simulation::Weapon> {
        match unit.kind {
            UnitKind::Humanoid { weapon, .. } => weapon,
            UnitKind::Monster(_) => panic!("not a humanoid"),
        }
    }

    #[test]
    fn unit_data_files_load() {
        load_unit_data();
    }

    #[test]
    fn encounters_name_existing_monsters_and_ask_for_at_least_one_enemy() {
        let data = load_unit_data();
        let encounters: EncounterManifest = load("encounters.ron");

        assert!(encounters.definitions.iter().next().is_some());
        for (_, encounter) in encounters.definitions.iter() {
            let name = &encounter.name;
            let mut min_total = 0;
            for enemy in &encounter.enemies {
                assert!(
                    data.monsters.definitions.get(enemy.monster).is_some(),
                    "{name}"
                );
                assert!(enemy.min_count <= enemy.max_count, "{name}");
                min_total += enemy.min_count;
            }
            assert!(min_total >= 1, "{name}");
            if let Some(max_budget) = encounter.max_budget {
                assert!(encounter.min_budget <= max_budget, "{name}");
            }
        }
    }

    #[test]
    fn slime_pack_is_1_to_5_slimes_with_a_level_spread_of_2_for_any_budget() {
        let encounters: EncounterManifest = load("encounters.ron");
        let pack = encounters
            .definitions
            .get(Id::from_name("Slime pack"))
            .unwrap();

        assert_eq!((0, None), (pack.min_budget, pack.max_budget));
        assert_eq!(2, pack.max_level_spread);
        assert_eq!(
            vec![simulation::EncounterEnemy {
                monster: Id::from_name("Slime"),
                min_count: 1,
                max_count: 5
            }],
            pack.enemies
        );
    }

    #[test]
    fn unit_data_references_exist() {
        let data = load_unit_data();
        let skill_exists = |id| data.skills.definitions.get(id).is_some();

        for (_, weapon) in data.weapons.definitions.iter() {
            assert!(skill_exists(weapon.basic_attack), "{}", weapon.name);
        }
        for (_, class) in data.classes.definitions.iter() {
            assert!(
                data.weapons
                    .definitions
                    .get(class.starting_weapon)
                    .is_some(),
                "{}",
                class.name
            );
            for skill in &class.starting_skills {
                assert!(skill_exists(*skill), "{}", class.name);
            }
        }
        for (_, monster) in data.monsters.definitions.iter() {
            for skill in &monster.skills {
                assert!(skill_exists(*skill), "{}", monster.name);
            }
        }
        for (_, skill) in data.skills.definitions.iter() {
            for (status_effect, _) in skill.applied_status_effects() {
                assert!(
                    data.status_effects.definitions.get(status_effect).is_some(),
                    "{}",
                    skill.name
                );
            }
        }
    }

    /// Panics unless every stat of `growth` has a minimum no greater than its maximum.
    fn assert_growth_range(growth: simulation::StatGrowth, name: &str) {
        let (min, max) = (growth.min, growth.max);
        assert!(min.health <= max.health, "{name}");
        assert!(min.mana <= max.mana, "{name}");
        assert!(min.movement <= max.movement, "{name}");
        assert!(min.jump <= max.jump, "{name}");
        assert!(min.strength <= max.strength, "{name}");
        assert!(min.speed <= max.speed, "{name}");
    }

    #[test]
    fn growth_ranges_have_their_minimum_below_their_maximum() {
        let data = load_unit_data();

        for (_, class) in data.classes.definitions.iter() {
            assert_growth_range(class.growth, &class.name);
        }
        for (_, race) in data.races.definitions.iter() {
            assert_growth_range(race.growth, &race.name);
        }
        for (_, monster) in data.monsters.definitions.iter() {
            assert_growth_range(monster.growth, &monster.name);
        }
    }

    /// Panics unless the living and the dead sprite of `visuals` are files in the assets folder.
    fn assert_sprite_exists(visuals: Option<&super::UnitVisuals>, name: &str) {
        let visuals = visuals.unwrap_or_else(|| panic!("{name} has no visuals"));
        for sprite in [&visuals.alive, &visuals.dead] {
            let path = sprite
                .sprite
                .path()
                .expect("sprites are loaded from a path");
            let file = format!(
                "{}/../../assets/{}",
                env!("CARGO_MANIFEST_DIR"),
                path.path().display()
            );
            assert!(std::path::Path::new(&file).is_file(), "{name}: {file}");
        }
    }

    #[test]
    fn every_class_and_monster_has_an_existing_sprite() {
        let data = load_unit_data();

        for (id, class) in data.classes.definitions.iter() {
            assert_sprite_exists(data.classes.visuals.get(&id), &class.name);
        }
        for (id, monster) in data.monsters.definitions.iter() {
            assert_sprite_exists(data.monsters.visuals.get(&id), &monster.name);
        }
    }

    #[test]
    fn mage_has_staff_melee_attack_and_fireball() {
        let data = load_unit_data();
        let mage = humanoid(&data, "Mage");

        assert_eq!(Id::from_name("Staff"), weapon_of(&mage));
        assert_eq!(skills(&["Melee Attack", "Fireball"]), mage.skills);
    }

    #[test]
    fn archer_has_bow_ranged_attack_and_aim() {
        let data = load_unit_data();
        let archer = humanoid(&data, "Archer");

        assert_eq!(Id::from_name("Bow"), weapon_of(&archer));
        assert_eq!(skills(&["Ranged Attack", "Aim"]), archer.skills);
    }

    #[test]
    fn rogue_has_sword_melee_attack_and_killer_instinct() {
        let data = load_unit_data();
        let rogue = humanoid(&data, "Rogue");

        assert_eq!(Id::from_name("Sword"), weapon_of(&rogue));
        assert_eq!(skills(&["Melee Attack", "Killer Instinct"]), rogue.skills);
    }

    #[test]
    fn aim_and_killer_instinct_are_self_buffs_for_2_ap() {
        use simulation::{SkillEffect, TargetShape};
        let data = load_unit_data();

        for (name, duration) in [("Aim", None), ("Killer Instinct", Some(2))] {
            let skill = data.skills.definitions.get(Id::from_name(name)).unwrap();
            assert_eq!(2, skill.ap_cost, "{name}");
            assert_eq!(TargetShape::Tile, skill.target_shape, "{name}");
            assert_eq!((0, 0), (skill.min_range, skill.max_range), "{name}");
            assert!(skill.can_target_self, "{name}");
            assert!(
                !skill.can_target_allies && !skill.can_target_enemies,
                "{name}"
            );
            assert_eq!(
                vec![SkillEffect::ApplyStatusEffect {
                    status_effect: Id::from_name(name),
                    duration
                }],
                skill.effects,
                "{name}"
            );
        }
    }

    #[test]
    fn aim_and_killer_instinct_have_the_issues_modifiers_and_conditions() {
        use simulation::{BaseStats, Condition};
        let data = load_unit_data();
        let effect = |name| {
            data.status_effects
                .definitions
                .get(Id::from_name(name))
                .unwrap()
        };

        let aim = effect("Aim");
        assert_eq!(150, aim.modifiers.damage_percent);
        assert_eq!(1, aim.charges);
        assert_eq!(vec![Condition::DealingDamage], aim.consumed_by);
        assert_eq!(
            vec![Condition::Move, Condition::TakingDamage],
            aim.broken_by
        );

        let killer_instinct = effect("Killer Instinct");
        assert_eq!(
            BaseStats {
                strength: 20,
                speed: 20,
                ..BaseStats::default()
            },
            killer_instinct.modifiers.percent
        );
        assert_eq!(BaseStats::default(), killer_instinct.modifiers.flat);
        assert_eq!(0, killer_instinct.modifiers.damage_percent);
        assert_eq!(1, killer_instinct.charges);
        assert!(killer_instinct.consumed_by.is_empty() && killer_instinct.broken_by.is_empty());
    }

    #[test]
    fn slime_has_melee_attack_and_base_attack_of_one() {
        let data = load_unit_data();
        let slime_id = Id::from_name("Slime");
        let slime = Unit::new_monster(slime_id, data.monsters.definitions.get(slime_id).unwrap());

        assert_eq!(skills(&["Melee Attack"]), slime.skills);
        assert_eq!(1, slime.base_attack);
        let threat = data.monsters.definitions.get(slime_id).unwrap().threat;
        assert_eq!(
            simulation::Threat {
                base: 3,
                per_level: 2
            },
            threat
        );
    }

    #[test]
    fn fireball_is_a_circle_hitting_everyone_and_the_attacks_hit_one_enemy() {
        let data = load_unit_data();
        let skill = |name| data.skills.definitions.get(Id::from_name(name)).unwrap();

        let fireball = skill("Fireball");
        assert_eq!(
            simulation::TargetShape::Circle {
                radius: 1,
                falloff_percent: 33
            },
            fireball.target_shape
        );
        assert_eq!((2, 6), (fireball.min_range, fireball.max_range));
        assert!(
            fireball.can_target_enemies && fireball.can_target_allies && fireball.can_target_self
        );

        for attack in ["Melee Attack", "Ranged Attack"] {
            let attack = skill(attack);
            assert_eq!(simulation::TargetShape::Tile, attack.target_shape);
            assert!(attack.can_target_enemies);
            assert!(!attack.can_target_allies && !attack.can_target_self);
        }
        for name in ["Melee Attack", "Ranged Attack", "Fireball"] {
            assert_eq!(
                vec![simulation::SkillEffect::Damage { percent: 100 }],
                skill(name).effects,
                "{name}"
            );
        }
    }
}
