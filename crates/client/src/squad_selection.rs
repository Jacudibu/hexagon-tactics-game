mod squad_selection_ui;

use crate::AppState;
use crate::data::UnitDataManifests;
use crate::squad_selection::squad_selection_ui::SquadSelectionUiPlugin;
use bevy::prelude::*;
use simulation::{Run, SeededRandom};

/// Starting a run and picking its squad from the offered units.
///
/// 1. [StartRunCommand] starts a [Run] with a seed from the OS and opens [AppState::SquadSelection]
/// 2. [PickUnitCommand] picks an offered unit, answered by [UnitPicked]
/// 3. Once the squad is full, nothing more is offered and a [crate::battle::StartBattleCommand] can start the battle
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

        app.add_systems(
            Update,
            (
                start_run_command_listener.run_if(on_message::<StartRunCommand>),
                pick_unit_command_listener
                    .run_if(on_message::<PickUnitCommand>)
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

#[cfg(test)]
mod tests {
    use super::{PickUnitCommand, SquadSelectionCommandsPlugin, StartRunCommand, UnitPicked};
    use crate::AppState;
    use crate::data::{UnitClassManifest, UnitRaceManifest, WeaponManifest};
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;
    use simulation::{
        BaseStats, Definitions, Id, OFFER_SIZE, Run, STARTING_SQUAD_SIZE, UnitClass, UnitRace,
        Weapon,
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
}
