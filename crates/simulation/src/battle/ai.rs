//! A simple AI: the active unit moves towards the closest enemy and attacks it.
//!
//! The AI decides one command at a time, by looking at the battle as it is, see [Battle::ai_command]. It uses
//! the same commands and checks as the player: whoever controls the unit applies the command with
//! [Battle::move_unit], [Battle::use_skill] or [Battle::end_turn], then asks for the next one.
//!
//! 1. **Attacks:** the unit's attacks are the skills it knows that deal damage and can target enemies.
//! 2. **Target:** the living enemy with the shortest path to an attack tile: a tile from which one of the
//!    unit's attacks can hit it. The path follows the movement rules but is not limited by the action
//!    points, and the tile the unit stands on is 0 steps away. Ties go to the enemy with the lowest health,
//!    then to the one placed first. Without any enemy that has an attack tile the unit can get to, the unit
//!    ends its turn.
//! 3. **Attack:** standing on an attack tile, the unit does not move. It uses the first of its attacks, in
//!    the order of its skills, that it can afford and that hits the target from there.
//! 4. **Move:** otherwise, it moves along the path towards the closest attack tile, as far as its action
//!    points allow, even if it cannot attack afterwards.
//! 5. **End turn:** when it can do none of that.

use super::{Battle, BattleUnitId, path_params};
use crate::pathfinding::{find_path, reachable_tiles};
use crate::{Definitions, GameMap, Id, Skill};
use hexx::Hex;
use std::collections::HashMap;

/// What the AI wants its active unit to do next, through the same commands as the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCommand {
    /// Move `unit` to the tile at `to`, see [Battle::move_unit].
    Move { unit: BattleUnitId, to: Hex },
    /// Have `unit` use `skill` on the tile at `target`, see [Battle::use_skill].
    UseSkill {
        unit: BattleUnitId,
        skill: Id<Skill>,
        target: Hex,
    },
    /// End the turn of `unit`, see [Battle::end_turn].
    EndTurn { unit: BattleUnitId },
}

/// The enemy the AI goes for, and the closest tile it can attack it from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Target {
    unit: BattleUnitId,
    attack_tile: Hex,
}

impl Battle {
    /// The next command for the active unit, as the AI sees it, see the [module documentation](self).
    /// `None` if no unit is active, e.g. while placing or once the battle has ended.
    ///
    /// The AI does not care which team owns the unit; the caller decides whom it controls.
    #[must_use]
    pub fn ai_command(&self, map: &GameMap, skills: &Definitions<Skill>) -> Option<AiCommand> {
        let unit = self.active_turn()?.unit;
        let end_turn = AiCommand::EndTurn { unit };
        let Some(from) = self.position(unit) else {
            return Some(end_turn);
        };
        let Some(target) = self.ai_target(map, unit, from, skills) else {
            return Some(end_turn);
        };

        let command = if target.attack_tile == from {
            self.ai_attack(map, unit, target.unit, skills)
        } else {
            self.ai_move(map, unit, from, target.attack_tile)
        };
        Some(command.unwrap_or(end_turn))
    }

    /// The skills of `unit` the AI attacks with, in the order the unit knows them.
    fn ai_attacks<'a>(
        &self,
        unit: BattleUnitId,
        skills: &'a Definitions<Skill>,
    ) -> Vec<(Id<Skill>, &'a Skill)> {
        let Some(battle_unit) = self.unit(unit) else {
            return Vec::new();
        };
        battle_unit
            .unit
            .skills
            .iter()
            .filter_map(|id| skills.get(*id).map(|skill| (*id, skill)))
            .filter(|(_, skill)| skill.can_target_enemies && skill.damage_percent().is_some())
            .collect()
    }

    /// The enemy of `unit` with the shortest path to a tile `unit` can attack it from, see the
    /// [module documentation](self) for the ties.
    fn ai_target(
        &self,
        map: &GameMap,
        unit: BattleUnitId,
        from: Hex,
        skills: &Definitions<Skill>,
    ) -> Option<Target> {
        let attacker = self.unit(unit)?;
        let attacks = self.ai_attacks(unit, skills);
        let occupants = self.occupants_for(unit);
        let mut steps: HashMap<Hex, u32> =
            reachable_tiles(map, from, path_params(attacker, u32::MAX, &occupants));
        steps.insert(from, 0);
        // Sorted, so ties between equally close attack tiles are broken the same way every time.
        let mut tiles: Vec<(Hex, u32)> = steps.into_iter().collect();
        tiles.sort_by_key(|(hex, steps)| (*steps, hex.x, hex.y));

        self.placed_units()
            .enumerate()
            .filter(|(_, (other, _))| {
                self.unit(*other)
                    .is_some_and(|other| other.is_alive() && other.team.is_enemy_of(attacker.team))
            })
            .filter_map(|(placement_order, (enemy, _))| {
                let (attack_tile, steps) = tiles.iter().copied().find(|(tile, _)| {
                    attacks.iter().any(|(_, skill)| {
                        self.attack_target_tile(map, unit, skill, *tile, enemy)
                            .is_some()
                    })
                })?;
                let health = self.unit(enemy)?.unit.current_health;
                Some((
                    (steps, health, placement_order),
                    Target {
                        unit: enemy,
                        attack_tile,
                    },
                ))
            })
            .min_by_key(|(key, _)| *key)
            .map(|(_, target)| target)
    }

    /// The first attack the active unit `unit` can afford and hit `target` with from where it stands.
    fn ai_attack(
        &self,
        map: &GameMap,
        unit: BattleUnitId,
        target: BattleUnitId,
        skills: &Definitions<Skill>,
    ) -> Option<AiCommand> {
        let from = self.position(unit)?;
        self.ai_attacks(unit, skills)
            .into_iter()
            .find_map(|(skill_id, skill)| {
                let tile = self.attack_target_tile(map, unit, skill, from, target)?;
                self.plan_skill(map, unit, skill_id, skills, tile).ok()?;
                Some(AiCommand::UseSkill {
                    unit,
                    skill: skill_id,
                    target: tile,
                })
            })
    }

    /// A move of the active unit `unit` along the shortest path from `from` towards `attack_tile`, to the
    /// farthest tile of it the unit can move to in this turn. `None` if it cannot take a single step of it.
    fn ai_move(
        &self,
        map: &GameMap,
        unit: BattleUnitId,
        from: Hex,
        attack_tile: Hex,
    ) -> Option<AiCommand> {
        let mover = self.unit(unit)?;
        let occupants = self.occupants_for(unit);
        let path = find_path(
            map,
            from,
            attack_tile,
            path_params(mover, u32::MAX, &occupants),
        )?;
        let reachable = self.reachable_tiles(map, unit);
        // Every tile of a shortest path is reached the shortest way along it, so the farthest one the unit
        // can move to is as close to the attack tile as it gets in this turn.
        let to = path
            .into_tiles()
            .into_iter()
            .rev()
            .find(|hex| reachable.iter().any(|tile| tile.hex == *hex))?;
        self.plan_move(map, unit, to).ok()?;
        Some(AiCommand::Move { unit, to })
    }
}

#[cfg(test)]
mod tests {
    use super::AiCommand;
    use crate::battle::tests::{
        MELEE, add_enemy, attack_battle, health, map, skill, skills, without_status_effects,
    };
    use crate::battle::{Battle, BattleUnitId, TurnError};
    use crate::{Definitions, GameMap, Hex, Id, Skill, TeamId};
    use pretty_assertions::assert_eq;

    /// An [attack_battle] in which the enemy on the first `enemy` position takes its turn, after the
    /// squad units ended theirs. The enemy only knows [MELEE]. Returns the battle and the enemy.
    fn ai_battle(
        map: &mut GameMap,
        player: &[(i32, i32)],
        enemy: (i32, i32),
    ) -> (Battle, BattleUnitId) {
        let (mut battle, _) = attack_battle(map, player, &[enemy]);
        let ai = battle.unit_at(Hex::new(enemy.0, enemy.1)).unwrap();
        battle.units[ai.0].unit.skills = vec![MELEE];
        end_turns_until(&mut battle, ai);
        (battle, ai)
    }

    fn end_turns_until(battle: &mut Battle, unit: BattleUnitId) {
        while let Some(turn) = battle.active_turn()
            && turn.unit != unit
        {
            battle.end_turn(turn.unit).unwrap();
        }
        assert_eq!(unit, battle.active_turn().unwrap().unit);
    }

    fn squad_unit_at(battle: &Battle, hex: (i32, i32)) -> BattleUnitId {
        let unit = battle.unit_at(Hex::new(hex.0, hex.1)).unwrap();
        assert_eq!(TeamId::Player, battle.unit(unit).unwrap().team);
        unit
    }

    fn command(battle: &Battle, map: &GameMap) -> AiCommand {
        battle.ai_command(map, &skills()).unwrap()
    }

    /// Applies `command` through the same functions the player's commands use.
    fn apply(battle: &mut Battle, map: &GameMap, command: AiCommand) {
        match command {
            AiCommand::Move { unit, to } => {
                battle.move_unit(map, unit, to).unwrap();
            }
            AiCommand::UseSkill {
                unit,
                skill,
                target,
            } => {
                battle
                    .use_skill(map, unit, skill, without_status_effects(&skills()), target)
                    .unwrap();
            }
            AiCommand::EndTurn { unit } => {
                battle.end_turn(unit).unwrap();
            }
        }
    }

    /// Applies the AI's commands for the active unit until it ends its turn, and returns them.
    fn take_turn(battle: &mut Battle, map: &GameMap) -> Vec<AiCommand> {
        let mut commands = Vec::new();
        loop {
            let command = command(battle, map);
            commands.push(command);
            apply(battle, map, command);
            if matches!(command, AiCommand::EndTurn { .. }) || commands.len() > 20 {
                return commands;
            }
        }
    }

    fn melee(unit: BattleUnitId, target: (i32, i32)) -> AiCommand {
        AiCommand::UseSkill {
            unit,
            skill: MELEE,
            target: Hex::new(target.0, target.1),
        }
    }

    fn move_to(unit: BattleUnitId, to: (i32, i32)) -> AiCommand {
        AiCommand::Move {
            unit,
            to: Hex::new(to.0, to.1),
        }
    }

    /// Lowers the tiles to height 0, which nobody can enter.
    fn wall(map: &mut GameMap, tiles: &[(i32, i32)]) {
        for (x, y) in tiles {
            map.get_tile_mut_unchecked(Hex::new(*x, *y)).height = 0;
        }
    }

    #[test]
    fn the_ai_picks_the_enemy_with_the_shortest_path_to_an_attack_tile() {
        let mut map = map(Vec::new());
        // A wall between the AI on (0, 0) and the squad unit on (2, 0), with a gap at (1, 4). That squad unit is
        // 2 tiles away, but the way around the wall is longer than the 3 steps to a tile next to the one on
        // (-4, 0), which is 4 tiles away.
        let wall_tiles: Vec<(i32, i32)> = (-5..=3).map(|y| (1, y)).collect();
        wall(&mut map, &wall_tiles);
        let (mut battle, ai) = ai_battle(&mut map, &[(-4, 0), (2, 0)], (0, 0));

        let unit_move = command(&battle, &map);
        apply(&mut battle, &map, unit_move);

        assert_eq!(move_to(ai, (-3, 0)), unit_move);
        assert_eq!(melee(ai, (-4, 0)), command(&battle, &map));
    }

    #[test]
    fn the_closest_attack_tile_takes_the_attack_range_into_account() {
        let mut map = map(Vec::new());
        // With a range of 3 to 4, the squad unit on (0, -2) is 1 step from an attack tile, the one on
        // (0, 3) is in range already.
        let (mut battle, ai) = ai_battle(&mut map, &[(0, -2), (0, 3)], (0, 0));
        let ranged = Id::<Skill>::from_name("Long Shot");
        let skills = Definitions::from_iter([skill("Long Shot", (3, 4), (true, false, false))]);
        battle.units[ai.0].unit.skills = vec![ranged];

        assert_eq!(
            Some(AiCommand::UseSkill {
                unit: ai,
                skill: ranged,
                target: Hex::new(0, 3)
            }),
            battle.ai_command(&map, &skills)
        );
    }

    #[test]
    fn ties_go_to_the_enemy_with_the_lowest_health() {
        let mut map = map(Vec::new());
        let (mut battle, ai) = ai_battle(&mut map, &[(0, -1), (0, 1)], (0, 0));
        let weaker = squad_unit_at(&battle, (0, 1));
        battle.units[weaker.0].unit.current_health = 50;

        assert_eq!(melee(ai, (0, 1)), command(&battle, &map));
    }

    #[test]
    fn ties_in_distance_and_health_go_to_the_enemy_placed_first() {
        let mut map = map(Vec::new());
        // The squad unit on (0, 1) is placed first.
        let (battle, ai) = ai_battle(&mut map, &[(0, 1), (0, -1)], (0, 0));

        assert_eq!(melee(ai, (0, 1)), command(&battle, &map));
    }

    #[test]
    fn the_ai_moves_as_close_as_it_can_when_the_target_is_out_of_reach_this_turn() {
        let mut map = map(Vec::new());
        // 4 AP buy 6 steps, the closest attack tile is 8 steps away.
        let (mut battle, ai) = ai_battle(&mut map, &[(0, -5)], (0, 4));

        let commands = take_turn(&mut battle, &map);

        assert_eq!(
            vec![move_to(ai, (0, -2)), AiCommand::EndTurn { unit: ai }],
            commands
        );
    }

    #[test]
    fn the_ai_does_not_end_its_move_on_an_ally() {
        let mut map = map(Vec::new());
        let (mut battle, ai) = ai_battle(&mut map, &[(0, -5)], (0, 4));
        add_enemy(&mut battle, Hex::new(0, -2));
        end_turns_until(&mut battle, ai);

        // 6 steps would end on the ally.
        assert_eq!(move_to(ai, (0, -1)), command(&battle, &map));
    }

    #[test]
    fn the_ai_moves_and_attacks_in_the_same_turn_when_it_can() {
        let mut map = map(Vec::new());
        let (mut battle, ai) = ai_battle(&mut map, &[(0, -3)], (0, 0));
        let target = squad_unit_at(&battle, (0, -3));

        let commands = take_turn(&mut battle, &map);

        assert_eq!(
            vec![
                move_to(ai, (0, -2)),
                melee(ai, (0, -3)),
                AiCommand::EndTurn { unit: ai }
            ],
            commands
        );
        assert_eq!(95, health(&battle, target));
    }

    #[test]
    fn the_ai_attacks_without_moving_when_in_range_and_again_while_it_has_the_ap() {
        let mut map = map(Vec::new());
        let (mut battle, ai) = ai_battle(&mut map, &[(0, 1)], (0, 0));
        let target = squad_unit_at(&battle, (0, 1));

        let commands = take_turn(&mut battle, &map);

        assert_eq!(
            vec![
                melee(ai, (0, 1)),
                melee(ai, (0, 1)),
                AiCommand::EndTurn { unit: ai }
            ],
            commands
        );
        assert_eq!(90, health(&battle, target));
        assert_eq!(Some((0, 0)), battle.position(ai).map(|hex| (hex.x, hex.y)));
    }

    #[test]
    fn the_ai_attacks_with_the_first_damaging_skill_it_can_afford() {
        let mut map = map(Vec::new());
        let (mut battle, ai) = ai_battle(&mut map, &[(0, 1)], (0, 0));
        let expensive = Id::<Skill>::from_name("Expensive Attack");
        let bonk = Id::<Skill>::from_name("Enemy Bonk");
        let mut skills = skills();
        let (_, mut expensive_skill) = skill("Expensive Attack", (1, 1), (true, false, false));
        expensive_skill.ap_cost = 6;
        skills.insert(expensive, expensive_skill);
        let (_, mut bonk_skill) = skill("Enemy Bonk", (1, 1), (true, false, false));
        bonk_skill.effects.clear();
        skills.insert(bonk, bonk_skill);
        battle.units[ai.0].unit.skills = vec![bonk, expensive, MELEE];

        assert_eq!(Some(melee(ai, (0, 1))), battle.ai_command(&map, &skills));
    }

    #[test]
    fn the_ai_ends_its_turn_when_no_enemy_can_be_reached() {
        let mut map = map(Vec::new());
        // The squad unit on (0, -4) is walled in.
        wall(
            &mut map,
            &[(-1, -3), (0, -3), (1, -4), (1, -5), (0, -5), (-1, -4)],
        );
        let (battle, ai) = ai_battle(&mut map, &[(0, -4)], (0, 0));

        assert_eq!(AiCommand::EndTurn { unit: ai }, command(&battle, &map));
    }

    #[test]
    fn the_ai_ends_its_turn_without_an_attack() {
        let mut map = map(Vec::new());
        let (mut battle, ai) = ai_battle(&mut map, &[(0, 1)], (0, 0));
        battle.units[ai.0].unit.skills = Vec::new();

        assert_eq!(AiCommand::EndTurn { unit: ai }, command(&battle, &map));
    }

    #[test]
    fn the_ai_ignores_corpses_and_goes_for_the_next_enemy() {
        let mut map = map(Vec::new());
        let (mut battle, ai) = ai_battle(&mut map, &[(0, 1), (0, -3), (0, 4)], (0, 0));
        let first = squad_unit_at(&battle, (0, 1));
        battle.units[first.0].unit.current_health = 5;

        let commands = take_turn(&mut battle, &map);

        // Killing the first one leaves 2 AP, enough to walk towards the next one.
        assert!(!battle.is_alive(first));
        assert_eq!(
            vec![
                melee(ai, (0, 1)),
                move_to(ai, (0, -2)),
                AiCommand::EndTurn { unit: ai }
            ],
            commands
        );
    }

    #[test]
    fn the_ai_has_no_command_once_the_battle_has_ended() {
        let mut map = map(Vec::new());
        let (mut battle, ai) = ai_battle(&mut map, &[(0, 1)], (0, 0));
        let target = squad_unit_at(&battle, (0, 1));
        battle.units[target.0].unit.current_health = 5;

        let commands = take_turn_until_over(&mut battle, &map);

        assert_eq!(vec![melee(ai, (0, 1))], commands);
        assert_eq!(None, battle.ai_command(&map, &skills()));
        assert_eq!(Err(TurnError::BattleOver), battle.end_turn(ai));
    }

    /// Applies the AI's commands until it has none.
    fn take_turn_until_over(battle: &mut Battle, map: &GameMap) -> Vec<AiCommand> {
        let mut commands = Vec::new();
        while let Some(command) = battle.ai_command(map, &skills()) {
            commands.push(command);
            apply(battle, map, command);
            assert!(commands.len() < 20);
        }
        commands
    }
}
