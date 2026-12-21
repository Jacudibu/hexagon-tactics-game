mod squad_selection_ui;

use crate::AppState;
use crate::data::UnitDataManifests;
use crate::squad_selection::squad_selection_ui::SquadSelectionUiPlugin;
use bevy::prelude::*;
use simulation::{Run, SeededRandom};

/// Starting a run and picking its squad from the offered units, and picking rewards between battles.
///
/// 1. [StartRunCommand] starts a [Run] with a seed from the OS and opens [AppState::SquadSelection]
/// 2. [PickUnitCommand] picks an offered unit, answered by [UnitPicked]
/// 3. Once the starting squad is complete, nothing more is offered and a [crate::battle::StartBattleCommand]
///    can start the battle
/// 4. After a won battle, the squad selection opens again with a reward offered, see
///    [crate::battle::ContinueRunCommand]. [PickUnitCommand] picks one unit of it, or [SkipRewardCommand]
///    declines it, answered by [RewardSkipped]. Then the next battle can start.
pub struct SquadSelectionPlugin;
impl Plugin for SquadSelectionPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(SquadSelectionCommandsPlugin);
        app.add_plugins(SquadSelectionUiPlugin);
    }
}

/// Handles the commands of the squad selection, without showing anything.
struct SquadSelectionCommandsPlugin;
impl Plugin for SquadSelectionCommandsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<StartRunCommand>();
        app.add_message::<PickUnitCommand>();
        app.add_message::<UnitPicked>();
        app.add_message::<SkipRewardCommand>();
        app.add_message::<RewardSkipped>();

        app.add_systems(
            Update,
            (
                start_run_command_listener.run_if(on_message::<StartRunCommand>),
                pick_unit_command_listener
                    .run_if(on_message::<PickUnitCommand>)
                    .run_if(in_state(AppState::SquadSelection)),
                skip_reward_command_listener
                    .run_if(on_message::<SkipRewardCommand>)
                    .run_if(in_state(AppState::SquadSelection)),
            )
                .in_set(SquadSelectionSystems::Commands),
        );
    }
}

/// System sets of the squad selection, so the screen can be updated after commands were handled.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
enum SquadSelectionSystems {
    Commands,
}

/// Send this [Message] to start a new [Run] and open the squad selection.
#[derive(Message, Clone, Copy)]
pub struct StartRunCommand;

/// Send this [Message] to add the offered unit at `index` to the squad.
#[derive(Message, Clone, Copy)]
pub struct PickUnitCommand {
    pub index: usize,
}

/// Sent after a [PickUnitCommand] added a unit to the squad.
#[derive(Message, Clone, Copy)]
pub struct UnitPicked;

/// Send this [Message] to decline the reward offered after a won battle.
#[derive(Message, Clone, Copy)]
pub struct SkipRewardCommand;

/// Sent after a [SkipRewardCommand] declined the reward. Nothing more is offered.
#[derive(Message, Clone, Copy)]
pub struct RewardSkipped;

fn start_run_command_listener(
    mut commands: Commands,
    mut messages: MessageReader<StartRunCommand>,
    units: UnitDataManifests,
    mut next_state: ResMut<NextState<AppState>>,
) {
    // Several commands in one frame still start one run.
    messages.clear();

    let seed = SeededRandom::seed_from_os();
    match Run::start(seed, units.unit_definitions()) {
        Ok(run) => {
            info!("Started a run with seed {seed}");
            commands.insert_resource(run);
            next_state.set(AppState::SquadSelection);
        }
        Err(error) => error!("Could not start a run: {error}"),
    }
}

fn pick_unit_command_listener(
    mut messages: MessageReader<PickUnitCommand>,
    mut run: ResMut<Run>,
    units: UnitDataManifests,
    mut picked: MessageWriter<UnitPicked>,
) {
    for command in messages.read() {
        match run.pick(command.index, units.unit_definitions()) {
            Ok(()) => {
                picked.write(UnitPicked);
            }
            Err(error) => warn!("Could not pick unit {}: {error}", command.index),
        }
    }
}

fn skip_reward_command_listener(
    mut messages: MessageReader<SkipRewardCommand>,
    mut run: ResMut<Run>,
    mut skipped: MessageWriter<RewardSkipped>,
) {
    // Several commands in one frame still skip once.
    messages.clear();

    match run.skip_reward() {
        Ok(()) => {
            skipped.write(RewardSkipped);
        }
        Err(error) => warn!("Could not skip the reward: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PickUnitCommand, RewardSkipped, SkipRewardCommand, SquadSelectionCommandsPlugin,
        StartRunCommand, UnitPicked,
    };
    use crate::AppState;
    use crate::battle::test_support::{self, win_and_continue};
    use crate::data::{UnitClassManifest, UnitRaceManifest, WeaponManifest};
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;
    use simulation::{
        BaseStats, Definitions, Id, OFFER_SIZE, Run, RunStage, STARTING_SQUAD_SIZE, StatGrowth,
        UnitClass, UnitRace, Weapon,
    };

    fn stats() -> BaseStats {
        BaseStats {
            health: 1,
            mana: 1,
            movement: 1,
            jump: 1,
            strength: 1,
            speed: 1,
        }
    }

    /// An app running only the squad selection rules, without the screen.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin));
        app.insert_state(AppState::MainMenu);
        app.insert_resource(UnitClassManifest {
            definitions: Definitions::from_iter([(
                Id::from_name("Knight"),
                UnitClass {
                    name: "Knight".to_string(),
                    description: String::new(),
                    base_stats: stats(),
                    growth: StatGrowth::default(),
                    starting_weapon: Id::from_name("Sword"),
                    starting_skills: Vec::new(),
                },
            )]),
            visuals: Default::default(),
        });
        app.insert_resource(UnitRaceManifest {
            definitions: Definitions::from_iter([(
                Id::from_name("hooman"),
                UnitRace {
                    name: "hooman".to_string(),
                    description: String::new(),
                    base_stats: stats(),
                    growth: StatGrowth::default(),
                    names: vec!["Alex".to_string()],
                },
            )]),
        });
        app.insert_resource(WeaponManifest {
            definitions: Definitions::from_iter([(
                Id::from_name("Sword"),
                Weapon {
                    name: "Sword".to_string(),
                    description: String::new(),
                    base_stats: stats(),
                    base_attack: 1,
                    basic_attack: Id::from_name("Melee Attack"),
                },
            )]),
        });
        app.add_plugins(SquadSelectionCommandsPlugin);
        app
    }

    fn start_run(app: &mut App) {
        app.world_mut().write_message(StartRunCommand);
        app.update();
        app.update();
    }

    #[test]
    fn start_run_command_starts_run_and_opens_squad_selection() {
        let mut app = app();

        start_run(&mut app);

        let run = app.world().resource::<Run>();
        assert_eq!(OFFER_SIZE, run.offer().unwrap().len());
        assert_eq!(
            AppState::SquadSelection,
            *app.world().resource::<State<AppState>>().get()
        );
    }

    #[test]
    fn pick_unit_command_adds_unit_to_squad_and_reports_it() {
        let mut app = app();
        start_run(&mut app);

        app.world_mut().write_message(PickUnitCommand { index: 0 });
        app.update();

        assert_eq!(1, app.world().resource::<Run>().squad().len());
        assert!(!app.world().resource::<Messages<UnitPicked>>().is_empty());
    }

    #[test]
    fn pick_unit_command_with_full_squad_changes_nothing() {
        let mut app = app();
        start_run(&mut app);
        for _ in 0..=STARTING_SQUAD_SIZE {
            app.world_mut().write_message(PickUnitCommand { index: 0 });
            app.update();
        }

        assert_eq!(
            STARTING_SQUAD_SIZE,
            app.world().resource::<Run>().squad().len()
        );
    }

    /// An app with the battle rules too, whose run has won a battle and is offered a reward.
    fn rewarded_app() -> App {
        let mut app = test_support::app(STARTING_SQUAD_SIZE);
        app.add_plugins(SquadSelectionCommandsPlugin);
        win_and_continue(&mut app);
        assert_eq!(RunStage::Reward, app.world().resource::<Run>().stage());
        app
    }

    #[test]
    fn pick_unit_command_for_a_reward_adds_one_unit_and_offers_nothing_more() {
        let mut app = rewarded_app();

        app.world_mut().write_message(PickUnitCommand { index: 1 });
        app.update();

        let run = app.world().resource::<Run>();
        assert_eq!(STARTING_SQUAD_SIZE + 1, run.squad().len());
        assert_eq!(None, run.offer());
        assert!(run.can_start_battle());
        assert!(!app.world().resource::<Messages<UnitPicked>>().is_empty());
    }

    #[test]
    fn skip_reward_command_adds_no_unit_and_offers_nothing_more() {
        let mut app = rewarded_app();

        app.world_mut().write_message(SkipRewardCommand);
        app.update();

        let run = app.world().resource::<Run>();
        assert_eq!(STARTING_SQUAD_SIZE, run.squad().len());
        assert_eq!(None, run.offer());
        assert!(run.can_start_battle());
        assert!(!app.world().resource::<Messages<RewardSkipped>>().is_empty());
    }

    #[test]
    fn skip_reward_command_while_picking_the_starting_squad_changes_nothing() {
        let mut app = app();
        start_run(&mut app);

        app.world_mut().write_message(SkipRewardCommand);
        app.update();

        let run = app.world().resource::<Run>();
        assert_eq!(RunStage::StartingSquad, run.stage());
        assert_eq!(OFFER_SIZE, run.offer().unwrap().len());
        assert!(app.world().resource::<Messages<RewardSkipped>>().is_empty());
    }
}
