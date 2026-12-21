use crate::AppState;
use crate::battle::attack_action::Targeted;
use crate::battle::move_animation::{MoveAnimation, start_move_animations};
use crate::battle::unit_selection::{Hovered, Selected};
use crate::battle::{BattleStarted, BattleSystems, SkillUsed, UnitMoved, UnitPlaced, UnitRemoved};
use crate::camera::MainCamera;
use crate::data::{MonsterManifest, SpriteVisuals, UnitClassManifest, UnitVisuals};
use crate::load::{ENEMY_SPAWN_COLOR, PLAYER_SPAWN_COLOR};
use crate::map::{HEX_LAYOUT, TilePickingProxy, calculate_tile_height};
use crate::sprite_material::{Outline, SpriteMaterial, SpriteMaterials};
use crate::sprite_picking::SpritePickable;
use bevy::asset::AssetId;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::{ScheduleSystem, SystemParam};
use bevy::ecs::world::DeferredWorld;
use bevy::image::TextureAccessError;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension};
use simulation::{Battle, BattleUnitId, GameMap, Hex, TeamId, Unit, UnitKind};
use std::collections::{HashMap, HashSet};

/// Shows every placed unit of the [Battle] as a billboard sprite standing on its tile, above a ring in
/// the color of its team. Dead units switch to their dead sprite.
///
/// Unit entities are spawned, moved and despawned as the [Battle]'s result messages report.
/// A sprite stands in for its unit's tile when picking, and is outlined while its unit is hovered, selected
/// or [Targeted].
pub(super) struct UnitSpritesPlugin;
impl Plugin for UnitSpritesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (create_sprite_mesh, create_team_rings));
        app.init_resource::<PaddedSpriteImages>();
        app.init_resource::<UnitEntities>();
        app.add_systems(
            Update,
            (
                sync_unit_entities()
                    .in_set(BattleSystems::UnitEntities)
                    .after(start_move_animations),
                (fit_sprites_to_images, face_camera)
                    .chain()
                    .after(BattleSystems::UnitEntities),
                update_outlines.after(BattleSystems::Selection),
            )
                .run_if(in_state(AppState::Battle)),
        );
    }
}

/// How many sprite pixels span one meter in the world.
const PIXELS_PER_METER: f32 = 16.0;

/// Transparent texels added around every sprite image, so the outline fits around the sprite.
const SPRITE_MARGIN: u32 = 1;

/// The radius of the inner edge of a [TeamRing], in meters.
const TEAM_RING_INNER_RADIUS: f32 = 0.42;

/// The radius of the outer edge of a [TeamRing], in meters. Slightly wider than a sprite of 16 pixels.
const TEAM_RING_OUTER_RADIUS: f32 = 0.55;

/// How far a [TeamRing] floats above its tile, so it lies on top of the tile highlights.
const TEAM_RING_HEIGHT: f32 = 0.015;

/// A placed unit of the [Battle], standing on its tile. Its [TeamId] is a component next to it.
///
/// Immutable, so that [UnitEntities] stays in step with it: the component's hooks keep the index up to date.
#[derive(Component, Debug)]
#[component(immutable, on_insert = index_unit_entity, on_discard = unindex_unit_entity)]
pub struct UnitEntity {
    pub unit: BattleUnitId,
}

/// The [UnitEntity] of every unit that has one, by its unit.
#[derive(Resource, Default, Debug)]
pub struct UnitEntities(HashMap<BattleUnitId, Entity>);

impl UnitEntities {
    /// The entity showing `unit`, if it has one.
    #[must_use]
    pub fn get(&self, unit: BattleUnitId) -> Option<Entity> {
        self.0.get(&unit).copied()
    }
}

/// Adds a [UnitEntity] to the [UnitEntities].
fn index_unit_entity(mut world: DeferredWorld, context: HookContext) {
    let Some(unit) = world
        .entity(context.entity)
        .get::<UnitEntity>()
        .map(|unit_entity| unit_entity.unit)
    else {
        return;
    };
    let previous = world
        .resource_mut::<UnitEntities>()
        .0
        .insert(unit, context.entity);
    if let Some(previous) = previous
        && previous != context.entity
    {
        error!(
            "Unit {unit:?} is shown by both {previous:?} and {:?}",
            context.entity
        );
    }
}

/// Takes a [UnitEntity] that is removed, replaced or despawned out of the [UnitEntities].
fn unindex_unit_entity(mut world: DeferredWorld, context: HookContext) {
    let Some(unit) = world
        .entity(context.entity)
        .get::<UnitEntity>()
        .map(|unit_entity| unit_entity.unit)
    else {
        return;
    };
    let mut index = world.resource_mut::<UnitEntities>();
    if index.get(unit) == Some(context.entity) {
        index.0.remove(&unit);
    }
}

/// A [UnitEntity] whose unit is dead, shown with its dead sprite.
#[derive(Component, Debug)]
pub struct Corpse;

/// The sprite of a [UnitEntity], a child of it. Picking it counts as picking the unit's tile, and only
/// its drawn texels can be picked, see [SpritePickable].
/// [SpriteOf] links it to its unit.
#[derive(Component, Debug)]
pub struct UnitSprite;

/// Links a [UnitSprite] to the [UnitEntity] it shows. The unit finds its sprite through [UnitSpriteRef].
#[derive(Component, Debug)]
#[relationship(relationship_target = UnitSpriteRef)]
pub struct SpriteOf(pub Entity);

/// The [UnitSprite] of a [UnitEntity], kept up to date by [SpriteOf].
#[derive(Component, Debug)]
#[relationship_target(relationship = SpriteOf)]
pub struct UnitSpriteRef(Entity);

impl UnitSpriteRef {
    #[must_use]
    pub fn sprite(&self) -> Entity {
        self.0
    }
}

/// The ring under a [UnitSprite], in the color of its unit's team. A child of the [UnitEntity].
#[derive(Component, Debug)]
pub struct TeamRing;

/// A sprite whose image is not loaded yet, so its size is not known. It stays hidden until then.
#[derive(Component)]
struct PendingSpriteSize(Handle<Image>);

/// The materials a sprite switches between when its outline changes.
#[derive(Component)]
struct OutlineMaterials(SpriteMaterials);

/// A quad of one by one meter, standing upright on the middle of its bottom edge.
#[derive(Resource)]
struct SpriteMesh(Handle<Mesh>);

/// The mesh and the materials of a [TeamRing].
#[derive(Resource)]
struct TeamRingAssets {
    mesh: Handle<Mesh>,
    player: Handle<StandardMaterial>,
    enemy: Handle<StandardMaterial>,
}

/// The color of a team: the blue of player spawn positions for the player's team, the red of enemy
/// spawn positions for the enemy team.
pub(super) fn team_color(team: TeamId) -> Color {
    match team {
        TeamId::Player => PLAYER_SPAWN_COLOR,
        TeamId::Enemy => ENEMY_SPAWN_COLOR,
    }
}

impl TeamRingAssets {
    /// The blue of player spawn positions for the player's team, the red of enemy spawn positions for the enemy team.
    fn material(&self, team: TeamId) -> &Handle<StandardMaterial> {
        match team {
            TeamId::Player => &self.player,
            TeamId::Enemy => &self.enemy,
        }
    }
}

/// The sprite images that already got their transparent margin.
#[derive(Resource, Default)]
struct PaddedSpriteImages(HashSet<AssetId<Image>>);

fn create_sprite_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mesh = Mesh::from(Rectangle::new(1.0, 1.0)).translated_by(Vec3::new(0.0, 0.5, 0.0));
    commands.insert_resource(SpriteMesh(meshes.add(mesh)));
}

/// A flat ring lying on the ground, and its unlit materials for each team.
fn create_team_rings(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = Mesh::from(Annulus::new(TEAM_RING_INNER_RADIUS, TEAM_RING_OUTER_RADIUS))
        .rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    let mut material = |color| {
        materials.add(StandardMaterial {
            base_color: color,
            unlit: true,
            ..default()
        })
    };

    commands.insert_resource(TeamRingAssets {
        mesh: meshes.add(mesh),
        player: material(team_color(TeamId::Player)),
        enemy: material(team_color(TeamId::Enemy)),
    });
}

/// Spawns, moves and despawns unit entities as the result messages of the [Battle] report, and turns those
/// of units that died into [Corpse]s. Each step only touches the units its message names, and sees the
/// entities the steps before it spawned or despawned.
fn sync_unit_entities() -> ScheduleConfigs<ScheduleSystem> {
    (
        spawn_unit_entities.run_if(on_message::<BattleStarted>.or_eager(on_message::<UnitPlaced>)),
        despawn_removed_units.run_if(on_message::<UnitRemoved>),
        move_unit_entities.run_if(on_message::<UnitMoved>),
        turn_dead_units_into_corpses.run_if(on_message::<SkillUsed>),
    )
        .chain()
        .run_if(resource_exists::<Battle>)
        .into_configs()
}

/// Spawns a unit entity for every unit placed at the start of the battle, and for every unit placed since.
/// Units that are already dead are spawned as [Corpse]s.
fn spawn_unit_entities(
    mut commands: Commands,
    mut started: MessageReader<BattleStarted>,
    mut placed: MessageReader<UnitPlaced>,
    battle: Res<Battle>,
    map: Res<GameMap>,
    unit_entities: Res<UnitEntities>,
    assets: SpriteAssets,
) {
    let units: Vec<BattleUnitId> = if started.read().count() > 0 {
        // The start covers every unit placed so far.
        placed.clear();
        battle.placed_units().map(|(unit, _)| unit).collect()
    } else {
        placed.read().map(|placed| placed.unit).collect()
    };

    for id in units {
        if unit_entities.get(id).is_some() {
            continue;
        }
        // A unit taken off the map again in the same frame needs no entity.
        let Some(hex) = battle.position(id) else {
            continue;
        };
        let Some(unit) = battle.unit(id) else {
            continue;
        };
        let Some(visuals) = assets.visuals(&unit.unit) else {
            error!("Unable to find the sprite of {}", unit.unit.name);
            continue;
        };

        let alive = unit.is_alive();
        let mut spawned = commands.spawn((
            Name::new(unit.unit.name.clone()),
            UnitEntity { unit: id },
            unit.team,
            Transform::from_translation(world_position(&map, hex)),
            Visibility::default(),
            DespawnOnExit(AppState::Battle),
            children![(
                Name::new("Team Ring"),
                TeamRing,
                Mesh3d(assets.team_rings.mesh.clone()),
                MeshMaterial3d(assets.team_rings.material(unit.team).clone()),
                Transform::from_xyz(0.0, TEAM_RING_HEIGHT, 0.0),
                NotShadowCaster,
            )],
        ));
        if !alive {
            spawned.insert(Corpse);
        }
        let unit_entity = spawned.id();
        commands.spawn((
            Name::new("Sprite"),
            UnitSprite,
            ChildOf(unit_entity),
            SpriteOf(unit_entity),
            TilePickingProxy { hex },
            sprite_components(visuals.sprite(alive), Outline::None),
            Mesh3d(assets.mesh.0.clone()),
            Transform::default(),
            Visibility::Hidden,
            SpritePickable,
        ));
    }
}

/// Despawns the unit entities of units taken off the map.
fn despawn_removed_units(
    mut commands: Commands,
    mut removed: MessageReader<UnitRemoved>,
    battle: Res<Battle>,
    unit_entities: Res<UnitEntities>,
) {
    for removed in removed.read() {
        if battle.position(removed.unit).is_none()
            && let Some(entity) = unit_entities.get(removed.unit)
        {
            commands.entity(entity).despawn();
        }
    }
}

/// Has the sprites of moved units stand in for their new tiles when picking, and puts them on those tiles.
/// A unit walking along its path is left where it is; it arrives at its tile by itself.
fn move_unit_entities(
    mut moved: MessageReader<UnitMoved>,
    battle: Res<Battle>,
    map: Res<GameMap>,
    unit_entities: Res<UnitEntities>,
    mut entities: Query<(&mut Transform, Option<&UnitSpriteRef>, Has<MoveAnimation>)>,
    mut proxies: Query<&mut TilePickingProxy>,
) {
    for moved in moved.read() {
        let Some(hex) = battle.position(moved.unit) else {
            continue;
        };
        let Some(Ok((mut transform, sprite, walking))) = unit_entities
            .get(moved.unit)
            .map(|entity| entities.get_mut(entity))
        else {
            continue;
        };
        if !walking {
            transform.translation = world_position(&map, hex);
        }
        if let Some(sprite) = sprite
            && let Ok(mut proxy) = proxies.get_mut(sprite.sprite())
        {
            proxy.hex = hex;
        }
    }
}

/// Living unit entities, whether they are selected, hovered and targeted, and their sprites.
type LivingUnitEntities<'w, 's> = Query<
    'w,
    's,
    (
        &'static UnitSpriteRef,
        Has<Selected>,
        Has<Hovered>,
        Has<Targeted>,
    ),
    Without<Corpse>,
>;

/// Turns the unit entities of units a skill killed into [Corpse]s, shown with their dead sprite.
fn turn_dead_units_into_corpses(
    mut commands: Commands,
    mut used: MessageReader<SkillUsed>,
    battle: Res<Battle>,
    unit_entities: Res<UnitEntities>,
    living: LivingUnitEntities,
    assets: SpriteAssets,
) {
    let killed = used
        .read()
        .flat_map(|used| &used.hits)
        .filter(|hit| hit.died)
        .map(|hit| hit.unit);
    for unit in killed {
        let Some(entity) = unit_entities.get(unit) else {
            continue;
        };
        let Ok((sprite, selected, hovered, targeted)) = living.get(entity) else {
            continue;
        };
        commands.entity(entity).insert(Corpse);
        let Some(visuals) = battle
            .unit(unit)
            .and_then(|unit| assets.visuals(&unit.unit))
        else {
            continue;
        };
        let outline = Outline::of(selected, hovered, targeted);
        commands
            .entity(sprite.sprite())
            .insert(sprite_components(&visuals.dead, outline));
    }
}

/// What shows `sprite` on a [UnitSprite] with `outline`, once its image is loaded.
fn sprite_components(
    sprite: &SpriteVisuals,
    outline: Outline,
) -> (
    PendingSpriteSize,
    MeshMaterial3d<SpriteMaterial>,
    OutlineMaterials,
) {
    (
        PendingSpriteSize(sprite.sprite.clone()),
        MeshMaterial3d(sprite.materials.get(outline).clone()),
        OutlineMaterials(sprite.materials.clone()),
    )
}

/// What unit sprites are made of.
#[derive(SystemParam)]
struct SpriteAssets<'w> {
    classes: Res<'w, UnitClassManifest>,
    monsters: Res<'w, MonsterManifest>,
    mesh: Res<'w, SpriteMesh>,
    team_rings: Res<'w, TeamRingAssets>,
}

impl SpriteAssets<'_> {
    fn visuals(&self, unit: &Unit) -> Option<&UnitVisuals> {
        unit_visuals(unit, &self.classes, &self.monsters)
    }
}

/// The visuals of a unit's class, or of its monster.
pub(super) fn unit_visuals<'a>(
    unit: &Unit,
    classes: &'a UnitClassManifest,
    monsters: &'a MonsterManifest,
) -> Option<&'a UnitVisuals> {
    match unit.kind {
        UnitKind::Humanoid { class, .. } => classes.visuals.get(&class),
        UnitKind::Monster(monster) => monsters.visuals.get(&monster),
    }
}

/// The middle of the top of the tile at `hex`.
pub(super) fn world_position(map: &GameMap, hex: Hex) -> Vec3 {
    let position = HEX_LAYOUT.hex_to_world_pos(hex);
    let height = map.get_tile(hex).map_or_else(
        || {
            error!("Unable to find the tile {hex:?} a unit stands on");
            0.0
        },
        |tile| calculate_tile_height(tile.height),
    );

    Vec3::new(position.x, height, position.y)
}

/// Sprites that are waiting for their image to load.
type PendingSprites<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static PendingSpriteSize,
        &'static OutlineMaterials,
        &'static mut Transform,
        &'static mut Visibility,
    ),
>;

/// Once a sprite's image is loaded, gives the image its transparent margin, scales the sprite to the
/// image's size and shows it.
///
/// The margin sinks into the tile, so the sprite still stands on it.
fn fit_sprites_to_images(
    mut commands: Commands,
    mut sprites: PendingSprites,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SpriteMaterial>>,
    mut padded: ResMut<PaddedSpriteImages>,
) {
    for (entity, pending, outline_materials, mut transform, mut visibility) in &mut sprites {
        let id = pending.0.id();
        if !padded.0.contains(&id) {
            let Some(image) = images.get(id) else {
                continue;
            };
            match with_transparent_margin(image, SPRITE_MARGIN) {
                Ok(with_margin) => {
                    if let Some(mut image) = images.get_mut(id) {
                        *image = with_margin;
                    }
                    // Materials keep using the image they were prepared with until they change themselves.
                    for outline in Outline::ALL {
                        materials.get_mut(outline_materials.0.get(outline));
                    }
                }
                Err(error) => error!(
                    "Unable to add a margin to a sprite, its outline may be cut off: {error}"
                ),
            }
            padded.0.insert(id);
        }
        let Some(image) = images.get(id) else {
            continue;
        };

        let size = image.size_f32() / PIXELS_PER_METER;
        transform.scale = Vec3::new(size.x, size.y, 1.0);
        transform.translation.y = -(SPRITE_MARGIN as f32) / PIXELS_PER_METER;
        *visibility = Visibility::Inherited;
        commands.entity(entity).remove::<PendingSpriteSize>();
    }
}

/// A copy of `image` with `margin` transparent texels added on every side.
fn with_transparent_margin(image: &Image, margin: u32) -> Result<Image, TextureAccessError> {
    let size = image.size();
    let transparent = vec![0; image.pixel_bytes(UVec3::ZERO)?.len()];
    let mut padded = Image::new_fill(
        Extent3d {
            width: size.x + 2 * margin,
            height: size.y + 2 * margin,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &transparent,
        image.texture_descriptor.format,
        image.asset_usage,
    );
    padded.sampler = image.sampler.clone();

    for y in 0..size.y {
        for x in 0..size.x {
            let texel = image.pixel_bytes(UVec3::new(x, y, 0))?;
            padded
                .pixel_bytes_mut(UVec3::new(x + margin, y + margin, 0))?
                .copy_from_slice(texel);
        }
    }
    Ok(padded)
}

/// Turns every sprite around the vertical axis to face the camera, so they stay upright on their tiles.
fn face_camera(
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut sprites: Query<&mut Transform, With<UnitSprite>>,
) {
    let towards_camera = -camera.forward();
    let rotation = Quat::from_rotation_y(towards_camera.x.atan2(towards_camera.z));

    for mut transform in &mut sprites {
        transform.rotation = rotation;
    }
}

/// Unit entities that were just selected, hovered or targeted.
type NewlyMarked<'w, 's> =
    Query<'w, 's, Entity, Or<(Added<Selected>, Added<Hovered>, Added<Targeted>)>>;

/// Whether a unit entity is selected, hovered and targeted, and its sprite.
type OutlineState<'w, 's> = Query<
    'w,
    's,
    (
        Has<Selected>,
        Has<Hovered>,
        Has<Targeted>,
        &'static UnitSpriteRef,
    ),
    With<UnitEntity>,
>;

/// Switches the outline of the sprites whose units were selected, deselected, hovered, unhovered,
/// targeted or no longer targeted.
fn update_outlines(
    added: NewlyMarked,
    mut deselected: RemovedComponents<Selected>,
    mut unhovered: RemovedComponents<Hovered>,
    mut untargeted: RemovedComponents<Targeted>,
    units: OutlineState,
    mut sprites: Query<(&OutlineMaterials, &mut MeshMaterial3d<SpriteMaterial>)>,
) {
    let changed: HashSet<Entity> = added
        .iter()
        .chain(deselected.read())
        .chain(unhovered.read())
        .chain(untargeted.read())
        .collect();

    for entity in changed {
        // Despawned units need no outline anymore.
        let Ok((selected, hovered, targeted, sprite)) = units.get(entity) else {
            continue;
        };
        let outline = Outline::of(selected, hovered, targeted);

        if let Ok((materials, mut material)) = sprites.get_mut(sprite.sprite()) {
            material.0 = materials.0.get(outline).clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Corpse, SpriteMesh, SpriteOf, TeamRing, TeamRingAssets, UnitEntities, UnitEntity,
        UnitSprite, UnitSpriteRef, sync_unit_entities, with_transparent_margin, world_position,
    };
    use crate::battle::test_support::{
        MELEE_ATTACK, SLIME, battle_app, enemy_positions, first_squad_unit, place_squad,
    };
    use crate::battle::{
        BattleSystems, MoveUnitCommand, PlaceUnitCommand, RemoveUnitCommand, StartTurnsCommand,
        UseSkillCommand,
    };
    use crate::data::{MonsterManifest, SpriteVisuals, UnitClassManifest, UnitVisuals};
    use crate::map::TilePickingProxy;
    use crate::sprite_material::{Outline, SpriteMaterial, SpriteMaterials};
    use bevy::asset::RenderAssetUsages;
    use bevy::prelude::*;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    use simulation::{Battle, BattleUnitId, GameMap, Hex, Id, TeamId};
    use std::collections::HashMap;

    fn sprite(materials: &mut Assets<SpriteMaterial>) -> SpriteVisuals {
        SpriteVisuals {
            sprite: Handle::default(),
            materials: SpriteMaterials::new(StandardMaterial::default(), materials),
        }
    }

    /// Visuals whose living and dead sprites have materials of their own.
    fn visuals() -> UnitVisuals {
        let mut materials = Assets::<SpriteMaterial>::default();
        UnitVisuals {
            alive: sprite(&mut materials),
            dead: sprite(&mut materials),
        }
    }

    /// A started battle with one placed squad unit, whose unit entities are synced to the [Battle].
    fn app() -> App {
        let mut app = battle_app();
        let mut materials = Assets::<StandardMaterial>::default();
        app.insert_resource(TeamRingAssets {
            mesh: Handle::default(),
            player: materials.add(StandardMaterial::default()),
            enemy: materials.add(StandardMaterial::default()),
        });
        app.insert_resource(SpriteMesh(Handle::default()));
        app.insert_resource(UnitClassManifest {
            definitions: Default::default(),
            visuals: HashMap::from([(Id::from_name("Knight"), visuals())]),
        });
        app.world_mut()
            .resource_mut::<MonsterManifest>()
            .visuals
            .insert(SLIME, visuals());
        app.add_systems(
            Update,
            sync_unit_entities().in_set(BattleSystems::UnitEntities),
        );

        let unit = first_squad_unit(&app);
        app.world_mut().write_message(PlaceUnitCommand {
            unit,
            hex: Hex::new(0, 2),
        });
        app.update();
        app
    }

    #[test]
    fn unit_entities_carry_their_units_team() {
        let mut app = app();

        let teams: Vec<(TeamId, TeamId)> = app
            .world_mut()
            .query::<(&UnitEntity, &TeamId)>()
            .iter(app.world())
            .map(|(entity, team)| {
                let battle = app.world().resource::<Battle>();
                (battle.unit(entity.unit).unwrap().team, *team)
            })
            .collect();

        let placed = app.world().resource::<Battle>().placed_units().count();
        assert_eq!(placed, teams.len());
        assert!(teams.contains(&(TeamId::Player, TeamId::Player)));
        assert!(teams.contains(&(TeamId::Enemy, TeamId::Enemy)));
        for (expected, actual) in teams {
            assert_eq!(expected, actual);
        }
    }

    #[test]
    fn team_rings_have_their_teams_color() {
        let mut app = app();
        let rings = app.world().resource::<TeamRingAssets>();
        let (player, enemy) = (rings.player.clone(), rings.enemy.clone());

        let mut units = app
            .world_mut()
            .query_filtered::<(&TeamId, &Children), With<UnitEntity>>();
        let mut ring_materials = app
            .world_mut()
            .query_filtered::<&MeshMaterial3d<StandardMaterial>, With<TeamRing>>();
        let world = app.world();
        for (team, children) in units.iter(world) {
            let materials: Vec<_> = children
                .iter()
                .filter_map(|child| ring_materials.get(world, child).ok())
                .map(|material| material.0.clone())
                .collect();
            let expected = match team {
                TeamId::Player => player.clone(),
                TeamId::Enemy => enemy.clone(),
            };
            assert_eq!(vec![expected], materials, "{team:?}");
        }
    }

    #[test]
    fn margin_surrounds_the_image_with_transparent_texels() {
        let opaque = [255, 0, 0, 255];
        let image = Image::new_fill(
            Extent3d {
                width: 2,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &opaque,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );

        let padded = with_transparent_margin(&image, 1).unwrap();

        assert_eq!(UVec2::new(4, 3), padded.size());
        for y in 0..3 {
            for x in 0..4 {
                let inside = y == 1 && (x == 1 || x == 2);
                let expected: &[u8] = if inside { &opaque } else { &[0, 0, 0, 0] };
                assert_eq!(
                    expected,
                    padded.pixel_bytes(UVec3::new(x, y, 0)).unwrap(),
                    "texel {x}, {y}"
                );
            }
        }
    }

    #[test]
    fn dead_units_become_corpses_shown_with_their_dead_sprite() {
        let mut app = app();
        place_squad(&mut app);
        app.world_mut().write_message(StartTurnsCommand);
        app.update();
        let battle = app.world().resource::<Battle>();
        let unit = battle.active_turn().unwrap().unit;
        let enemy = enemy_positions(&app)[0];
        let enemy_unit = battle.unit_at(enemy).unwrap();

        app.world_mut().write_message(UseSkillCommand {
            unit,
            skill: MELEE_ATTACK,
            target: enemy,
        });
        app.update();
        app.update();

        let dead_material = app.world().resource::<MonsterManifest>().visuals[&SLIME]
            .dead
            .materials
            .get(Outline::None)
            .clone();
        let mut corpses = app
            .world_mut()
            .query_filtered::<(&UnitEntity, &UnitSpriteRef), With<Corpse>>();
        let corpses: Vec<_> = corpses
            .iter(app.world())
            .map(|(entity, sprite)| (entity.unit, sprite.sprite()))
            .collect();
        assert_eq!(1, corpses.len());
        assert_eq!(enemy_unit, corpses[0].0);
        let material = app
            .world()
            .get::<MeshMaterial3d<SpriteMaterial>>(corpses[0].1)
            .unwrap();
        assert_eq!(dead_material, material.0);
    }

    #[test]
    fn unit_entities_index_every_unit_entity_by_its_unit_until_it_is_despawned() {
        let mut app = app();
        let unit = first_squad_unit(&app);

        let mut query = app.world_mut().query::<(Entity, &UnitEntity)>();
        let shown: Vec<(Entity, BattleUnitId)> = query
            .iter(app.world())
            .map(|(entity, unit_entity)| (entity, unit_entity.unit))
            .collect();
        let index = app.world().resource::<UnitEntities>();
        assert_eq!(shown.len(), index.0.len());
        for (entity, unit) in shown {
            assert_eq!(Some(entity), index.get(unit));
        }

        app.world_mut().write_message(RemoveUnitCommand { unit });
        app.update();

        assert_eq!(None, app.world().resource::<UnitEntities>().get(unit));
    }

    #[test]
    fn a_moved_units_entity_stands_on_its_new_tile_and_its_sprite_stands_in_for_it() {
        let mut app = app();
        place_squad(&mut app);
        app.world_mut().write_message(StartTurnsCommand);
        app.update();
        let battle = app.world().resource::<Battle>();
        let unit = battle.active_turn().unwrap().unit;
        let to = battle.reachable_tiles(app.world().resource::<GameMap>(), unit)[0].hex;

        app.world_mut().write_message(MoveUnitCommand { unit, to });
        app.update();

        let entity = app.world().resource::<UnitEntities>().get(unit).unwrap();
        let expected = world_position(app.world().resource::<GameMap>(), to);
        assert_eq!(
            expected,
            app.world().get::<Transform>(entity).unwrap().translation
        );
        let sprite = app.world().get::<UnitSpriteRef>(entity).unwrap().sprite();
        assert_eq!(to, app.world().get::<TilePickingProxy>(sprite).unwrap().hex);
    }

    #[test]
    fn every_unit_entity_is_linked_to_its_own_sprite_child() {
        let mut app = app();

        let mut units = app
            .world_mut()
            .query_filtered::<(Entity, &UnitSpriteRef), With<UnitEntity>>();
        let links: Vec<(Entity, Entity)> = units
            .iter(app.world())
            .map(|(unit, sprite)| (unit, sprite.sprite()))
            .collect();

        let placed = app.world().resource::<Battle>().placed_units().count();
        assert_eq!(placed, links.len());
        for (unit, sprite) in links {
            let sprite = app.world().entity(sprite);
            assert!(sprite.contains::<UnitSprite>());
            assert_eq!(unit, sprite.get::<SpriteOf>().unwrap().0);
            assert_eq!(unit, sprite.get::<ChildOf>().unwrap().parent());
        }
    }
}
