use crate::AppState;
use crate::battle::unit_selection::Selected;
use crate::battle::unit_sprites::UnitEntity;
use crate::battle::unit_stat_popups::SelectedUnitActions;
use crate::battle::{
    BattleStarted, BattleSystems, PlaceUnitCommand, RemoveUnitCommand, StartTurnsCommand,
    TurnsStarted, UnitPlaced, UnitRemoved, in_battle_phase,
};
use crate::data::{UnitClassManifest, UnitRaceManifest};
use crate::map::{OnTileClicked, PlayerSpawnHighlights};
use crate::unit_description::describe_kind;
use bevy::ecs::schedule::SystemCondition;
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use simulation::{Battle, BattlePhase, BattleUnitId, SpawnSide, TeamId};

/// Placing the squad: the list of units still to place, the free player spawn positions and the way to battle.
///
/// The player picks a unit from the list, then clicks a free player spawn position to place it.
/// A selected placed squad unit is taken off the map again by the "Remove" button below its panel.
/// Once every squad unit is placed, the "Start battle" button ends the placement and starts the turns.
/// Then the list, the spawn position highlights and the buttons go away.
pub(super) struct PlacementUiPlugin;
impl Plugin for PlacementUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::Battle),
            (
                unit_list_root.spawn(),
                start_battle_root.spawn(),
                init_picked_unit,
            ),
        );
        app.add_systems(OnExit(AppState::Battle), remove_picked_unit);

        app.add_systems(
            Update,
            tile_click_listener
                .run_if(on_message::<OnTileClicked>)
                .run_if(in_battle_phase(BattlePhase::Placement))
                .run_if(in_state(AppState::Battle))
                .in_set(BattleSystems::Input),
        );
        app.add_systems(
            Update,
            (
                forget_placed_pick.run_if(on_message::<UnitPlaced>),
                (
                    update_spawn_highlights.run_if(placements_may_have_changed()),
                    rebuild_unit_list.run_if(
                        placements_may_have_changed()
                            .or_eager(resource_exists_and_changed::<PickedUnit>),
                    ),
                    rebuild_start_battle_button.run_if(placements_may_have_changed()),
                ),
            )
                .chain()
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
        app.add_systems(
            Update,
            rebuild_remove_button
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Selection),
        );
    }
}

/// Run condition: a result message reports a change to which units are placed or to the battle's phase.
fn placements_may_have_changed() -> impl SystemCondition<()> {
    on_message::<BattleStarted>
        .or_eager(on_message::<UnitPlaced>)
        .or_eager(on_message::<UnitRemoved>)
        .or_eager(on_message::<TurnsStarted>)
}

/// The squad unit picked from the list, which a click on a free player spawn position places.
#[derive(Resource, Default)]
struct PickedUnit(Option<BattleUnitId>);

fn init_picked_unit(mut commands: Commands) {
    commands.init_resource::<PickedUnit>();
}

fn remove_picked_unit(mut commands: Commands) {
    commands.remove_resource::<PickedUnit>();
}

/// Places the picked unit on the clicked tile, if nobody stands there. Clicking a unit selects it instead.
fn tile_click_listener(
    mut clicks: MessageReader<OnTileClicked>,
    battle: Res<Battle>,
    picked: Res<PickedUnit>,
    mut place: MessageWriter<PlaceUnitCommand>,
) {
    let Some(unit) = picked.0 else {
        return;
    };
    for click in clicks.read() {
        if battle.unit_at(click.tile).is_none() {
            place.write(PlaceUnitCommand {
                unit,
                hex: click.tile,
            });
        }
    }
}

fn is_squad_unit(battle: &Battle, unit: BattleUnitId) -> bool {
    battle
        .unit(unit)
        .is_some_and(|unit| unit.team == TeamId::Player)
}

/// The selected unit, if it is a placed squad unit and can be taken off the map.
fn removable_selected_unit(
    selected: &Query<&UnitEntity, With<Selected>>,
    battle: &Battle,
) -> Option<BattleUnitId> {
    if battle.phase() != BattlePhase::Placement {
        return None;
    }
    selected
        .iter()
        .map(|unit| unit.unit)
        .find(|unit| is_squad_unit(battle, *unit) && battle.position(*unit).is_some())
}

/// The "Remove" button below the selected unit's panel, shown while a placed squad unit is selected.
#[derive(Component, Clone, Default)]
struct RemoveButton;

fn rebuild_remove_button(
    mut commands: Commands,
    actions: Single<Entity, With<SelectedUnitActions>>,
    buttons: Query<Entity, With<RemoveButton>>,
    selected: Query<&UnitEntity, With<Selected>>,
    battle: Res<Battle>,
) {
    let wanted = removable_selected_unit(&selected, &battle).is_some();
    if wanted == !buttons.is_empty() {
        return;
    }

    for button in &buttons {
        commands.entity(button).despawn();
    }
    if wanted {
        commands.spawn_scene(remove_button(actions.entity()));
    }
}

fn remove_button(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        RemoveButton
        @FeathersButton {
            @caption: bsn! { Text("Remove") ThemedText },
        }
        AccessibleLabel("Remove")
        on(remove_selected_unit)
    }
}

/// Takes the selected unit off the map, back into the list.
fn remove_selected_unit(
    _activate: On<Activate>,
    selected: Query<&UnitEntity, With<Selected>>,
    battle: Res<Battle>,
    mut remove: MessageWriter<RemoveUnitCommand>,
) {
    if let Some(unit) = removable_selected_unit(&selected, &battle) {
        remove.write(RemoveUnitCommand { unit });
    }
}

/// Once the picked unit is placed, nothing is picked anymore.
fn forget_placed_pick(mut placed: MessageReader<UnitPlaced>, mut picked: ResMut<PickedUnit>) {
    for placed in placed.read() {
        if picked.0 == Some(placed.unit) {
            picked.0 = None;
        }
    }
}

/// Highlights the free player spawn positions while placing, and nothing afterwards.
fn update_spawn_highlights(mut commands: Commands, battle: Res<Battle>) {
    if battle.phase() == BattlePhase::Placement {
        commands.insert_resource(PlayerSpawnHighlights {
            tiles: battle.free_spawn_positions(SpawnSide::Player).collect(),
        });
    } else {
        commands.remove_resource::<PlayerSpawnHighlights>();
    }
}

#[derive(Component, Clone, Default)]
struct UnitListRoot;

#[derive(Component, Clone, Default)]
struct StartBattleRoot;

fn unit_list_root() -> impl SceneList {
    bsn! {
        UnitListRoot
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Center,
            justify_self: JustifySelf::Start,
            padding: px(8),
            row_gap: px(8),
            max_width: px(240),
        }
    }
}

fn start_battle_root() -> impl SceneList {
    bsn! {
        StartBattleRoot
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_self: AlignSelf::End,
            justify_self: JustifySelf::End,
            padding: px(8),
        }
    }
}

fn rebuild_unit_list(
    mut commands: Commands,
    root: Single<Entity, With<UnitListRoot>>,
    battle: Res<Battle>,
    picked: Res<PickedUnit>,
    classes: Res<UnitClassManifest>,
    races: Res<UnitRaceManifest>,
) {
    let root = root.entity();
    commands.entity(root).despawn_related::<Children>();

    let mut unplaced = battle.unplaced_squad_units().peekable();
    if unplaced.peek().is_none() {
        return;
    }

    commands.spawn_scene(heading(root, "Place your units"));
    commands.spawn_scene(hint(
        root,
        "Pick a unit, then click a blue tile\nto place it. Select a placed unit\nto remove it again.",
    ));
    for (id, unit) in unplaced {
        let label = format!(
            "{}\n{}",
            unit.unit.name,
            describe_kind(&unit.unit, &classes.definitions, &races.definitions)
        );
        commands.spawn_scene(unit_button(root, id, &label, picked.0 == Some(id)));
    }
}

fn rebuild_start_battle_button(
    mut commands: Commands,
    root: Single<Entity, With<StartBattleRoot>>,
    battle: Res<Battle>,
) {
    let root = root.entity();
    commands.entity(root).despawn_related::<Children>();

    if battle.phase() != BattlePhase::Placement {
        return;
    }

    let any_squad_unit_placed = battle
        .placed_units()
        .any(|(unit, _)| is_squad_unit(&battle, unit));
    if !any_squad_unit_placed {
        return;
    }

    let button = commands.spawn_scene(start_battle_button(root)).id();
    let every_squad_unit_placed = battle.unplaced_squad_units().next().is_none();
    if !every_squad_unit_placed {
        commands.entity(button).insert(InteractionDisabled);
    }
}

fn heading(parent: Entity, text: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node
        InheritableFont {
            font: fonts::BOLD,
            font_size: size::HEADER_FONT,
            weight: FontWeight::BOLD,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(text) ThemedText
        ]
    }
}

fn hint(parent: Entity, text: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node
        InheritableFont {
            font: fonts::REGULAR,
            font_size: size::MEDIUM_FONT,
            weight: FontWeight::NORMAL,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(text) ThemedText
        ]
    }
}

fn unit_button(parent: Entity, unit: BattleUnitId, label: &str, picked: bool) -> impl Scene {
    let variant = if picked {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Normal
    };

    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text(label) ThemedText },
            @variant: variant,
        }
        Node {
            height: Val::Auto,
            padding: px(8),
            justify_content: JustifyContent::Start,
            border_radius: BorderRadius::all(px(4)),
        }
        AccessibleLabel(label)
        on (move |_activate: On<Activate>, mut picked: ResMut<PickedUnit>| {
            picked.0 = Some(unit);
        })
    }
}

/// Shown once a squad unit is placed, and disabled until every squad unit is placed.
fn start_battle_button(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text("Start battle") ThemedText },
            @variant: ButtonVariant::Primary,
        }
        AccessibleLabel("Start battle")
        on(start_turns)
    }
}

fn start_turns(_activate: On<Activate>, mut start: MessageWriter<StartTurnsCommand>) {
    start.write(StartTurnsCommand);
}

#[cfg(test)]
mod tests {
    use super::{
        placements_may_have_changed, remove_selected_unit, start_turns, update_spawn_highlights,
    };
    use crate::battle::test_support::{battle_app, first_squad_unit, place_squad, turns_app};
    use crate::battle::unit_selection::Selected;
    use crate::battle::unit_sprites::UnitEntity;
    use crate::battle::{BattleSystems, PlaceUnitCommand};
    use crate::map::PlayerSpawnHighlights;
    use bevy::ecs::system::IntoObserverSystem;
    use bevy::prelude::*;
    use bevy::ui_widgets::Activate;
    use simulation::{Battle, BattlePhase, Hex};

    fn press<M>(app: &mut App, observer: impl IntoObserverSystem<Activate, M>) {
        let button = app.world_mut().spawn_empty().observe(observer).id();
        app.world_mut().trigger(Activate { entity: button });
        app.update();
    }

    #[test]
    fn removing_a_selected_placed_unit_returns_it_to_the_list() {
        let mut app = battle_app();
        let unit = first_squad_unit(&app);
        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, 2),
        });
        app.update();
        app.world_mut().spawn((UnitEntity { unit }, Selected));

        press(&mut app, remove_selected_unit);

        let battle = app.world().resource::<Battle>();
        assert_eq!(None, battle.position(unit));
        assert!(battle.unplaced_squad_units().any(|(id, _)| id == unit));
    }

    #[test]
    fn remove_button_does_nothing_for_a_selected_enemy() {
        let mut app = battle_app();
        let (enemy, hex) = app
            .world()
            .resource::<Battle>()
            .placed_units()
            .next()
            .unwrap();
        app.world_mut()
            .spawn((UnitEntity { unit: enemy }, Selected));

        press(&mut app, remove_selected_unit);

        assert_eq!(Some(hex), app.world().resource::<Battle>().position(enemy));
    }

    #[test]
    fn pressing_start_battle_with_every_unit_placed_starts_the_turns() {
        let mut app = battle_app();
        place_squad(&mut app);

        press(&mut app, start_turns);

        let battle = app.world().resource::<Battle>();
        assert_eq!(BattlePhase::Turns, battle.phase());
    }

    #[test]
    fn remove_button_does_nothing_once_the_turns_started() {
        let mut app = turns_app();
        let unit = first_placed_squad_unit(&app);
        let hex = app.world().resource::<Battle>().position(unit);
        app.world_mut().spawn((UnitEntity { unit }, Selected));

        press(&mut app, remove_selected_unit);

        assert_eq!(hex, app.world().resource::<Battle>().position(unit));
    }

    #[test]
    fn spawn_positions_are_no_longer_highlighted_once_the_turns_started() {
        let mut app = battle_app();
        app.add_systems(
            Update,
            update_spawn_highlights
                .run_if(placements_may_have_changed())
                .after(BattleSystems::Commands),
        );
        app.update();
        place_squad(&mut app);
        assert!(
            app.world()
                .get_resource::<PlayerSpawnHighlights>()
                .is_some()
        );

        press(&mut app, start_turns);

        assert!(
            app.world()
                .get_resource::<PlayerSpawnHighlights>()
                .is_none()
        );
    }

    fn first_placed_squad_unit(app: &App) -> simulation::BattleUnitId {
        let battle = app.world().resource::<Battle>();
        battle
            .placed_units()
            .map(|(unit, _)| unit)
            .find(|unit| battle.unit(*unit).unwrap().team == simulation::TeamId::Player)
            .unwrap()
    }
}
