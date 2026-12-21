use crate::AppState;
use crate::battle::{
    BattleEnded, BattleSystems, ContinueRunCommand, EndRunCommand, VictoryRewarded,
};
use crate::unit_description::describe_level_up;
use bevy::feathers::constants::{fonts, size};
use bevy::feathers::controls::{ButtonVariant, FeathersButton};
use bevy::feathers::font_styles::InheritableFont;
use bevy::feathers::theme::{InheritableThemeTextColor, ThemeBackgroundColor, ThemedText};
use bevy::feathers::tokens;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Activate;
use simulation::{BattleOutcome, EXPERIENCE_PER_LEVEL, ExperienceGain, Run};

/// Once the battle has ended, a screen over the whole battle says how it ended.
///
/// - Victory: a "Victory" panel listing every squad unit with an experience bar, and a "Continue" button,
///   which leads to the reward, see [ContinueRunCommand]. The bars fill up with the experience the units
///   gained, see [VictoryRewarded], once per level for several level-ups. On each level-up, a popup next to
///   the unit shows how its stats grew while its bar waits. "Continue" becomes clickable once every bar is
///   done, see [experience_frame] for the timings.
/// - Defeat: a "Defeat" panel with a "Main menu" button, which ends the run, see [EndRunCommand].
///
/// The screen dims the battle behind it and blocks the pointer from reaching the map, so nothing there can
/// be hovered or clicked anymore. The camera can still be moved.
pub(super) struct BattleEndUiPlugin;
impl Plugin for BattleEndUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                show_battle_end_screen.run_if(on_message::<BattleEnded>),
                fill_experience_bars,
            )
                .chain()
                .run_if(in_state(AppState::Battle))
                .after(BattleSystems::Commands),
        );
    }
}

/// The size of the title, in logical pixels.
const TITLE_FONT_SIZE: f32 = 48.0;

/// How much the battle behind the screen is dimmed.
const BACKDROP_ALPHA: f32 = 0.5;

/// Covers the whole battle once it has ended.
#[derive(Component, Clone, Default)]
struct BattleEndScreen;

/// The panel in the middle of the [BattleEndScreen], holding the title and the button. What a battle
/// brings, such as experience, goes between the two.
#[derive(Component, Clone, Default)]
struct BattleEndPanel;

/// The "Continue" button after a victory, disabled while experience bars fill up.
#[derive(Component, Clone, Default)]
struct ContinueButton;

/// How long the experience bars wait before they start filling, in seconds, so the screen can be taken in.
const FILL_DELAY: f32 = 0.5;

/// How long an experience bar takes to fill up from empty to full, in seconds.
const FILL_DURATION: f32 = 1.0;

/// How long a level-up popup is shown, in seconds. The bar waits meanwhile.
const LEVEL_UP_POPUP_DURATION: f32 = 1.5;

/// The width of an experience bar, in logical pixels.
const BAR_WIDTH: f32 = 200.0;

/// The height of an experience bar, in logical pixels.
const BAR_HEIGHT: f32 = 12.0;

/// A squad unit's row on the victory screen, with the entities showing its experience.
#[derive(Component, Debug)]
struct ExperienceBar {
    gain: ExperienceGain,
    /// How long the bar has been shown, in seconds.
    elapsed: f32,
    level_text: Entity,
    experience_text: Entity,
    fill: Entity,
    popup: Entity,
    popup_title: Entity,
    popup_text: Entity,
}

/// What an experience bar shows at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ExperienceFrame {
    level: u32,
    /// The experience towards the next level.
    experience: f32,
    /// The index of the level-up whose popup is shown, if any.
    level_up: Option<usize>,
    /// Whether the bar has filled up completely and no popup is left.
    done: bool,
}

/// What the experience bar of `gain` shows `elapsed` seconds after it appeared.
///
/// The bar waits [FILL_DELAY], then fills up at the speed of one level per [FILL_DURATION]. On every
/// level-up, it starts over at the new level, waiting while the level-up's popup is shown for
/// [LEVEL_UP_POPUP_DURATION]. Then it fills up with the rest of the experience.
fn experience_frame(gain: &ExperienceGain, elapsed: f32) -> ExperienceFrame {
    let per_level = EXPERIENCE_PER_LEVEL as f32;
    let speed = per_level / FILL_DURATION;
    let filling = |level, experience| ExperienceFrame {
        level,
        experience,
        level_up: None,
        done: false,
    };

    let mut time = elapsed - FILL_DELAY;
    let mut level = gain.level_before;
    let mut experience = gain.experience_before as f32;
    let mut remaining = gain.experience_gained as f32;
    if time <= 0.0 {
        return filling(level, experience);
    }

    for (index, level_up) in gain.level_ups.iter().enumerate() {
        let missing = per_level - experience;
        let fill_time = missing / speed;
        if time < fill_time {
            return filling(level, experience + time * speed);
        }
        time -= fill_time;
        remaining -= missing;
        level = level_up.level;
        experience = 0.0;
        if time < LEVEL_UP_POPUP_DURATION {
            return ExperienceFrame {
                level_up: Some(index),
                ..filling(level, experience)
            };
        }
        time -= LEVEL_UP_POPUP_DURATION;
    }

    let fill_time = remaining / speed;
    if time < fill_time {
        return filling(level, experience + time * speed);
    }
    ExperienceFrame {
        done: true,
        ..filling(level, experience + remaining)
    }
}

/// What the [BattleEndScreen] shows for an outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BattleEndContent {
    title: &'static str,
    button: &'static str,
}

impl BattleEndContent {
    fn of(outcome: BattleOutcome) -> Self {
        match outcome {
            BattleOutcome::Victory => Self {
                title: "Victory",
                button: "Continue",
            },
            BattleOutcome::Defeat => Self {
                title: "Defeat",
                button: "Main menu",
            },
        }
    }
}

/// Shows the screen for the outcome, unless it is shown already. After a victory, it lists the squad's
/// experience bars, and "Continue" stays disabled until they are done.
fn show_battle_end_screen(
    mut commands: Commands,
    mut ended: MessageReader<BattleEnded>,
    mut rewarded: MessageReader<VictoryRewarded>,
    run: Option<Res<Run>>,
    screens: Query<(), With<BattleEndScreen>>,
) {
    let Some(ended) = ended.read().last() else {
        return;
    };
    if !screens.is_empty() {
        return;
    }

    let content = BattleEndContent::of(ended.outcome);
    let screen = commands.spawn_scene(backdrop()).id();
    let panel = commands.spawn_scene(panel(screen)).id();
    commands.spawn_scene(title(panel, content.title));

    let gains = rewarded
        .read()
        .last()
        .map(|rewarded| rewarded.experience.clone())
        .unwrap_or_default();
    if let Some(run) = run
        && !gains.is_empty()
    {
        let list = commands.spawn_scene(experience_list(panel)).id();
        for (unit, gain) in run.squad().iter().zip(gains) {
            spawn_experience_bar(&mut commands, list, &unit.name, gain);
        }
    }

    let mut button = commands.spawn_scene(button(panel, content.button));
    match ended.outcome {
        BattleOutcome::Victory => {
            button.insert((ContinueButton, InteractionDisabled));
            button.observe(continue_run);
        }
        BattleOutcome::Defeat => {
            button.observe(end_run);
        }
    };
}

/// Spawns a squad unit's row: its name, level and experience, its bar and its hidden level-up popup.
fn spawn_experience_bar(commands: &mut Commands, list: Entity, name: &str, gain: ExperienceGain) {
    let row = commands.spawn_scene(experience_row(list)).id();

    let labels = commands.spawn_scene(labels(row)).id();
    let name_group = commands
        .spawn_scene(text_group(labels, fonts::BOLD, tokens::TEXT_MAIN))
        .id();
    commands.spawn_scene(text(name_group, name));
    let level_group = commands
        .spawn_scene(text_group(labels, fonts::REGULAR, tokens::TEXT_DIM))
        .id();
    let level_text = commands.spawn_scene(text(level_group, "")).id();

    let track = commands.spawn_scene(bar_track(row)).id();
    let fill = commands.spawn_scene(bar_fill(track)).id();

    let experience_group = commands.spawn_scene(experience_number(row)).id();
    let experience_text = commands.spawn_scene(text(experience_group, "")).id();

    let popup = commands.spawn_scene(level_up_popup(row)).id();
    let popup_title_group = commands
        .spawn_scene(text_group(popup, fonts::BOLD, tokens::TEXT_MAIN))
        .id();
    let popup_title = commands.spawn_scene(text(popup_title_group, "")).id();
    let popup_group = commands
        .spawn_scene(text_group(popup, fonts::REGULAR, tokens::TEXT_MAIN))
        .id();
    let popup_text = commands.spawn_scene(text(popup_group, "")).id();

    commands.entity(row).insert(ExperienceBar {
        gain,
        elapsed: 0.0,
        level_text,
        experience_text,
        fill,
        popup,
        popup_title,
        popup_text,
    });
}

/// Advances the experience bars, shows and hides the level-up popups, and enables "Continue" once every
/// bar is done.
fn fill_experience_bars(
    time: Res<Time>,
    mut commands: Commands,
    mut bars: Query<&mut ExperienceBar>,
    mut texts: Query<&mut Text>,
    mut nodes: Query<&mut Node>,
    mut visibilities: Query<&mut Visibility>,
    disabled_buttons: Query<Entity, (With<ContinueButton>, With<InteractionDisabled>)>,
) {
    let mut all_done = true;
    for mut bar in &mut bars {
        bar.elapsed += time.delta_secs();
        let frame = experience_frame(&bar.gain, bar.elapsed);
        all_done &= frame.done;

        // Whole experience points only, so the text does not run ahead of the gain.
        let experience = frame.experience.floor() as u32;
        if let Ok(mut text) = texts.get_mut(bar.level_text) {
            set_text(&mut text, format!("Level {}", frame.level));
        }
        if let Ok(mut text) = texts.get_mut(bar.experience_text) {
            set_text(&mut text, format!("{experience}/{EXPERIENCE_PER_LEVEL}"));
        }
        if let Ok(mut node) = nodes.get_mut(bar.fill) {
            node.width = Val::Percent(100.0 * frame.experience / EXPERIENCE_PER_LEVEL as f32);
        }
        let level_up = frame
            .level_up
            .and_then(|index| bar.gain.level_ups.get(index));
        if let Ok(mut visibility) = visibilities.get_mut(bar.popup) {
            let shown = if level_up.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            visibility.set_if_neq(shown);
        }
        if let Some(level_up) = level_up {
            if let Ok(mut text) = texts.get_mut(bar.popup_title) {
                set_text(&mut text, format!("Level {}!", level_up.level));
            }
            if let Ok(mut text) = texts.get_mut(bar.popup_text) {
                set_text(&mut text, describe_level_up(level_up));
            }
        }
    }

    if all_done {
        for button in &disabled_buttons {
            commands.entity(button).remove::<InteractionDisabled>();
        }
    }
}

/// Changes `text` only if it differs, so the text is not laid out again every frame.
fn set_text(text: &mut Mut<Text>, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

fn backdrop() -> impl Scene {
    let color = Color::srgba(0.0, 0.0, 0.0, BACKDROP_ALPHA);
    bsn! {
        BattleEndScreen
        DespawnOnExit<AppState>(AppState::Battle)
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            display: Display::Flex,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        BackgroundColor(color)
        // Above everything else of the battle, damage numbers included.
        GlobalZIndex(3)
    }
}

fn panel(parent: Entity) -> impl Scene {
    bsn! {
        BattleEndPanel
        ChildOf(parent)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: px(24),
            row_gap: px(24),
            min_width: px(240),
            border_radius: BorderRadius::all(px(4)),
        }
        ThemeBackgroundColor(tokens::WINDOW_BG)
    }
}

fn title(parent: Entity, text: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node
        InheritableFont {
            font: fonts::BOLD,
            font_size: FontSize::Px(TITLE_FONT_SIZE),
            weight: FontWeight::BOLD,
        }
        InheritableThemeTextColor(tokens::TEXT_MAIN)
        Children [
            Text(text) ThemedText
        ]
    }
}

fn experience_list(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
        }
    }
}

/// A squad unit's row. Its level-up popup sticks out to the right, so the panel keeps its size.
fn experience_row(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(16),
        }
    }
}

/// The name above the level.
fn labels(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            min_width: px(120),
        }
    }
}

fn text_group(
    parent: Entity,
    font: &'static str,
    color: bevy::feathers::theme::ThemeToken,
) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node
        InheritableFont {
            font: font,
            font_size: size::MEDIUM_FONT,
            weight: FontWeight::NORMAL,
        }
        InheritableThemeTextColor(color)
    }
}

fn text(parent: Entity, text: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Text(text)
        ThemedText
    }
}

fn bar_track(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            width: px(BAR_WIDTH),
            height: px(BAR_HEIGHT),
            border_radius: BorderRadius::all(px(3)),
            overflow: Overflow::clip(),
        }
        ThemeBackgroundColor(tokens::SLIDER_BG)
    }
}

fn bar_fill(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            width: px(0),
            height: Val::Percent(100.0),
        }
        ThemeBackgroundColor(tokens::SLIDER_BAR)
    }
}

/// The experience towards the next level, wide enough for every number, so the panel keeps its size.
fn experience_number(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            min_width: px(56),
            justify_content: JustifyContent::End,
        }
        InheritableFont {
            font: fonts::REGULAR,
            font_size: size::MEDIUM_FONT,
            weight: FontWeight::NORMAL,
        }
        InheritableThemeTextColor(tokens::TEXT_DIM)
    }
}

/// Shows a level-up next to the unit's row, hidden until the bar reaches the level: the level on the left,
/// the stat increases in up to two lines on the right, so it is no taller than the row with its gap.
fn level_up_popup(parent: Entity) -> impl Scene {
    bsn! {
        ChildOf(parent)
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(100.0),
            top: px(-4),
            margin: UiRect::left(px(36)),
            padding: UiRect::axes(px(10), px(4)),
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(12),
            border_radius: BorderRadius::all(px(4)),
        }
        Visibility::Hidden
        ThemeBackgroundColor(tokens::WINDOW_BG)
    }
}

fn button(parent: Entity, label: &str) -> impl Scene {
    bsn! {
        ChildOf(parent)
        @FeathersButton {
            @caption: bsn! { Text(label) ThemedText },
            @variant: ButtonVariant::Primary,
        }
        Node {
            min_width: px(160),
        }
        AccessibleLabel(label)
    }
}

/// Goes on to the reward after a won battle. The button is disabled again, so it continues only once.
fn continue_run(
    activate: On<Activate>,
    mut commands: Commands,
    mut continue_run: MessageWriter<ContinueRunCommand>,
) {
    commands.entity(activate.entity).insert(InteractionDisabled);
    continue_run.write(ContinueRunCommand);
}

/// Ends the run after a lost battle.
fn end_run(_activate: On<Activate>, mut end_run: MessageWriter<EndRunCommand>) {
    end_run.write(EndRunCommand);
}

#[cfg(test)]
mod tests {
    use super::{
        BattleEndContent, ContinueButton, ExperienceBar, ExperienceFrame, FILL_DELAY,
        FILL_DURATION, LEVEL_UP_POPUP_DURATION, continue_run, end_run, experience_frame,
        fill_experience_bars,
    };
    use crate::battle::test_support::{lose_battle, turns_app, win_battle};
    use crate::battle::{ContinueRunCommand, EndRunCommand, RewardOffered};
    use crate::map::UnloadMapCommand;
    use bevy::ecs::message::Messages;
    use bevy::prelude::*;
    use bevy::time::TimeUpdateStrategy;
    use bevy::ui::InteractionDisabled;
    use bevy::ui_widgets::Activate;
    use simulation::{BaseStats, BattleOutcome, ExperienceGain, LevelUp, Run, RunStage};
    use std::time::Duration;

    #[test]
    fn a_victory_shows_a_continue_button() {
        assert_eq!(
            BattleEndContent {
                title: "Victory",
                button: "Continue",
            },
            BattleEndContent::of(BattleOutcome::Victory)
        );
    }

    #[test]
    fn a_defeat_shows_a_main_menu_button() {
        assert_eq!(
            BattleEndContent {
                title: "Defeat",
                button: "Main menu",
            },
            BattleEndContent::of(BattleOutcome::Defeat)
        );
    }

    #[test]
    fn pressing_main_menu_after_a_defeat_ends_the_run_and_returns_to_the_main_menu() {
        let mut app = turns_app();
        lose_battle(&mut app);
        let button = app.world_mut().spawn_empty().observe(end_run).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert!(!app.world().resource::<Messages<EndRunCommand>>().is_empty());
        assert!(app.world().get_resource::<Run>().is_none());
        let unloads = app.world().resource::<Messages<UnloadMapCommand>>();
        assert!(matches!(
            unloads.iter_current_update_messages().next(),
            Some(UnloadMapCommand::UnloadAndReturnToMainMenu)
        ));
    }

    #[test]
    fn pressing_continue_after_a_victory_offers_a_reward_and_opens_the_squad_selection() {
        let mut app = turns_app();
        win_battle(&mut app);
        let button = app.world_mut().spawn_empty().observe(continue_run).id();

        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert!(
            !app.world()
                .resource::<Messages<ContinueRunCommand>>()
                .is_empty()
        );
        assert!(!app.world().resource::<Messages<RewardOffered>>().is_empty());
        assert_eq!(RunStage::Reward, app.world().resource::<Run>().stage());
        let unloads = app.world().resource::<Messages<UnloadMapCommand>>();
        assert!(matches!(
            unloads.iter_current_update_messages().next(),
            Some(UnloadMapCommand::UnloadAndOpenSquadSelection)
        ));
    }

    fn gain(experience_before: u32, experience_gained: u32, levels: &[u32]) -> ExperienceGain {
        ExperienceGain {
            level_before: 1,
            experience_before,
            experience_gained,
            level_ups: levels
                .iter()
                .map(|level| LevelUp {
                    level: *level,
                    stat_increases: BaseStats::default(),
                })
                .collect(),
        }
    }

    fn frame(level: u32, experience: f32, level_up: Option<usize>, done: bool) -> ExperienceFrame {
        ExperienceFrame {
            level,
            experience,
            level_up,
            done,
        }
    }

    #[test]
    fn an_experience_bar_waits_before_it_fills() {
        let gain = gain(30, 50, &[]);

        assert_eq!(frame(1, 30.0, None, false), experience_frame(&gain, 0.0));
        assert_eq!(
            frame(1, 30.0, None, false),
            experience_frame(&gain, FILL_DELAY)
        );
    }

    #[test]
    fn an_experience_bar_fills_steadily_and_is_done_with_the_gained_experience() {
        let gain = gain(30, 50, &[]);

        assert_eq!(
            frame(1, 55.0, None, false),
            experience_frame(&gain, FILL_DELAY + FILL_DURATION / 4.0)
        );
        assert_eq!(
            frame(1, 80.0, None, true),
            experience_frame(&gain, FILL_DELAY + FILL_DURATION)
        );
    }

    #[test]
    fn an_experience_bar_waits_at_each_level_up_while_its_popup_is_shown() {
        // 80 + 140 experience: two level-ups, then 20 experience.
        let gain = gain(80, 140, &[2, 3]);
        let first = FILL_DELAY + FILL_DURATION / 5.0;
        let second = first + LEVEL_UP_POPUP_DURATION + FILL_DURATION;
        let end = second + LEVEL_UP_POPUP_DURATION + FILL_DURATION / 5.0;

        assert_eq!(
            frame(1, 90.0, None, false),
            experience_frame(&gain, first - FILL_DURATION / 10.0)
        );
        assert_eq!(
            frame(2, 0.0, Some(0), false),
            experience_frame(&gain, first + 0.01)
        );
        assert_eq!(
            frame(2, 0.0, Some(0), false),
            experience_frame(&gain, first + LEVEL_UP_POPUP_DURATION - 0.01)
        );
        assert_eq!(
            frame(2, 50.0, None, false),
            experience_frame(&gain, first + LEVEL_UP_POPUP_DURATION + FILL_DURATION / 2.0)
        );
        assert_eq!(
            frame(3, 0.0, Some(1), false),
            experience_frame(&gain, second + 0.01)
        );
        assert!(!experience_frame(&gain, end - 0.01).done);
        let last = experience_frame(&gain, end + 0.001);
        assert_eq!((3, None, true), (last.level, last.level_up, last.done));
        assert!((last.experience - 20.0).abs() < 0.001);
    }

    #[test]
    fn continue_becomes_clickable_once_every_experience_bar_is_done() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )));
        app.add_systems(Update, fill_experience_bars);
        let shown = app.world_mut().spawn_empty().id();
        let bar = |gain| ExperienceBar {
            gain,
            elapsed: 0.0,
            level_text: shown,
            experience_text: shown,
            fill: shown,
            popup: shown,
            popup_title: shown,
            popup_text: shown,
        };
        app.world_mut().spawn(bar(gain(0, 50, &[])));
        app.world_mut().spawn(bar(gain(90, 120, &[2, 3])));
        let button = app
            .world_mut()
            .spawn((ContinueButton, InteractionDisabled))
            .id();
        let is_disabled = |app: &App| app.world().get::<InteractionDisabled>(button).is_some();
        let longest = FILL_DELAY + 1.2 * FILL_DURATION + 2.0 * LEVEL_UP_POPUP_DURATION;
        let updates = (longest / 0.1).ceil() as usize;

        // The first update only starts the clock.
        for _ in 0..updates {
            app.update();
            assert!(is_disabled(&app));
        }
        app.update();
        app.update();

        assert!(!is_disabled(&app));
    }
}
