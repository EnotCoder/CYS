// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::core::constants::{
    BASEMENT_LAMP_X, BASEMENT_LAMP_Y, DOOR_QUAD_X_SCALE, DOOR_QUAD_Y_OFFSET, DOOR_TEX_CLOSED,
    DOOR_X_MAX, DOOR_X_MIN, DOOR_Y_MAX, DOOR_Y_MIN, PETER_X, PETER_Y, POWER_PLANT_SIZE,
    POWER_PLANT_TEX_OFF, POWER_PLANT_TEX_ON, POWER_PLANT_X_MIN, POWER_PLANT_Y_MIN, TEX_PETER,
    Z_CARPET, Z_DECOR, Z_DOOR, Z_LIGHT, Z_NPC,
};
use crate::data::map::door_texture_for_step;
use crate::ecs::components::SpriteComponent;
use crate::{EcsAdapter, GroupInfoResource};
use cys_engine::ecs::{ObjectDef, ObjectHandle, ObjectOrigin, ObjectRules};
use specs::WorldExt;

pub const FIXED_BASEMENT_LAMP: &str = "basement_lamp";
pub const FIXED_DOOR_SHOP: &str = "door_shop";
pub const FIXED_POWER_PLANT: &str = "power_plant";
pub const FIXED_PETER: &str = "peter_businessman";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickResult {
    None,
    Highlight,
    SwitchLevel,
    PeterDeal,
}

impl From<ClickResult> for i32 {
    fn from(result: ClickResult) -> Self {
        match result {
            ClickResult::None => 0,
            ClickResult::Highlight => 1,
            ClickResult::SwitchLevel => 2,
            ClickResult::PeterDeal => 3,
        }
    }
}

fn door_size() -> [i32; 2] {
    [DOOR_X_MAX - DOOR_X_MIN + 1, DOOR_Y_MAX - DOOR_Y_MIN + 1]
}

fn door_render_path(texture: &str) -> String {
    let size = door_size();
    format!(
        "{}@{}x{}",
        texture,
        size[0] as f32 * DOOR_QUAD_X_SCALE,
        size[1]
    )
}

fn power_plant_render_path(texture: &str) -> String {
    format!(
        "{}@{}x{}",
        texture, POWER_PLANT_SIZE[0], POWER_PLANT_SIZE[1]
    )
}

fn shop_fixed_defs() -> Vec<ObjectDef> {
    let size = door_size();
    vec![
        ObjectDef {
            name: FIXED_DOOR_SHOP.to_string(),
            origin: ObjectOrigin::Level,
            rules: ObjectRules::fixed(),
            pos: [DOOR_X_MIN, DOOR_Y_MIN],
            size,
            texture: door_render_path(DOOR_TEX_CLOSED),
            frame: [0, 0],
            atlas: [1, 1],
            offset: [0.0, DOOR_QUAD_Y_OFFSET],
            z: Z_DOOR,
            is_carpet: false,
            is_light: false,
            animated: false,
            frame_paths: Vec::new(),
        },
        ObjectDef {
            name: FIXED_POWER_PLANT.to_string(),
            origin: ObjectOrigin::Level,
            rules: ObjectRules::fixed(),
            pos: [POWER_PLANT_X_MIN, POWER_PLANT_Y_MIN],
            size: POWER_PLANT_SIZE,
            texture: POWER_PLANT_TEX_ON.to_string(),
            frame: [0, 0],
            atlas: [1, 1],
            offset: [0.0, 0.0],
            z: Z_DECOR,
            is_carpet: false,
            is_light: false,
            animated: false,
            frame_paths: Vec::new(),
        },
        ObjectDef {
            name: FIXED_PETER.to_string(),
            origin: ObjectOrigin::Level,
            rules: ObjectRules::fixed(),
            pos: [PETER_X, PETER_Y],
            size: [1, 1],
            texture: TEX_PETER.to_string(),
            frame: [0, 0],
            atlas: [1, 1],
            offset: [0.0, 0.5],
            z: Z_NPC,
            is_carpet: false,
            is_light: false,
            animated: false,
            frame_paths: Vec::new(),
        },
    ]
}

fn basement_fixed_defs() -> Vec<ObjectDef> {
    vec![ObjectDef {
        name: FIXED_BASEMENT_LAMP.to_string(),
        origin: ObjectOrigin::Level,
        rules: ObjectRules::fixed(),
        pos: [BASEMENT_LAMP_X, BASEMENT_LAMP_Y],
        size: [1, 2],
        texture: "assets/tex/decor/light/big_lamp.png".to_string(),
        frame: [0, 0],
        atlas: [1, 1],
        offset: [0.0, 0.0],
        z: Z_LIGHT,
        is_carpet: false,
        is_light: true,
        animated: false,
        frame_paths: Vec::new(),
    }]
}

fn fixed_defs() -> Vec<ObjectDef> {
    let mut defs = shop_fixed_defs();
    defs.extend(basement_fixed_defs());
    defs
}

fn fixed_def(name: &str) -> Option<ObjectDef> {
    fixed_defs().into_iter().find(|def| def.name == name)
}

fn spawn_def(ecs: &mut EcsAdapter, def: &ObjectDef) -> ObjectHandle {
    let handle = ecs.add_object(def);
    if def.origin == ObjectOrigin::Level {
        ecs.fixed_handles.insert(def.name.clone(), handle);
    }
    handle
}

pub fn spawn_player(ecs: &mut EcsAdapter, name: &str, x: i32, y: i32) -> Option<ObjectHandle> {
    if fixed_def(name).is_some() {
        return None;
    }
    if !crate::data::all_objects()
        .iter()
        .any(|obj| obj.name == name)
    {
        return None;
    }

    let slot = crate::data::make_slot(name);
    let is_carpet = crate::data::is_carpet_name(name);
    let is_light = crate::data::is_light_name(name);
    let z = if is_carpet {
        Z_CARPET
    } else if is_light {
        Z_LIGHT
    } else {
        Z_DECOR
    };
    let def = ObjectDef {
        name: name.to_string(),
        origin: ObjectOrigin::Player,
        rules: ObjectRules::player(),
        pos: [x, y],
        size: [slot.obj.width, slot.obj.height],
        texture: slot.obj.path.to_string(),
        frame: slot.obj.texture_frame,
        atlas: slot.obj.texture_count,
        offset: [0.0, 0.0],
        z,
        is_carpet,
        is_light,
        animated: slot.obj.animated,
        frame_paths: slot
            .obj
            .frame_paths
            .iter()
            .map(|path| (*path).to_string())
            .collect(),
    };
    Some(spawn_def(ecs, &def))
}

pub fn spawn_fixed(ecs: &mut EcsAdapter, name: &str, x: i32, y: i32) -> Option<ObjectHandle> {
    if let Some(handle) = find_fixed(ecs, name) {
        return Some(handle);
    }
    let mut def = fixed_def(name)?;
    def.pos = [x, y];
    Some(spawn_def(ecs, &def))
}

pub fn spawn_level_objects(ecs: &mut EcsAdapter) {
    for def in shop_fixed_defs() {
        let handle = spawn_fixed(ecs, &def.name, def.pos[0], def.pos[1]);
        if def.name == FIXED_PETER {
            if let Some(handle) = handle {
                let entity = {
                    let groups = ecs.world.read_resource::<GroupInfoResource>();
                    groups
                        .groups
                        .get(&handle.group_id())
                        .and_then(|g| g.entities.first().copied())
                };
                if let Some(entity) = entity {
                    ecs.update_sprite_scale(entity, crate::core::constants::NPC_SCALE);
                }
            }
        }
    }
    let on = ecs
        .world
        .read_resource::<crate::ecs::components::PowerOn>()
        .0;
    set_power_plant_on(ecs, on);
}

pub fn spawn_basement_objects(ecs: &mut EcsAdapter) {
    for def in basement_fixed_defs() {
        let Some(handle) = spawn_fixed(ecs, &def.name, def.pos[0], def.pos[1]) else {
            continue;
        };
        let entity = {
            let groups = ecs.world.read_resource::<GroupInfoResource>();
            groups
                .groups
                .get(&handle.group_id())
                .and_then(|info| info.entities.first().copied())
        };
        if let Some(entity) = entity {
            crate::data::attach_point_light(ecs, entity, "big_lamp");
        }
    }
}

pub fn find_fixed(ecs: &EcsAdapter, name: &str) -> Option<ObjectHandle> {
    ecs.fixed_handles.get(name).copied()
}

pub fn find_at(ecs: &EcsAdapter, x: i32, y: i32) -> Option<ObjectHandle> {
    ecs.find_group_at_position(x, y).map(ObjectHandle)
}

pub fn click(ecs: &mut EcsAdapter, x: i32, y: i32) -> ClickResult {
    match crate::input::interact::try_interact(ecs, x, y) {
        2 => ClickResult::SwitchLevel,
        1 => ClickResult::Highlight,
        _ => {
            let Some(handle) = find_at(ecs, x, y) else {
                return ClickResult::None;
            };
            let group = ecs
                .world
                .read_resource::<GroupInfoResource>()
                .groups
                .get(&handle.group_id())
                .cloned();
            match group {
                Some(group) if group.name == FIXED_PETER => ClickResult::PeterDeal,
                // Переключатель питания не должен включать пасхалку подсветки.
                Some(group) if group.name == FIXED_POWER_PLANT => ClickResult::None,
                Some(group) if group.origin == ObjectOrigin::Level => ClickResult::Highlight,
                _ => ClickResult::None,
            }
        }
    }
}

pub fn remove(ecs: &mut EcsAdapter, x: i32, y: i32) -> bool {
    let Some(handle) = find_at(ecs, x, y) else {
        return false;
    };
    let removable = ecs
        .world
        .read_resource::<GroupInfoResource>()
        .groups
        .get(&handle.group_id())
        .map(|group| group.rules.removable)
        .unwrap_or(false);
    if !removable {
        return false;
    }
    crate::data::remove(ecs, x, y)
}

/// Применяет текущее состояние питания к текстуре электростанции.
pub fn set_power_plant_on(ecs: &mut EcsAdapter, on: bool) {
    let Some(handle) = find_fixed(ecs, FIXED_POWER_PLANT) else {
        return;
    };
    let path = power_plant_render_path(if on {
        POWER_PLANT_TEX_ON
    } else {
        POWER_PLANT_TEX_OFF
    });
    let entities = ecs
        .world
        .read_resource::<GroupInfoResource>()
        .groups
        .get(&handle.group_id())
        .map(|group| group.entities.clone())
        .unwrap_or_default();
    for entity in entities {
        ecs.update_sprite_texture(entity, &path);
    }
}

pub fn set_door_step(ecs: &mut EcsAdapter, step: i32) {
    let Some(handle) = find_fixed(ecs, FIXED_DOOR_SHOP) else {
        return;
    };
    let path = door_render_path(door_texture_for_step(step));
    let entities = ecs
        .world
        .read_resource::<GroupInfoResource>()
        .groups
        .get(&handle.group_id())
        .map(|group| group.entities.clone())
        .unwrap_or_default();
    for entity in entities {
        ecs.update_sprite_texture(entity, &path);
        if let Some(sprite) = ecs.world.write_storage::<SpriteComponent>().get_mut(entity) {
            sprite.texture_frame = [0, 0];
            sprite.texture_count = [1, 1];
        }
    }
}
