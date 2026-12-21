use crate::{BaseStats, Random, Unit, UnitStats};
use serde::{Deserialize, Serialize};

/// How much experience a level takes. Experience beyond it carries over to the next level.
pub const EXPERIENCE_PER_LEVEL: u32 = 100;

/// How much experience every squad unit gains from a won battle per point of threat of the defeated enemies,
/// whether it survived or not. See [crate::Threat].
pub const EXPERIENCE_PER_THREAT: u32 = 5;

/// How much a unit's stats grow with each level: every stat by a random amount between its value in
/// `min` and its value in `max`, both included.
///
/// Classes, races and monsters each have one. A humanoid grows by the sum of its class's and race's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatGrowth {
    pub min: BaseStats,
    pub max: BaseStats,
}

impl std::ops::Add for StatGrowth {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self {
            min: self.min + rhs.min,
            max: self.max + rhs.max,
        }
    }
}

impl StatGrowth {
    /// Rolls the stat increases of one level-up, one stat after another in the order of [BaseStats]'
    /// fields.
    ///
    /// A stat whose maximum is below its minimum always grows by its minimum, without drawing a number.
    #[must_use]
    pub fn roll(&self, random: &mut impl Random) -> BaseStats {
        let mut roll = |min: i32, max: i32| roll_between(random, min, max);
        BaseStats {
            health: roll(self.min.health, self.max.health),
            mana: roll(self.min.mana, self.max.mana),
            movement: roll_i8(&mut roll, self.min.movement, self.max.movement),
            jump: roll_i8(&mut roll, self.min.jump, self.max.jump),
            strength: roll(self.min.strength, self.max.strength),
            speed: roll(self.min.speed, self.max.speed),
        }
    }
}

fn roll_i8(roll: &mut impl FnMut(i32, i32) -> i32, min: i8, max: i8) -> i8 {
    // Both ends fit into an i8, and so does every value between them.
    roll(min.into(), max.into()) as i8
}

/// A random number in `min..=max`, or `min` if `max` is below it.
fn roll_between(random: &mut impl Random, min: i32, max: i32) -> i32 {
    if max <= min {
        return min;
    }
    // The span of two i32 always fits into a u32.
    let span = max.abs_diff(min);
    let offset = random.between(0, span);
    (i64::from(min) + i64::from(offset)) as i32
}

/// One level a unit gained, with how much each of its stats grew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelUp {
    /// The level the unit reached.
    pub level: u32,
    pub stat_increases: BaseStats,
}

/// The experience a unit gained at once, and the levels that came with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExperienceGain {
    /// The unit's level before it gained the experience.
    pub level_before: u32,
    /// The unit's experience towards its next level before it gained the experience.
    pub experience_before: u32,
    pub experience_gained: u32,
    /// Every level the experience gave, in order. Empty if it gave none.
    pub level_ups: Vec<LevelUp>,
}

impl Unit {
    /// Adds `experience`. Every [EXPERIENCE_PER_LEVEL] experience gives a level-up, which raises every stat
    /// by a value rolled from `growth`, see [StatGrowth::roll]. Experience beyond the last level-up is kept
    /// towards the next one. There is no maximum level.
    ///
    /// A higher maximum health raises the current health by as much.
    pub fn gain_experience(
        &mut self,
        experience: u32,
        growth: StatGrowth,
        random: &mut impl Random,
    ) -> ExperienceGain {
        let mut gain = ExperienceGain {
            level_before: self.level,
            experience_before: self.experience,
            experience_gained: experience,
            level_ups: Vec::new(),
        };

        let mut total = u64::from(self.experience) + u64::from(experience);
        let per_level = u64::from(EXPERIENCE_PER_LEVEL);
        while total >= per_level {
            total -= per_level;
            gain.level_ups.push(self.level_up(growth, random));
        }
        // Less than one level is left.
        self.experience = total as u32;

        gain
    }

    /// Raises the unit's level by one, and every stat by a value rolled from `growth`, see [StatGrowth::roll].
    /// Its experience stays as it is. A higher maximum health raises the current health by as much.
    pub fn level_up(&mut self, growth: StatGrowth, random: &mut impl Random) -> LevelUp {
        let stat_increases = growth.roll(random);
        self.level = self.level.saturating_add(1);
        self.raise_stats(stat_increases);
        LevelUp {
            level: self.level,
            stat_increases,
        }
    }

    fn raise_stats(&mut self, increases: BaseStats) {
        let before = self.stats.max_health;
        self.stats = self.stats.clone() + increases;
        let health_increase = self.stats.max_health.saturating_sub(before);
        self.current_health = self
            .current_health
            .saturating_add(health_increase)
            .min(self.stats.max_health);
    }
}

impl std::ops::Add<BaseStats> for UnitStats {
    type Output = Self;

    /// Adds `rhs` to every stat. A stat does not drop below 0.
    fn add(self, rhs: BaseStats) -> Self {
        fn add_u32(value: u32, change: i32) -> u32 {
            value.saturating_add_signed(change)
        }
        fn add_u8(value: u8, change: i8) -> u8 {
            value.saturating_add_signed(change)
        }
        Self {
            max_health: add_u32(self.max_health, rhs.health),
            max_mana: add_u32(self.max_mana, rhs.mana),
            movement: add_u8(self.movement, rhs.movement),
            jump: add_u8(self.jump, rhs.jump),
            strength: add_u32(self.strength, rhs.strength),
            speed: add_u32(self.speed, rhs.speed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{EXPERIENCE_PER_LEVEL, ExperienceGain, LevelUp, StatGrowth};
    use crate::random::FixedRandom;
    use crate::{BaseStats, Id, Monster, SeededRandom, Unit, UnitStats};
    use pretty_assertions::assert_eq;

    fn all(value: i32) -> BaseStats {
        BaseStats {
            health: value,
            mana: value,
            movement: value as i8,
            jump: value as i8,
            strength: value,
            speed: value,
        }
    }

    fn growth(min: i32, max: i32) -> StatGrowth {
        StatGrowth {
            min: all(min),
            max: all(max),
        }
    }

    fn unit() -> Unit {
        let slime = Monster {
            name: "Slime".to_string(),
            description: String::new(),
            base_stats: all(5),
            base_attack: 1,
            skills: Vec::new(),
            growth: StatGrowth::default(),
            threat: crate::Threat::default(),
        };
        Unit::new_monster(Id::from_name("Slime"), &slime)
    }

    #[test]
    fn less_than_a_level_of_experience_gives_no_level_up() {
        let mut unit = unit();

        let gain = unit.gain_experience(99, growth(1, 1), &mut FixedRandom::new([]));

        assert_eq!(
            ExperienceGain {
                level_before: 1,
                experience_before: 0,
                experience_gained: 99,
                level_ups: Vec::new(),
            },
            gain
        );
        assert_eq!(1, unit.level);
        assert_eq!(99, unit.experience);
        assert_eq!(UnitStats::from(all(5)), unit.stats);
    }

    #[test]
    fn a_hundred_experience_give_a_level_up() {
        let mut unit = unit();

        let gain = unit.gain_experience(
            EXPERIENCE_PER_LEVEL,
            growth(1, 1),
            &mut FixedRandom::new([]),
        );

        assert_eq!(
            vec![LevelUp {
                level: 2,
                stat_increases: all(1),
            }],
            gain.level_ups
        );
        assert_eq!(2, unit.level);
        assert_eq!(0, unit.experience);
        assert_eq!(UnitStats::from(all(6)), unit.stats);
    }

    #[test]
    fn leftover_experience_carries_over_to_the_next_level() {
        let mut unit = unit();
        unit.gain_experience(120, growth(0, 0), &mut FixedRandom::new([]));

        let gain = unit.gain_experience(90, growth(0, 0), &mut FixedRandom::new([]));

        assert_eq!(20, gain.experience_before);
        assert_eq!(2, gain.level_before);
        assert_eq!(1, gain.level_ups.len());
        assert_eq!(3, unit.level);
        assert_eq!(10, unit.experience);
    }

    #[test]
    fn several_level_ups_at_once_are_possible() {
        let mut unit = unit();
        unit.experience = 80;

        let gain = unit.gain_experience(320, growth(1, 1), &mut FixedRandom::new([]));

        assert_eq!(vec![2, 3, 4, 5], levels(&gain));
        assert_eq!(5, unit.level);
        assert_eq!(0, unit.experience);
        assert_eq!(UnitStats::from(all(9)), unit.stats);
    }

    fn levels(gain: &ExperienceGain) -> Vec<u32> {
        gain.level_ups
            .iter()
            .map(|level_up| level_up.level)
            .collect()
    }

    #[test]
    fn there_is_no_maximum_level() {
        let mut unit = unit();
        unit.level = 1000;

        unit.gain_experience(
            EXPERIENCE_PER_LEVEL,
            growth(0, 0),
            &mut FixedRandom::new([]),
        );

        assert_eq!(1001, unit.level);
    }

    #[test]
    fn a_level_up_raises_the_current_health_with_the_maximum_health() {
        let mut unit = unit();
        unit.current_health = 3;

        unit.gain_experience(
            EXPERIENCE_PER_LEVEL,
            growth(2, 2),
            &mut FixedRandom::new([]),
        );

        assert_eq!(7, unit.stats.max_health);
        assert_eq!(5, unit.current_health);
    }

    #[test]
    fn each_stat_is_rolled_within_its_own_range_in_field_order() {
        let growth = StatGrowth {
            min: BaseStats {
                health: 0,
                mana: 1,
                movement: 0,
                jump: -1,
                strength: 10,
                speed: 0,
            },
            max: BaseStats {
                health: 3,
                mana: 2,
                movement: 1,
                jump: 1,
                strength: 20,
                speed: 0,
            },
        };

        // The speed range holds a single value: no number is drawn for it.
        let increases = growth.roll(&mut FixedRandom::new([2, 1, 1, 0, 10]));

        assert_eq!(
            BaseStats {
                health: 2,
                mana: 2,
                movement: 1,
                jump: -1,
                strength: 20,
                speed: 0,
            },
            increases
        );
    }

    #[test]
    fn a_stat_whose_maximum_is_below_its_minimum_grows_by_its_minimum() {
        let increases = growth(2, 1).roll(&mut FixedRandom::new([]));

        assert_eq!(all(2), increases);
    }

    #[test]
    fn stat_increases_stay_within_the_growth_range() {
        let growth = growth(0, 3);
        let mut random = SeededRandom::from_seed(3);
        let mut seen = Vec::new();

        for _ in 0..1000 {
            let increases = growth.roll(&mut random);
            for value in [
                increases.health,
                increases.mana,
                increases.movement.into(),
                increases.jump.into(),
                increases.strength,
                increases.speed,
            ] {
                assert!((0..=3).contains(&value), "{value}");
                seen.push(value);
            }
        }
        // Both ends of the range are reached.
        assert!(seen.contains(&0));
        assert!(seen.contains(&3));
    }

    #[test]
    fn growth_ranges_add_up() {
        assert_eq!(growth(1, 5), growth(0, 2) + growth(1, 3));
    }

    #[test]
    fn stats_do_not_drop_below_zero() {
        let stats = UnitStats::from(all(1)) + all(-2);

        assert_eq!(UnitStats::from(all(0)), stats);
    }
}
