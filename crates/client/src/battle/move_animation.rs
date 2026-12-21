use crate::AppState;
use crate::battle::unit_sprites::{UnitEntity, world_position};
use crate::battle::{BattleSystems, UnitMoved};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use simulation::GameMap;

/// Moved units walk along their path, in a straight line from the middle of each tile to the next,
/// heights included, at [TILES_PER_SECOND].
///
/// The [Battle](simulation::Battle) already has the unit on its new tile while it walks: its entity
/// carries a [MoveAnimation] until it arrives, which keeps the sprite sync from putting it there right away.
/// Input that changes the battle waits until no unit is moving, see [UnitsMoving].
pub(super) struct MoveAnimationPlugin;
impl Plugin for MoveAnimationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                start_move_animations
                    .run_if(on_message::<UnitMoved>)
                    .in_set(BattleSystems::UnitEntities),
                animate_moves.after(BattleSystems::UnitEntities),
            )
                .run_if(in_state(AppState::Battle)),
        );
    }
}

/// How fast moving units walk.
const TILES_PER_SECOND: f32 = 2.0;

/// A unit walking along its path. Removed once it arrives.
#[derive(Component, Debug)]
pub(super) struct MoveAnimation {
    /// The positions of the path's tiles, from where the unit stood to where it ends up.
    points: Vec<Vec3>,
    /// How many tiles of the path the unit has walked, counting fractions.
    walked: f32,
}

/// Whether a unit is walking along its path. Input that changes the battle is blocked while one is.
#[derive(SystemParam)]
pub(super) struct UnitsMoving<'w, 's> {
    moving: Query<'w, 's, (), With<MoveAnimation>>,
}

impl UnitsMoving<'_, '_> {
    #[must_use]
    pub(super) fn any(&self) -> bool {
        !self.moving.is_empty()
    }
}

/// Run condition: no unit is walking along its path.
pub(super) fn no_unit_is_moving(moving: UnitsMoving) -> bool {
    !moving.any()
}

/// Gives the entities of moved units their [MoveAnimation]. Runs before the sprite sync, which leaves
/// them where they are then.
pub(super) fn start_move_animations(
    mut commands: Commands,
    mut moved: MessageReader<UnitMoved>,
    map: Res<GameMap>,
    units: Query<(Entity, &UnitEntity)>,
) {
    for moved in moved.read() {
        let Some((entity, _)) = units.iter().find(|(_, unit)| unit.unit == moved.unit) else {
            continue;
        };
        let points = moved
            .path
            .iter()
            .map(|hex| world_position(&map, *hex))
            .collect();
        commands.entity(entity).insert(MoveAnimation {
            points,
            walked: 0.0,
        });
    }
}

fn animate_moves(
    mut commands: Commands,
    time: Res<Time>,
    mut moving: Query<(Entity, &mut MoveAnimation, &mut Transform)>,
) {
    for (entity, mut animation, mut transform) in &mut moving {
        animation.walked += time.delta_secs() * TILES_PER_SECOND;
        match position_along(&animation.points, animation.walked) {
            Some(position) => transform.translation = position,
            None => {
                if let Some(last) = animation.points.last() {
                    transform.translation = *last;
                }
                commands.entity(entity).remove::<MoveAnimation>();
            }
        }
    }
}

/// Where on the path through `points` a unit is after walking `walked` tiles, in a straight line from
/// point to point. `None` once it has arrived at the last point.
#[must_use]
fn position_along(points: &[Vec3], walked: f32) -> Option<Vec3> {
    let segment = walked.max(0.0).floor() as usize;
    let from = points.get(segment)?;
    let to = points.get(segment + 1)?;
    Some(from.lerp(*to, walked - segment as f32))
}

#[cfg(test)]
mod tests {
    use super::{MoveAnimation, MoveAnimationPlugin, position_along};
    use crate::battle::MoveUnitCommand;
    use crate::battle::test_support::turns_app;
    use crate::battle::unit_sprites::{UnitEntity, world_position};
    use bevy::prelude::*;
    use bevy::time::TimeUpdateStrategy;
    use simulation::{Battle, GameMap};
    use std::time::Duration;

    const POINTS: [Vec3; 3] = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(1.0, 2.0, 0.0),
    ];

    #[test]
    fn a_walking_unit_moves_in_a_straight_line_between_tiles() {
        assert_eq!(Some(POINTS[0]), position_along(&POINTS, 0.0));
        assert_eq!(Some(Vec3::new(0.5, 0.0, 0.0)), position_along(&POINTS, 0.5));
        assert_eq!(Some(POINTS[1]), position_along(&POINTS, 1.0));
        assert_eq!(
            Some(Vec3::new(1.0, 0.5, 0.0)),
            position_along(&POINTS, 1.25)
        );
    }

    #[test]
    fn a_walking_unit_arrives_at_the_end_of_the_path() {
        assert_eq!(None, position_along(&POINTS, 2.0));
        assert_eq!(None, position_along(&POINTS, 7.0));
        assert_eq!(None, position_along(&POINTS[..1], 0.0));
    }

    /// A battle whose units have entities, as the sprites would, and whose clock advances
    /// an eighth of a second per update.
    fn app() -> App {
        let mut app = turns_app();
        app.add_plugins(MoveAnimationPlugin);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            125,
        )));
        let placed: Vec<_> = app.world().resource::<Battle>().placed_units().collect();
        for (unit, _) in placed {
            app.world_mut()
                .spawn((UnitEntity { unit }, Transform::default()));
        }
        app.update();
        app
    }

    fn animations(app: &mut App) -> usize {
        app.world_mut()
            .query::<&MoveAnimation>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn a_moved_unit_walks_two_tiles_per_second() {
        let mut app = app();
        let battle = app.world().resource::<Battle>();
        let map = app.world().resource::<GameMap>();
        let unit = battle.active_turn().unwrap().unit;
        let from = battle.position(unit).unwrap();
        let to = from
            .all_neighbors()
            .into_iter()
            .find(|hex| battle.plan_move(map, unit, *hex).is_ok())
            .unwrap();

        app.world_mut().write_message(MoveUnitCommand { unit, to });

        // An eighth of a second per update: one tile takes half a second, four updates.
        for _ in 0..3 {
            app.update();
            assert_eq!(1, animations(&mut app));
        }
        app.update();
        assert_eq!(0, animations(&mut app));

        let arrived = app
            .world_mut()
            .query::<(&UnitEntity, &Transform)>()
            .iter(app.world())
            .find(|(entity, _)| entity.unit == unit)
            .map(|(_, transform)| transform.translation);
        let map = app.world().resource::<GameMap>();
        assert_eq!(Some(world_position(map, to)), arrived);
    }
}
