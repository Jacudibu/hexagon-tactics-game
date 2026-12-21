//! Using skills: whom a skill can target, what it costs and the damage it deals.
//!
//! For now, every skill targets a single unit: a living one on the target tile, within the skill's minimum
//! and maximum hex distance of the caster, that the skill's targeting flags allow. Height and line of
//! sight do not matter. Using a skill spends its AP cost and deals damage, see [attack_damage].
//! A unit at 0 health dies: it leaves the turn order and stays on its tile as a corpse.
//!
//! A use of a skill is resolved in two steps, so later rules can hook into either: [Battle::plan_skill]
//! works out the [SkillHit]s without changing the battle, then [Battle::use_skill] applies them.

use super::timeline::NotEnoughActionPoints;
use super::{Battle, BattleUnit, BattleUnitId, TurnError};
use crate::{Definitions, GameMap, Id, Skill, TeamId, Unit};
use hexx::Hex;
use std::fmt::{Display, Formatter};

/// The damage `attacker` deals with an attack: its base attack plus its strength.
///
/// The base attack is the weapon's for humanoids and the monster's own for monsters, see
/// [Unit::base_attack]. There is no defense for now. A placeholder formula.
#[must_use]
pub(super) fn attack_damage(attacker: &Unit) -> u32 {
    attacker.base_attack.saturating_add(attacker.stats.strength)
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
fn in_range(skill: &Skill, distance: u32) -> bool {
    (u32::from(skill.min_range)..=u32::from(skill.max_range)).contains(&distance)
}

/// What a skill does to one unit it hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillHit {
    pub unit: BattleUnitId,
    /// The health the unit loses. At most the health it had.
    pub damage: u32,
    /// Whether the unit dies of the hit.
    pub died: bool,
}

/// A use of a skill by the active unit, and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillUse {
    pub skill: Id<Skill>,
    /// The tile the skill was used on.
    pub target: Hex,
    /// The action points the skill costs.
    pub action_points: u32,
    /// Every unit the skill hits. For now, single target skills hit exactly the unit on the target tile.
    pub hits: Vec<SkillHit>,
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

    /// The tiles within [Battle::skill_range] with a unit the unit `id` can target with `skill`, whether it
    /// has the action points to use it or not.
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
            .filter(|hex| self.check_target(id, skill_id, skills, *hex).is_ok())
            .collect()
    }

    /// What the active unit `id` using `skill` on the tile at `target` would do, without changing the battle.
    ///
    /// The unit must know the skill and have enough action points left, and the tile must hold a target
    /// the skill allows, see the module documentation.
    pub fn plan_skill(
        &self,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        skills: &Definitions<Skill>,
        target: Hex,
    ) -> Result<SkillUse, SkillError> {
        let turn = self.active_turn().ok_or_else(|| self.no_turn_error())?;
        if turn.unit != id {
            return Err(TurnError::NotTheActiveUnit(turn.unit).into());
        }
        let (target_unit, skill) = self.check_target(id, skill_id, skills, target)?;
        let action_points = u32::from(skill.ap_cost);
        if turn.action_points < action_points {
            return Err(SkillError::NotEnoughActionPoints);
        }

        let (caster, hit) = self
            .unit(id)
            .zip(self.unit(target_unit))
            .ok_or(SkillError::NoTarget)?;
        let health = hit.unit.current_health;
        let damage = attack_damage(&caster.unit).min(health);
        let hits = vec![SkillHit {
            unit: target_unit,
            damage,
            died: damage == health,
        }];

        Ok(SkillUse {
            skill: skill_id,
            target,
            action_points,
            hits,
        })
    }

    /// The active unit `id` uses `skill` on the tile at `target`, as planned by [Battle::plan_skill]: it
    /// spends the skill's AP cost, and every unit hit loses health. Units at 0 health die, leave the turn
    /// order and stay on their tiles as corpses.
    ///
    /// Nothing changes if using the skill fails.
    pub fn use_skill(
        &mut self,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        skills: &Definitions<Skill>,
        target: Hex,
    ) -> Result<SkillUse, SkillError> {
        let skill_use = self.plan_skill(id, skill_id, skills, target)?;

        self.active_turn_mut(id)?
            .spend_action_points(skill_use.action_points)?;

        for hit in &skill_use.hits {
            let Some(unit) = self.units.get_mut(hit.unit.0) else {
                continue;
            };
            unit.unit.current_health = unit.unit.current_health.saturating_sub(hit.damage);
            if hit.died
                && let Some(timeline) = self.timeline.as_mut()
            {
                timeline.remove(hit.unit, &self.units);
            }
        }
        Ok(skill_use)
    }

    /// Why no unit can act now.
    fn no_turn_error(&self) -> TurnError {
        if self.timeline.is_some() {
            TurnError::NoActiveUnit
        } else {
            TurnError::TurnsNotStarted
        }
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

    /// The unit that the unit `id` would target with `skill` on the tile at `target`, ignoring whose turn it
    /// is and the action points.
    fn check_target<'a>(
        &self,
        id: BattleUnitId,
        skill_id: Id<Skill>,
        skills: &'a Definitions<Skill>,
        target: Hex,
    ) -> Result<(BattleUnitId, &'a Skill), SkillError> {
        let (from, skill) = self.caster_and_skill(id, skill_id, skills)?;
        if !in_range(skill, from.unsigned_distance_to(target)) {
            return Err(SkillError::OutOfRange);
        }
        let target_unit = self
            .unit_at(target)
            .filter(|unit| self.is_alive(*unit))
            .ok_or(SkillError::NoTarget)?;
        let (caster_team, target_team) = self
            .unit(id)
            .zip(self.unit(target_unit))
            .map(|(caster, target)| (caster.team, target.team))
            .ok_or(SkillError::NoTarget)?;

        if TargetRelation::of(id, caster_team, target_unit, target_team).is_allowed_by(skill) {
            Ok((target_unit, skill))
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
    /// The tile is closer or farther than the skill's range.
    OutOfRange,
    /// No living unit stands on the tile.
    NoTarget,
    /// The skill's targeting flags do not allow the unit on the tile.
    NotAllowedTarget,
    /// The skill costs more action points than the unit has left.
    NotEnoughActionPoints,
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
            Self::OutOfRange => write!(f, "the tile is out of the skill's range"),
            Self::NoTarget => write!(f, "no living unit stands on the tile"),
            Self::NotAllowedTarget => write!(f, "the skill cannot target the unit on the tile"),
            Self::NotEnoughActionPoints => {
                write!(
                    f,
                    "the unit has not enough action points left for the skill"
                )
            }
        }
    }
}

impl std::error::Error for SkillError {}

#[cfg(test)]
mod tests {
    use super::{TargetRelation, attack_damage, in_range};
    use crate::battle::BattleUnitId;
    use crate::{
        BaseStats, Definitions, Id, Monster, Skill, TeamId, Unit, UnitClass, UnitRace, Weapon,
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
        }
    }

    #[test]
    fn humanoid_damage_is_the_weapons_base_attack_plus_strength() {
        let class = UnitClass {
            name: "Knight".to_string(),
            description: String::new(),
            base_stats: stats(2),
            starting_weapon: Id::from_name("Sword"),
            starting_skills: Vec::new(),
        };
        let race = UnitRace {
            name: "hooman".to_string(),
            description: String::new(),
            base_stats: stats(3),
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

        assert_eq!(7 + 5, attack_damage(&unit));
    }

    #[test]
    fn monster_damage_is_the_monsters_base_attack_plus_strength() {
        let monster = Monster {
            name: "Slime".to_string(),
            description: String::new(),
            base_stats: stats(4),
            base_attack: 3,
            skills: Vec::new(),
        };
        let unit = Unit::new_monster(Id::from_name("Slime"), &monster);

        assert_eq!(3 + 4, attack_damage(&unit));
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
}
