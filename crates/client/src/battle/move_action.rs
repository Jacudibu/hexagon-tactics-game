use crate::AppState;
use crate::battle::move_animation::{UnitsMoving, no_unit_is_moving};
use crate::battle::unit_actions::SelectedUnitAction;
use crate::battle::{BattleSystems, MoveUnitCommand, players_turn};
use crate::map::{CursorOnTile, OnTileClicked, PathLine, RangeHighlights, RangeShade};
use bevy::prelude::*;
use simulation::{Battle, GameMap, MOVEMENT_COST};

/// Move mode, [SelectedUnitAction::Move]: the tiles the active unit can reach are highlighted, darker the
/// more action points reaching them costs. Hovering one shows the path there as a line, clicking it moves the unit.
///
/// The unit stays in move mode after moving. The highlights are hidden while it walks.
pub(super) struct MoveActionPlugin;
impl Plugin for MoveActionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                move_to_clicked_tile
                    .run_if(on_message::<OnTileClicked>)
                    .run_if(no_unit_is_moving)
                    .in_set(BattleSystems::Input),
                update_move_highlights.after(BattleSystems::UnitEntities),
            )
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(SelectedUnitAction::Move))
                .run_if(in_state(AppState::Battle)),
        );
        app.add_systems(OnExit(SelectedUnitAction::Move), remove_move_highlights);
    }
}

/// How dark a tile is shown that the active unit reaches by spending `action_points`: light within the
/// movement left in the turn, then darker for each purchase of [MOVEMENT_COST] action points.
fn shade(action_points: u32) -> RangeShade {
    match action_points / MOVEMENT_COST {
        0 => RangeShade::Light,
        1 => RangeShade::Medium,
        _ => RangeShade::Dark,
    }
}

/// Moves the active unit to the clicked tile, if it can get there.
fn move_to_clicked_tile(
    mut clicks: MessageReader<OnTileClicked>,
    battle: Res<Battle>,
    map: Res<GameMap>,
    mut move_unit: MessageWriter<MoveUnitCommand>,
) {
    // Only the last click of a frame counts.
    let Some(click) = clicks.read().last() else {
        return;
    };
    let Some(turn) = players_turn(&battle) else {
        return;
    };
    if battle.plan_move(&map, turn.unit, click.tile).is_ok() {
        move_unit.write(MoveUnitCommand {
            unit: turn.unit,
            to: click.tile,
        });
    }
}

/// Highlights the reachable tiles and the path to the hovered one. Nothing while a unit is moving.
///
/// The highlight resources are only replaced when they change, so their tiles are not respawned every frame.
fn update_move_highlights(
    mut commands: Commands,
    battle: Res<Battle>,
    map: Res<GameMap>,
    cursor: Option<Res<CursorOnTile>>,
    moving: UnitsMoving,
    range: Option<Res<RangeHighlights>>,
    path: Option<Res<PathLine>>,
) {
    let turn = players_turn(&battle).filter(|_| !moving.any());
    let Some(turn) = turn else {
        remove_move_highlights(commands);
        return;
    };

    let wanted_range = RangeHighlights {
        tiles: battle
            .reachable_tiles(&map, turn.unit)
            .into_iter()
            .map(|tile| (tile.hex, shade(tile.action_points)))
            .collect(),
    };
    if range.as_deref() != Some(&wanted_range) {
        commands.insert_resource(wanted_range);
    }

    let wanted_path = cursor
        .and_then(|cursor| battle.plan_move(&map, turn.unit, cursor.hex).ok())
        .map(|unit_move| PathLine {
            tiles: unit_move.path,
        });
    match wanted_path {
        Some(wanted) if path.as_deref() != Some(&wanted) => commands.insert_resource(wanted),
        Some(_) => {}
        None => commands.remove_resource::<PathLine>(),
    }
}

fn remove_move_highlights(mut commands: Commands) {
    commands.remove_resource::<RangeHighlights>();
    commands.remove_resource::<PathLine>();
}

#[cfg(test)]
mod tests {
    use super::{MoveActionPlugin, shade};
    use crate::battle::move_animation::MoveAnimationPlugin;
    use crate::battle::test_support::turns_app;
    use crate::battle::unit_actions::SelectedUnitAction;
    use crate::battle::unit_sprites::UnitEntity;
    use crate::map::{CursorOnTile, OnTileClicked, PathLine, RangeHighlights, RangeShade};
    use bevy::prelude::*;
    use hexx::storage::HexStore;
    use simulation::{Battle, GameMap, Hex};

    #[test]
    fn tiles_get_darker_the_more_action_points_reaching_them_costs() {
        assert_eq!(RangeShade::Light, shade(0));
        assert_eq!(RangeShade::Medium, shade(2));
        assert_eq!(RangeShade::Dark, shade(4));
    }

    /// A battle in the active squad unit's turn, in move mode, whose units have entities as the sprites would.
    fn app() -> App {
        let mut app = turns_app();
        app.add_message::<OnTileClicked>();
        app.add_plugins((MoveActionPlugin, MoveAnimationPlugin));
        let placed: Vec<_> = app.world().resource::<Battle>().placed_units().collect();
        for (unit, _) in placed {
            app.world_mut()
                .spawn((UnitEntity { unit }, Transform::default()));
        }
        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Move);
        app.update();
        app
    }

    /// A tile the active unit can reach, and the tile it stands on.
    fn reachable_tile(app: &App) -> (Hex, Hex) {
        let battle = app.world().resource::<Battle>();
        let map = app.world().resource::<GameMap>();
        let unit = battle.active_turn().unwrap().unit;
        let tile = battle.reachable_tiles(map, unit)[0].hex;
        (tile, battle.position(unit).unwrap())
    }

    #[test]
    fn move_mode_highlights_the_reachable_tiles_in_shades_of_their_cost() {
        let app = app();
        let battle = app.world().resource::<Battle>();
        let map = app.world().resource::<GameMap>();
        let unit = battle.active_turn().unwrap().unit;

        let range = app.world().resource::<RangeHighlights>();

        let expected: Vec<(Hex, RangeShade)> = battle
            .reachable_tiles(map, unit)
            .into_iter()
            .map(|tile| (tile.hex, shade(tile.action_points)))
            .collect();
        assert!(!expected.is_empty());
        assert_eq!(expected, range.tiles);
    }

    #[test]
    fn hovering_a_reachable_tile_shows_the_path_there() {
        let mut app = app();
        let (tile, _) = reachable_tile(&app);

        app.insert_resource(CursorOnTile { hex: tile });
        app.update();

        let battle = app.world().resource::<Battle>();
        let map = app.world().resource::<GameMap>();
        let unit = battle.active_turn().unwrap().unit;
        let planned = battle.plan_move(map, unit, tile).unwrap().path;
        let path = app.world().resource::<PathLine>();
        // From the tile the unit stands on, the same path it would walk.
        assert_eq!(planned, path.tiles);
        assert_eq!(battle.position(unit), path.tiles.first().copied());
    }

    #[test]
    fn hovering_an_unreachable_tile_shows_no_line() {
        let mut app = app();
        let (tile, _) = reachable_tile(&app);
        app.insert_resource(CursorOnTile { hex: tile });
        app.update();

        let battle = app.world().resource::<Battle>();
        let map = app.world().resource::<GameMap>();
        let unit = battle.active_turn().unwrap().unit;
        let unreachable = map
            .tiles
            .iter()
            .map(|(hex, _)| hex)
            .find(|hex| battle.plan_move(map, unit, *hex).is_err())
            .expect("the test map has a tile the unit can't reach");
        app.insert_resource(CursorOnTile { hex: unreachable });
        app.update();

        assert!(app.world().get_resource::<PathLine>().is_none());
    }

    #[test]
    fn clicking_a_reachable_tile_moves_the_unit_and_stays_in_move_mode() {
        let mut app = app();
        let (tile, _) = reachable_tile(&app);
        let unit = app.world().resource::<Battle>().active_turn().unwrap().unit;

        app.world_mut().write_message(OnTileClicked { tile });
        app.update();

        assert_eq!(Some(tile), app.world().resource::<Battle>().position(unit));
        assert_eq!(
            SelectedUnitAction::Move,
            *app.world().resource::<State<SelectedUnitAction>>().get()
        );
        // The highlights are hidden while the unit walks.
        assert!(app.world().get_resource::<RangeHighlights>().is_none());
    }

    #[test]
    fn clicks_are_ignored_while_a_unit_is_moving() {
        let mut app = app();
        let (tile, from) = reachable_tile(&app);
        let unit = app.world().resource::<Battle>().active_turn().unwrap().unit;
        app.world_mut().write_message(OnTileClicked { tile });
        app.update();

        app.world_mut().write_message(OnTileClicked { tile: from });
        app.update();

        assert_eq!(Some(tile), app.world().resource::<Battle>().position(unit));
    }

    #[test]
    fn leaving_move_mode_removes_the_highlights() {
        let mut app = app();
        let (tile, _) = reachable_tile(&app);
        app.insert_resource(CursorOnTile { hex: tile });
        app.update();

        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::None);
        app.update();

        assert!(app.world().get_resource::<RangeHighlights>().is_none());
        assert!(app.world().get_resource::<PathLine>().is_none());
    }
}
