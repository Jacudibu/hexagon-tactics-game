//! Status effects on battle units: what they change and when they end.
//!
//! A unit has at most one instance of each [StatusEffect]; applying it again replaces the existing one.
//! An instance ends when it runs out of charges or turns:
//! - A [Condition] the status effect is consumed by removes one charge, one it is broken by removes all of
//!   them. See [Battle::use_skill](super::Battle::use_skill) and [Battle::move_unit](super::Battle::move_unit)
//!   for when the conditions happen.
//! - A duration counts the affected unit's turns: it ticks down by 1 at the end of each of them. A duration
//!   of 2 therefore covers the turn it is applied in and the next one.
//!
//! A unit's stats in battle are its own stats changed by the modifiers of its status effects, see
//! [BattleUnit::stats]. Every rule reading stats in battle goes through it, so changes count right away.

use super::{BattleUnit, BattleUnitId};
use crate::{Condition, Id, Modifiers, StatusEffect, UnitStats};

/// A status effect that ended on a unit: it was broken, ran out of charges or ran out of turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndedStatusEffect {
    pub unit: BattleUnitId,
    pub status_effect: Id<StatusEffect>,
}

impl EndedStatusEffect {
    /// The status effects `ended` on `unit`.
    pub(super) fn of(
        unit: BattleUnitId,
        ended: Vec<Id<StatusEffect>>,
    ) -> impl Iterator<Item = EndedStatusEffect> {
        ended
            .into_iter()
            .map(move |status_effect| EndedStatusEffect {
                unit,
                status_effect,
            })
    }
}

/// A status effect on a unit, with what it has left.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveStatusEffect {
    pub status_effect: Id<StatusEffect>,
    /// The charges left. The status effect ends at 0.
    pub charges: u8,
    /// The turns of the affected unit left, counting the current one, or `None` if the status effect
    /// lasts until it runs out of charges.
    pub turns_left: Option<u8>,
    modifiers: Modifiers,
    consumed_by: Vec<Condition>,
    broken_by: Vec<Condition>,
}

impl ActiveStatusEffect {
    /// A fresh instance of `definition`, with all of its charges, lasting `duration` turns.
    #[must_use]
    pub fn new(id: Id<StatusEffect>, definition: &StatusEffect, duration: Option<u8>) -> Self {
        Self {
            status_effect: id,
            charges: definition.charges,
            turns_left: duration,
            modifiers: definition.modifiers,
            consumed_by: definition.consumed_by.clone(),
            broken_by: definition.broken_by.clone(),
        }
    }

    fn is_over(&self) -> bool {
        self.charges == 0 || self.turns_left == Some(0)
    }
}

impl BattleUnit {
    /// The unit's stats in battle: its own stats, changed by the modifiers of its status effects.
    ///
    /// The flat modifiers of every status effect are added first, then the percentage modifiers, which
    /// add up, are applied. The change a percentage makes is rounded away from zero, so every percentage
    /// changes a stat by at least 1, unless the stat is 0. Stats do not go below 0.
    #[must_use]
    pub fn stats(&self) -> UnitStats {
        modified_stats(
            &self.unit.stats,
            self.status_effects.iter().map(|effect| &effect.modifiers),
        )
    }

    /// The unit's active status effects, in the order they were first applied.
    #[must_use]
    pub fn status_effects(&self) -> &[ActiveStatusEffect] {
        &self.status_effects
    }

    /// How much the damage the unit deals changes, in percent: the damage modifiers of its status effects
    /// added together.
    #[must_use]
    pub(super) fn damage_modifier_percent(&self) -> i32 {
        self.status_effects
            .iter()
            .map(|effect| effect.modifiers.damage_percent)
            .fold(0, i32::saturating_add)
    }

    /// Applies `effect`, replacing an instance of the same status effect the unit already has.
    pub(super) fn apply_status_effect(&mut self, effect: ActiveStatusEffect) {
        match self
            .status_effects
            .iter_mut()
            .find(|existing| existing.status_effect == effect.status_effect)
        {
            Some(existing) => *existing = effect,
            None => self.status_effects.push(effect),
        }
    }

    /// `condition` happened to the unit: it breaks or consumes its status effects as they define.
    /// Returns the status effects that ended.
    pub(super) fn trigger(&mut self, condition: Condition) -> Vec<Id<StatusEffect>> {
        for effect in &mut self.status_effects {
            if effect.broken_by.contains(&condition) {
                effect.charges = 0;
            } else if effect.consumed_by.contains(&condition) {
                effect.charges = effect.charges.saturating_sub(1);
            }
        }
        self.remove_ended_status_effects()
    }

    /// The unit's turn ends: the durations of its status effects tick down by 1.
    /// Returns the status effects that ended.
    pub(super) fn tick_status_effects(&mut self) -> Vec<Id<StatusEffect>> {
        for effect in &mut self.status_effects {
            if let Some(turns_left) = &mut effect.turns_left {
                *turns_left = turns_left.saturating_sub(1);
            }
        }
        self.remove_ended_status_effects()
    }

    /// Removes the status effects that are over, and returns them.
    fn remove_ended_status_effects(&mut self) -> Vec<Id<StatusEffect>> {
        let ended = self
            .status_effects
            .iter()
            .filter(|effect| effect.is_over())
            .map(|effect| effect.status_effect)
            .collect();
        self.status_effects.retain(|effect| !effect.is_over());
        ended
    }
}

/// `stats` changed by `modifiers`, see [BattleUnit::stats].
fn modified_stats<'a>(
    stats: &UnitStats,
    modifiers: impl Iterator<Item = &'a Modifiers>,
) -> UnitStats {
    let (flat, percent) = modifiers.fold(
        (Totals::default(), Totals::default()),
        |(flat, percent), modifiers| {
            (
                flat.plus(&Totals::from(modifiers.flat)),
                percent.plus(&Totals::from(modifiers.percent)),
            )
        },
    );
    let modify = |value: u32, flat: i64, percent: i64| {
        apply_percent(i64::from(value) + flat, percent).clamp(0, i64::from(u32::MAX)) as u32
    };
    let modify_u8 = |value: u8, flat: i64, percent: i64| {
        apply_percent(i64::from(value) + flat, percent).clamp(0, i64::from(u8::MAX)) as u8
    };

    UnitStats {
        max_health: modify(stats.max_health, flat.health, percent.health),
        max_mana: modify(stats.max_mana, flat.mana, percent.mana),
        movement: modify_u8(stats.movement, flat.movement, percent.movement),
        jump: modify_u8(stats.jump, flat.jump, percent.jump),
        strength: modify(stats.strength, flat.strength, percent.strength),
        speed: modify(stats.speed, flat.speed, percent.speed),
    }
}

/// `value` changed by `percent` percent, with the change rounded away from zero.
fn apply_percent(value: i64, percent: i64) -> i64 {
    let change = value.saturating_mul(percent);
    value.saturating_add(change / 100 + (change % 100).signum())
}

/// [crate::BaseStats] summed up without overflowing.
#[derive(Debug, Clone, Copy, Default)]
struct Totals {
    health: i64,
    mana: i64,
    movement: i64,
    jump: i64,
    strength: i64,
    speed: i64,
}

impl Totals {
    fn plus(self, other: &Self) -> Self {
        Self {
            health: self.health + other.health,
            mana: self.mana + other.mana,
            movement: self.movement + other.movement,
            jump: self.jump + other.jump,
            strength: self.strength + other.strength,
            speed: self.speed + other.speed,
        }
    }
}

impl From<crate::BaseStats> for Totals {
    fn from(stats: crate::BaseStats) -> Self {
        Self {
            health: i64::from(stats.health),
            mana: i64::from(stats.mana),
            movement: i64::from(stats.movement),
            jump: i64::from(stats.jump),
            strength: i64::from(stats.strength),
            speed: i64::from(stats.speed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ActiveStatusEffect, EndedStatusEffect, apply_percent, modified_stats};
    use crate::battle::tests::{MELEE, attack_battle, map, skill, skills, without_status_effects};
    use crate::battle::{AppliedStatusEffect, Battle, BattleUnitId, SkillDefinitions, SkillError};
    use crate::{
        BaseStats, Condition, Definitions, Hex, Id, Modifiers, Skill, SkillEffect, StatusEffect,
        TargetShape, UnitStats,
    };
    use pretty_assertions::assert_eq;

    const AIM: Id<StatusEffect> = Id::from_name("Aim");
    const KILLER_INSTINCT: Id<StatusEffect> = Id::from_name("Killer Instinct");
    const AIM_SKILL: Id<Skill> = Id::from_name("Aim");
    const KILLER_INSTINCT_SKILL: Id<Skill> = Id::from_name("Killer Instinct");

    fn percent(strength: i32, speed: i32) -> BaseStats {
        BaseStats {
            strength,
            speed,
            ..BaseStats::default()
        }
    }

    /// Aim and Killer Instinct as the issue defines them.
    fn status_effects() -> Definitions<StatusEffect> {
        Definitions::from_iter([
            (
                AIM,
                StatusEffect {
                    name: "Aim".to_string(),
                    description: String::new(),
                    modifiers: Modifiers {
                        damage_percent: 150,
                        ..Modifiers::default()
                    },
                    charges: 1,
                    consumed_by: vec![Condition::DealingDamage],
                    broken_by: vec![Condition::Move, Condition::TakingDamage],
                },
            ),
            (
                KILLER_INSTINCT,
                StatusEffect {
                    name: "Killer Instinct".to_string(),
                    description: String::new(),
                    modifiers: Modifiers {
                        percent: percent(20, 20),
                        ..Modifiers::default()
                    },
                    charges: 1,
                    consumed_by: Vec::new(),
                    broken_by: Vec::new(),
                },
            ),
        ])
    }

    /// A skill on the caster only, for 2 AP, applying `status_effect` for `duration`.
    fn self_buff(
        name: &str,
        status_effect: Id<StatusEffect>,
        duration: Option<u8>,
    ) -> (Id<Skill>, Skill) {
        let (id, mut buff) = skill(name, (0, 0), (false, false, true));
        buff.effects = vec![SkillEffect::ApplyStatusEffect {
            status_effect,
            duration,
        }];
        (id, buff)
    }

    /// The skills of [attack_battle], plus Aim and Killer Instinct.
    fn buff_skills() -> Definitions<Skill> {
        let mut skills = skills();
        for (id, skill) in [
            self_buff("Aim", AIM, None),
            self_buff("Killer Instinct", KILLER_INSTINCT, Some(2)),
        ] {
            skills.insert(id, skill);
        }
        skills
    }

    /// An [attack_battle] whose units also know Aim and Killer Instinct. Every unit has an attack damage
    /// of 5, 100 health and a speed of 1, except the returned active unit, which has a speed of 50.
    fn buff_battle(player: &[(i32, i32)], enemy: &[(i32, i32)]) -> (Battle, BattleUnitId) {
        let mut map = map(Vec::new());
        let (mut battle, unit) = attack_battle(&mut map, player, enemy);
        for battle_unit in &mut battle.units {
            battle_unit
                .unit
                .skills
                .extend([AIM_SKILL, KILLER_INSTINCT_SKILL]);
        }
        (battle, unit)
    }

    /// Uses `skill` of the active unit `unit` on `target`.
    fn use_skill(
        battle: &mut Battle,
        unit: BattleUnitId,
        skill: Id<Skill>,
        target: Hex,
    ) -> Result<crate::SkillUse, SkillError> {
        let skills = buff_skills();
        let status_effects = status_effects();
        let definitions = SkillDefinitions {
            skills: &skills,
            status_effects: &status_effects,
        };
        battle.use_skill(&map(Vec::new()), unit, skill, definitions, target)
    }

    fn effects_of(battle: &Battle, unit: BattleUnitId) -> Vec<Id<StatusEffect>> {
        battle
            .unit(unit)
            .unwrap()
            .status_effects()
            .iter()
            .map(|effect| effect.status_effect)
            .collect()
    }

    /// An instance of a status effect with `charges`, consumed by dealing damage and broken by moving.
    fn charged(charges: u8) -> ActiveStatusEffect {
        let definition = StatusEffect {
            name: "Charged".to_string(),
            description: String::new(),
            modifiers: Modifiers::default(),
            charges,
            consumed_by: vec![Condition::DealingDamage],
            broken_by: vec![Condition::Move],
        };
        ActiveStatusEffect::new(Id::from_name("Charged"), &definition, None)
    }

    #[test]
    fn aim_increases_the_next_attacks_damage_by_150_percent_and_is_consumed_by_it() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 1)]);
        let enemy = battle.unit_at(Hex::new(0, 1)).unwrap();

        let aim = use_skill(&mut battle, unit, AIM_SKILL, Hex::new(0, 0)).unwrap();
        assert_eq!(
            vec![AppliedStatusEffect {
                unit,
                status_effect: AIM,
                duration: None,
            }],
            aim.status_effects
        );
        assert_eq!(0, aim.hits[0].damage);
        assert_eq!(vec![AIM], effects_of(&battle, unit));

        // 250 % of 5 is 12.5, rounded up. The plan shows it before the attack, too.
        let plan = battle
            .plan_skill(
                &map(Vec::new()),
                unit,
                MELEE,
                &buff_skills(),
                Hex::new(0, 1),
            )
            .unwrap();
        assert_eq!(13, plan.hits[0].damage);
        let attack = use_skill(&mut battle, unit, MELEE, Hex::new(0, 1)).unwrap();

        assert_eq!(13, attack.hits[0].damage);
        assert_eq!(100 - 13, battle.unit(enemy).unwrap().unit.current_health);
        assert!(effects_of(&battle, unit).is_empty());
        let consumed = vec![EndedStatusEffect {
            unit,
            status_effect: AIM,
        }];
        assert_eq!(consumed, attack.ended_status_effects);
        assert_eq!(consumed, plan.ended_status_effects);
    }

    #[test]
    fn moving_breaks_aim() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);
        use_skill(&mut battle, unit, AIM_SKILL, Hex::new(0, 0)).unwrap();
        let plan = battle
            .plan_move(&map(Vec::new()), unit, Hex::new(1, 0))
            .unwrap();

        let unit_move = battle
            .move_unit(&map(Vec::new()), unit, Hex::new(1, 0))
            .unwrap();

        assert!(effects_of(&battle, unit).is_empty());
        let broken = vec![EndedStatusEffect {
            unit,
            status_effect: AIM,
        }];
        assert_eq!(broken, unit_move.ended_status_effects);
        assert_eq!(broken, plan.ended_status_effects);
    }

    #[test]
    fn moving_without_status_effects_to_break_reports_none_ended() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);

        let unit_move = battle
            .move_unit(&map(Vec::new()), unit, Hex::new(1, 0))
            .unwrap();

        assert!(unit_move.ended_status_effects.is_empty());
    }

    #[test]
    fn taking_damage_breaks_aim() {
        let (mut battle, unit) = buff_battle(&[(0, 0), (1, 0)], &[(0, 3)]);
        let ally = battle.unit_at(Hex::new(1, 0)).unwrap();
        battle.units[ally.0].apply_status_effect(ActiveStatusEffect::new(
            AIM,
            status_effects().get(AIM).unwrap(),
            None,
        ));

        let bonk = use_skill(
            &mut battle,
            unit,
            Id::from_name("Ally Bonk"),
            Hex::new(1, 0),
        )
        .unwrap();

        assert!(effects_of(&battle, ally).is_empty());
        assert_eq!(
            vec![EndedStatusEffect {
                unit: ally,
                status_effect: AIM,
            }],
            bonk.ended_status_effects
        );
    }

    #[test]
    fn a_status_effect_used_up_by_both_damage_conditions_of_one_skill_use_ends_once_as_planned() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);
        let (blast, mut blast_skill) = skill("Self Blast", (0, 4), (true, false, true));
        blast_skill.target_shape = TargetShape::Circle {
            radius: 1,
            falloff_percent: 0,
        };
        let mut skills = buff_skills();
        skills.insert(blast, blast_skill);
        battle.units[unit.0].unit.skills.push(blast);
        let definition = StatusEffect {
            name: "Fragile".to_string(),
            description: String::new(),
            modifiers: Modifiers::default(),
            charges: 2,
            consumed_by: vec![Condition::TakingDamage, Condition::DealingDamage],
            broken_by: Vec::new(),
        };
        let fragile = Id::from_name("Fragile");
        battle.units[unit.0].apply_status_effect(ActiveStatusEffect::new(
            fragile,
            &definition,
            None,
        ));
        let plan = battle
            .plan_skill(&map(Vec::new()), unit, blast, &skills, Hex::new(0, 0))
            .unwrap();

        let blast_use = battle
            .use_skill(
                &map(Vec::new()),
                unit,
                blast,
                without_status_effects(&skills),
                Hex::new(0, 0),
            )
            .unwrap();

        let ended = vec![EndedStatusEffect {
            unit,
            status_effect: fragile,
        }];
        assert_eq!(ended, blast_use.ended_status_effects);
        assert_eq!(ended, plan.ended_status_effects);
        assert!(effects_of(&battle, unit).is_empty());
    }

    #[test]
    fn an_attack_hitting_nobody_does_not_consume_aim() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);
        let (blast, mut blast_skill) = skill("Blast", (1, 4), (true, false, false));
        blast_skill.target_shape = TargetShape::Circle {
            radius: 1,
            falloff_percent: 0,
        };
        let mut skills = buff_skills();
        skills.insert(blast, blast_skill);
        battle.units[unit.0].unit.skills.push(blast);
        use_skill(&mut battle, unit, AIM_SKILL, Hex::new(0, 0)).unwrap();

        let empty = battle
            .use_skill(
                &map(Vec::new()),
                unit,
                blast,
                without_status_effects(&skills),
                Hex::new(-2, 0),
            )
            .unwrap();

        assert!(empty.hits.is_empty());
        assert_eq!(vec![AIM], effects_of(&battle, unit));
    }

    #[test]
    fn killer_instinct_raises_speed_and_strength_by_20_percent_rounded_away_from_zero() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);

        use_skill(&mut battle, unit, KILLER_INSTINCT_SKILL, Hex::new(0, 0)).unwrap();

        let stats = battle.unit(unit).unwrap().stats();
        assert_eq!(60, stats.speed);
        // 20 % of 2 is 0.4, rounded away from zero.
        assert_eq!(3, stats.strength);
        assert_eq!(2, battle.unit(unit).unwrap().unit.stats.strength);
    }

    #[test]
    fn killer_instinct_counts_toward_the_turn_order_and_ends_after_the_units_next_turn() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);
        let enemy = battle.unit_at(Hex::new(0, 3)).unwrap();
        // Charge times: the unit 150, the enemy 101.
        use_skill(&mut battle, unit, KILLER_INSTINCT_SKILL, Hex::new(0, 0)).unwrap();

        // 150 - 100 + 2 unspent AP: 70.
        let first_end = battle.end_turn(unit).unwrap();
        assert_eq!(enemy, first_end.next.unwrap().unit);
        assert!(first_end.ended_status_effects.is_empty());
        assert_eq!(vec![KILLER_INSTINCT], effects_of(&battle, unit));
        assert_eq!(
            Some(1),
            battle.unit(unit).unwrap().status_effects()[0].turns_left
        );

        // After one tick at the speed of 60, not 50: 130.
        assert_eq!(unit, battle.end_turn(enemy).unwrap().next.unwrap().unit);
        assert_eq!(Some(130), battle.charge_time(unit));
        assert_eq!(vec![KILLER_INSTINCT], effects_of(&battle, unit));

        let last_end = battle.end_turn(unit).unwrap();
        assert!(effects_of(&battle, unit).is_empty());
        assert_eq!(50, battle.unit(unit).unwrap().stats().speed);
        assert_eq!(
            vec![EndedStatusEffect {
                unit,
                status_effect: KILLER_INSTINCT,
            }],
            last_end.ended_status_effects
        );
    }

    #[test]
    fn upcoming_turns_account_for_status_effects_running_out() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);
        // The unit acts twice as often as the enemy with Killer Instinct, less often without it.
        let enemy = battle.unit_at(Hex::new(0, 3)).unwrap();
        battle.units[enemy.0].unit.stats.speed = 30;
        use_skill(&mut battle, unit, KILLER_INSTINCT_SKILL, Hex::new(0, 0)).unwrap();
        let upcoming = battle.upcoming_turns(12);

        let mut taken = Vec::new();
        for _ in 0..12 {
            let active = battle.active_turn().unwrap();
            taken.push(active.unit);
            battle.end_turn(active.unit).unwrap();
        }

        assert_eq!(taken, upcoming);
    }

    #[test]
    fn applying_a_status_effect_again_replaces_it() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);
        let enemy = battle.unit_at(Hex::new(0, 3)).unwrap();
        use_skill(&mut battle, unit, KILLER_INSTINCT_SKILL, Hex::new(0, 0)).unwrap();
        battle.end_turn(unit).unwrap();
        battle.end_turn(enemy).unwrap();

        use_skill(&mut battle, unit, KILLER_INSTINCT_SKILL, Hex::new(0, 0)).unwrap();

        let effects = battle.unit(unit).unwrap().status_effects();
        assert_eq!(1, effects.len());
        assert_eq!(Some(2), effects[0].turns_left);
        // Not stacked: still 20 %.
        assert_eq!(60, battle.unit(unit).unwrap().stats().speed);
    }

    #[test]
    fn consuming_removes_one_charge_and_breaking_removes_all() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);
        let battle_unit = &mut battle.units[unit.0];
        battle_unit.apply_status_effect(charged(3));

        battle_unit.trigger(Condition::DealingDamage);
        assert_eq!(2, battle_unit.status_effects()[0].charges);
        battle_unit.trigger(Condition::TakingDamage);
        assert_eq!(2, battle_unit.status_effects()[0].charges);
        battle_unit.trigger(Condition::Move);
        assert!(battle_unit.status_effects().is_empty());

        battle_unit.apply_status_effect(charged(1));
        battle_unit.trigger(Condition::DealingDamage);
        assert!(battle_unit.status_effects().is_empty());
    }

    #[test]
    fn damage_modifiers_add_up_and_apply_to_every_unit_hit_before_rounding() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 1)]);
        let enemy = battle.unit_at(Hex::new(0, 1)).unwrap();
        let mut definition = status_effects().get(AIM).unwrap().clone();
        definition.modifiers.damage_percent = 50;
        battle.units[unit.0].apply_status_effect(ActiveStatusEffect::new(
            Id::from_name("Half"),
            &definition,
            None,
        ));
        definition.modifiers.damage_percent = 100;
        battle.units[unit.0].apply_status_effect(ActiveStatusEffect::new(
            Id::from_name("Full"),
            &definition,
            None,
        ));

        let attack = battle
            .use_skill(
                &map(Vec::new()),
                unit,
                MELEE,
                without_status_effects(&skills()),
                Hex::new(0, 1),
            )
            .unwrap();

        // 250 % of 5.
        assert_eq!(13, attack.hits[0].damage);
        assert_eq!(enemy, attack.hits[0].unit);
    }

    #[test]
    fn a_skill_applying_an_unknown_status_effect_changes_nothing() {
        let (mut battle, unit) = buff_battle(&[(0, 0)], &[(0, 3)]);

        let result = battle.use_skill(
            &map(Vec::new()),
            unit,
            AIM_SKILL,
            without_status_effects(&buff_skills()),
            Hex::new(0, 0),
        );

        assert_eq!(Err(SkillError::UnknownStatusEffect), result);
        assert!(effects_of(&battle, unit).is_empty());
        assert_eq!(4, battle.active_turn().unwrap().action_points);
    }

    #[test]
    fn durations_tick_down_at_the_end_of_the_affected_units_turn_only() {
        let (mut battle, unit) = buff_battle(&[(0, 0), (1, 0)], &[(0, 3)]);
        let ally = battle.unit_at(Hex::new(1, 0)).unwrap();
        battle.units[ally.0].apply_status_effect(ActiveStatusEffect::new(
            KILLER_INSTINCT,
            status_effects().get(KILLER_INSTINCT).unwrap(),
            Some(1),
        ));

        battle.end_turn(unit).unwrap();

        assert_eq!(vec![KILLER_INSTINCT], effects_of(&battle, ally));
    }

    fn stats(value: u32) -> UnitStats {
        UnitStats {
            max_health: value,
            max_mana: value,
            movement: value as u8,
            jump: value as u8,
            strength: value,
            speed: value,
        }
    }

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

    #[test]
    fn flat_modifiers_are_added_before_percentages_are_applied() {
        let modifiers = [
            Modifiers {
                flat: all(5),
                percent: all(10),
                damage_percent: 0,
            },
            Modifiers {
                flat: all(5),
                percent: all(10),
                damage_percent: 0,
            },
        ];

        // (10 + 5 + 5) × 120 %.
        assert_eq!(stats(24), modified_stats(&stats(10), modifiers.iter()));
    }

    #[test]
    fn percentage_changes_are_rounded_away_from_zero() {
        assert_eq!(9, apply_percent(7, 20));
        assert_eq!(5, apply_percent(7, -20));
        assert_eq!(12, apply_percent(10, 20));
        assert_eq!(-9, apply_percent(-7, 20));
    }

    #[test]
    fn a_percentage_of_a_stat_of_0_leaves_it_at_0() {
        let modifiers = Modifiers {
            percent: all(50),
            ..Modifiers::default()
        };

        assert_eq!(stats(0), modified_stats(&stats(0), [modifiers].iter()));
    }

    #[test]
    fn stats_do_not_drop_below_0() {
        let modifiers = Modifiers {
            flat: all(-20),
            ..Modifiers::default()
        };

        assert_eq!(stats(0), modified_stats(&stats(10), [modifiers].iter()));
    }
}
