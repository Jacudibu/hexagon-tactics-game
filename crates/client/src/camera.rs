use bevy::prelude::*;
use bevy_rts_camera::{RtsCamera, RtsCameraControls, RtsCameraPlugin};

pub struct CameraPlugin;
impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(RtsCameraPlugin);
        app.add_systems(Startup, setup);
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Name::new("Main Camera"),
        RtsCamera {
            height_max: 100.0,
            height_min: 10.0,
            min_angle: 40.0f32.to_radians(),
            dynamic_angle: false,
            ..Default::default()
        },
        RtsCameraControls {
            key_up: KeyCode::KeyW,
            key_down: KeyCode::KeyS,
            key_left: KeyCode::KeyA,
            key_right: KeyCode::KeyD,
            button_drag: Some(MouseButton::Middle),
            button_rotate: MouseButton::Right,
            edge_pan_width: 0.0,
            ..Default::default()
        },
        MainCamera {},
        MeshPickingCamera,
    ));
}

#[derive(Component)]
pub struct MainCamera {}
