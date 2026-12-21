//! Which enemies a battle starts with: a threat budget that grows with the run's progress, filled from
//! handmade encounter templates.

use crate::unit_generation::sorted_ids;
use crate::{Definitions, Id, Monster, Random, Unit};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// The threat budget of a run's first battle.
pub const FIRST_BATTLE_THREAT_BUDGET: u32 = 10;

/// How much the threat budget grows with every further battle of a run.
pub const THREAT_BUDGET_PER_BATTLE: u32 = 5;

/// The threat budget of a run's battle, where `battle_index` counts the battles started before it:
/// [FIRST_BATTLE_THREAT_BUDGET] plus [THREAT_BUDGET_PER_BATTLE] for every further battle.
#[must_use]
pub fn threat_budget(battle_index: u32) -> u32 {
    THREAT_BUDGET_PER_BATTLE
        .saturating_mul(battle_index)
        .saturating_add(FIRST_BATTLE_THREAT_BUDGET)
}

/// How much of a battle's threat budget a monster costs, depending on its level, see [Threat::cost].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Threat {
    /// The cost at level 1.
    pub base: u32,
    /// The cost of every level above 1.
    pub per_level: u32,
}

impl Threat {
    /// `base + per_level × (level − 1)`.
    #[must_use]
    pub fn cost(&self, level: u32) -> u32 {
        self.per_level
            .saturating_mul(level.saturating_sub(1))
            .saturating_add(self.base)
    }
}

/// A handmade template for the enemies of a battle, such as a pack of slimes.
#[derive(Debug, Clone, PartialEq)]
pub struct Encounter {
    pub name: String,
    pub description: String,
    /// The smallest threat budget the template is used for.
    pub min_budget: u32,
    /// The largest threat budget the template is used for, or `None` for no upper limit.
    pub max_budget: Option<u32>,
    /// By how many levels the enemies' levels may differ at most.
    pub max_level_spread: u32,
    /// Which monsters appear, and how many of each. The minimum counts should add up to at least 1:
    /// a template that may come without enemies is never used.
    pub enemies: Vec<EncounterEnemy>,
}

/// One kind of monster in an [Encounter], with how many of it appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncounterEnemy {
    pub monster: Id<Monster>,
    pub min_count: u32,
    /// A maximum below the minimum counts as the minimum.
    pub max_count: u32,
}

impl EncounterEnemy {
    fn max_count(&self) -> u32 {
        self.max_count.max(self.min_count)
    }
}

impl Encounter {
    /// Whether `budget` lies within the template's budget range, both ends included.
    #[must_use]
    pub fn fits_budget(&self, budget: u32) -> bool {
        budget >= self.min_budget && self.max_budget.is_none_or(|max| budget <= max)
    }

    /// Whether the template can be used for `budget` with at most `max_enemies` enemies: its budget
    /// range fits, and its minimum counts ask for at least one enemy, no more than `max_enemies` and no
    /// more than `budget` at level 1.
    fn fits(&self, budget: u32, max_enemies: u32, monsters: &Definitions<Monster>) -> bool {
        let min_count = self
            .enemies
            .iter()
            .fold(0u32, |sum, enemy| sum.saturating_add(enemy.min_count));
        let min_cost = self.enemies.iter().fold(0u32, |sum, enemy| {
            let base = monsters.get(enemy.monster).map_or(0, |m| m.threat.base);
            sum.saturating_add(base.saturating_mul(enemy.min_count))
        });
        self.fits_budget(budget) && min_count >= 1 && min_count <= max_enemies && min_cost <= budget
    }
}

/// The definitions enemies are generated from.
#[derive(Debug, Clone, Copy)]
pub struct EnemyDefinitions<'a> {
    pub encounters: &'a Definitions<Encounter>,
    pub monsters: &'a Definitions<Monster>,
}

/// An enemy generated for a battle, with what it cost from the threat budget.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedEnemy {
    pub unit: Unit,
    /// The monster's [Threat::cost] at the unit's level.
    pub threat: u32,
}

/// Why no enemies could be generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncounterError {
    /// An encounter template names a monster that is not among the definitions.
    UnknownMonster(Id<Monster>),
    /// No encounter template fits the budget and the number of enemy spawn positions.
    NoFittingEncounter { budget: u32, max_enemies: usize },
}

impl Display for EncounterError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownMonster(id) => write!(f, "monster {id:?} is not defined"),
            Self::NoFittingEncounter {
                budget,
                max_enemies,
            } => write!(
                f,
                "no encounter fits a threat budget of {budget} with at most {max_enemies} enemies"
            ),
        }
    }
}

impl std::error::Error for EncounterError {}

/// Generates the enemies of a battle with a threat budget of `budget`, at most `max_enemies` of them,
/// usually the number of enemy spawn positions.
///
/// 1. Picks a random template whose budget range fits `budget`, among those whose minimum counts fit
///    `budget` and `max_enemies`, see [Encounter]
/// 2. Draws a random number of each of its monsters, within the template's counts, `max_enemies` and
///    `budget`, all at level 1
/// 3. Spreads the remaining budget as levels, one level at a time to a random enemy, as long as an enemy
///    can take one more level within the remaining budget and the template's level spread. A monster whose
///    levels cost nothing stays at level 1.
/// 4. Rolls the growth of every enemy once per level above 1, see [Unit::level_up].
///
/// The enemies never cost more than `budget` together. They come in the order of the template's entries.
pub fn generate_enemies(
    budget: u32,
    max_enemies: usize,
    definitions: EnemyDefinitions,
    random: &mut impl Random,
) -> Result<Vec<GeneratedEnemy>, EncounterError> {
    let max_enemies_u32 = u32::try_from(max_enemies).unwrap_or(u32::MAX);
    let monsters = definitions.monsters;

    let ids = sorted_ids(definitions.encounters);
    for id in &ids {
        let encounter = definitions
            .encounters
            .get(*id)
            .expect("ids come from the definitions");
        if let Some(enemy) = encounter
            .enemies
            .iter()
            .find(|enemy| monsters.get(enemy.monster).is_none())
        {
            return Err(EncounterError::UnknownMonster(enemy.monster));
        }
    }

    let fitting: Vec<&Encounter> = ids
        .iter()
        .filter_map(|id| definitions.encounters.get(*id))
        .filter(|encounter| encounter.fits(budget, max_enemies_u32, monsters))
        .collect();
    let encounter = random
        .choose(&fitting)
        .ok_or(EncounterError::NoFittingEncounter {
            budget,
            max_enemies,
        })?;

    let mut planned = draw_counts(encounter, budget, max_enemies_u32, monsters, random);
    let spent = planned
        .iter()
        .fold(0u32, |sum, enemy| sum.saturating_add(enemy.threat.base));
    spread_levels(
        &mut planned,
        encounter.max_level_spread,
        budget.saturating_sub(spent),
        random,
    );

    Ok(planned
        .into_iter()
        .map(|enemy| {
            let monster = monsters.get(enemy.monster).expect("checked above");
            let mut unit = Unit::new_monster(enemy.monster, monster);
            for _ in 1..enemy.level {
                unit.level_up(monster.growth, random);
            }
            GeneratedEnemy {
                threat: enemy.threat.cost(enemy.level),
                unit,
            }
        })
        .collect())
}

/// An enemy before its unit is created.
struct PlannedEnemy {
    monster: Id<Monster>,
    threat: Threat,
    level: u32,
}

/// Draws how many of each monster of `encounter` appear, one entry after another, all at level 1. Every
/// entry gets at least its minimum count, and the room the later entries' minimums need is kept free.
///
/// `encounter` must fit `budget` and `max_enemies`, see [Encounter::fits].
fn draw_counts(
    encounter: &Encounter,
    budget: u32,
    max_enemies: u32,
    monsters: &Definitions<Monster>,
    random: &mut impl Random,
) -> Vec<PlannedEnemy> {
    let threat = |enemy: &EncounterEnemy| {
        monsters
            .get(enemy.monster)
            .map_or_else(Threat::default, |monster| monster.threat)
    };
    let mut reserved_count: u32 = encounter.enemies.iter().map(|enemy| enemy.min_count).sum();
    let mut reserved_cost: u32 = encounter
        .enemies
        .iter()
        .map(|enemy| threat(enemy).base.saturating_mul(enemy.min_count))
        .sum();
    let mut free_count = max_enemies;
    let mut free_budget = budget;

    let mut planned = Vec::new();
    for enemy in &encounter.enemies {
        let threat = threat(enemy);
        reserved_count -= enemy.min_count;
        reserved_cost -= threat.base * enemy.min_count;

        let by_positions = free_count - reserved_count;
        let by_budget = (free_budget - reserved_cost)
            .checked_div(threat.base)
            .unwrap_or(u32::MAX);
        let max = enemy.max_count().min(by_positions).min(by_budget);
        let count = random.between(enemy.min_count, max);

        free_count -= count;
        free_budget -= threat.base * count;
        planned.extend((0..count).map(|_| PlannedEnemy {
            monster: enemy.monster,
            threat,
            level: 1,
        }));
    }
    planned
}

/// Spends `budget` on levels, one level at a time to a random enemy that can take one more level: its
/// level cost fits the remaining budget, isn't 0, and the level keeps it within `max_level_spread` of the
/// lowest level.
fn spread_levels(
    enemies: &mut [PlannedEnemy],
    max_level_spread: u32,
    mut budget: u32,
    random: &mut impl Random,
) {
    loop {
        let Some(lowest) = enemies.iter().map(|enemy| enemy.level).min() else {
            return;
        };
        let eligible: Vec<usize> = enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| {
                let cost = enemy.threat.per_level;
                cost > 0 && cost <= budget && enemy.level - lowest < max_level_spread
            })
            .map(|(index, _)| index)
            .collect();
        let Some(&index) = random.choose(&eligible) else {
            return;
        };
        let enemy = &mut enemies[index];
        enemy.level += 1;
        budget -= enemy.threat.per_level;
    }
}

#[cfg(test)]
pub(crate) mod test_fixtures {
    use super::{Encounter, EncounterEnemy, EnemyDefinitions, Threat};
    use crate::{BaseStats, Definitions, Id, Monster, StatGrowth};

    pub(crate) const SLIME: Id<Monster> = Id::from_name("Slime");

    /// A slime with every stat at 1 and the given threat. It does not grow.
    pub(crate) fn slime(threat: Threat) -> Monster {
        Monster {
            name: "Slime".to_string(),
            description: String::new(),
            base_stats: BaseStats {
                health: 1,
                mana: 1,
                movement: 1,
                jump: 1,
                strength: 1,
                speed: 1,
            },
            base_attack: 1,
            skills: Vec::new(),
            growth: StatGrowth::default(),
            threat,
        }
    }

    /// `min_count` to `max_count` slimes for any budget.
    pub(crate) fn slime_pack(min_count: u32, max_count: u32, max_level_spread: u32) -> Encounter {
        Encounter {
            name: "Slime pack".to_string(),
            description: String::new(),
            min_budget: 0,
            max_budget: None,
            max_level_spread,
            enemies: vec![EncounterEnemy {
                monster: SLIME,
                min_count,
                max_count,
            }],
        }
    }

    /// Definitions enemies are generated from in tests.
    pub(crate) struct TestEnemies {
        pub(crate) encounters: Definitions<Encounter>,
        pub(crate) monsters: Definitions<Monster>,
    }

    impl TestEnemies {
        /// The issue's slime pack: 1 to 5 slimes costing 3, plus 2 per level, with a level spread of 2.
        pub(crate) fn slime_pack() -> Self {
            Self::new(
                slime_pack(1, 5, 2),
                slime(Threat {
                    base: 3,
                    per_level: 2,
                }),
            )
        }

        /// 1 to 3 slimes at level 1, costing 1 each: with a budget of 3 or more, as many as the old fixed
        /// enemy count, with no random numbers drawn for levels.
        pub(crate) fn one_to_three_slimes() -> Self {
            Self::new(
                slime_pack(1, 3, 0),
                slime(Threat {
                    base: 1,
                    per_level: 0,
                }),
            )
        }

        pub(crate) fn new(encounter: Encounter, slime: Monster) -> Self {
            Self {
                encounters: Definitions::from_iter([(Id::from_name(&encounter.name), encounter)]),
                monsters: Definitions::from_iter([(SLIME, slime)]),
            }
        }

        pub(crate) fn as_enemy_definitions(&self) -> EnemyDefinitions<'_> {
            EnemyDefinitions {
                encounters: &self.encounters,
                monsters: &self.monsters,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_fixtures::{SLIME, TestEnemies, slime, slime_pack};
    use super::{
        Encounter, EncounterEnemy, EncounterError, GeneratedEnemy, Threat, generate_enemies,
        threat_budget,
    };
    use crate::random::FixedRandom;
    use crate::{BaseStats, Definitions, Id, Monster, SeededRandom, StatGrowth, UnitKind};
    use pretty_assertions::assert_eq;
    use std::collections::HashMap;

    const BAT: Id<Monster> = Id::from_name("Bat");

    fn levels(enemies: &[GeneratedEnemy]) -> Vec<u32> {
        enemies.iter().map(|enemy| enemy.unit.level).collect()
    }

    fn total_threat(enemies: &[GeneratedEnemy]) -> u32 {
        enemies.iter().map(|enemy| enemy.threat).sum()
    }

    /// 1 to 2 slimes (3, plus 2 per level) and 0 to 3 bats (2, plus 3 per level), with a level spread of 1.
    fn mixed() -> TestEnemies {
        let mut enemies = TestEnemies::slime_pack();
        enemies.encounters = Definitions::from_iter([(
            Id::from_name("Mixed"),
            Encounter {
                name: "Mixed".to_string(),
                description: String::new(),
                min_budget: 0,
                max_budget: None,
                max_level_spread: 1,
                enemies: vec![
                    EncounterEnemy {
                        monster: SLIME,
                        min_count: 1,
                        max_count: 2,
                    },
                    EncounterEnemy {
                        monster: BAT,
                        min_count: 0,
                        max_count: 3,
                    },
                ],
            },
        )]);
        let mut bat = slime(Threat {
            base: 2,
            per_level: 3,
        });
        bat.name = "Bat".to_string();
        enemies.monsters.insert(BAT, bat);
        enemies
    }

    #[test]
    fn the_budget_is_10_in_the_first_battle_and_grows_by_5_per_battle() {
        let budgets: Vec<u32> = (0..5).map(threat_budget).collect();

        assert_eq!(vec![10, 15, 20, 25, 30], budgets);
    }

    #[test]
    fn a_monsters_cost_is_its_base_plus_its_cost_per_level_above_1() {
        let threat = Threat {
            base: 3,
            per_level: 2,
        };

        assert_eq!(
            vec![3, 5, 7, 21],
            [1, 2, 3, 10].map(|level| threat.cost(level))
        );
    }

    #[test]
    fn generated_enemies_never_exceed_the_budget_counts_level_spread_or_spawn_positions() {
        for (enemies, template) in [(TestEnemies::slime_pack(), "pack"), (mixed(), "mixed")] {
            let encounter = enemies.encounters.iter().next().unwrap().1.clone();
            for budget in [3, 5, 10, 15, 20, 40, 100] {
                for positions in 1..=6 {
                    for seed in 0..30 {
                        let mut random = SeededRandom::from_seed(seed);
                        let generated = generate_enemies(
                            budget,
                            positions,
                            enemies.as_enemy_definitions(),
                            &mut random,
                        )
                        .unwrap();
                        let context = format!("{template}, budget {budget}, {positions} positions");

                        assert!(total_threat(&generated) <= budget, "{context}");
                        assert!(!generated.is_empty(), "{context}");
                        assert!(generated.len() <= positions, "{context}");
                        let mut counts = HashMap::new();
                        for enemy in &generated {
                            let UnitKind::Monster(monster) = enemy.unit.kind else {
                                panic!("{context}: not a monster");
                            };
                            *counts.entry(monster).or_insert(0) += 1;
                            let threat = enemies.monsters.get(monster).unwrap().threat;
                            assert_eq!(threat.cost(enemy.unit.level), enemy.threat, "{context}");
                        }
                        for entry in &encounter.enemies {
                            let count = counts.get(&entry.monster).copied().unwrap_or(0);
                            assert!(
                                (entry.min_count..=entry.max_count).contains(&count),
                                "{context}: {count}"
                            );
                        }
                        let levels = levels(&generated);
                        let spread = levels.iter().max().unwrap() - levels.iter().min().unwrap();
                        assert!(
                            spread <= encounter.max_level_spread,
                            "{context}: {levels:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_whole_budget_is_spent_when_levels_allow_it() {
        // One slime: 3 at level 1, the remaining 7 buy three levels, 1 is left.
        let enemies = TestEnemies::slime_pack();
        // The template, one slime, then three levels for the only slime.
        let mut random = FixedRandom::new([0, 0, 0, 0, 0]);

        let generated =
            generate_enemies(10, 6, enemies.as_enemy_definitions(), &mut random).unwrap();

        assert_eq!(vec![4], levels(&generated));
        assert_eq!(9, total_threat(&generated));
    }

    #[test]
    fn levels_go_to_random_enemies_one_at_a_time() {
        let enemies = TestEnemies::slime_pack();
        // The template, two slimes, then both levels for the second slime.
        let mut random = FixedRandom::new([0, 1, 1, 1]);

        let generated =
            generate_enemies(10, 6, enemies.as_enemy_definitions(), &mut random).unwrap();

        assert_eq!(vec![1, 3], levels(&generated));
        assert_eq!(10, total_threat(&generated));
    }

    #[test]
    fn levels_keep_within_the_level_spread() {
        let mut enemies = TestEnemies::slime_pack();
        enemies.encounters = Definitions::from_iter([(Id::from_name("Pack"), slime_pack(1, 5, 1))]);
        // The template, two slimes, a level for the second; then only the first may take the next level.
        let mut random = FixedRandom::new([0, 1, 1, 0]);

        let generated =
            generate_enemies(10, 6, enemies.as_enemy_definitions(), &mut random).unwrap();

        assert_eq!(vec![2, 2], levels(&generated));
    }

    #[test]
    fn the_number_of_enemies_is_drawn_within_the_counts_spawn_positions_and_budget() {
        let enemies = TestEnemies::slime_pack();
        // The most enemies any of many seeds draws.
        let largest = |budget, positions| {
            (0..200)
                .map(|seed| {
                    let mut random = SeededRandom::from_seed(seed);
                    generate_enemies(
                        budget,
                        positions,
                        enemies.as_enemy_definitions(),
                        &mut random,
                    )
                    .unwrap()
                    .len()
                })
                .max()
                .unwrap()
        };

        // At most 5 by the template, 6 positions and 6 slimes by the budget.
        assert_eq!(5, largest(18, 6));
        // At most 2 positions.
        assert_eq!(2, largest(18, 2));
        // At most 3 slimes by the budget.
        assert_eq!(3, largest(10, 6));
    }

    #[test]
    fn monsters_above_level_1_get_their_growth_rolled_once_per_level_above_1() {
        let mut enemies = TestEnemies::slime_pack();
        let growth = BaseStats {
            health: 2,
            mana: 1,
            movement: 0,
            jump: 0,
            strength: 1,
            speed: 1,
        };
        enemies.monsters.insert(
            SLIME,
            Monster {
                growth: StatGrowth {
                    min: growth,
                    max: growth,
                },
                ..slime(Threat {
                    base: 3,
                    per_level: 2,
                })
            },
        );
        // The template, one slime, three levels.
        let mut random = FixedRandom::new([0, 0, 0, 0, 0]);

        let generated =
            generate_enemies(10, 6, enemies.as_enemy_definitions(), &mut random).unwrap();

        let unit = &generated[0].unit;
        assert_eq!(4, unit.level);
        assert_eq!(1 + 3 * 2, unit.stats.max_health);
        assert_eq!(unit.stats.max_health, unit.current_health);
        assert_eq!(1 + 3, unit.stats.strength);
        assert_eq!(1, unit.stats.movement);
    }

    #[test]
    fn the_same_seed_generates_the_same_enemies() {
        for enemies in [TestEnemies::slime_pack(), mixed()] {
            for seed in 0..20 {
                let generate = || {
                    generate_enemies(
                        25,
                        6,
                        enemies.as_enemy_definitions(),
                        &mut SeededRandom::from_seed(seed),
                    )
                };

                assert_eq!(generate(), generate());
            }
        }
    }

    #[test]
    fn only_templates_whose_budget_range_fits_are_picked() {
        let mut enemies = TestEnemies::slime_pack();
        let ranged = |name: &str, min_budget, max_budget, count| Encounter {
            name: name.to_string(),
            min_budget,
            max_budget,
            ..slime_pack(count, count, 0)
        };
        enemies.encounters = Definitions::from_iter([
            (Id::from_name("Small"), ranged("Small", 0, Some(9), 1)),
            (Id::from_name("Medium"), ranged("Medium", 10, Some(14), 2)),
            (Id::from_name("Large"), ranged("Large", 15, None, 3)),
        ]);
        let count = |budget, seed| {
            generate_enemies(
                budget,
                6,
                enemies.as_enemy_definitions(),
                &mut SeededRandom::from_seed(seed),
            )
            .unwrap()
            .len()
        };

        for seed in 0..20 {
            assert_eq!(1, count(9, seed));
            assert_eq!(2, count(10, seed));
            assert_eq!(2, count(14, seed));
            assert_eq!(3, count(15, seed));
            assert_eq!(3, count(1000, seed));
        }
    }

    #[test]
    fn templates_whose_minimum_does_not_fit_the_budget_or_spawn_positions_are_not_picked() {
        let enemies = TestEnemies::new(
            slime_pack(3, 5, 2),
            slime(Threat {
                base: 3,
                per_level: 2,
            }),
        );
        let generate = |budget, positions| {
            generate_enemies(
                budget,
                positions,
                enemies.as_enemy_definitions(),
                &mut FixedRandom::new([0; 20]),
            )
        };

        assert!(generate(9, 3).is_ok());
        assert_eq!(
            Err(EncounterError::NoFittingEncounter {
                budget: 8,
                max_enemies: 3
            }),
            generate(8, 3)
        );
        assert_eq!(
            Err(EncounterError::NoFittingEncounter {
                budget: 9,
                max_enemies: 2
            }),
            generate(9, 2)
        );
    }

    #[test]
    fn templates_that_may_come_without_enemies_are_not_picked() {
        let enemies = TestEnemies::new(slime_pack(0, 5, 2), slime(Threat::default()));

        let result = generate_enemies(
            10,
            6,
            enemies.as_enemy_definitions(),
            &mut FixedRandom::new([0; 5]),
        );

        assert_eq!(
            Err(EncounterError::NoFittingEncounter {
                budget: 10,
                max_enemies: 6
            }),
            result
        );
    }

    #[test]
    fn a_template_with_an_unknown_monster_is_an_error() {
        let mut enemies = TestEnemies::slime_pack();
        enemies.monsters = Definitions::default();

        let result = generate_enemies(
            10,
            6,
            enemies.as_enemy_definitions(),
            &mut FixedRandom::new([0; 5]),
        );

        assert_eq!(Err(EncounterError::UnknownMonster(SLIME)), result);
    }
}
