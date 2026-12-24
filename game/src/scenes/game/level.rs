// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  level.rs — управление уровнями, сохранение/загрузка и переходы
// ========================================================================
//  Содержит логику переключения между магазином (0) и подвалом (-1),
//  кэширование состояний уровней, ручное сохранение на диск (Ctrl+S)
//  и загрузку с диска (Ctrl+L), а также установку выхода из подвала.
// ========================================================================

use super::GameScene;
use crate::core::constants::*;
use crate::data::map::{
    is_floor_tile, is_wall_tile, load_basement_to_ecs, load_map_to_ecs, load_walkable_cells,
};
use crate::data::{attach_point_light, make_slot};
use crate::ecs::components::{
    BasementPlaced, BusyCassas, BusySpots, FenceComponent, FoodStorage, Money, ObjectTag, PowerOn,
    ShopOwned, TotalFood,
};
use crate::ui::text_renderer::TextRenderer;
use crate::EcsAdapter;
use crate::GroupInfoResource;
use cys_engine::ecs::{ObjectOrigin, ObjectRules};
use serde::{Deserialize, Serialize};
use specs::WorldExt;
use std::collections::HashMap;
use wgpu::{Device, Queue};

/// Мгновенный снимок объекта группы для сохранения состояния уровня
#[derive(Clone)]
pub struct SavedObject {
    pub slot_name: String,
    pub x: i32,
    pub y: i32,
    pub food_count: i32,
    pub max_food: i32,
    pub is_carpet: bool,
}

/// Полное состояние одного уровня: карта, токены и размещённые объекты
pub struct LevelState {
    pub map_grid: Vec<Vec<String>>,
    pub original_tokens: HashMap<(i32, i32), String>,
    pub objects: Vec<SavedObject>,
}

fn power_on_default() -> bool {
    true
}

impl GameScene {
    /// Сохраняет состояние текущего уровня в память (при переключении на другой)
    pub fn save_current_level(&mut self, ecs: &mut EcsAdapter) {
        let mut objects = Vec::new();
        let groups = ecs.world.read_resource::<GroupInfoResource>();
        let foods = ecs.world.read_storage::<FoodStorage>();
        // Перебираем все группы объектов и собираем их параметры
        for (_, group) in &groups.groups {
            let name = &group.name;
            if name.is_empty() || group.origin != ObjectOrigin::Player {
                continue;
            }

            let food_storage = group.entities.iter().find_map(|e| foods.get(*e));
            objects.push(SavedObject {
                slot_name: name.clone(),
                x: group.pos_x,
                y: group.pos_y,
                food_count: food_storage.map_or(0, |f| f.food_count),
                max_food: food_storage.map_or(0, |f| f.max_food),
                is_carpet: group.is_carpet,
            });
        }
        self.level_states.insert(
            self.current_level,
            LevelState {
                map_grid: ecs.map_grid.clone(),
                original_tokens: ecs.original_tokens.clone(),
                objects,
            },
        );
    }

    /// Переключает игрока между магазином (0) и подвалом (-1).
    /// Сохраняет текущий уровень, очищает мир и строит новый из кэша
    /// level_states либо из файлов карты.
    pub fn load_level(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &Device,
        queue: &Queue,
        level: i32,
        skip_save: bool,
    ) {
        let from_level = self.current_level;
        if !skip_save {
            self.save_current_level(ecs);
        }

        // Закрываем открытый инвентарь и чистим мир под новый уровень
        if self.inventory.open {
            self.inventory.exit(ecs);
        }

        self.toasts.reset(ecs);
        ecs.clear_world();
        self.clear_food_fx();
        self.particles.reset(ecs);
        self.weather_fx.reset();
        crate::audio::stop_ambient();
        // Сущности покупателей удалены вместе с миром, а брони касс и мест
        // больше не принадлежат никому: иначе они перейдут на новый уровень.
        self.shoppers.clear();
        self.peter_deal = None;
        ecs.world.write_resource::<BusyCassas>().0.clear();
        ecs.world.write_resource::<BusySpots>().0.clear();

        self.current_level = level;
        ecs.current_level = level;

        // Восстановление сохранённого состояния уровня (возврат с другого)
        if let Some(state) = self.level_states.get(&level) {
            // Оба уровня — один фон-спрайт; загрузчик наполняет сетки из картинки,
            // после чего возвращаем сохранённое состояние игровых клеток.
            if level == -1 {
                load_basement_to_ecs(ecs);
            } else {
                load_map_to_ecs(ecs);
            }
            ecs.map_grid = state.map_grid.clone();
            ecs.original_tokens = state.original_tokens.clone();
            // Восстанавливаем вспомогательные множества (стены, пол, трава и т.д.)
            ecs.wall_positions.clear();
            ecs.floor_positions.clear();
            ecs.outdoor_positions.clear();
            ecs.flower_positions.clear();
            for (j, row) in ecs.map_grid.iter().enumerate() {
                for (i, token) in row.iter().enumerate() {
                    let x = i as f32 + WORLD_OFFSET_X;
                    let y = -(j as f32) + WORLD_OFFSET_Y;
                    let gx = (x + 0.5).floor() as i32;
                    let gy = (y + 0.5).floor() as i32;
                    let is_grass = crate::data::is_grass_token(token);
                    if is_wall_tile(token) {
                        ecs.wall_positions.insert((gx, gy));
                    } else if is_floor_tile(token) {
                        ecs.floor_positions.insert((gx, gy));
                    }
                    if is_grass {
                        ecs.outdoor_positions.insert((gx, gy));
                        ecs.flower_positions.insert((gx, gy));
                    }
                }
            }
            // Восстанавливаем размещённые объекты: спрайты, теги, хранилища еды
            for obj in &state.objects {
                let new_group_id =
                    crate::data::objects::spawn_player(ecs, &obj.slot_name, obj.x, obj.y)
                        .map(|handle| handle.group_id())
                        .unwrap_or_default();
                if level == -1 && obj.slot_name == "basement" {
                    Self::make_basement_exit_fixed(ecs, new_group_id);
                }
                let groups = ecs.world.read_resource::<GroupInfoResource>();
                if let Some(info) = groups.groups.get(&new_group_id) {
                    // Вешаем ObjectTag на все сущности группы, чтобы при сохранении
                    // гарантированно найти имя объекта.
                    for &entity in &info.entities {
                        let tag = ObjectTag {
                            name: obj.slot_name.clone(),
                        };
                        ecs.world
                            .write_storage::<ObjectTag>()
                            .insert(entity, tag)
                            .ok();
                    }

                    if let Some(&entity) = info.entities.first() {
                        // Восстанавливаем специфичные компоненты по имени объекта
                        if obj.slot_name == "basement" {
                            ecs.world.write_resource::<BasementPlaced>().0 = true;
                        } else if obj.slot_name == "rack"
                            || obj.slot_name == "box"
                            || obj.slot_name == "candies"
                            || obj.slot_name == "street_ice_cream"
                        {
                            ecs.world
                                .write_storage::<FoodStorage>()
                                .insert(
                                    entity,
                                    FoodStorage {
                                        food_count: obj.food_count,
                                        max_food: obj.max_food,
                                    },
                                )
                                .ok();
                        }
                        if obj.slot_name == "fence" || obj.slot_name == "street_fence" {
                            ecs.world
                                .write_storage::<FenceComponent>()
                                .insert(
                                    entity,
                                    FenceComponent {
                                        name: obj.slot_name.clone(),
                                    },
                                )
                                .ok();
                        }
                        // Источники света (лампы, автоматы, мороженое, конфеты)
                        // восстанавливаются по имени — иначе после загрузки свет пропадает.
                        attach_point_light(ecs, entity, &obj.slot_name);
                    }
                }
            }
            ecs.update_fence_textures();
            ecs.update_object_textures();
        } else {
            // Уровень ещё не открывался — строим с нуля из файла карты
            if level == -1 {
                load_basement_to_ecs(ecs);
                self.place_basement_exit(ecs);
            } else {
                load_map_to_ecs(ecs);
            }
        }

        // Сбрасываем камеру и пересоздаём UI для нового уровня
        if level == -1 {
            self.camera_offset_x = BASEMENT_CAM_X;
            self.camera_offset_y = BASEMENT_CAM_Y;
            self.map_size = BASEMENT_ZOOM;
        } else {
            self.camera_offset_x = 0.0;
            self.camera_offset_y = 0.0;
            self.map_size = 0.8;
        }

        self.hud.reset(ecs);
        self.rebuild_ui(ecs, text_renderer, device, queue);

        // Возвращение из подвала: магазин был очищен вместе с миром, поэтому
        // населяем его заново — иначе кажется, что все посетители ушли.
        if level == 0 && from_level == -1 && self.active {
            let count = (self.config.max_shoppers / 4).max(2);
            self.shoppers
                .refill(ecs, &self.npc_walkable, &self.config, count, self.peter_deal_paid);
        }
    }

    /// Пересоздаёт UI-сущности сцены после смены уровня (т.к. мир очищен)
    pub fn rebuild_ui(
        &mut self,
        ecs: &mut EcsAdapter,
        _text_renderer: &mut TextRenderer,
        device: &Device,
        queue: &Queue,
    ) {
        let dy = self.bottom_dy;
        self.slot_entities.clear();
        for (i, slot) in self.slots.iter().enumerate() {
            let icon_path = crate::core::util::slot_icon_path(slot.obj.name);
            let ent = ecs.add_ui(HOTBAR_X + i as f32, SLOT_BAR_Y + dy, &icon_path);
            ecs.update_transform_z(ent, Z_UI_HOTBAR);
            self.slot_entities.push(ent);
        }
        let cursor_x = HOTBAR_X + self.act_slot as f32;
        let icons_slot_cursor = ecs.add_ui(cursor_x, SLOT_BAR_Y + dy, SLOT_CURSOR_TEX);
        ecs.update_transform_z(icons_slot_cursor, Z_UI_HOTBAR_CURSOR);
        self.icons_slot_cursor = Some(icons_slot_cursor);
        let icon_mode = ecs.add_ui(
            ICON_MODE_X,
            SLOT_BAR_Y + dy,
            MODE_ICON_TEX[self.mode as usize],
        );
        self.icon_mode = Some(icon_mode);
        let active_entity = ecs.add_ui(ACTIVE_X, SLOT_BAR_Y + dy, TEX_ACTIVE);
        self.active_entity = Some(active_entity);
        let inv_entity = ecs.add_ui(INV_BTN_X, SLOT_BAR_Y + dy, TEX_INV_BUTTON);
        self.inv_entity = Some(inv_entity);
        let shop_entity = ecs.add_ui(SHOP_BTN_X, SLOT_BAR_Y + dy, TEX_SHOP);
        self.shop_entity = Some(shop_entity);
        let weather_entity = ecs.add_ui(WEATHER_BTN_X, WEATHER_BTN_Y + dy, TEX_WEATHER);
        self.weather_entity = Some(weather_entity);
        let settings_entity = ecs.add_ui(SETTINGS_BTN_X, SETTINGS_BTN_Y + dy, TEX_SETTINGS);
        self.settings_entity = Some(settings_entity);
        let console_entity = ecs.add_ui(CONSOLE_BTN_X, CONSOLE_BTN_Y + dy, TEX_CONSOLE_BTN);
        self.console_entity = Some(console_entity);
        self.cursor_entity = Some(ecs.add_cursor(0.0, 0.0, CURSOR_TEX[self.mode as usize]));

        self.hud.create_info_panel(ecs, device, queue);

        self.npc_walkable = load_walkable_cells();
    }

    /// Сохраняет игру в файл save.json (Ctrl+S)
    pub fn save_to_disk(&mut self, ecs: &mut EcsAdapter, world_id: u32) {
        self.save_current_level(ecs);
        #[derive(Serialize)]
        struct ObjSave {
            slot_name: String,
            x: i32,
            y: i32,
            food_count: i32,
            max_food: i32,
            is_carpet: bool,
        }
        #[derive(Serialize)]
        struct LevelSave {
            map_grid: Vec<Vec<String>>,
            original_tokens: Vec<(i32, i32, String)>,
            objects: Vec<ObjSave>,
        }
        #[derive(Serialize)]
        struct Data {
            levels: HashMap<i32, LevelSave>,
            current_level: i32,
            money: i32,
            total_food: i32,
            slots: Vec<String>,
            act_slot: i32,
            mode: i32,
            camera_offset_x: f32,
            camera_offset_y: f32,
            map_size: f32,
            active: bool,
            basement_placed: bool,
            power_on: bool,
            busy_cassas: Vec<(i32, i32)>,
            shop_owned: Vec<String>,
            #[serde(default)]
            peter_deal_paid: bool,
            #[serde(default)]
            tutorial_done: bool,
        }
        let mut levels = HashMap::new();
        // Сериализуем состояния всех уровней в транспортные структуры
        for (&lvl, ls) in &self.level_states {
            let objects: Vec<ObjSave> = ls
                .objects
                .iter()
                .map(|o| ObjSave {
                    slot_name: o.slot_name.clone(),
                    x: o.x,
                    y: o.y,
                    food_count: o.food_count,
                    max_food: o.max_food,
                    is_carpet: o.is_carpet,
                })
                .collect();
            let original_tokens: Vec<(i32, i32, String)> = ls
                .original_tokens
                .iter()
                .map(|((x, y), t)| (*x, *y, t.clone()))
                .collect();
            levels.insert(
                lvl,
                LevelSave {
                    map_grid: ls.map_grid.clone(),
                    original_tokens,
                    objects,
                },
            );
        }
        // Собираем глобальное состояние мира и UI
        let basement_placed = ecs.world.read_resource::<BasementPlaced>().0;
        let power_on = ecs.world.read_resource::<PowerOn>().0;
        let busy_cassas: Vec<(i32, i32)> = ecs
            .world
            .read_resource::<BusyCassas>()
            .0
            .iter()
            .copied()
            .collect();
        let money = ecs.world.read_resource::<Money>().0;
        let total_food = ecs.world.read_resource::<TotalFood>().0;
        let slots: Vec<String> = self.slots.iter().map(|s| s.obj.name.to_string()).collect();
        let data = Data {
            levels,
            current_level: self.current_level,
            money,
            total_food,
            slots,
            act_slot: self.act_slot,
            mode: self.mode,
            camera_offset_x: self.camera_offset_x,
            camera_offset_y: self.camera_offset_y,
            map_size: self.map_size,
            active: self.active,
            basement_placed,
            power_on,
            busy_cassas,
            shop_owned: ecs
                .world
                .read_resource::<crate::ecs::components::ShopOwned>()
                .0
                .clone(),
            peter_deal_paid: self.peter_deal_paid,
            tutorial_done: self.tutorial.is_done(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&data) {
            let path = crate::save::world_save_path(world_id);
            // При асинхронной записи звук проигрывается в jobs::poll на главном потоке.
            if !crate::core::jobs::save_async(&path, &json)
                && crate::core::asset::save_data(&path, json.as_bytes()).is_ok()
            {
                crate::audio::play("save");
            }
        }
    }

    /// Загружает игру из файла мира data/worlds/world_{world_id}.json.
    /// Возвращает true, если загрузка прошла успешно (файл есть и валиден).
    pub fn load_from_disk(
        &mut self,
        ecs: &mut EcsAdapter,
        text_renderer: &mut TextRenderer,
        device: &Device,
        queue: &Queue,
        world_id: u32,
    ) -> bool {
        let content = match crate::core::asset::load_data(&crate::save::world_save_path(world_id)) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(c) => c,
                Err(_) => return false,
            },
            Err(_) => return false,
        };
        #[derive(Deserialize)]
        struct ObjSave {
            slot_name: String,
            x: i32,
            y: i32,
            food_count: i32,
            max_food: i32,
            is_carpet: bool,
        }
        #[derive(Deserialize)]
        struct LevelSave {
            map_grid: Vec<Vec<String>>,
            original_tokens: Vec<(i32, i32, String)>,
            objects: Vec<ObjSave>,
        }
        #[derive(Deserialize)]
        struct Data {
            levels: HashMap<i32, LevelSave>,
            current_level: i32,
            money: i32,
            total_food: i32,
            slots: Vec<String>,
            act_slot: i32,
            mode: i32,
            camera_offset_x: f32,
            camera_offset_y: f32,
            map_size: f32,
            active: bool,
            basement_placed: bool,
            #[serde(default = "power_on_default")]
            power_on: bool,
            busy_cassas: Vec<(i32, i32)>,
            #[serde(default)]
            shop_owned: Vec<String>,
            #[serde(default)]
            peter_deal_paid: bool,
            #[serde(default)]
            tutorial_done: bool,
        }
        let data: Data = match serde_json::from_str(&content) {
            Ok(d) => d,
            Err(_) => return false,
        };
        let has_basement = data.basement_placed
            || data
                .levels
                .values()
                .any(|level| level.objects.iter().any(|o| o.slot_name == "basement"));
        let retroactive = crate::achievements::achievements_from_save(
            has_basement,
            &data.shop_owned,
            data.peter_deal_paid,
        );
        crate::audio::play("save");

        // Восстанавливаем глобальные ресурсы мира и настройки игрока
        ecs.clear_world();
        ecs.world.write_resource::<BusyCassas>().0 = data.busy_cassas.into_iter().collect();
        ecs.world.write_resource::<ShopOwned>().0 = data.shop_owned.clone();
        ecs.world.write_resource::<Money>().0 = data.money;
        ecs.world.write_resource::<TotalFood>().0 = data.total_food;
        ecs.world.write_resource::<BasementPlaced>().0 = data.basement_placed;
        ecs.world.write_resource::<PowerOn>().0 = data.power_on;

        self.slots = data.slots.iter().map(|n| make_slot(n)).collect();
        self.act_slot = data.act_slot;
        self.mode = data.mode;
        self.camera_offset_x = data.camera_offset_x;
        self.camera_offset_y = data.camera_offset_y;
        self.map_size = data.map_size;
        self.active = data.active;
        self.current_level = data.current_level;
        ecs.current_level = data.current_level;
        self.peter_deal_paid = data.peter_deal_paid;
        self.tutorial.set_done(data.tutorial_done);

        // Преобразуем декодированные состояния обратно во внутренний формат
        self.level_states.clear();
        for (lvl, ls) in &data.levels {
            let mut original_tokens = HashMap::new();
            for (x, y, t) in &ls.original_tokens {
                original_tokens.insert((*x, *y), t.clone());
            }
            let objects: Vec<SavedObject> = ls
                .objects
                .iter()
                .map(|o| SavedObject {
                    slot_name: o.slot_name.clone(),
                    x: o.x,
                    y: o.y,
                    food_count: o.food_count,
                    max_food: o.max_food,
                    is_carpet: o.is_carpet,
                })
                .collect();
            self.level_states.insert(
                *lvl,
                LevelState {
                    map_grid: ls.map_grid.clone(),
                    original_tokens,
                    objects,
                },
            );
        }

        // Строим сохранённый уровень (объекты уже в level_states)
        self.load_level(ecs, text_renderer, device, queue, self.current_level, true);
        for achievement in retroactive {
            crate::achievements::unlock(achievement);
        }
        true
    }

    /// Выход из подвала создаётся как обычный объект игрока, но в самом подвале
    /// он является частью уровня: его нельзя удалить в режиме сноса.
    fn make_basement_exit_fixed(ecs: &EcsAdapter, group_id: u32) {
        if let Some(info) = ecs
            .world
            .write_resource::<GroupInfoResource>()
            .groups
            .get_mut(&group_id)
        {
            info.rules = ObjectRules::fixed();
        }
    }

    /// Отмечает, что подвал установлен у игрока, и рисует его выход в подвал
    pub fn place_basement_exit(&mut self, ecs: &mut EcsAdapter) {
        let gid = ecs.add_group_object(
            BASEMENT_EXIT_X,
            BASEMENT_EXIT_Y,
            1,
            2,
            "basement",
            "assets/tex/decor/regular/basement.png",
            [0, 1],
            [1, 2],
            false,
            false,
            false,
            &[],
        );
        {
            let groups = ecs.world.read_resource::<GroupInfoResource>();
            if let Some(info) = groups.groups.get(&gid) {
                if let Some(&entity) = info.entities.first() {
                    ecs.world
                        .write_storage::<ObjectTag>()
                        .insert(
                            entity,
                            ObjectTag {
                                name: "basement".to_string(),
                            },
                        )
                        .ok();
                }
            }
        }
        Self::make_basement_exit_fixed(ecs, gid);
        ecs.world.write_resource::<BasementPlaced>().0 = true;
    }
}
