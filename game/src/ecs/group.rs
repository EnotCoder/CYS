// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Групповые объекты (multicell): add_group_object, delete_group,
//  find_group_at_position. Здесь создаются многоклеточные сущности —
//  один объект (стол, ковёр, касса) = несколько сущностей с общим group_id.
// ========================================================================

use crate::ecs::adapter::EcsAdapter;
use crate::ecs::components::{ObjectTag, SpriteComponent, Transform};
use crate::{GroupComponent, GroupInfo, GroupInfoResource};
use cys_engine::ecs::{ObjectDef, ObjectHandle, ObjectOrigin, ObjectRules};
use specs::{Builder, WorldExt};
use std::sync::Arc;

impl EcsAdapter {
    pub fn add_group_object(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        name: &str,
        texture_path: &str,
        base_frame: [i32; 2],
        tex_count: [i32; 2],
        is_carpet: bool,
        is_light: bool,
        animated: bool,
        frame_paths: &[&str],
    ) -> u32 {
        let z = if is_carpet {
            crate::core::constants::Z_CARPET
        } else if is_light {
            crate::core::constants::Z_LIGHT
        } else {
            crate::core::constants::Z_DECOR
        };
        let def = ObjectDef {
            name: name.to_string(),
            origin: ObjectOrigin::Player,
            rules: ObjectRules::player(),
            pos: [x, y],
            size: [width, height],
            texture: texture_path.to_string(),
            frame: base_frame,
            atlas: tex_count,
            offset: [0.0, 0.0],
            z,
            is_carpet,
            is_light,
            animated,
            frame_paths: frame_paths.iter().map(|path| (*path).to_string()).collect(),
        };
        self.add_object(&def).group_id()
    }

    pub fn add_object(&mut self, def: &ObjectDef) -> ObjectHandle {
        let group_id = self.next_group_id;
        self.next_group_id += 1;

        use crate::core::texture_pack as pack;
        let x = def.pos[0];
        let y = def.pos[1];
        let width = def.size[0].max(1);
        let height = def.size[1].max(1);
        let name = def.name.as_str();
        let stateful = name == "box" || name == "rack";
        let texture_path = if stateful {
            def.texture.clone()
        } else {
            pack::object_texture(name, &def.texture)
        };
        let base_frame = pack::object_frame(name, def.frame);
        let tex_count = pack::object_atlas(name, def.atlas);
        let animated = if stateful {
            false
        } else {
            pack::object_animated(name, def.animated)
        };
        let frame_refs: Vec<&str> = def.frame_paths.iter().map(String::as_str).collect();
        let frames = pack::object_frames(name, &frame_refs);
        let anim_fps = pack::object_fps(name);
        let anim_loop = pack::object_loop(name);

        let mut entities = Vec::with_capacity((width * height) as usize);
        let tag = ObjectTag {
            name: def.name.clone(),
        };
        let spanning = width * height > 1 && tex_count == [1, 1];
        if spanning {
            let cx = x as f32 + (width as f32 - 1.0) * 0.5 + def.offset[0];
            let cy = y as f32 + (height as f32 - 1.0) * 0.5 + def.offset[1];
            let render_path = if crate::Sprite::split_sized_path(&texture_path)
                .1
                .is_some()
            {
                texture_path.clone()
            } else {
                format!("{}@{}x{}", texture_path, width, height)
            };
            let entity = self
                .world
                .create_entity()
                .with(Transform {
                    position: [cx, cy, def.z],
                })
                .with(SpriteComponent {
                    texture_path: Arc::from(render_path.as_str()),
                    texture_frame: [0, 0],
                    texture_count: [1, 1],
                    scale: 1.0,
                    alpha: 1.0,
                    animated,
                    frame_paths: frames.clone(),
                    current_frame: 0,
                    anim_fps,
                    anim_loop,
                    anim_timer: 0.0,
                })
                .with(GroupComponent { group_id })
                .with(tag)
                .build();
            entities.push(entity);
        } else {
            for i in 0..width {
                for j in 0..height {
                    let entity = self
                        .world
                        .create_entity()
                        .with(Transform {
                            position: [
                                (x + i) as f32 + def.offset[0],
                                (y + j) as f32 + def.offset[1],
                                def.z,
                            ],
                        })
                        .with(SpriteComponent {
                            texture_path: Arc::from(texture_path.as_str()),
                            texture_frame: [
                                (base_frame[0] + i) % tex_count[0],
                                (base_frame[1] + j) % tex_count[1],
                            ],
                            texture_count: tex_count,
                            scale: 1.0,
                            alpha: 1.0,
                            animated,
                            frame_paths: frames.clone(),
                            current_frame: 0,
                            anim_fps,
                            anim_loop,
                            anim_timer: 0.0,
                        })
                        .with(GroupComponent { group_id })
                        .with(tag.clone())
                        .build();
                    entities.push(entity);
                }
            }
        }

        self.world
            .write_resource::<GroupInfoResource>()
            .groups
            .insert(
                group_id,
                GroupInfo {
                    entities,
                    name: def.name.clone(),
                    width,
                    height,
                    pos_x: x,
                    pos_y: y,
                    is_carpet: def.is_carpet,
                    is_light: def.is_light,
                    origin: def.origin,
                    rules: def.rules,
                },
            );

        ObjectHandle(group_id)
    }

    // ====================================================================
    //  delete_group: Удаляет все сущности группы и её метаданные
    //  (компоненты вычищаются вручную, т.к. specs не делает это автоматически).
    // ====================================================================
    pub fn delete_group(&mut self, group_id: u32) {
        let group = self
            .world
            .read_resource::<GroupInfoResource>()
            .groups
            .get(&group_id)
            .cloned();

        if let Some(group) = group {
            let entities = self.world.entities();
            let mut transforms = self.world.write_storage::<Transform>();
            let mut sprites = self.world.write_storage::<SpriteComponent>();
            let mut group_comps = self.world.write_storage::<GroupComponent>();
            let mut lights = self.world.write_storage::<crate::ecs::components::PointLight>();
            let mut rotations = self.world.write_storage::<crate::ecs::components::Rotation>();
            let mut tags = self.world.write_storage::<ObjectTag>();
            let mut foods = self.world.write_storage::<crate::ecs::components::FoodStorage>();
            let mut fences = self.world.write_storage::<crate::ecs::components::FenceComponent>();
            let mut shoppers =
                self.world.write_storage::<crate::ecs::components::ShopperTag>();

            for entity in group.entities {
                let _ = entities.delete(entity);
                transforms.remove(entity);
                sprites.remove(entity);
                group_comps.remove(entity);
                lights.remove(entity);
                rotations.remove(entity);
                tags.remove(entity);
                foods.remove(entity);
                fences.remove(entity);
                shoppers.remove(entity);
            }

            self.world
                .write_resource::<GroupInfoResource>()
                .groups
                .remove(&group_id);
            self.fixed_handles
                .retain(|_, handle| *handle != ObjectHandle(group_id));
        }
    }

    // ====================================================================
    //  find_group_at_position: Ищет ID группы по координатам сетки
    //  (декор и свет приоритетнее ковра, если клетки перекрываются).
    // ====================================================================
    pub fn find_group_at_position(&self, x: i32, y: i32) -> Option<u32> {
        let groups = &self.world.read_resource::<GroupInfoResource>().groups;
        let mut light_gid: Option<u32> = None;
        let mut carpet_gid: Option<u32> = None;
        for (&gid, group) in groups {
            // Проверяем, попадает ли клетка в прямоугольник группы.
            if x >= group.pos_x
                && x < group.pos_x + group.width
                && y >= group.pos_y
                && y < group.pos_y + group.height
            {
                // Приоритет удаления повторяет z-порядок: декор > свет > ковёр,
                // поэтому декор возвращаем сразу, остальное запоминаем.
                if !group.is_carpet && !group.is_light {
                    return Some(gid);
                }
                if group.is_light {
                    if light_gid.is_none() {
                        light_gid = Some(gid);
                    }
                } else if carpet_gid.is_none() {
                    carpet_gid = Some(gid);
                }
            }
        }
        light_gid.or(carpet_gid)
    }
}
