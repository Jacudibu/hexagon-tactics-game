use crate::AppState;
use crate::battle::move_animation::UnitsMoving;
use crate::battle::unit_actions::{SelectedUnitAction, can_select_units};
use crate::battle::unit_sprites::UnitEntity;
use crate::battle::{BattleSystems, TurnEnded, TurnsStarted};
use crate::map::{CursorOnTile, OnTileClicked};
use bevy::ecs::schedule::SystemCondition;
use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered as PointerHovered;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use bevy::window::Window;
use simulation::{Battle, BattleUnitId};

/// Which unit is hovered and which one is selected, as [Hovered] and [Selected] on [UnitEntity]s.
///
/// - The unit on the tile under the cursor is hovered. The map counts a unit's sprite as its tile,
///   so hovering the sprite hovers the unit and its tile.
/// - Clicking a unit, or its tile, selects it. Clicking an empty tile or nothing at all deselects.
///   Clicks on UI never reach the tiles or the window, so they change nothing.
/// - Clicks are handled after the battle's commands, so a click that places a unit selects it.
/// - UI elements can stand in for a unit, see [UnitProxy].
/// - When a turn starts, its unit is selected. Choosing an action selects it again, in case another
///   unit was selected in the meantime.
/// - Clicks do not select while an action is chosen for the active unit or while a unit is moving,
///   see [can_select_units]. Hovering always works.
///
/// Nothing here knows about placing units, so other features, such as choosing targets, can build on it.
pub(super) struct UnitSelectionPlugin;
impl Plugin for UnitSelectionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (
                    (
                        tile_click_listener.run_if(on_message::<OnTileClicked>),
                        window_click_listener.run_if(on_message::<PointerClick>),
                    )
                        .run_if(can_select_units),
                    select_active_unit
                        .run_if(on_message::<TurnsStarted>.or_eager(on_message::<TurnEnded>)),
                )
                    .chain(),
                update_hovered,
            )
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .in_set(BattleSystems::Selection),
        );
        app.add_systems(
            Update,
            reselect_active_unit
                .run_if(state_changed::<SelectedUnitAction>)
                .run_if(an_action_is_chosen)
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AppState::Battle))
                .in_set(BattleSystems::Selection),
        );
        app.add_observer(select_proxied_unit);
    }
}

/// A UI element standing in for a unit, such as an entry of the turn order bar: while the pointer is on
/// it, its unit is hovered instead of the unit on the tile under the cursor, and activating it selects
/// its unit. It needs the pointer's [PointerHovered] next to it, which feathers buttons have.
#[derive(Component, Debug)]
pub struct UnitProxy {
    pub unit: BattleUnitId,
}

/// The unit the cursor is on. At most one unit is hovered at a time.
#[derive(Component, Debug)]
pub struct Hovered;

/// The unit the player clicked last. At most one unit is selected at a time.
#[derive(Component, Debug)]
pub struct Selected;

/// The entity showing `unit`, if it is placed.
fn unit_entity(units: &Query<(Entity, &UnitEntity)>, unit: BattleUnitId) -> Option<Entity> {
    units
        .iter()
        .find(|(_, unit_entity)| unit_entity.unit == unit)
        .map(|(entity, _)| entity)
}

/// Puts the marker `T` on `target` only, taking it off every other entity.
fn mark_only<T: Component>(
    commands: &mut Commands,
    marked: &Query<Entity, With<T>>,
    target: Option<Entity>,
    marker: impl FnOnce() -> T,
) {
    for entity in marked {
        if Some(entity) != target {
            commands.entity(entity).remove::<T>();
        }
    }
    if let Some(target) = target
        && !marked.contains(target)
    {
        commands.entity(target).insert(marker());
    }
}

/// Selects the unit on the clicked tile, or deselects if there is none.
fn tile_click_listener(
    mut commands: Commands,
    mut clicks: MessageReader<OnTileClicked>,
    battle: Res<Battle>,
    units: Query<(Entity, &UnitEntity)>,
    selected: Query<Entity, With<Selected>>,
) {
    // Only the last click of a frame counts.
    let Some(click) = clicks.read().last() else {
        return;
    };

    let target = battle
        .unit_at(click.tile)
        .and_then(|unit| unit_entity(&units, unit));
    mark_only(&mut commands, &selected, target, || Selected);
}

/// Deselects when clicking nothing: clicks that hit nothing else go to the window.
fn window_click_listener(
    mut commands: Commands,
    mut clicks: MessageReader<PointerClick>,
    windows: Query<(), With<Window>>,
    selected: Query<Entity, With<Selected>>,
) {
    let clicked_nothing = clicks
        .read()
        .any(|click| click.button == PointerButton::Primary && windows.contains(click.entity));
    if clicked_nothing {
        mark_only(&mut commands, &selected, None, || Selected);
    }
}

/// Selects the unit whose turn just started.
fn select_active_unit(
    mut commands: Commands,
    mut started: MessageReader<TurnsStarted>,
    mut ended: MessageReader<TurnEnded>,
    units: Query<(Entity, &UnitEntity)>,
    selected: Query<Entity, With<Selected>>,
) {
    // Turns end one after another, so the last message tells whose turn it is now.
    let active = started
        .read()
        .map(|started| started.first)
        .chain(ended.read().map(|ended| ended.next))
        .last()
        .flatten();
    let target = active.and_then(|unit| unit_entity(&units, unit));
    mark_only(&mut commands, &selected, target, || Selected);
}

/// Run condition: an action is chosen for the active unit.
fn an_action_is_chosen(action: Option<Res<State<SelectedUnitAction>>>) -> bool {
    action.is_some_and(|action| *action.get() != SelectedUnitAction::None)
}

/// Selects the active unit, as an action for it was chosen.
fn reselect_active_unit(
    mut commands: Commands,
    battle: Res<Battle>,
    units: Query<(Entity, &UnitEntity)>,
    selected: Query<Entity, With<Selected>>,
) {
    let target = battle
        .active_turn()
        .and_then(|turn| unit_entity(&units, turn.unit));
    mark_only(&mut commands, &selected, target, || Selected);
}

/// Selects the unit of an activated [UnitProxy], if units can be selected.
fn select_proxied_unit(
    activate: On<Activate>,
    mut commands: Commands,
    proxies: Query<&UnitProxy>,
    units: Query<(Entity, &UnitEntity)>,
    selected: Query<Entity, With<Selected>>,
    action: Option<Res<State<SelectedUnitAction>>>,
    moving: UnitsMoving,
) {
    let Ok(proxy) = proxies.get(activate.entity) else {
        return;
    };
    if !can_select_units(action, moving) {
        return;
    }
    let target = unit_entity(&units, proxy.unit);
    mark_only(&mut commands, &selected, target, || Selected);
}

/// Hovers the unit of the [UnitProxy] under the pointer, or else the unit on the tile under the cursor.
fn update_hovered(
    mut commands: Commands,
    cursor: Option<Res<CursorOnTile>>,
    battle: Res<Battle>,
    proxies: Query<(&UnitProxy, &PointerHovered)>,
    units: Query<(Entity, &UnitEntity)>,
    hovered: Query<Entity, With<Hovered>>,
) {
    let proxied = proxies
        .iter()
        .find(|(_, pointer)| pointer.get())
        .map(|(proxy, _)| proxy.unit);
    let target = proxied
        .or_else(|| cursor.and_then(|cursor| battle.unit_at(cursor.hex)))
        .and_then(|unit| unit_entity(&units, unit));
    mark_only(&mut commands, &hovered, target, || Hovered);
}

#[cfg(test)]
mod tests {
    use super::{Hovered, PointerHovered, Selected, UnitProxy, UnitSelectionPlugin};
    use crate::battle::test_support::{
        MELEE_ATTACK, battle_app, enemy_positions, first_squad_unit, place_squad,
    };
    use crate::battle::unit_actions::SelectedUnitAction;
    use crate::battle::unit_sprites::UnitEntity;
    use crate::battle::{EndTurnCommand, PlaceUnitCommand, StartTurnsCommand, UseSkillCommand};
    use crate::map::{CursorOnTile, OnTileClicked};
    use bevy::picking::events::PointerClick;
    use bevy::prelude::*;
    use bevy::ui_widgets::Activate;
    use simulation::{Battle, Hex};

    /// A started battle with an entity for each placed unit, as the sprites would have.
    fn app() -> App {
        let mut app = battle_app();
        app.add_message::<OnTileClicked>();
        app.add_message::<PointerClick>();
        app.add_plugins(UnitSelectionPlugin);

        let placed: Vec<_> = app.world().resource::<Battle>().placed_units().collect();
        for (unit, _) in placed {
            app.world_mut().spawn(UnitEntity { unit });
        }
        app
    }

    fn entity_at(app: &mut App, hex: Hex) -> Entity {
        let unit = app.world().resource::<Battle>().unit_at(hex).unwrap();
        app.world_mut()
            .query::<(Entity, &UnitEntity)>()
            .iter(app.world())
            .find(|(_, entity)| entity.unit == unit)
            .unwrap()
            .0
    }

    /// Places a squad unit and gives it an entity, returning where it stands.
    fn place_squad_unit(app: &mut App) -> Hex {
        let unit = first_squad_unit(app);
        let hex = Hex::new(0, 2);
        app.world_mut()
            .write_message(PlaceUnitCommand { unit, hex });
        app.update();
        assert_eq!(Some(hex), app.world().resource::<Battle>().position(unit));
        app.world_mut().spawn(UnitEntity { unit });
        hex
    }

    fn marked<T: Component>(app: &mut App) -> Vec<Entity> {
        app.world_mut()
            .query_filtered::<Entity, With<T>>()
            .iter(app.world())
            .collect()
    }

    fn click(app: &mut App, tile: Hex) {
        app.world_mut().write_message(OnTileClicked { tile });
        app.update();
    }

    /// A tile of the test map nobody stands on.
    fn empty_tile(app: &App) -> Hex {
        let battle = app.world().resource::<Battle>();
        let hex = Hex::new(3, -3);
        assert!(battle.unit_at(hex).is_none());
        hex
    }

    #[test]
    fn clicking_a_unit_selects_it() {
        let mut app = app();
        let hex = enemy_positions(&app)[0];

        click(&mut app, hex);

        let selected = entity_at(&mut app, hex);
        assert_eq!(vec![selected], marked::<Selected>(&mut app));
    }

    #[test]
    fn selecting_a_unit_removes_selected_from_the_previously_selected_one() {
        let mut app = app();
        let enemy = enemy_positions(&app)[0];
        let squad_unit = place_squad_unit(&mut app);

        click(&mut app, enemy);
        click(&mut app, squad_unit);

        let selected = entity_at(&mut app, squad_unit);
        assert_eq!(vec![selected], marked::<Selected>(&mut app));
    }

    #[test]
    fn clicking_an_empty_tile_deselects() {
        let mut app = app();
        let enemy = enemy_positions(&app)[0];
        click(&mut app, enemy);

        let empty = empty_tile(&app);
        click(&mut app, empty);

        assert!(marked::<Selected>(&mut app).is_empty());
    }

    #[test]
    fn hovering_a_tile_hovers_the_unit_on_it() {
        let mut app = app();
        let hex = enemy_positions(&app)[0];

        app.insert_resource(CursorOnTile { hex });
        app.update();

        let hovered = entity_at(&mut app, hex);
        assert_eq!(vec![hovered], marked::<Hovered>(&mut app));
    }

    #[test]
    fn hovering_an_empty_tile_hovers_nothing() {
        let mut app = app();
        app.insert_resource(CursorOnTile {
            hex: enemy_positions(&app)[0],
        });
        app.update();

        let hex = empty_tile(&app);
        app.insert_resource(CursorOnTile { hex });
        app.update();

        assert!(marked::<Hovered>(&mut app).is_empty());
    }

    #[test]
    fn leaving_the_map_hovers_nothing() {
        let mut app = app();
        app.insert_resource(CursorOnTile {
            hex: enemy_positions(&app)[0],
        });
        app.update();

        app.world_mut().remove_resource::<CursorOnTile>();
        app.update();

        assert!(marked::<Hovered>(&mut app).is_empty());
    }

    #[test]
    fn hovering_a_proxy_hovers_its_unit_instead_of_the_unit_under_the_cursor() {
        let mut app = app();
        let enemy = enemy_positions(&app)[0];
        let squad_unit = place_squad_unit(&mut app);
        let unit = app
            .world()
            .resource::<Battle>()
            .unit_at(squad_unit)
            .unwrap();
        app.insert_resource(CursorOnTile { hex: enemy });
        app.world_mut()
            .spawn((UnitProxy { unit }, PointerHovered(true)));

        app.update();

        let hovered = entity_at(&mut app, squad_unit);
        assert_eq!(vec![hovered], marked::<Hovered>(&mut app));
    }

    #[test]
    fn a_proxy_the_pointer_is_not_on_hovers_nothing() {
        let mut app = app();
        let hex = enemy_positions(&app)[0];
        let unit = app.world().resource::<Battle>().unit_at(hex).unwrap();
        app.world_mut()
            .spawn((UnitProxy { unit }, PointerHovered(false)));

        app.update();

        assert!(marked::<Hovered>(&mut app).is_empty());
    }

    #[test]
    fn activating_a_proxy_selects_its_unit() {
        let mut app = app();
        let hex = enemy_positions(&app)[0];
        let unit = app.world().resource::<Battle>().unit_at(hex).unwrap();
        let proxy = app.world_mut().spawn(UnitProxy { unit }).id();

        app.world_mut().trigger(Activate { entity: proxy });
        app.update();

        let selected = entity_at(&mut app, hex);
        assert_eq!(vec![selected], marked::<Selected>(&mut app));
    }

    /// [app] with every squad unit placed and given an entity, and the turns started.
    fn turns_app() -> App {
        let mut app = app();
        let squad: Vec<_> = app
            .world()
            .resource::<Battle>()
            .unplaced_squad_units()
            .map(|(unit, _)| unit)
            .collect();
        place_squad(&mut app);
        for unit in squad {
            app.world_mut().spawn(UnitEntity { unit });
        }
        app.world_mut().write_message(StartTurnsCommand);
        app.update();
        app
    }

    fn active_entity(app: &mut App) -> Entity {
        let battle = app.world().resource::<Battle>();
        let hex = battle.position(battle.active_turn().unwrap().unit).unwrap();
        entity_at(app, hex)
    }

    #[test]
    fn the_active_unit_is_selected_when_the_turns_start() {
        let mut app = turns_app();

        let active = active_entity(&mut app);
        assert_eq!(vec![active], marked::<Selected>(&mut app));
    }

    #[test]
    fn the_next_unit_is_selected_when_a_turn_ends() {
        let mut app = turns_app();
        let unit = app.world().resource::<Battle>().active_turn().unwrap().unit;

        app.world_mut().write_message(EndTurnCommand { unit });
        app.update();

        let active = active_entity(&mut app);
        assert_eq!(vec![active], marked::<Selected>(&mut app));
    }

    #[test]
    fn clicking_a_unit_does_not_select_it_while_an_action_is_chosen() {
        let mut app = turns_app();
        let active = active_entity(&mut app);
        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Move);
        app.update();

        let enemy = enemy_positions(&app)[0];
        click(&mut app, enemy);
        let empty = empty_tile(&app);
        click(&mut app, empty);

        assert_eq!(vec![active], marked::<Selected>(&mut app));
    }

    #[test]
    fn hovering_works_while_an_action_is_chosen() {
        let mut app = turns_app();
        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Move);
        app.update();
        let hex = enemy_positions(&app)[0];

        app.insert_resource(CursorOnTile { hex });
        app.update();

        let hovered = entity_at(&mut app, hex);
        assert_eq!(vec![hovered], marked::<Hovered>(&mut app));
    }

    #[test]
    fn entering_move_mode_selects_the_active_unit_again() {
        let mut app = turns_app();
        let active = active_entity(&mut app);
        let enemy = enemy_positions(&app)[0];
        click(&mut app, enemy);
        assert_ne!(vec![active], marked::<Selected>(&mut app));

        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Move);
        app.update();

        assert_eq!(vec![active], marked::<Selected>(&mut app));
    }

    #[test]
    fn entering_attack_mode_selects_the_active_unit_again() {
        let mut app = turns_app();
        let active = active_entity(&mut app);
        let enemy = enemy_positions(&app)[0];
        click(&mut app, enemy);

        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Attack(MELEE_ATTACK));
        app.update();

        assert_eq!(vec![active], marked::<Selected>(&mut app));
    }

    #[test]
    fn corpses_can_be_hovered_and_selected() {
        let mut app = turns_app();
        let unit = app.world().resource::<Battle>().active_turn().unwrap().unit;
        let enemy = enemy_positions(&app)[0];
        app.world_mut().write_message(UseSkillCommand {
            unit,
            skill: MELEE_ATTACK,
            target: enemy,
        });
        app.update();
        let corpse = app.world().resource::<Battle>().unit_at(enemy).unwrap();
        assert!(!app.world().resource::<Battle>().is_alive(corpse));

        app.insert_resource(CursorOnTile { hex: enemy });
        click(&mut app, enemy);

        let entity = entity_at(&mut app, enemy);
        assert_eq!(vec![entity], marked::<Hovered>(&mut app));
        assert_eq!(vec![entity], marked::<Selected>(&mut app));
    }
}
