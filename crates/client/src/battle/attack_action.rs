use crate::AppState;
use crate::battle::move_animation::{UnitsMoving, no_unit_is_moving};
use crate::battle::unit_actions::{AttackMode, SelectedUnitAction};
use crate::battle::unit_sprites::UnitEntity;
use crate::battle::{BattleSystems, UseSkillCommand, players_turn};
use crate::data::SkillManifest;
use crate::map::{AttackHighlights, AttackShade, CursorOnTile, OnTileClicked};
use bevy::prelude::*;
use simulation::{Battle, GameMap, Hex, Id, Skill, SkillUse, TargetShape};
use std::collections::HashSet;

/// Attack mode, [SelectedUnitAction::Attack]: the tiles within the chosen skill's range are highlighted in
/// a light shade. For a [TargetShape::Tile] skill, the tiles with a valid target get a stronger one. For a
/// skill that only targets the caster, such as Aim, that is the caster's own tile, so the player uses it
/// by clicking the unit.
///
/// Hovering a valid target tile the active unit can afford to use the skill on previews the use: the tiles
/// the skill would cover get the strongest shade, and the units it would hit are [Targeted], outlined in
/// red. Clicking the tile uses the skill on it.
///
/// The unit stays in attack mode after attacking, as it does in move mode after moving.
pub(super) struct AttackActionPlugin;
impl Plugin for AttackActionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                attack_clicked_tile
                    .run_if(on_message::<OnTileClicked>)
                    .run_if(no_unit_is_moving)
                    .in_set(BattleSystems::Input),
                update_attack_highlights.after(BattleSystems::UnitEntities),
                mark_targeted_units.in_set(BattleSystems::Selection),
            )
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AttackMode))
                .run_if(in_state(AppState::Battle)),
        );
        app.add_systems(
            OnExit(AttackMode),
            (remove_attack_highlights, remove_targeted),
        );
    }
}

/// A unit the hovered use of a skill in attack mode would hit.
#[derive(Component, Debug)]
pub(super) struct Targeted;

/// The skill of the chosen attack.
fn chosen_skill(action: &SelectedUnitAction) -> Option<Id<Skill>> {
    match action {
        SelectedUnitAction::Attack(skill) => Some(*skill),
        SelectedUnitAction::None | SelectedUnitAction::Move => None,
    }
}

/// Uses the chosen skill on the clicked tile, if it holds a target the active unit can attack.
fn attack_clicked_tile(
    mut clicks: MessageReader<OnTileClicked>,
    battle: Res<Battle>,
    map: Res<GameMap>,
    skills: Res<SkillManifest>,
    action: Res<State<SelectedUnitAction>>,
    mut use_skill: MessageWriter<UseSkillCommand>,
) {
    // Only the last click of a frame counts.
    let Some(click) = clicks.read().last() else {
        return;
    };
    let (Some(turn), Some(skill)) = (players_turn(&battle), chosen_skill(action.get())) else {
        return;
    };
    if battle
        .plan_skill(&map, turn.unit, skill, &skills.definitions, click.tile)
        .is_ok()
    {
        use_skill.write(UseSkillCommand {
            unit: turn.unit,
            skill,
            target: click.tile,
        });
    }
}

/// What the active unit's chosen skill would do if used on the hovered tile, if the player can use it
/// there now: in the player's turn, with the AP for it, while no unit is moving.
fn hovered_skill_use(
    battle: &Battle,
    map: &GameMap,
    skills: &SkillManifest,
    skill: Id<Skill>,
    cursor: Option<&CursorOnTile>,
    moving: &UnitsMoving,
) -> Option<SkillUse> {
    let turn = players_turn(battle).filter(|_| !moving.any())?;
    battle
        .plan_skill(map, turn.unit, skill, &skills.definitions, cursor?.hex)
        .ok()
}

/// Highlights the chosen skill's range, the valid targets of a [TargetShape::Tile] skill and the tiles the
/// skill would cover if used on the hovered tile. Nothing while a unit is moving.
///
/// The highlight resource is only replaced when it changes, so its tiles are not respawned every frame.
#[expect(clippy::too_many_arguments, reason = "a Bevy system")]
fn update_attack_highlights(
    mut commands: Commands,
    battle: Res<Battle>,
    map: Res<GameMap>,
    skills: Res<SkillManifest>,
    action: Res<State<SelectedUnitAction>>,
    cursor: Option<Res<CursorOnTile>>,
    moving: UnitsMoving,
    highlights: Option<Res<AttackHighlights>>,
) {
    let turn = players_turn(&battle).filter(|_| !moving.any());
    let (Some(turn), Some(skill)) = (turn, chosen_skill(action.get())) else {
        remove_attack_highlights(commands);
        return;
    };

    // Any tile in a circle skill's range is a valid target, so only the range is shown for those.
    let targets = match skills
        .definitions
        .get(skill)
        .map(|skill| skill.target_shape)
    {
        Some(TargetShape::Tile) => {
            battle.skill_targets(&map, turn.unit, skill, &skills.definitions)
        }
        Some(TargetShape::Circle { .. }) | None => Vec::new(),
    };
    let covered = hovered_skill_use(&battle, &map, &skills, skill, cursor.as_deref(), &moving)
        .map(|skill_use| skill_use.area)
        .unwrap_or_default();
    let range = battle.skill_range(&map, turn.unit, skill, &skills.definitions);

    let mut tiles: Vec<(Hex, AttackShade)> = range
        .iter()
        .map(|hex| {
            let shade = if covered.contains(hex) {
                AttackShade::Covered
            } else if targets.contains(hex) {
                AttackShade::Target
            } else {
                AttackShade::InRange
            };
            (*hex, shade)
        })
        .collect();
    tiles.extend(
        covered
            .into_iter()
            .filter(|hex| !range.contains(hex))
            .map(|hex| (hex, AttackShade::Covered)),
    );
    let wanted = AttackHighlights { tiles };
    if highlights.as_deref() != Some(&wanted) {
        commands.insert_resource(wanted);
    }
}

fn remove_attack_highlights(mut commands: Commands) {
    commands.remove_resource::<AttackHighlights>();
}

/// Marks the units the chosen skill would hit if used on the hovered tile as [Targeted], and only those.
#[expect(clippy::too_many_arguments, reason = "a Bevy system")]
fn mark_targeted_units(
    mut commands: Commands,
    battle: Res<Battle>,
    map: Res<GameMap>,
    skills: Res<SkillManifest>,
    action: Res<State<SelectedUnitAction>>,
    cursor: Option<Res<CursorOnTile>>,
    moving: UnitsMoving,
    units: Query<(Entity, &UnitEntity, Has<Targeted>)>,
) {
    let hit: HashSet<_> = chosen_skill(action.get())
        .and_then(|skill| {
            hovered_skill_use(&battle, &map, &skills, skill, cursor.as_deref(), &moving)
        })
        .map(|skill_use| skill_use.hits.iter().map(|hit| hit.unit).collect())
        .unwrap_or_default();

    for (entity, unit_entity, targeted) in &units {
        match (hit.contains(&unit_entity.unit), targeted) {
            (true, false) => {
                commands.entity(entity).insert(Targeted);
            }
            (false, true) => {
                commands.entity(entity).remove::<Targeted>();
            }
            _ => {}
        }
    }
}

fn remove_targeted(mut commands: Commands, targeted: Query<Entity, With<Targeted>>) {
    for entity in &targeted {
        commands.entity(entity).remove::<Targeted>();
    }
}

#[cfg(test)]
mod tests {
    use super::{AttackActionPlugin, Targeted};
    use crate::battle::move_animation::MoveAnimationPlugin;
    use crate::battle::test_support::{
        AIM, AIM_EFFECT, FIREBALL, MELEE_ATTACK, enemy_positions, turns_app,
    };
    use crate::battle::unit_actions::SelectedUnitAction;
    use crate::battle::unit_sprites::UnitEntity;
    use crate::battle::{SkillUsed, StatusEffectApplied};
    use crate::map::{AttackHighlights, AttackShade, CursorOnTile, OnTileClicked};
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use simulation::{Battle, BattleUnitId, GameMap, Hex, Id, Skill};
    use std::collections::HashSet;

    /// A battle in the active squad unit's turn, in the attack mode of its melee attack, which reaches
    /// every enemy.
    fn app() -> App {
        app_with(MELEE_ATTACK)
    }

    /// A battle in the active squad unit's turn, in the attack mode of `skill`, with an entity for every
    /// placed unit.
    fn app_with(skill: Id<Skill>) -> App {
        let mut app = turns_app();
        app.add_message::<OnTileClicked>();
        app.add_plugins((AttackActionPlugin, MoveAnimationPlugin));
        let units: Vec<BattleUnitId> = app
            .world()
            .resource::<Battle>()
            .placed_units()
            .map(|(unit, _)| unit)
            .collect();
        for unit in units {
            app.world_mut().spawn(UnitEntity { unit });
        }
        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Attack(skill));
        app.update();
        app
    }

    fn hover(app: &mut App, hex: Hex) {
        app.insert_resource(CursorOnTile { hex });
        app.update();
    }

    /// The units marked as [Targeted].
    fn targeted(app: &mut App) -> HashSet<BattleUnitId> {
        app.world_mut()
            .query_filtered::<&UnitEntity, With<Targeted>>()
            .iter(app.world())
            .map(|entity| entity.unit)
            .collect()
    }

    /// The living units within one step of `center`.
    fn living_units_around(app: &App, center: Hex) -> HashSet<BattleUnitId> {
        let battle = app.world().resource::<Battle>();
        battle
            .placed_units()
            .filter(|(unit, hex)| battle.is_alive(*unit) && center.unsigned_distance_to(*hex) <= 1)
            .map(|(unit, _)| unit)
            .collect()
    }

    /// The tiles of the map within one step of `center`.
    fn map_tiles_around(app: &App, center: Hex) -> HashSet<Hex> {
        let map = app.world().resource::<GameMap>();
        center
            .range(1)
            .filter(|hex| map.get_tile(*hex).is_some())
            .collect()
    }

    fn tiles_with(app: &App, shade: AttackShade) -> HashSet<Hex> {
        app.world()
            .resource::<AttackHighlights>()
            .tiles
            .iter()
            .filter(|(_, tile_shade)| *tile_shade == shade)
            .map(|(hex, _)| *hex)
            .collect()
    }

    fn shade_of(app: &App, hex: Hex) -> Option<AttackShade> {
        app.world()
            .resource::<AttackHighlights>()
            .tiles
            .iter()
            .find(|(tile, _)| *tile == hex)
            .map(|(_, shade)| *shade)
    }

    /// A tile within range without a target: an ally's.
    fn ally_tile(app: &App) -> Hex {
        let battle = app.world().resource::<Battle>();
        let active = battle.active_turn().unwrap().unit;
        let enemies = enemy_positions(app);
        battle
            .placed_units()
            .find(|(unit, hex)| *unit != active && !enemies.contains(hex))
            .unwrap()
            .1
    }

    #[test]
    fn attack_mode_highlights_the_range_lightly_and_the_targets_stronger() {
        let app = app();
        let enemies = enemy_positions(&app);

        for enemy in &enemies {
            assert_eq!(Some(AttackShade::Target), shade_of(&app, *enemy));
        }
        assert_eq!(Some(AttackShade::InRange), shade_of(&app, ally_tile(&app)));
        let targets = app
            .world()
            .resource::<AttackHighlights>()
            .tiles
            .iter()
            .filter(|(_, shade)| *shade != AttackShade::InRange)
            .count();
        assert_eq!(enemies.len(), targets);
    }

    #[test]
    fn a_hovered_valid_target_gets_the_strongest_shade() {
        let mut app = app();
        let enemy = enemy_positions(&app)[0];

        hover(&mut app, enemy);
        assert_eq!(Some(AttackShade::Covered), shade_of(&app, enemy));

        let ally = ally_tile(&app);
        hover(&mut app, ally);
        assert_eq!(Some(AttackShade::Target), shade_of(&app, enemy));
        assert_eq!(Some(AttackShade::InRange), shade_of(&app, ally));
    }

    #[test]
    fn clicking_a_valid_target_uses_the_skill_on_it_and_stays_in_attack_mode() {
        let mut app = app();
        let enemy = enemy_positions(&app)[0];
        let target = app.world().resource::<Battle>().unit_at(enemy).unwrap();

        app.world_mut().write_message(OnTileClicked { tile: enemy });
        app.update();

        let used = app.world().resource::<Messages<SkillUsed>>();
        let used = used.iter_current_update_messages().next().unwrap();
        assert_eq!(target, used.hits[0].unit);
        assert_eq!(
            SelectedUnitAction::Attack(MELEE_ATTACK),
            *app.world().resource::<State<SelectedUnitAction>>().get()
        );
    }

    #[test]
    fn clicking_a_tile_without_a_valid_target_does_nothing() {
        let mut app = app();
        let ally = ally_tile(&app);

        app.world_mut().write_message(OnTileClicked { tile: ally });
        app.update();

        assert!(app.world().resource::<Messages<SkillUsed>>().is_empty());
    }

    #[test]
    fn leaving_attack_mode_removes_the_highlights() {
        let mut app = app();
        assert!(app.world().get_resource::<AttackHighlights>().is_some());

        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Move);
        app.update();

        assert!(app.world().get_resource::<AttackHighlights>().is_none());
    }

    #[test]
    fn a_hovered_single_target_is_targeted() {
        let mut app = app();
        let enemy = enemy_positions(&app)[0];
        let target = app.world().resource::<Battle>().unit_at(enemy).unwrap();

        hover(&mut app, enemy);
        assert_eq!(HashSet::from([target]), targeted(&mut app));

        let ally = ally_tile(&app);
        hover(&mut app, ally);
        assert!(targeted(&mut app).is_empty());
    }

    #[test]
    fn a_circle_skill_highlights_its_whole_range_lightly() {
        let app = app_with(FIREBALL);

        assert!(tiles_with(&app, AttackShade::Target).is_empty());
        assert!(tiles_with(&app, AttackShade::Covered).is_empty());
        assert!(!tiles_with(&app, AttackShade::InRange).is_empty());
    }

    #[test]
    fn hovering_a_tile_with_a_circle_skill_shows_the_covered_tiles_with_the_strongest_shade() {
        let mut app = app_with(FIREBALL);
        let center = enemy_positions(&app)[0];

        hover(&mut app, center);

        assert_eq!(
            map_tiles_around(&app, center),
            tiles_with(&app, AttackShade::Covered)
        );
        assert!(tiles_with(&app, AttackShade::Target).is_empty());
    }

    #[test]
    fn every_unit_a_hovered_circle_skill_would_hit_is_targeted() {
        let mut app = app_with(FIREBALL);
        let center = enemy_positions(&app)[0];

        hover(&mut app, center);
        let expected = living_units_around(&app, center);
        assert!(!expected.is_empty());
        assert_eq!(expected, targeted(&mut app));
    }

    #[test]
    fn leaving_attack_mode_removes_the_targeted_marks() {
        let mut app = app_with(FIREBALL);
        let enemy = enemy_positions(&app)[0];
        hover(&mut app, enemy);
        assert!(!targeted(&mut app).is_empty());

        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Move);
        app.update();

        assert!(targeted(&mut app).is_empty());
    }

    #[test]
    fn clicking_an_empty_tile_in_range_uses_a_circle_skill_on_it() {
        let mut app = app_with(FIREBALL);
        let battle = app.world().resource::<Battle>();
        let map = app.world().resource::<GameMap>();
        let active = battle.active_turn().unwrap().unit;
        let from = battle.position(active).unwrap();
        let empty = Hex::ZERO
            .range(u32::from(map.radius))
            .find(|hex| {
                map.get_tile(*hex).is_some()
                    && battle.unit_at(*hex).is_none()
                    && (1..=6).contains(&from.unsigned_distance_to(*hex))
            })
            .unwrap();

        app.world_mut().write_message(OnTileClicked { tile: empty });
        app.update();

        let used = app.world().resource::<Messages<SkillUsed>>();
        let used = used.iter_current_update_messages().next().unwrap();
        assert_eq!(empty, used.target);
        assert_eq!(FIREBALL, used.skill);
    }

    #[test]
    fn a_skill_on_the_caster_only_has_the_casters_tile_as_its_only_target() {
        let app = app_with(AIM);
        let battle = app.world().resource::<Battle>();
        let own_tile = battle.position(battle.active_turn().unwrap().unit).unwrap();

        assert_eq!(
            HashSet::from([own_tile]),
            tiles_with(&app, AttackShade::Target)
        );
        assert_eq!(1, app.world().resource::<AttackHighlights>().tiles.len());
    }

    #[test]
    fn clicking_the_caster_uses_a_skill_on_the_caster_only() {
        let mut app = app_with(AIM);
        let battle = app.world().resource::<Battle>();
        let unit = battle.active_turn().unwrap().unit;
        let own_tile = battle.position(unit).unwrap();

        app.world_mut()
            .write_message(OnTileClicked { tile: own_tile });
        app.update();

        let used = app.world().resource::<Messages<SkillUsed>>();
        let used = used.iter_current_update_messages().next().unwrap();
        assert_eq!(AIM, used.skill);
        let applied = app.world().resource::<Messages<StatusEffectApplied>>();
        let applied: Vec<_> = applied.iter_current_update_messages().copied().collect();
        assert_eq!(1, applied.len());
        assert_eq!(unit, applied[0].unit);
        assert_eq!(AIM_EFFECT, applied[0].status_effect);
        // Aim lasts until its charge is used.
        assert_eq!(None, applied[0].duration);
        let battle = app.world().resource::<Battle>();
        assert_eq!(
            AIM_EFFECT,
            battle.unit(unit).unwrap().status_effects()[0].status_effect
        );
    }

    #[test]
    fn clicking_another_unit_does_not_use_a_skill_on_the_caster_only() {
        let mut app = app_with(AIM);
        let enemy = enemy_positions(&app)[0];

        app.world_mut().write_message(OnTileClicked { tile: enemy });
        app.update();

        assert!(app.world().resource::<Messages<SkillUsed>>().is_empty());
    }
}
