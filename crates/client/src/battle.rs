mod attack_action;
mod battle_end_ui;
mod damage_numbers;
mod move_action;
mod move_animation;
mod placement_ui;
mod status_effect_markers;
#[cfg(test)]
pub(crate) mod test_support;
mod turn_order_bar;
mod turn_ui;
mod unit_actions;
mod unit_selection;
mod unit_sprites;
mod unit_stat_popups;

use crate::AppState;
use crate::battle::attack_action::AttackActionPlugin;
use crate::battle::battle_end_ui::BattleEndUiPlugin;
use crate::battle::damage_numbers::DamageNumbersPlugin;
use crate::battle::move_action::MoveActionPlugin;
use crate::battle::move_animation::{MoveAnimationPlugin, no_unit_is_moving};
use crate::battle::placement_ui::PlacementUiPlugin;
use crate::battle::status_effect_markers::StatusEffectMarkersPlugin;
use crate::battle::turn_order_bar::TurnOrderBarPlugin;
use crate::battle::turn_ui::TurnUiPlugin;
use crate::battle::unit_actions::{AttackMode, SelectedUnitAction, UnitActionsPlugin};
use crate::battle::unit_selection::UnitSelectionPlugin;
use crate::battle::unit_sprites::UnitSpritesPlugin;
use crate::battle::unit_stat_popups::UnitStatPopupsPlugin;
use crate::data::{
    EncounterManifest, MonsterManifest, SkillManifest, StatusEffectManifest, UnitDataManifests,
};
use crate::map::{LoadMapCommand, MapState, TilePickingSystems, UnloadMapCommand};
use bevy::ecs::schedule::SystemCondition;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use simulation::{
    AiCommand, AppliedStatusEffect, Battle, BattleOutcome, BattlePhase, BattleUnitId,
    EndedStatusEffect, EnemyDefinitions, ExperienceGain, GameMap, Hex, Id, Run, RunStage, Skill,
    SkillDefinitions, SkillHit, StatusEffect, TeamId, TeamOwner, Turn,
};
use std::path::PathBuf;
use std::time::Duration;

/// A battle, from loading its map to its end.
///
/// 1. [StartBattleCommand] opens [AppState::Battle] and loads the battle map
/// 2. Once the map is ready, the [Battle] starts with the enemies placed, reported by [BattleStarted], or the
///    game returns to the main menu
/// 3. [PlaceUnitCommand] places a squad unit, answered by [UnitPlaced]
/// 4. [RemoveUnitCommand] takes a placed squad unit off the map again, answered by [UnitRemoved]
/// 5. Once every squad unit is placed, [StartTurnsCommand] ends the placement and starts the turns,
///    answered by [TurnsStarted]
/// 6. [EndTurnCommand] ends the active unit's turn and starts the next one, answered by [TurnEnded].
///    Units of a team owned by the AI act on their own, through the same commands as the player: the AI
///    picks them one at a time, see [Battle::ai_command]. It waits while a unit walks, and for
///    [AI_ATTACK_PAUSE] after each attack, so the player can follow. The player's input is blocked meanwhile.
/// 7. [MoveUnitCommand] moves the active unit and spends the action points it costs, answered by
///    [UnitMoved]. The player chooses where in move mode, see [SelectedUnitAction].
/// 8. [UseSkillCommand] has the active unit use one of its skills on a tile, spending its AP cost,
///    answered by [SkillUsed] with the damage dealt and the status effects applied. The player chooses the
///    skill and the target in the skill's attack mode, see [SelectedUnitAction]; skills on the caster
///    only, such as Aim, are used on the unit's own tile.
/// 9. The battle ends as soon as one side has no living units left, even in the middle of a turn: the
///    [SkillUsed] of the deciding use reports the [BattleOutcome], and [BattleEnded] follows it. From then
///    on, the battle accepts no more commands, and a victory or defeat screen is shown.
/// 10. After a defeat, [EndRunCommand] ends the [Run] and returns to the main menu, answered by [RunEnded].
///     A victory is rewarded right away: the [Run] gives the squad experience and prepares the units it
///     offers, reported by [VictoryRewarded]. The victory screen shows the experience. Then
///     [ContinueRunCommand] opens the squad selection with the offer, answered by [RewardOffered]. From
///     there, the next battle starts with a [StartBattleCommand] again.
///
/// Throughout the battle, units can be hovered and selected to see their stats.
///
/// The presentation follows the [Battle] through these result messages only, never by watching the
/// [Battle] change: each result tells which units it concerns, so only those are updated.
pub struct BattlePlugin;
impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.add_sub_state::<SelectedUnitAction>();
        app.add_computed_state::<AttackMode>();
        app.add_plugins(BattleCommandsPlugin);
        app.add_plugins(UnitSpritesPlugin);
        app.add_plugins(UnitSelectionPlugin);
        app.add_plugins(UnitStatPopupsPlugin);
        app.add_plugins(PlacementUiPlugin);
        app.add_plugins(TurnOrderBarPlugin);
        app.add_plugins(TurnUiPlugin);
        app.add_plugins(UnitActionsPlugin);
        app.add_plugins(MoveActionPlugin);
        app.add_plugins(MoveAnimationPlugin);
        app.add_plugins(AttackActionPlugin);
        app.add_plugins(DamageNumbersPlugin);
        app.add_plugins(StatusEffectMarkersPlugin);
        app.add_plugins(BattleEndUiPlugin);
    }
}

/// Handles the commands of a battle, without showing anything.
struct BattleCommandsPlugin;
impl Plugin for BattleCommandsPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Update,
            (
                BattleSystems::Input,
                BattleSystems::Commands,
                BattleSystems::UnitEntities,
                BattleSystems::Selection,
            )
                .chain()
                .after(TilePickingSystems),
        );
        app.add_message::<StartBattleCommand>();
        app.add_message::<BattleStarted>();
        app.add_message::<PlaceUnitCommand>();
        app.add_message::<UnitPlaced>();
        app.add_message::<RemoveUnitCommand>();
        app.add_message::<UnitRemoved>();
        app.add_message::<StartTurnsCommand>();
        app.add_message::<TurnsStarted>();
        app.add_message::<EndTurnCommand>();
        app.add_message::<TurnEnded>();
        app.add_message::<MoveUnitCommand>();
        app.add_message::<UnitMoved>();
        app.add_message::<UseSkillCommand>();
        app.add_message::<SkillUsed>();
        app.add_message::<StatusEffectApplied>();
        app.add_message::<StatusEffectEnded>();
        app.add_message::<BattleEnded>();
        app.add_message::<EndRunCommand>();
        app.add_message::<RunEnded>();
        app.add_message::<ContinueRunCommand>();
        app.add_message::<RewardOffered>();
        app.add_message::<VictoryRewarded>();

        app.add_systems(
            Update,
            (
                start_battle_command_listener
                    .run_if(on_message::<StartBattleCommand>)
                    .run_if(in_state(AppState::SquadSelection)),
                (
                    place_unit_command_listener.run_if(on_message::<PlaceUnitCommand>),
                    remove_unit_command_listener.run_if(on_message::<RemoveUnitCommand>),
                    start_turns_command_listener.run_if(on_message::<StartTurnsCommand>),
                    end_turn_command_listener.run_if(on_message::<EndTurnCommand>),
                    move_unit_command_listener.run_if(on_message::<MoveUnitCommand>),
                    use_skill_command_listener.run_if(on_message::<UseSkillCommand>),
                    reward_victory.run_if(on_message::<BattleEnded>),
                    end_run_command_listener.run_if(on_message::<EndRunCommand>),
                    continue_run_command_listener.run_if(on_message::<ContinueRunCommand>),
                )
                    .chain()
                    .run_if(resource_exists::<Battle>)
                    .run_if(in_state(AppState::Battle)),
            )
                .in_set(BattleSystems::Commands),
        );
        app.init_resource::<AiPause>();
        app.add_systems(
            Update,
            (
                tick_ai_pause,
                send_ai_commands
                    .run_if(ai_pause_is_over)
                    .run_if(no_unit_is_moving),
            )
                .chain()
                .run_if(in_battle_phase(BattlePhase::Turns))
                .run_if(in_state(AppState::Battle))
                .in_set(BattleSystems::Input),
        );
        app.add_systems(
            OnEnter(MapState::Ready),
            start_battle.run_if(in_state(AppState::Battle)),
        );
        app.add_systems(OnExit(AppState::Battle), clean_up);
    }
}

/// System sets of the battle, so its presentation can be updated after commands were handled.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
enum BattleSystems {
    /// Clicks are turned into commands.
    Input,
    /// Commands change the [Battle].
    Commands,
    /// Unit entities are spawned, moved and despawned as the result messages report.
    UnitEntities,
    /// Units are hovered and selected.
    Selection,
}

/// Whether a [Battle] is going on and in `phase`.
fn in_battle_phase(phase: BattlePhase) -> impl FnMut(Option<Res<Battle>>) -> bool + Clone {
    move |battle| battle.is_some_and(|battle| battle.phase() == phase)
}

/// Run condition: a result message reports a change to whose turn it is, where the active unit stands or
/// the turn order. Moves and skill uses count, as they spend the action points the turn order is forecast
/// with, and a skill use can kill units or end the battle.
pub(super) fn turns_may_have_changed() -> impl SystemCondition<()> {
    on_message::<TurnsStarted>
        .or_eager(on_message::<TurnEnded>)
        .or_eager(on_message::<UnitMoved>)
        .or_eager(on_message::<SkillUsed>)
}

/// Whether a result message reports a change to a unit's health or status effects, including the charges
/// and turns they have left, which change without the status effect ending.
#[derive(SystemParam)]
pub(super) struct UnitsChanged<'w, 's> {
    moved: MessageReader<'w, 's, UnitMoved>,
    used: MessageReader<'w, 's, SkillUsed>,
    ended: MessageReader<'w, 's, TurnEnded>,
}

impl UnitsChanged<'_, '_> {
    /// Reads every message, so none of them counts again in a later frame.
    pub(super) fn any(&mut self) -> bool {
        let moved = self.moved.read().count() > 0;
        let used = self.used.read().count() > 0;
        let ended = self.ended.read().count() > 0;
        moved || used || ended
    }
}

/// The active unit's turn, if the player controls it.
fn players_turn(battle: &Battle) -> Option<Turn> {
    battle.active_turn().filter(|turn| {
        battle
            .unit(turn.unit)
            .is_some_and(|unit| unit.team.owner() == TeamOwner::Player)
    })
}

/// The map every battle is fought on, for now.
const TEST_MAP: [&str; 3] = ["assets", "maps", "test.map.ron"];

/// Send this [Message] to start the [Run]'s next battle with its squad, once the starting squad is complete
/// and no reward is waiting.
#[derive(Message, Clone, Copy)]
pub struct StartBattleCommand;

/// Sent once the [Battle] has started on the loaded map, with the enemies already placed.
#[derive(Message, Clone, Copy)]
pub struct BattleStarted;

/// Send this [Message] to place the squad unit `unit` on the tile at `hex`.
#[derive(Message, Clone, Copy)]
pub struct PlaceUnitCommand {
    pub unit: BattleUnitId,
    pub hex: Hex,
}

/// Sent after a [PlaceUnitCommand] placed a unit.
#[derive(Message, Clone, Copy)]
pub struct UnitPlaced {
    pub unit: BattleUnitId,
    #[expect(dead_code, reason = "part of the result, nothing needs it yet")]
    pub hex: Hex,
}

/// Send this [Message] to take the placed squad unit `unit` off the map.
#[derive(Message, Clone, Copy)]
pub struct RemoveUnitCommand {
    pub unit: BattleUnitId,
}

/// Sent after a [RemoveUnitCommand] took a unit off the tile at `hex`.
#[derive(Message, Clone, Copy)]
#[expect(dead_code, reason = "part of the result, nothing needs it yet")]
pub struct UnitRemoved {
    pub unit: BattleUnitId,
    pub hex: Hex,
}

/// Send this [Message] to end the placement and start the turns, once every squad unit is placed.
#[derive(Message, Clone, Copy)]
pub struct StartTurnsCommand;

/// Sent after a [StartTurnsCommand] started the turns, with the unit whose turn came first.
#[derive(Message, Clone, Copy)]
pub struct TurnsStarted {
    pub first: Option<BattleUnitId>,
}

/// Send this [Message] to end the turn of `unit`, which must be the active unit.
#[derive(Message, Clone, Copy)]
pub struct EndTurnCommand {
    pub unit: BattleUnitId,
}

/// Sent after an [EndTurnCommand] ended the turn of `unit`, with the unit whose turn starts next.
/// A [StatusEffectEnded] follows for every status effect of `unit` that ran out of turns.
#[derive(Message, Clone, Copy)]
pub struct TurnEnded {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub unit: BattleUnitId,
    pub next: Option<BattleUnitId>,
}

/// Send this [Message] to move `unit`, which must be the active unit, to the tile at `to`.
#[derive(Message, Clone, Copy)]
pub struct MoveUnitCommand {
    pub unit: BattleUnitId,
    pub to: Hex,
}

/// Sent after a [MoveUnitCommand] moved `unit` along `path`, which runs from the tile it stood on to
/// the one it stands on now, spending `action_points`. A [StatusEffectEnded] follows for every status
/// effect moving ended.
#[derive(Message, Clone)]
pub struct UnitMoved {
    pub unit: BattleUnitId,
    pub path: Vec<Hex>,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub action_points: u32,
}

/// Send this [Message] to have `unit`, which must be the active unit, use its `skill` on the tile at
/// `target`.
#[derive(Message, Clone, Copy)]
pub struct UseSkillCommand {
    pub unit: BattleUnitId,
    pub skill: Id<Skill>,
    pub target: Hex,
}

/// Sent after a [UseSkillCommand] had `unit` use `skill` on the tile at `target`, spending
/// `action_points`. `hits` tells the damage dealt to every unit hit and whether it died.
///
/// A [StatusEffectEnded] follows for every status effect that taking and dealing the damage ended, then a
/// [StatusEffectApplied] for every status effect the skill applied, in that order, as the skill does it.
#[derive(Message, Clone)]
pub struct SkillUsed {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub unit: BattleUnitId,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub skill: Id<Skill>,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub target: Hex,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub action_points: u32,
    pub hits: Vec<SkillHit>,
    /// How the battle ended, if this use of the skill decided it, or `None` if the battle goes on.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, BattleEnded follows it")
    )]
    pub outcome: Option<BattleOutcome>,
}

/// Sent after the result of an action, such as [SkillUsed], for every status effect it applied to a unit.
/// An existing instance of the same status effect is replaced.
#[derive(Message, Clone, Copy)]
pub struct StatusEffectApplied {
    pub unit: BattleUnitId,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub status_effect: Id<StatusEffect>,
    /// The turns of the unit it lasts, or `None` if it lasts until it runs out of charges.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub duration: Option<u8>,
}

/// Sent after the result of an action, such as [UnitMoved], [SkillUsed] or [TurnEnded], for every status
/// effect of a unit that it ended: broken, out of charges or out of turns.
#[derive(Message, Clone, Copy)]
pub struct StatusEffectEnded {
    pub unit: BattleUnitId,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "part of the result, nothing needs it yet")
    )]
    pub status_effect: Id<StatusEffect>,
}

/// Writes [StatusEffectApplied] and [StatusEffectEnded] for the results of the commands.
#[derive(SystemParam)]
struct StatusEffectWriters<'w> {
    applied: MessageWriter<'w, StatusEffectApplied>,
    ended: MessageWriter<'w, StatusEffectEnded>,
}

impl StatusEffectWriters<'_> {
    fn applied(&mut self, applied: Vec<AppliedStatusEffect>) {
        self.applied
            .write_batch(applied.into_iter().map(|applied| StatusEffectApplied {
                unit: applied.unit,
                status_effect: applied.status_effect,
                duration: applied.duration,
            }));
    }

    fn ended(&mut self, ended: Vec<EndedStatusEffect>) {
        self.ended
            .write_batch(ended.into_iter().map(|ended| StatusEffectEnded {
                unit: ended.unit,
                status_effect: ended.status_effect,
            }));
    }
}

/// Sent once the battle has ended, right after the result of the command that decided it.
/// Nobody acts anymore; what comes next depends on the `outcome`.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleEnded {
    pub outcome: BattleOutcome,
}

/// Send this [Message] after a lost battle to end the [Run] and return to the main menu.
#[derive(Message, Clone, Copy)]
pub struct EndRunCommand;

/// Sent after an [EndRunCommand] ended the [Run]. The game returns to the main menu.
#[derive(Message, Clone, Copy)]
pub struct RunEnded;

/// Sent right after [BattleEnded] once a won battle was rewarded: the [Run]'s squad gained experience,
/// and units are waiting to be offered.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct VictoryRewarded {
    /// The experience every squad unit gained, in the order of [Run::squad], with its level-ups.
    pub experience: Vec<ExperienceGain>,
}

/// Send this [Message] after a won and rewarded battle to open the squad selection with the reward.
#[derive(Message, Clone, Copy)]
pub struct ContinueRunCommand;

/// Sent after a [ContinueRunCommand] once the reward is offered. The game opens the squad selection.
#[derive(Message, Clone, Copy)]
pub struct RewardOffered;

fn start_battle_command_listener(
    mut messages: MessageReader<StartBattleCommand>,
    run: Res<Run>,
    mut next_state: ResMut<NextState<AppState>>,
    mut load_map: MessageWriter<LoadMapCommand>,
) {
    // Several commands in one frame still start one battle.
    messages.clear();

    if !run.can_start_battle() {
        warn!("Could not start a battle: the squad is not ready yet");
        return;
    }

    let path: PathBuf = match std::env::current_dir() {
        Ok(dir) => TEST_MAP.iter().fold(dir, |path, part| path.join(part)),
        Err(error) => {
            error!("Could not find the battle map: {error}");
            return;
        }
    };

    next_state.set(AppState::Battle);
    load_map.write(LoadMapCommand::Path { path });
}

/// Starts the [Battle] on the freshly loaded map, or returns to the main menu if the map is not set up for it.
fn start_battle(
    mut commands: Commands,
    map: Res<GameMap>,
    mut run: ResMut<Run>,
    monsters: Res<MonsterManifest>,
    encounters: Res<EncounterManifest>,
    mut unload_map: MessageWriter<UnloadMapCommand>,
    mut started: MessageWriter<BattleStarted>,
) {
    let enemies = EnemyDefinitions {
        encounters: &encounters.definitions,
        monsters: &monsters.definitions,
    };
    let threat_budget = run.threat_budget();
    match run.start_battle(&map, enemies) {
        Ok(battle) => {
            let levels: Vec<String> = battle
                .units()
                .filter(|(_, unit)| unit.team == TeamId::Enemy)
                .map(|(_, unit)| format!("{} (level {})", unit.unit.name, unit.unit.level))
                .collect();
            info!(
                "Battle started with a threat budget of {threat_budget} against {}",
                levels.join(", ")
            );
            commands.insert_resource(battle);
            started.write(BattleStarted);
        }
        Err(error) => {
            error!("Could not start the battle: {error}");
            unload_map.write(UnloadMapCommand::UnloadAndReturnToMainMenu);
        }
    }
}

fn place_unit_command_listener(
    mut messages: MessageReader<PlaceUnitCommand>,
    mut battle: ResMut<Battle>,
    mut placed: MessageWriter<UnitPlaced>,
) {
    for command in messages.read() {
        match battle.place(command.unit, command.hex) {
            Ok(()) => {
                placed.write(UnitPlaced {
                    unit: command.unit,
                    hex: command.hex,
                });
            }
            Err(error) => warn!(
                "Could not place unit {:?} on {:?}: {error}",
                command.unit, command.hex
            ),
        }
    }
}

fn remove_unit_command_listener(
    mut messages: MessageReader<RemoveUnitCommand>,
    mut battle: ResMut<Battle>,
    mut removed: MessageWriter<UnitRemoved>,
) {
    for command in messages.read() {
        match battle.remove(command.unit) {
            Ok(hex) => {
                removed.write(UnitRemoved {
                    unit: command.unit,
                    hex,
                });
            }
            Err(error) => warn!("Could not remove unit {:?}: {error}", command.unit),
        }
    }
}

fn start_turns_command_listener(
    mut messages: MessageReader<StartTurnsCommand>,
    mut battle: ResMut<Battle>,
    mut started: MessageWriter<TurnsStarted>,
) {
    // Several commands in one frame still start the turns once.
    messages.clear();

    match battle.start_turns() {
        Ok(first) => {
            started.write(TurnsStarted {
                first: first.map(|turn| turn.unit),
            });
        }
        Err(error) => warn!("Could not start the turns: {error}"),
    }
}

fn end_turn_command_listener(
    mut messages: MessageReader<EndTurnCommand>,
    mut battle: ResMut<Battle>,
    mut ended: MessageWriter<TurnEnded>,
    mut status_effects: StatusEffectWriters,
) {
    for command in messages.read() {
        match battle.end_turn(command.unit) {
            Ok(turn_end) => {
                ended.write(TurnEnded {
                    unit: command.unit,
                    next: turn_end.next.map(|turn| turn.unit),
                });
                status_effects.ended(turn_end.ended_status_effects);
            }
            Err(error) => warn!("Could not end the turn of unit {:?}: {error}", command.unit),
        }
    }
}

fn move_unit_command_listener(
    mut messages: MessageReader<MoveUnitCommand>,
    mut battle: ResMut<Battle>,
    map: Res<GameMap>,
    mut moved: MessageWriter<UnitMoved>,
    mut status_effects: StatusEffectWriters,
) {
    for command in messages.read() {
        match battle.move_unit(&map, command.unit, command.to) {
            Ok(unit_move) => {
                moved.write(UnitMoved {
                    unit: command.unit,
                    path: unit_move.path,
                    action_points: unit_move.action_points,
                });
                status_effects.ended(unit_move.ended_status_effects);
            }
            Err(error) => warn!(
                "Could not move unit {:?} to {:?}: {error}",
                command.unit, command.to
            ),
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "a Bevy system")]
fn use_skill_command_listener(
    mut messages: MessageReader<UseSkillCommand>,
    mut battle: ResMut<Battle>,
    map: Res<GameMap>,
    skills: Res<SkillManifest>,
    status_effects: Res<StatusEffectManifest>,
    mut used: MessageWriter<SkillUsed>,
    mut status_effect_writers: StatusEffectWriters,
    mut ended: MessageWriter<BattleEnded>,
) {
    let definitions = SkillDefinitions {
        skills: &skills.definitions,
        status_effects: &status_effects.definitions,
    };
    for command in messages.read() {
        match battle.use_skill(
            &map,
            command.unit,
            command.skill,
            definitions,
            command.target,
        ) {
            Ok(skill_use) => {
                used.write(SkillUsed {
                    unit: command.unit,
                    skill: skill_use.skill,
                    target: skill_use.target,
                    action_points: skill_use.action_points,
                    hits: skill_use.hits,
                    outcome: skill_use.outcome,
                });
                status_effect_writers.ended(skill_use.ended_status_effects);
                status_effect_writers.applied(skill_use.status_effects);
                if let Some(outcome) = skill_use.outcome {
                    info!("The battle has ended: {outcome:?}");
                    ended.write(BattleEnded { outcome });
                }
            }
            Err(error) => warn!(
                "Could not use skill {:?} of unit {:?} on {:?}: {error}",
                command.skill, command.unit, command.target
            ),
        }
    }
}

/// Ends the run after a lost battle: the [Run] is discarded and the game returns to the main menu.
fn end_run_command_listener(
    mut commands: Commands,
    mut messages: MessageReader<EndRunCommand>,
    battle: Res<Battle>,
    run: Option<Res<Run>>,
    mut unload_map: MessageWriter<UnloadMapCommand>,
    mut run_ended: MessageWriter<RunEnded>,
) {
    // Several commands in one frame still end the run once.
    messages.clear();

    if battle.outcome() != Some(BattleOutcome::Defeat) {
        warn!("Could not end the run: the battle was not lost");
        return;
    }
    if run.is_none() {
        warn!("Could not end the run: it has ended already");
        return;
    }

    commands.remove_resource::<Run>();
    unload_map.write(UnloadMapCommand::UnloadAndReturnToMainMenu);
    run_ended.write(RunEnded);
}

/// Rewards a won battle as soon as it has ended: the [Run]'s squad gains experience, and units are
/// prepared for the reward.
fn reward_victory(
    mut ended: MessageReader<BattleEnded>,
    battle: Res<Battle>,
    run: Option<ResMut<Run>>,
    units: UnitDataManifests,
    mut rewarded: MessageWriter<VictoryRewarded>,
) {
    if !ended
        .read()
        .any(|ended| ended.outcome == BattleOutcome::Victory)
    {
        return;
    }
    let Some(mut run) = run else {
        warn!("Could not reward the victory: there is no run");
        return;
    };

    match run.reward_victory(&battle, units.unit_definitions()) {
        Ok(experience) => {
            rewarded.write(VictoryRewarded { experience });
        }
        Err(error) => warn!("Could not reward the victory: {error}"),
    }
}

/// Opens the squad selection with the reward of a won battle once the map is unloaded.
fn continue_run_command_listener(
    mut messages: MessageReader<ContinueRunCommand>,
    battle: Res<Battle>,
    run: Option<Res<Run>>,
    mut unload_map: MessageWriter<UnloadMapCommand>,
    mut offered: MessageWriter<RewardOffered>,
) {
    // Several commands in one frame still continue once.
    messages.clear();

    let Some(run) = run else {
        warn!("Could not continue the run: it has ended");
        return;
    };
    if battle.outcome() != Some(BattleOutcome::Victory) || run.stage() != RunStage::Reward {
        warn!("Could not continue the run: no reward is waiting");
        return;
    }

    unload_map.write(UnloadMapCommand::UnloadAndOpenSquadSelection);
    offered.write(RewardOffered);
}

/// How long the AI waits after an attack before its next command, so the player can follow.
const AI_ATTACK_PAUSE: Duration = Duration::from_millis(500);

/// The pause after an AI attack, see [AI_ATTACK_PAUSE]. `None` if the AI does not wait.
#[derive(Resource, Default)]
struct AiPause(Option<Timer>);

/// Counts down the [AiPause], and ends it once it is over.
fn tick_ai_pause(time: Res<Time>, mut pause: ResMut<AiPause>) {
    if let Some(timer) = pause.0.as_mut()
        && timer.tick(time.delta()).is_finished()
    {
        pause.0 = None;
    }
}

/// Run condition: the AI does not pause after an attack.
fn ai_pause_is_over(pause: Res<AiPause>) -> bool {
    pause.0.is_none()
}

/// Sends the AI's next command for the active unit, if a team owned by the AI controls it, through the
/// same commands as the player's input. Runs only while no unit walks, so moves are animated before the
/// next command is picked, and not during an [AiPause].
fn send_ai_commands(
    battle: Res<Battle>,
    map: Res<GameMap>,
    skills: Res<SkillManifest>,
    mut pause: ResMut<AiPause>,
    mut end_turn: MessageWriter<EndTurnCommand>,
    mut move_unit: MessageWriter<MoveUnitCommand>,
    mut use_skill: MessageWriter<UseSkillCommand>,
) {
    let Some(turn) = battle.active_turn() else {
        return;
    };
    let owned_by_ai = battle
        .unit(turn.unit)
        .is_some_and(|unit| unit.team.owner() == TeamOwner::Ai);
    if !owned_by_ai {
        return;
    }

    match battle.ai_command(&map, &skills.definitions) {
        Some(AiCommand::Move { unit, to }) => {
            move_unit.write(MoveUnitCommand { unit, to });
        }
        Some(AiCommand::UseSkill {
            unit,
            skill,
            target,
        }) => {
            use_skill.write(UseSkillCommand {
                unit,
                skill,
                target,
            });
            pause.0 = Some(Timer::new(AI_ATTACK_PAUSE, TimerMode::Once));
        }
        Some(AiCommand::EndTurn { unit }) => {
            end_turn.write(EndTurnCommand { unit });
        }
        None => {}
    }
}

fn clean_up(mut commands: Commands, mut pause: ResMut<AiPause>) {
    commands.remove_resource::<Battle>();
    pause.0 = None;
}

#[cfg(test)]
mod tests {
    use super::{
        AI_ATTACK_PAUSE, BattleEnded, ContinueRunCommand, EndRunCommand, EndTurnCommand,
        MoveUnitCommand, PlaceUnitCommand, RemoveUnitCommand, RewardOffered, RunEnded, SkillUsed,
        StartBattleCommand, StartTurnsCommand, TEST_MAP, TurnEnded, TurnsStarted, UnitMoved,
        UnitPlaced, UnitRemoved, UseSkillCommand, VictoryRewarded, players_turn,
    };
    use crate::AppState;
    use crate::battle::test_support::{
        AI_APP_FRAME, MELEE_ATTACK, active_unit_owner, ai_app, app, battle_app, enemy_positions,
        first_squad_unit, load_map, lose_battle, map, place_squad, roomy_map, turns_app,
        win_and_continue, win_battle,
    };
    use crate::data::{UnitClassManifest, UnitRaceManifest, WeaponManifest};
    use crate::map::{LoadMapCommand, UnloadMapCommand};
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use simulation::{
        Battle, BattleOutcome, BattlePhase, BattleUnitId, EXPERIENCE_PER_LEVEL,
        EXPERIENCE_PER_THREAT, GameMap, Hex, MOVEMENT_COST, Run, RunStage, STARTING_SQUAD_SIZE,
        TeamId, TeamOwner, UnitDefinitions,
    };
    use std::path::PathBuf;

    #[test]
    fn start_battle_command_opens_battle_and_loads_map() {
        let mut app = app(STARTING_SQUAD_SIZE);

        app.world_mut().write_message(StartBattleCommand);
        app.update();
        app.update();

        assert_eq!(
            AppState::Battle,
            *app.world().resource::<State<AppState>>().get()
        );
        assert!(
            !app.world()
                .resource::<Messages<LoadMapCommand>>()
                .is_empty()
        );
    }

    #[test]
    fn start_battle_command_with_incomplete_squad_changes_nothing() {
        let mut app = app(STARTING_SQUAD_SIZE - 1);

        app.world_mut().write_message(StartBattleCommand);
        app.update();
        app.update();

        assert_eq!(
            AppState::SquadSelection,
            *app.world().resource::<State<AppState>>().get()
        );
    }

    #[test]
    fn ready_map_starts_battle_with_the_squad() {
        let app = battle_app();

        let battle = app.world().resource::<Battle>();
        assert_eq!(STARTING_SQUAD_SIZE, battle.unplaced_squad_units().count());
        assert!(
            battle
                .placed_units()
                .all(|(id, _)| battle.unit(id).unwrap().team == TeamId::Enemy)
        );
    }

    #[test]
    fn map_without_spawn_positions_returns_to_main_menu() {
        let mut app = app(STARTING_SQUAD_SIZE);
        app.world_mut().write_message(StartBattleCommand);
        app.update();

        load_map(&mut app, map(Vec::new()));

        assert!(app.world().get_resource::<Battle>().is_none());
        let unloads = app.world().resource::<Messages<UnloadMapCommand>>();
        assert!(matches!(
            unloads.iter_current_update_messages().next(),
            Some(UnloadMapCommand::UnloadAndReturnToMainMenu)
        ));
    }

    #[test]
    fn place_unit_command_places_unit_and_reports_it() {
        let mut app = battle_app();
        let unit = first_squad_unit(&app);

        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, 2),
        });
        app.update();

        let battle = app.world().resource::<Battle>();
        assert_eq!(Some(Hex::new(0, 2)), battle.position(unit));
        assert!(!app.world().resource::<Messages<UnitPlaced>>().is_empty());
    }

    #[test]
    fn place_unit_command_on_enemy_spawn_position_changes_nothing() {
        let mut app = battle_app();
        let unit = first_squad_unit(&app);

        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, -1),
        });
        app.update();

        assert_eq!(None, app.world().resource::<Battle>().position(unit));
        assert!(app.world().resource::<Messages<UnitPlaced>>().is_empty());
    }

    #[test]
    fn remove_unit_command_removes_placed_unit_and_reports_it() {
        let mut app = battle_app();
        let unit = first_squad_unit(&app);
        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, 2),
        });
        app.update();

        app.world_mut().write_message(RemoveUnitCommand { unit });
        app.update();

        assert_eq!(None, app.world().resource::<Battle>().position(unit));
        assert!(!app.world().resource::<Messages<UnitRemoved>>().is_empty());
    }

    #[test]
    fn leaving_the_battle_ends_it() {
        let mut app = battle_app();

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();

        assert!(app.world().get_resource::<Battle>().is_none());
    }

    #[test]
    fn test_map_can_hold_a_full_squad_and_some_enemies() {
        let path = TEST_MAP.iter().fold(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
            |path, part| path.join(part),
        );
        let map = persistence::read_map(&path).unwrap();

        assert!(!map.spawn_positions.is_empty());
        for tiles in &map.spawn_positions {
            assert!(tiles.player().len() >= STARTING_SQUAD_SIZE);
            // Encounters that need more enemy spawn positions than a set has are not used with it.
            assert!(!tiles.enemy().is_empty());
        }
    }

    #[test]
    fn start_turns_command_with_every_unit_placed_starts_the_turns_and_reports_it() {
        let mut app = battle_app();
        place_squad(&mut app);

        app.world_mut().write_message(StartTurnsCommand);
        app.update();

        let battle = app.world().resource::<Battle>();
        assert_eq!(BattlePhase::Turns, battle.phase());
        let started = app.world().resource::<Messages<TurnsStarted>>();
        let first = started.iter_current_update_messages().next().unwrap().first;
        assert!(first.is_some());
    }

    #[test]
    fn start_turns_command_before_every_unit_is_placed_changes_nothing() {
        let mut app = battle_app();
        let unit = first_squad_unit(&app);
        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, 2),
        });
        app.update();

        app.world_mut().write_message(StartTurnsCommand);
        app.update();

        let battle = app.world().resource::<Battle>();
        assert_eq!(BattlePhase::Placement, battle.phase());
        assert!(app.world().resource::<Messages<TurnsStarted>>().is_empty());
    }

    #[test]
    fn end_turn_command_ends_the_active_units_turn_and_reports_it() {
        let mut app = turns_app();
        assert_eq!(Some(TeamOwner::Player), active_unit_owner(&app));
        let battle = app.world().resource::<Battle>();
        let unit = battle.active_turn().unwrap().unit;
        let next = battle.upcoming_turns(2)[1];

        app.world_mut().write_message(EndTurnCommand { unit });
        app.update();

        let ended = app.world().resource::<Messages<TurnEnded>>();
        let ended = ended.iter_current_update_messages().next().unwrap();
        assert_eq!(unit, ended.unit);
        assert_eq!(Some(next), ended.next);
    }

    #[test]
    fn end_turn_command_for_a_unit_that_is_not_active_changes_nothing() {
        let mut app = turns_app();
        let battle = app.world().resource::<Battle>();
        let active = battle.active_turn().unwrap().unit;
        let other = battle
            .placed_units()
            .map(|(unit, _)| unit)
            .find(|unit| *unit != active)
            .unwrap();

        app.world_mut()
            .write_message(EndTurnCommand { unit: other });
        app.update();

        let battle = app.world().resource::<Battle>();
        assert_eq!(active, battle.active_turn().unwrap().unit);
        assert!(app.world().resource::<Messages<TurnEnded>>().is_empty());
    }

    #[test]
    fn units_of_an_ai_owned_team_end_their_turns_automatically() {
        let mut app = turns_app();
        let mut ended_ai_turns = 0;

        for _ in 0..40 {
            let battle = app.world().resource::<Battle>();
            let turn = battle.active_turn().unwrap();
            if battle.unit(turn.unit).unwrap().team.owner() == TeamOwner::Player {
                app.world_mut()
                    .write_message(EndTurnCommand { unit: turn.unit });
            }
            app.update();

            let battle = app.world().resource::<Battle>();
            let ended = app.world().resource::<Messages<TurnEnded>>();
            ended_ai_turns += ended
                .iter_current_update_messages()
                .filter(|ended| battle.unit(ended.unit).unwrap().team == TeamId::Enemy)
                .count();
        }

        assert!(ended_ai_turns > 0);
    }

    /// Ends the turn of the active unit, if the player controls it, then updates the app.
    fn end_players_turn_and_update(app: &mut App) {
        if let Some(turn) = players_turn(app.world().resource::<Battle>()) {
            app.world_mut()
                .write_message(EndTurnCommand { unit: turn.unit });
        }
        app.update();
    }

    /// Whether `unit` belongs to a team owned by the AI.
    fn owned_by_ai(app: &App, unit: BattleUnitId) -> bool {
        let battle = app.world().resource::<Battle>();
        battle.unit(unit).unwrap().team.owner() == TeamOwner::Ai
    }

    #[test]
    fn ai_units_attack_through_the_same_commands_as_the_player_until_the_squad_is_defeated() {
        let mut app = ai_app();
        let mut ai_attacks = 0;
        let mut ended = Vec::new();

        for _ in 0..1000 {
            end_players_turn_and_update(&mut app);
            let used = app.world().resource::<Messages<SkillUsed>>();
            let used: Vec<SkillUsed> = used.iter_current_update_messages().cloned().collect();
            ai_attacks += used
                .iter()
                .filter(|used| owned_by_ai(&app, used.unit))
                .count();
            let battle_ended = app.world().resource::<Messages<BattleEnded>>();
            ended.extend(battle_ended.iter_current_update_messages().copied());
            if !ended.is_empty() {
                break;
            }
        }

        assert!(ai_attacks > 0);
        assert_eq!(
            vec![BattleEnded {
                outcome: BattleOutcome::Defeat
            }],
            ended
        );
        // Nobody acts once the battle has ended.
        app.update();
        let used = app.world().resource::<Messages<SkillUsed>>();
        assert_eq!(0, used.iter_current_update_messages().count());
        let ended = app.world().resource::<Messages<TurnEnded>>();
        assert_eq!(0, ended.iter_current_update_messages().count());
    }

    #[test]
    fn the_ai_waits_half_a_second_after_each_attack() {
        let mut app = ai_app();
        // The frame of every command of an AI unit, and whether it was an attack.
        let mut ai_commands: Vec<(u32, bool)> = Vec::new();

        for frame in 0..300 {
            end_players_turn_and_update(&mut app);
            let used = app.world().resource::<Messages<SkillUsed>>();
            let attackers: Vec<BattleUnitId> = used
                .iter_current_update_messages()
                .map(|used| used.unit)
                .collect();
            let ended = app.world().resource::<Messages<TurnEnded>>();
            let ended: Vec<BattleUnitId> = ended
                .iter_current_update_messages()
                .map(|ended| ended.unit)
                .collect();
            for unit in attackers {
                if owned_by_ai(&app, unit) {
                    ai_commands.push((frame, true));
                }
            }
            for unit in ended {
                if owned_by_ai(&app, unit) {
                    ai_commands.push((frame, false));
                }
            }
            if app.world().resource::<Battle>().outcome().is_some() {
                break;
            }
        }

        let pause_frames = (AI_ATTACK_PAUSE.as_millis() / AI_APP_FRAME.as_millis()) as u32;
        let after_attacks: Vec<u32> = ai_commands
            .windows(2)
            .filter(|pair| pair[0].1)
            .map(|pair| pair[1].0 - pair[0].0)
            .collect();
        assert!(!after_attacks.is_empty());
        assert!(
            after_attacks.iter().all(|frames| *frames >= pause_frames),
            "{after_attacks:?}"
        );
    }

    #[test]
    fn move_unit_command_moves_the_active_unit_and_reports_the_path_and_action_points() {
        let mut app = turns_app();
        let battle = app.world().resource::<Battle>();
        let map = app.world().resource::<GameMap>();
        let unit = battle.active_turn().unwrap().unit;
        let to = battle.reachable_tiles(map, unit)[0].hex;
        let planned = battle.plan_move(map, unit, to).unwrap();

        app.world_mut().write_message(MoveUnitCommand { unit, to });
        app.update();

        let battle = app.world().resource::<Battle>();
        assert_eq!(Some(to), battle.position(unit));
        let moved = app.world().resource::<Messages<UnitMoved>>();
        let moved = moved.iter_current_update_messages().next().unwrap();
        assert_eq!(unit, moved.unit);
        assert_eq!(planned.path, moved.path);
        assert_eq!(MOVEMENT_COST, moved.action_points);
    }

    #[test]
    fn move_unit_command_for_a_unit_that_is_not_active_changes_nothing() {
        let mut app = turns_app();
        let battle = app.world().resource::<Battle>();
        let active = battle.active_turn().unwrap().unit;
        let (other, position) = battle
            .placed_units()
            .find(|(unit, _)| *unit != active)
            .unwrap();
        let to = position
            .all_neighbors()
            .into_iter()
            .find(|hex| battle.unit_at(*hex).is_none())
            .unwrap();

        app.world_mut()
            .write_message(MoveUnitCommand { unit: other, to });
        app.update();

        assert_eq!(
            Some(position),
            app.world().resource::<Battle>().position(other)
        );
        assert!(app.world().resource::<Messages<UnitMoved>>().is_empty());
    }

    #[test]
    fn use_skill_command_damages_the_target_and_reports_the_damage_and_death() {
        let mut app = turns_app();
        let battle = app.world().resource::<Battle>();
        let unit = battle.active_turn().unwrap().unit;
        let target = enemy_positions(&app)[0];
        let enemy = battle.unit_at(target).unwrap();

        app.world_mut().write_message(UseSkillCommand {
            unit,
            skill: MELEE_ATTACK,
            target,
        });
        app.update();

        let used = app.world().resource::<Messages<SkillUsed>>();
        let used = used.iter_current_update_messages().next().unwrap();
        assert_eq!(unit, used.unit);
        assert_eq!(MELEE_ATTACK, used.skill);
        assert_eq!(target, used.target);
        assert_eq!(2, used.action_points);
        assert_eq!(enemy, used.hits[0].unit);
        // Base attack 1 + strength 3 of the test's knights, against the slimes' 1 health.
        assert_eq!(4, used.hits[0].damage);
        assert!(used.hits[0].died);
        assert!(!app.world().resource::<Battle>().is_alive(enemy));
    }

    #[test]
    fn use_skill_command_for_a_unit_that_is_not_active_changes_nothing() {
        let mut app = turns_app();
        let battle = app.world().resource::<Battle>();
        let active = battle.active_turn().unwrap().unit;
        let other = battle
            .placed_units()
            .map(|(unit, _)| unit)
            .find(|unit| *unit != active && battle.unit(*unit).unwrap().team == TeamId::Player)
            .unwrap();
        let target = enemy_positions(&app)[0];

        app.world_mut().write_message(UseSkillCommand {
            unit: other,
            skill: MELEE_ATTACK,
            target,
        });
        app.update();

        assert!(app.world().resource::<Messages<SkillUsed>>().is_empty());
        let battle = app.world().resource::<Battle>();
        assert!(battle.is_alive(battle.unit_at(target).unwrap()));
    }

    #[test]
    fn use_skill_command_killing_the_last_enemy_reports_the_victory() {
        let mut app = turns_app();

        win_battle(&mut app);

        let used = app.world().resource::<Messages<SkillUsed>>();
        let used = used.iter_current_update_messages().last().unwrap();
        assert_eq!(Some(BattleOutcome::Victory), used.outcome);
        let ended = app.world().resource::<Messages<BattleEnded>>();
        assert_eq!(
            vec![BattleEnded {
                outcome: BattleOutcome::Victory
            }],
            ended
                .iter_current_update_messages()
                .copied()
                .collect::<Vec<_>>()
        );
        assert_eq!(None, app.world().resource::<Battle>().active_turn());
    }

    #[test]
    fn use_skill_command_wiping_out_the_squad_reports_the_defeat() {
        let mut app = turns_app();

        lose_battle(&mut app);

        let used = app.world().resource::<Messages<SkillUsed>>();
        let used = used.iter_current_update_messages().last().unwrap();
        assert_eq!(Some(BattleOutcome::Defeat), used.outcome);
        let ended = app.world().resource::<Messages<BattleEnded>>();
        assert_eq!(
            Some(&BattleEnded {
                outcome: BattleOutcome::Defeat
            }),
            ended.iter_current_update_messages().next()
        );
    }

    #[test]
    fn commands_change_nothing_once_the_battle_has_ended() {
        let mut app = turns_app();
        win_battle(&mut app);
        let battle = app.world().resource::<Battle>();
        let (unit, position) = battle
            .placed_units()
            .find(|(unit, _)| battle.is_alive(*unit))
            .unwrap();
        let to = position
            .all_neighbors()
            .into_iter()
            .find(|hex| battle.unit_at(*hex).is_none())
            .unwrap();
        app.world_mut()
            .resource_mut::<Messages<SkillUsed>>()
            .clear();

        app.world_mut().write_message(EndTurnCommand { unit });
        app.world_mut().write_message(MoveUnitCommand { unit, to });
        app.world_mut().write_message(UseSkillCommand {
            unit,
            skill: MELEE_ATTACK,
            target: position,
        });
        app.update();

        assert!(app.world().resource::<Messages<TurnEnded>>().is_empty());
        assert!(app.world().resource::<Messages<UnitMoved>>().is_empty());
        assert!(app.world().resource::<Messages<SkillUsed>>().is_empty());
        let battle = app.world().resource::<Battle>();
        assert_eq!(Some(position), battle.position(unit));
        assert_eq!(BattlePhase::Ended(BattleOutcome::Victory), battle.phase());
    }

    #[test]
    fn end_run_command_after_a_defeat_ends_the_run_and_returns_to_the_main_menu() {
        let mut app = turns_app();
        lose_battle(&mut app);

        app.world_mut().write_message(EndRunCommand);
        app.update();

        assert!(app.world().get_resource::<Run>().is_none());
        assert!(!app.world().resource::<Messages<RunEnded>>().is_empty());
        let unloads = app.world().resource::<Messages<UnloadMapCommand>>();
        assert!(matches!(
            unloads.iter_current_update_messages().next(),
            Some(UnloadMapCommand::UnloadAndReturnToMainMenu)
        ));
    }

    #[test]
    fn end_run_command_during_or_after_a_won_battle_changes_nothing() {
        let mut app = turns_app();
        app.world_mut().write_message(EndRunCommand);
        app.update();
        assert!(app.world().get_resource::<Run>().is_some());

        win_battle(&mut app);
        app.world_mut().write_message(EndRunCommand);
        app.update();

        assert!(app.world().get_resource::<Run>().is_some());
        assert!(app.world().resource::<Messages<RunEnded>>().is_empty());
        assert!(
            app.world()
                .resource::<Messages<UnloadMapCommand>>()
                .is_empty()
        );
    }

    #[test]
    fn a_won_battle_gives_every_squad_unit_experience_right_away() {
        let mut app = turns_app();

        win_battle(&mut app);

        let rewarded: Vec<VictoryRewarded> = app
            .world()
            .resource::<Messages<VictoryRewarded>>()
            .iter_current_update_messages()
            .cloned()
            .collect();
        assert_eq!(1, rewarded.len());
        let run = app.world().resource::<Run>();
        assert_eq!(RunStage::Reward, run.stage());
        assert_eq!(STARTING_SQUAD_SIZE, rewarded[0].experience.len());
        let experience = app.world().resource::<Battle>().defeated_threat() * EXPERIENCE_PER_THREAT;
        assert!(experience > 0);
        for (gain, unit) in rewarded[0].experience.iter().zip(run.squad()) {
            assert_eq!(experience, gain.experience_gained);
            assert_eq!(1 + experience / EXPERIENCE_PER_LEVEL, unit.level);
        }
        // The squad selection opens only once the player continues.
        assert!(app.world().resource::<Messages<RewardOffered>>().is_empty());
    }

    #[test]
    fn a_lost_battle_gives_no_experience() {
        let mut app = turns_app();

        lose_battle(&mut app);

        assert!(
            app.world()
                .resource::<Messages<VictoryRewarded>>()
                .is_empty()
        );
        assert!(
            app.world()
                .resource::<Run>()
                .squad()
                .iter()
                .all(|unit| unit.level == 1)
        );
    }

    #[test]
    fn continue_run_command_during_or_after_a_lost_battle_changes_nothing() {
        let mut app = turns_app();
        app.world_mut().write_message(ContinueRunCommand);
        app.update();
        assert_eq!(RunStage::InBattle, app.world().resource::<Run>().stage());

        lose_battle(&mut app);
        app.world_mut().write_message(ContinueRunCommand);
        app.update();

        assert_eq!(RunStage::InBattle, app.world().resource::<Run>().stage());
        assert!(app.world().resource::<Messages<RewardOffered>>().is_empty());
        assert!(
            app.world()
                .resource::<Messages<UnloadMapCommand>>()
                .is_empty()
        );
    }

    #[test]
    fn after_a_won_battle_and_a_picked_reward_the_next_battle_starts_with_the_bigger_squad() {
        let mut app = app(STARTING_SQUAD_SIZE);
        win_and_continue(&mut app);
        assert!(app.world().get_resource::<Battle>().is_none());
        app.world_mut()
            .resource_scope(|world, mut run: Mut<Run>| {
                let definitions = UnitDefinitions {
                    classes: &world.resource::<UnitClassManifest>().definitions,
                    races: &world.resource::<UnitRaceManifest>().definitions,
                    weapons: &world.resource::<WeaponManifest>().definitions,
                };
                run.pick(0, definitions)
            })
            .unwrap();

        app.world_mut().write_message(StartBattleCommand);
        app.update();
        load_map(&mut app, roomy_map());

        let battle = app.world().resource::<Battle>();
        assert_eq!(BattlePhase::Placement, battle.phase());
        assert_eq!(
            STARTING_SQUAD_SIZE + 1,
            battle.unplaced_squad_units().count()
        );
        assert!(
            battle
                .unplaced_squad_units()
                .all(|(_, unit)| unit.unit.current_health == unit.unit.stats.max_health)
        );
    }
}
