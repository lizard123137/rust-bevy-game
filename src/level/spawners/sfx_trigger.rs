use bevy::prelude::*;

use crate::{
    audio::sfx_trigger::SfxTrigger,
    gameplay::physics::Rigidbody,
};

pub fn spawn_sfx_trigger(
    commands: &mut Commands,
    pos: Vec3,
    size: Vec2,
    sfx: &str,
) {
    commands.spawn((
        Transform::from_xyz(pos.x, pos.y, pos.z),
        Rigidbody {
            size: size,
            moveable: false,
            solid: false,
            ..default()
        },
        SfxTrigger {
            sfx: sfx.to_string(),
            triggered: false,
        },
    ));
}