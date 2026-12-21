//! Using skills: whom a skill can target, what it costs and the damage it deals.
//!
//! A skill is used on a map tile within its minimum and maximum hex distance of the caster. Its
//! [TargetShape] decides what it hits:
//! - [TargetShape::Tile]: the living unit on the target tile, which the skill's targeting flags must allow.
//!   Empty tiles cannot be targeted.
//! - [TargetShape::Circle]: every living unit within the circle's radius of the target tile that the
//!   targeting flags allow. Any tile in range can be targeted, empty ones included.
//!
//! Height and line of sight do not matter. Using a skill spends its AP cost and applies the skill's
//! [SkillEffect](crate::SkillEffect)s to every unit hit: it deals damage, see [skill_damage], and applies
//! status effects. A unit at 0 health dies: it leaves the turn order and stays on its tile as a corpse.
//!
//! A use of a skill is resolved in two steps, so later rules can hook into either: [Battle::plan_skill]
//! works out the [SkillHit]s without changing the battle, then [Battle::use_skill] applies them. The plan
//! already includes the caster's damage modifiers, such as a prep skill's bonus.

use super::status_effects::{ActiveStatusEffect, EndedStatusEffect};
use super::timeline::NotEnoughActionPoints;
use super::{Battle, BattleOutcome, BattleUnit, BattleUnitId, TurnError};
use crate::{Condition, Definitions, GameMap, Id, Skill, StatusEffect, TargetShape, TeamId};
use hexx::Hex;
use std::fmt::{Display, Formatter};

/// The damage `attacker` deals with an attack: its base attack plus its strength in battle.
///
/// The base attack is the weapon's for humanoids and the monster's own for monsters, see
/// [Unit::base_attack](crate::Unit::base_attack). There is no defense for now. A placeholder formula.
#[must_use]
pub(super) fn attack_damage(attacker: &BattleUnit) -> u32 {
    attacker
        .unit
        .base_attack
        .saturating_add(attacker.stats().strength)
}

/// The damage `skill` deals to a unit `steps` away from the tile it is used on, for an [attack_damage] of
/// `attack` and a damage modifier of `modifier_percent`. Skills without damage deal at least 1, too, so
/// check [Skill::damage_percent] first.
///
/// The attack damage is scaled by the skill's damage percent, less a circle's `falloff_percent`
/// percentage points per step: with a falloff of 33, a unit one step away takes 67 % of a 100 % skill's
/// damage. A negative falloff increases the damage instead. Then the damage modifier is applied: 150 adds
/// 150 %. The damage is rounded up only after that, and is always at least 1.
#[must_use]
pub(super) fn skill_damage(attack: u32, skill: &Skill, steps: u32, modifier_percent: i32) -> u32 {
    let falloff = match skill.target_shape {
        TargetShape::Tile => 0,
        TargetShape::Circle {
            falloff_percent, ..
        } => i64::from(falloff_percent),
    };
    let percent = i64::from(skill.damage_percent().unwrap_or(0)) - falloff * i64::from(steps);
    let modifier = (100 + i64::from(modifier_percent)).max(0);
    let damage = u64::try_from(i64::from(attack) * percent * modifier)
        .map_or(0, |scaled| scaled.div_ceil(100 * 100));
    u32::try_from(damage).unwrap_or(u32::MAX).max(1)
}

/// The definitions using a skill needs.
#[derive(Debug, Clone, Copy)]
pub struct SkillDefinitions<'a> {
    pub skills: &'a Definitions<Skill>,
    pub status_effects: &'a Definitions<StatusEffect>,
}

/// How a skill's target is related to its caster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TargetRelation {
    /// The caster itself.
    Caster,
    /// Another unit of the caster's team.
    Ally,
    /// A unit of another team.
    Enemy,
}

impl TargetRelation {
    fn of(caster: BattleUnitId, caster_team: TeamId, target: BattleUnitId, team: TeamId) -> Self {
        if caster == target {
            Self::Caster
        } else if caster_team.is_ally_of(team) {
            Self::Ally
        } else {
            Self::Enemy
        }
    }

    /// Whether `skill`'s targeting flags allow a target of this relation.
    pub(super) fn is_allowed_by(self, skill: &Skill) -> bool {
        match self {
            Self::Caster => skill.can_target_self,
            Self::Ally => skill.can_target_allies,
            Self::Enemy => skill.can_target_enemies,
        }
    }
}

/// Whether `distance` lies within `skill`'s minimum and maximum range.
/// The status effects that end when the units `hits` take their damage and the caster `id` deals it, in
/// the order [Battle::use_skill] applies those conditions. Changes the status effects in `units`, so
/// predicting it works on a copy.
fn ended_by_damage(
    units: &mut [BattleUnit],
    id: BattleUnitId,
    hits: &[SkillHit],
) -> Vec<EndedStatusEffect> {
    let mut ended = Vec::new();
    for hit in hits.iter().filter(|hit| hit.damage > 0) {
        if let Some(unit) = units.get_mut(hit.unit.0) {
            ended.extend(EndedStatusEffect::of(
                hit.unit,
                unit.trigger(Condition::TakingDamage),
            ));
        }
    }
    if hits.iter().any(|hit| hit.damage > 0)
        && let Some(caster) = units.get_mut(id.0)
    {
        ended.extend(EndedStatusEffect::of(
            id,
            caster.trigger(Condition::DealingDamage),
        ));
    }
    ended
}

fn in_range(skill: &Skill, distance: u32) -> bool {
    (u32::from(skill.min_range)..=u32::from(skill.max_range)).contains(&distance)
}

/// What a skill does to one unit it hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillHit {
    pub unit: BattleUnitId,
    /// The damage dealt to the unit, 0 for a skill without damage. It loses as much health, down to 0.
    pub damage: u32,
    /// Whether the unit dies of the hit.
    pub died: bool,
}

/// A status effect a skill applies to a unit it hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedStatusEffect {
    pub unit: BattleUnitId,
    pub status_effect: Id<StatusEffect>,
    /// The turns of the unit it lasts, or `None` if it lasts until it runs out of charges.
    pub duration: Option<u8>,
}

/// A use of a skill by the active unit, and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillUse {
    pub skill: Id<Skill>,
    /// The tile the skill was used on.
    pub target: Hex,
    /// Every map tile the skill covers, see [TargetShape::covered_tiles]: the target tile first.
    pub area: Vec<Hex>,
    /// The action points the skill costs.
    pub action_points: u32,
    /// Every unit the skill hits, in the order of [SkillUse::area]: a [TargetShape::Tile] skill hits
    /// exactly the unit on the target tile.
    pub hits: Vec<SkillHit>,
    /// Every status effect the skill applies, to the units hit that survive, in the order of
    /// [SkillUse::hits].
    pub status_effects: Vec<AppliedStatusEffect>,
    /// Every status effect that ends as the units hit take damage and the caster deals it, before the
    /// skill's own status effects are applied. A status effect can end and be applied again by the same use.
    pub ended_status_effects: Vec<EndedStatusEffect>,
    /// How the battle ends if this use of the skill decides it, or `None` if the battle goes on.
    pub outcome: Option<BattleOutcome>,
}

impl BattleUnit {
    /// Whether the unit still has health. Dead units stay on their tile as corpses.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        self.unit.current_health > 0
    }
}

impl Battle {
    /// Whether the unit `id` is part of the battle and alive.
    #[must_use]
    pub fn is_alive(&self, id: BattleUnitId) -> bool {
        self.unit(id).is_some_and(BattleUnit::is_alive)
    }

    /// Every tile of `map` within the range of `skill` around the unit `id`, whether a unit stands there
    /// or not. Empty if the unit is not placed or does not know the skill.
    #[must_use]
    pub fn skill_range(
        &self,
        map: &GameMap,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        skills: &Definitions<Skill>,
    ) -> Vec<Hex> {
        let Ok((from, skill)) = self.caster_and_skill(id, skill_id, skills) else {
            return Vec::new();
        };
        let mut tiles: Vec<Hex> = from
            .range(u32::from(skill.max_range))
            .filter(|hex| in_range(skill, from.unsigned_distance_to(*hex)))
            .filter(|hex| map.get_tile(*hex).is_some())
            .collect();
        tiles.sort_by_key(|hex| (hex.x, hex.y));
        tiles
    }

    /// The tiles within [Battle::skill_range] the unit `id` can use `skill` on, whether it has the action
    /// points to use it or not: those with a unit it can target for a [TargetShape::Tile] skill, all of
    /// them for a [TargetShape::Circle] skill.
    #[must_use]
    pub fn skill_targets(
        &self,
        map: &GameMap,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        skills: &Definitions<Skill>,
    ) -> Vec<Hex> {
        self.skill_range(map, id, skill_id, skills)
            .into_iter()
            .filter(|hex| self.check_target(map, id, skill_id, skills, *hex).is_ok())
            .collect()
    }

    /// What the active unit `id` using `skill` on the tile at `target` would do, without changing the battle.
    ///
    /// The unit must know the skill and have enough action points left, and the tile must be a valid target
    /// of the skill, see the module documentation.
    pub fn plan_skill(
        &self,
        map: &GameMap,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        skills: &Definitions<Skill>,
        target: Hex,
    ) -> Result<SkillUse, SkillError> {
        let turn = self.active_turn().ok_or_else(|| self.no_turn_error())?;
        if turn.unit != id {
            return Err(TurnError::NotTheActiveUnit(turn.unit).into());
        }
        let skill = self.check_target(map, id, skill_id, skills, target)?;
        let action_points = u32::from(skill.ap_cost);
        if turn.action_points < action_points {
            return Err(SkillError::NotEnoughActionPoints);
        }

        let (attack, modifier) = self
            .unit(id)
            .map(|caster| (attack_damage(caster), caster.damage_modifier_percent()))
            .ok_or(SkillError::NotItsSkill)?;
        let deals_damage = skill.damage_percent().is_some();
        let area: Vec<Hex> = skill
            .target_shape
            .covered_tiles(target)
            .into_iter()
            .filter(|hex| map.get_tile(*hex).is_some())
            .collect();
        let hits: Vec<SkillHit> = area
            .iter()
            .filter_map(|hex| {
                let unit = self.unit_at(*hex)?;
                self.check_hit(id, skill, unit).ok()?;
                let health = self.unit(unit)?.unit.current_health;
                let damage = if deals_damage {
                    skill_damage(attack, skill, target.unsigned_distance_to(*hex), modifier)
                } else {
                    0
                };
                Some(SkillHit {
                    unit,
                    damage,
                    died: damage >= health,
                })
            })
            .collect();
        let status_effects = hits
            .iter()
            .filter(|hit| !hit.died)
            .flat_map(|hit| {
                skill
                    .applied_status_effects()
                    .map(|(status_effect, duration)| AppliedStatusEffect {
                        unit: hit.unit,
                        status_effect,
                        duration,
                    })
            })
            .collect();
        let dying: Vec<BattleUnitId> = hits
            .iter()
            .filter(|hit| hit.died)
            .map(|hit| hit.unit)
            .collect();
        let outcome = self.outcome_if_dying(&dying);
        let ended_status_effects = ended_by_damage(&mut self.units.clone(), id, &hits);

        Ok(SkillUse {
            skill: skill_id,
            target,
            area,
            action_points,
            hits,
            status_effects,
            ended_status_effects,
            outcome,
        })
    }

    /// The active unit `id` uses `skill` on the tile at `target`, as planned by [Battle::plan_skill]: it
    /// spends the skill's AP cost, and every unit hit loses health. Units at 0 health die, leave the turn
    /// order and stay on their tiles as corpses.
    ///
    /// Losing health is a [Condition::TakingDamage] for the unit hit. Dealing damage to at least one unit
    /// is a [Condition::DealingDamage] for the caster, once per use. The skill's status effects are applied
    /// after that, to the units hit that survive.
    ///
    /// The battle ends right away once one side has no living units left, even in the middle of the turn,
    /// see [BattleOutcome]. [SkillUse::outcome] reports it.
    ///
    /// Nothing changes if using the skill fails.
    pub fn use_skill(
        &mut self,
        map: &GameMap,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        definitions: SkillDefinitions,
        target: Hex,
    ) -> Result<SkillUse, SkillError> {
        let mut skill_use = self.plan_skill(map, id, skill_id, definitions.skills, target)?;
        let status_effects = skill_use
            .status_effects
            .iter()
            .map(|applied| {
                let definition = definitions
                    .status_effects
                    .get(applied.status_effect)
                    .ok_or(SkillError::UnknownStatusEffect)?;
                let effect =
                    ActiveStatusEffect::new(applied.status_effect, definition, applied.duration);
                Ok((applied.unit, effect))
            })
            .collect::<Result<Vec<_>, SkillError>>()?;

        self.active_turn_mut(id)?
            .spend_action_points(skill_use.action_points)?;

        // Keep the order of the conditions in step with ended_by_damage, which predicts what they end.
        let mut ended = Vec::new();
        for hit in skill_use.hits.iter().filter(|hit| hit.damage > 0) {
            let Some(unit) = self.units.get_mut(hit.unit.0) else {
                continue;
            };
            unit.unit.current_health = unit.unit.current_health.saturating_sub(hit.damage);
            ended.extend(EndedStatusEffect::of(
                hit.unit,
                unit.trigger(Condition::TakingDamage),
            ));
            if hit.died
                && let Some(timeline) = self.timeline.as_mut()
            {
                timeline.remove(hit.unit, &self.units);
            }
        }
        if skill_use.hits.iter().any(|hit| hit.damage > 0)
            && let Some(caster) = self.units.get_mut(id.0)
        {
            ended.extend(EndedStatusEffect::of(
                id,
                caster.trigger(Condition::DealingDamage),
            ));
        }
        debug_assert_eq!(skill_use.ended_status_effects, ended);
        skill_use.ended_status_effects = ended;
        for (unit, effect) in status_effects {
            if let Some(unit) = self.units.get_mut(unit.0) {
                unit.apply_status_effect(effect);
            }
        }
        skill_use.outcome = self.check_outcome();
        Ok(skill_use)
    }

    /// Where the unit `id` stands, and the skill it knows.
    fn caster_and_skill<'a>(
        &self,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        skills: &'a Definitions<Skill>,
    ) -> Result<(Hex, &'a Skill), SkillError> {
        let caster = self.unit(id).ok_or(SkillError::NotItsSkill)?;
        if !caster.unit.skills.contains(&skill_id) {
            return Err(SkillError::NotItsSkill);
        }
        let skill = skills.get(skill_id).ok_or(SkillError::UnknownSkill)?;
        let from = self.position(id).ok_or(SkillError::NoTarget)?;
        Ok((from, skill))
    }

    /// The skill, if the unit `id` can use `skill` on the tile at `target`, ignoring whose turn it is and the
    /// action points.
    fn check_target<'a>(
        &self,
        map: &GameMap,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        skills: &'a Definitions<Skill>,
        target: Hex,
    ) -> Result<&'a Skill, SkillError> {
        let (from, skill) = self.caster_and_skill(id, skill_id, skills)?;
        if !in_range(skill, from.unsigned_distance_to(target)) || map.get_tile(target).is_none() {
            return Err(SkillError::OutOfRange);
        }
        match skill.target_shape {
            TargetShape::Tile => {
                let target_unit = self.unit_at(target).ok_or(SkillError::NoTarget)?;
                self.check_hit(id, skill, target_unit)?;
            }
            TargetShape::Circle { .. } => {}
        }
        Ok(skill)
    }

    /// A tile on which the unit `id`, if it stood on the tile at `from`, could use `skill` so that it hits the
    /// unit `target`, ignoring whose turn it is and the action points. `None` if there is none.
    ///
    /// The target's own tile comes first, then the tiles farther from it.
    pub(super) fn attack_target_tile(
        &self,
        map: &GameMap,
        id: BattleUnitId,
        skill: &Skill,
        from: Hex,
        target: BattleUnitId,
    ) -> Option<Hex> {
        self.check_hit(id, skill, target).ok()?;
        let target_hex = self.position(target)?;
        skill
            .target_shape
            .covered_tiles(target_hex)
            .into_iter()
            .find(|hex| {
                map.get_tile(*hex).is_some() && in_range(skill, from.unsigned_distance_to(*hex))
            })
    }

    /// Whether `skill` used by the unit `id` can hit the unit `target`: a living one its targeting flags
    /// allow.
    fn check_hit(
        &self,
        id: BattleUnitId,
        skill: &Skill,
        target: BattleUnitId,
    ) -> Result<(), SkillError> {
        let (caster, hit) = self
            .unit(id)
            .zip(self.unit(target))
            .ok_or(SkillError::NoTarget)?;
        if !hit.is_alive() {
            return Err(SkillError::NoTarget);
        }
        if TargetRelation::of(id, caster.team, target, hit.team).is_allowed_by(skill) {
            Ok(())
        } else {
            Err(SkillError::NotAllowedTarget)
        }
    }
}

/// Why a unit could not use a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillError {
    /// It is not the unit's turn.
    NotItsTurn(TurnError),
    /// The unit does not know the skill.
    NotItsSkill,
    /// The skill is not among the skill definitions.
    UnknownSkill,
    /// The tile is closer or farther than the skill's range, or not on the map.
    OutOfRange,
    /// No living unit stands on the tile.
    NoTarget,
    /// The skill's targeting flags do not allow the unit on the tile.
    NotAllowedTarget,
    /// The skill costs more action points than the unit has left.
    NotEnoughActionPoints,
    /// A status effect the skill applies is not among the status effect definitions.
    UnknownStatusEffect,
}

impl From<TurnError> for SkillError {
    fn from(error: TurnError) -> Self {
        Self::NotItsTurn(error)
    }
}

impl From<NotEnoughActionPoints> for SkillError {
    fn from(_: NotEnoughActionPoints) -> Self {
        Self::NotEnoughActionPoints
    }
}

impl Display for SkillError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotItsTurn(error) => write!(f, "{error}"),
            Self::NotItsSkill => write!(f, "the unit does not know the skill"),
            Self::UnknownSkill => write!(f, "the skill is not defined"),
            Self::OutOfRange => write!(f, "the tile is out of the skill's range or off the map"),
            Self::NoTarget => write!(f, "no living unit stands on the tile"),
            Self::NotAllowedTarget => write!(f, "the skill cannot target the unit on the tile"),
            Self::NotEnoughActionPoints => {
                write!(
                    f,
                    "the unit has not enough action points left for the skill"
                )
            }
            Self::UnknownStatusEffect => {
                write!(f, "a status effect of the skill is not defined")
            }
        }
    }
}

impl std::error::Error for SkillError {}

#[cfg(test)]
mod tests {
    use super::{TargetRelation, attack_damage, in_range, skill_damage};
    use crate::battle::{BattleUnit, BattleUnitId};
    use crate::{
        BaseStats, Definitions, Hex, Id, Monster, Skill, SkillEffect, StatGrowth, TargetShape,
        TeamId, Unit, UnitClass, UnitRace, Weapon,
    };
    use pretty_assertions::assert_eq;

    fn stats(strength: i32) -> BaseStats {
        BaseStats {
            health: 10,
            mana: 0,
            movement: 3,
            jump: 1,
            strength,
            speed: 1,
        }
    }

    fn skill(enemies: bool, allies: bool, caster: bool) -> Skill {
        Skill {
            name: "Test".to_string(),
            description: String::new(),
            ap_cost: 2,
            min_range: 2,
            max_range: 4,
            can_target_enemies: enemies,
            can_target_allies: allies,
            can_target_self: caster,
            target_shape: TargetShape::Tile,
            effects: vec![SkillEffect::Damage { percent: 100 }],
        }
    }

    /// A [TargetShape::Circle] skill dealing `damage_percent` with `falloff_percent`.
    fn circle(damage_percent: u16, falloff_percent: i8) -> Skill {
        Skill {
            target_shape: TargetShape::Circle {
                radius: 3,
                falloff_percent,
            },
            effects: vec![SkillEffect::Damage {
                percent: damage_percent,
            }],
            ..skill(true, false, false)
        }
    }

    #[test]
    fn humanoid_damage_is_the_weapons_base_attack_plus_strength() {
        let class = UnitClass {
            name: "Knight".to_string(),
            description: String::new(),
            base_stats: stats(2),
            growth: StatGrowth::default(),
            starting_weapon: Id::from_name("Sword"),
            starting_skills: Vec::new(),
        };
        let race = UnitRace {
            name: "hooman".to_string(),
            description: String::new(),
            base_stats: stats(3),
            growth: StatGrowth::default(),
            names: Vec::new(),
        };
        let weapons = Definitions::from_iter([(
            Id::from_name("Sword"),
            Weapon {
                name: "Sword".to_string(),
                description: String::new(),
                base_stats: stats(0),
                base_attack: 7,
                basic_attack: Id::from_name("Melee Attack"),
            },
        )]);
        let unit = Unit::new_humanoid(
            "Bob".to_string(),
            Id::from_name("Knight"),
            &class,
            Id::from_name("hooman"),
            &race,
            &weapons,
        )
        .unwrap();

        assert_eq!(7 + 5, attack_damage(&BattleUnit::new(unit, TeamId::Player)));
    }

    #[test]
    fn monster_damage_is_the_monsters_base_attack_plus_strength() {
        let monster = Monster {
            name: "Slime".to_string(),
            description: String::new(),
            base_stats: stats(4),
            growth: StatGrowth::default(),
            threat: crate::Threat::default(),
            base_attack: 3,
            skills: Vec::new(),
        };
        let unit = Unit::new_monster(Id::from_name("Slime"), &monster);

        assert_eq!(3 + 4, attack_damage(&BattleUnit::new(unit, TeamId::Enemy)));
    }

    #[test]
    fn targets_are_the_caster_allies_and_enemies_by_team() {
        let caster = BattleUnitId(0);
        let other = BattleUnitId(1);

        assert_eq!(
            TargetRelation::Caster,
            TargetRelation::of(caster, TeamId::Player, caster, TeamId::Player)
        );
        assert_eq!(
            TargetRelation::Ally,
            TargetRelation::of(caster, TeamId::Player, other, TeamId::Player)
        );
        assert_eq!(
            TargetRelation::Enemy,
            TargetRelation::of(caster, TeamId::Player, other, TeamId::Enemy)
        );
    }

    #[test]
    fn each_flag_allows_only_its_kind_of_target() {
        let relations = [
            TargetRelation::Enemy,
            TargetRelation::Ally,
            TargetRelation::Caster,
        ];
        let skills = [
            skill(true, false, false),
            skill(false, true, false),
            skill(false, false, true),
        ];

        for (index, skill) in skills.iter().enumerate() {
            for (other, relation) in relations.iter().enumerate() {
                assert_eq!(
                    index == other,
                    relation.is_allowed_by(skill),
                    "{relation:?}"
                );
            }
        }
    }

    #[test]
    fn range_includes_the_minimum_and_maximum_distance() {
        let skill = skill(true, false, false);

        let allowed: Vec<u32> = (0..6)
            .filter(|distance| in_range(&skill, *distance))
            .collect();

        assert_eq!(vec![2, 3, 4], allowed);
    }

    #[test]
    fn a_circle_covers_every_tile_within_its_radius() {
        let center = Hex::new(2, -1);
        let shape = TargetShape::Circle {
            radius: 2,
            falloff_percent: 0,
        };

        let tiles = shape.covered_tiles(center);

        // 1 center tile, 6 tiles one step away, 12 tiles two steps away.
        assert_eq!(1 + 6 + 12, tiles.len());
        assert_eq!(center, tiles[0]);
        assert!(center.range(2).all(|hex| tiles.contains(&hex)));
        assert!(
            tiles
                .iter()
                .all(|hex| center.unsigned_distance_to(*hex) <= 2)
        );
    }

    #[test]
    fn a_circle_of_radius_0_and_a_tile_cover_only_the_target_tile() {
        let center = Hex::new(1, 1);
        let point = TargetShape::Circle {
            radius: 0,
            falloff_percent: 50,
        };

        assert_eq!(vec![center], point.covered_tiles(center));
        assert_eq!(vec![center], TargetShape::Tile.covered_tiles(center));
    }

    #[test]
    fn damage_percent_scales_the_attack_damage() {
        let mut half = skill(true, false, false);
        half.effects = vec![SkillEffect::Damage { percent: 50 }];

        assert_eq!(10, skill_damage(10, &skill(true, false, false), 0, 0));
        assert_eq!(5, skill_damage(10, &half, 0, 0));
    }

    #[test]
    fn falloff_reduces_damage_by_its_percentage_points_per_step_from_the_center() {
        let skill = circle(100, 33);

        // 100 %, then 67 %, 34 % and 1 %.
        assert_eq!(300, skill_damage(300, &skill, 0, 0));
        assert_eq!(201, skill_damage(300, &skill, 1, 0));
        assert_eq!(102, skill_damage(300, &skill, 2, 0));
        assert_eq!(3, skill_damage(300, &skill, 3, 0));
    }

    #[test]
    fn negative_falloff_increases_damage_per_step_from_the_center() {
        let skill = circle(100, -25);

        assert_eq!(20, skill_damage(20, &skill, 0, 0));
        assert_eq!(25, skill_damage(20, &skill, 1, 0));
        assert_eq!(30, skill_damage(20, &skill, 2, 0));
    }

    #[test]
    fn falloff_starts_from_the_damage_percent() {
        // 150 % less 33 percentage points: 117 %.
        assert_eq!(117, skill_damage(100, &circle(150, 33), 1, 0));
    }

    #[test]
    fn the_damage_modifier_applies_before_the_damage_is_rounded() {
        // 67 % of 10 is 6.7, 250 % of that 16.75.
        assert_eq!(17, skill_damage(10, &circle(100, 33), 1, 150));
        // 100 % less 50 %.
        assert_eq!(5, skill_damage(10, &circle(100, 33), 0, -50));
        // Never below 1.
        assert_eq!(1, skill_damage(10, &circle(100, 33), 0, -300));
    }

    #[test]
    fn damage_is_rounded_up() {
        // 67 % of 10 is 6.7, 34 % of 10 is 3.4.
        let skill = circle(100, 33);

        assert_eq!(7, skill_damage(10, &skill, 1, 0));
        assert_eq!(4, skill_damage(10, &skill, 2, 0));
    }

    #[test]
    fn damage_is_always_at_least_1() {
        let skill = circle(100, 60);

        // 40 % of 1 is 0.4, rounded up to 1.
        assert_eq!(1, skill_damage(1, &skill, 1, 0));
        // -20 %.
        assert_eq!(1, skill_damage(10, &skill, 2, 0));
        // No attack damage at all.
        assert_eq!(1, skill_damage(0, &skill, 0, 0));
        assert_eq!(1, skill_damage(0, &self::skill(true, false, false), 0, 0));
    }
}
