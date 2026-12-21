use crate::AppState;
use crate::battle::move_animation::{UnitsMoving, no_unit_is_moving};
use crate::battle::unit_actions::{AttackMode, SelectedUnitAction};
use crate::battle::{BattleSystems, UseSkillCommand, players_turn};
use crate::data::SkillManifest;
use crate::map::{AttackHighlights, AttackShade, CursorOnTile, OnTileClicked};
use bevy::prelude::*;
use simulation::{Battle, GameMap, Id, Skill};

/// Attack mode, [SelectedUnitAction::Attack]: the tiles within the chosen skill's range are highlighted in
/// a light shade, the tiles with a valid target in a stronger one. A hovered valid target the active unit
/// can afford to attack gets the strongest shade, and clicking it uses the skill on it.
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
            )
                .run_if(resource_exists::<Battle>)
                .run_if(in_state(AttackMode))
                .run_if(in_state(AppState::Battle)),
        );
        app.add_systems(OnExit(AttackMode), remove_attack_highlights);
    }
}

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

/// Highlights the chosen skill's range, its valid targets and the hovered target. Nothing while a unit is
/// moving.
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

    let skills = &skills.definitions;
    let targets = battle.skill_targets(&map, turn.unit, skill, skills);
    let hovered = cursor.map(|cursor| cursor.hex).filter(|hex| {
        battle
            .plan_skill(&map, turn.unit, skill, skills, *hex)
            .is_ok()
    });
    let wanted = AttackHighlights {
        tiles: battle
            .skill_range(&map, turn.unit, skill, skills)
            .into_iter()
            .map(|hex| {
                let shade = if Some(hex) == hovered {
                    AttackShade::HoveredTarget
                } else if targets.contains(&hex) {
                    AttackShade::Target
                } else {
                    AttackShade::InRange
                };
                (hex, shade)
            })
            .collect(),
    };
    if highlights.as_deref() != Some(&wanted) {
        commands.insert_resource(wanted);
    }
}

fn remove_attack_highlights(mut commands: Commands) {
    commands.remove_resource::<AttackHighlights>();
}

#[cfg(test)]
mod tests {
    use super::AttackActionPlugin;
    use crate::battle::SkillUsed;
    use crate::battle::move_animation::MoveAnimationPlugin;
    use crate::battle::test_support::{MELEE_ATTACK, enemy_positions, turns_app};
    use crate::battle::unit_actions::SelectedUnitAction;
    use crate::map::{AttackHighlights, AttackShade, CursorOnTile, OnTileClicked};
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use simulation::{Battle, Hex};

    /// A battle in the active squad unit's turn, in the attack mode of its melee attack, which reaches
    /// every enemy.
    fn app() -> App {
        let mut app = turns_app();
        app.add_message::<OnTileClicked>();
        app.add_plugins((AttackActionPlugin, MoveAnimationPlugin));
        app.world_mut()
            .resource_mut::<NextState<SelectedUnitAction>>()
            .set(SelectedUnitAction::Attack(MELEE_ATTACK));
        app.update();
        app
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

        app.insert_resource(CursorOnTile { hex: enemy });
        app.update();
        assert_eq!(Some(AttackShade::HoveredTarget), shade_of(&app, enemy));

        let ally = ally_tile(&app);
        app.insert_resource(CursorOnTile { hex: ally });
        app.update();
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
}
