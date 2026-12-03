use bevy::prelude::*;

#[derive(Debug, Component)]
pub struct SfxTrigger {
    pub sfx: String,
    pub triggered: bool,
}