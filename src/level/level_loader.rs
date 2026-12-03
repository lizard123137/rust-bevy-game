use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
};

use super::spawners;
use crate::{
    GameState,
    asset_loader::GameAssets,
    level::{
        spawners::shader::ShaderMaterials,
        dialogue::DialogueRegistry,
        tile::TileRegistry,
        item::ItemRegistry,
    },
};

#[derive(Asset, TypePath, Serialize, Deserialize, Debug, Clone)]
pub struct LevelData {
    pub name: String,
    pub description: String,
    pub objects: Vec<ObjectData>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ObjectData {
    pub obj_type: ObjectType,
    pub pos: Vec3,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum ObjectType {
    Dialogue {name: String, sentences: Vec<String>},
    Item {name: String},
    Shader {name: String, size: Vec2},
    Tile {name: String, solid: bool},
    SfxTrigger {name: String, size: Vec2},
    Player,
    Empty, // For removing blocks in editor
}

#[derive(SystemParam)]
pub struct Registries<'w> {
    pub dialogue: Res<'w, Assets<DialogueRegistry>>,
    pub tile: Res<'w, Assets<TileRegistry>>,
    pub item: Res<'w, Assets<ItemRegistry>>,
}

pub fn spawn_level(
    assets: Res<GameAssets>,
    levels: Res<Assets<LevelData>>,
    asset_server: Res<AssetServer>,
    registries: Registries,
    game_state: Res<State<GameState>>,
    mut commands: Commands,
    mut texture_atlas_layout: ResMut<Assets<TextureAtlasLayout>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ShaderMaterials,
) {
    let (
        Some(level),
        Some(dialogue_registry),
        Some(tile_registry),
        Some(item_registry)
    ) = (
        levels.get(&assets.level),
        registries.dialogue.get(&assets.dialogues),
        registries.tile.get(&assets.tiles),
        registries.item.get(&assets.items),
    ) else { return };

    let mut solid_cells: HashSet<IVec2> = HashSet::new();
    let current_game_state = game_state.get();

    for obj in &level.objects {
        match &obj.obj_type {
            ObjectType::Dialogue {name, sentences} => spawners::spawn_dialogue(&mut commands, &asset_server, &dialogue_registry, obj.pos, name, &sentences),
            // TODO come up with something better than passing shader type as string
            ObjectType::Shader {name, size} => spawners::spawn_shader(&mut commands, &mut meshes, &mut materials, obj.pos, name, *size),
            ObjectType::Tile {name, solid } => {
                spawners::spawn_tile(&mut commands, &mut texture_atlas_layout, &asset_server, &tile_registry, obj.pos, name);
                if *solid {
                    solid_cells.insert((obj.pos.truncate() / 16.0).round().as_ivec2());
                }
            },
            ObjectType::Player => spawners::spawn_player(&mut commands, &asset_server, obj.pos, *current_game_state == GameState::Game),
            ObjectType::Item {name} => spawners::spawn_item(&mut commands, &asset_server, &item_registry, obj.pos, name),
            ObjectType::SfxTrigger {name, size} => spawners::spawn_sfx_trigger(&mut commands, obj.pos, *size, name),
            ObjectType::Empty => continue,
        }
    }

    spawners::spawn_tile_colliders(&mut commands, &solid_cells);
}