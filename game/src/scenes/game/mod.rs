// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  GameScene — главная игровая сцена: цикл (ввод, камера, объекты, HUD,
//  покупатели, день/ночь), режимы build/del/interact, экономика (аренда,
//  банкротство), FoodPulse для «попа еды», настройки и уровни.
// ========================================================================

use crate::core::constants::*;
use crate::data::map::pathfinding::Node;
use crate::ecs::components::{
    BusyCassas, FoodStorage, Money, ObjectTag, PlacementError, ShopDenied, ShopOwned, TotalFood,
};
use crate::ui::system::{is_clicked, is_inside, ndc_to_ui};
use crate::input::platform::InputSource;
use crate::scenes::game::day_night::DayNightCycle;
use crate::scenes::game::hud::{GameHud, ThoughtBubble};
use crate::scenes::game::shoppers::ShopperManager;
use crate::scenes::scene_trait::{Scene, SceneAction};
use crate::ui::inventory::Inventory;
use specs::{Join, WorldExt};
use std::collections::{HashMap, HashSet};
use winit::keyboard::KeyCode;

mod background;
mod camera;
pub(crate) mod day_night;
mod hud;
mod inventory_input;
mod level;
mod shoppers;
mod tutorial;
pub(crate) use crate::weather_fx;

pub use level::LevelState;

// Пульс объекта («поп») при добавлении еды: масштаб растёт и возвращается.
struct FoodPulse {
    group_id: u32,
    timer: f64,
    lifetime: f64,
}

// ========================================================================
//  GameScene — основная игровая сцена
// ========================================================================
//  Координирует игровой цикл: загрузку уровней (level), режимы строительства
//  (interact/build/delete/move), управление камерой (camera), слоты хотбара и
//  инвентарь (inventory_input), сохранение/загрузку состояния, покупку и продажу.
//  На шкале кадра: сначала ввод, затем камера, потом обновление компонентов
//  (еда, заборы, HUD) и покупатели с днём/ночью.

pub struct GameScene {
    loaded: bool,
    loading: bool,
    // Хотбар: список слотов-предметов, активный слот и режим игры
    // (interact/build/delete/move)
    slots: Vec<crate::data::Slot>,
    act_slot: i32,
    mode: i32,
    map_size: f32,
    zoom_step: f32,
    // UI-сущности: курсор, иконка режима, рамка выбора слота, блокировка кассы
    cursor_entity: Option<specs::Entity>,
    icon_mode: Option<specs::Entity>,
    icons_slot_cursor: Option<specs::Entity>,
    slot_entities: Vec<specs::Entity>,
    inventory: Inventory,
    // Проходимые клетки для поиска пути покупателей
    npc_walkable: HashSet<Node>,
    last_frame: std::time::Instant,
    // Позиция и зум камеры
    camera_offset_x: f32,
    camera_offset_y: f32,
    // Всплывающая надпись "Minecraft" после установки магазина
    ilm_entity: Option<specs::Entity>,
    ilm_timer: f64,
    ilm_cooldown: f64,
    // Всплывающая красная подсказка «не хватает денег» при попытке поставить объект
    no_money_entity: Option<specs::Entity>,
    no_money_timer: f64,
    // Таймер регенерации еды в ящиках
    food_timer: f64,
    // Магазин открыт для покупателей или закрыт (иконка ACTIVE)
    active: bool,
    active_entity: Option<specs::Entity>,
    settings: crate::ui::settings::Settings,
    mods: crate::ui::mods::Mods,
    shop: crate::ui::shop::Shop,
    weather: crate::ui::weather::Weather,
    shop_entity: Option<specs::Entity>,
    weather_entity: Option<specs::Entity>,
    inv_entity: Option<specs::Entity>,
    // Уровни: 0 — магазин, -1 — подвал; кэш состояний при хождении между ними
    current_level: i32,
    level_states: HashMap<i32, LevelState>,
    config: crate::scripts::config::BalanceConfig,
    npc_script: Option<crate::scripts::npc::NpcScript>,
    hud: GameHud,
    shoppers: ShopperManager,
    // Экономика магазина, пока игрок находится в подвале.
    background_shop: background::BackgroundShop,
    day_night: DayNightCycle,
    /// Предыдущая фаза дня/ночи — для событий day_start / night_start.
    was_night: bool,
    // Пульсы объектов при появлении еды («поп»)
    food_pulses: Vec<FoodPulse>,
    // Аренда магазина: таймер с момента последнего списания
    rent_timer: f64,
    // Банкротство: магазин не может зарабатывать и на восстановление не хватает денег
    bankrupt: bool,
    // Система миров: id текущего загруженного мира (None до первого входа)
    world_id: Option<u32>,
    // Сущность кнопки настроек (иконка gear) в углу экрана
    settings_entity: Option<specs::Entity>,
    console_entity: Option<specs::Entity>,
    bankrupt_bg: Option<specs::Entity>,
    bankrupt_title: Option<specs::Entity>,
    bankrupt_hint: Option<specs::Entity>,
    bankrupt_button: Option<specs::Entity>,
    bankrupt_button_label: Option<specs::Entity>,
    // Пульс рамки выбранного слота хотбара и иконки режима при смене
    slot_pulse: f64,
    mode_pulse: f64,
    prev_act_slot: i32,
    prev_mode: i32,
    // Масштаб UI для текущего соотношения сторон (адаптация под экран)
    ui_scale: f32,
    // Сдвиги групп UI для прижатия к краям: хотбар/кнопки — к низу,
    // HUD-панель — к верху (пересчитываются при смене масштаба).
    bottom_dy: f32,
    top_dy: f32,
    // Погодные частицы (снег зимой, дождь осенью)
    weather_fx: weather_fx::WeatherFx,
    // Вспышки при установке и удалении объектов
    particles: crate::ecs::particles::ParticleSystem,
    // Сезон, для которого сейчас играет фоновая музыка
    music_season: Option<crate::ecs::components::Season>,
    // Мини-туториал: интерактивная карточка «как играть»
    tutorial: tutorial::Tutorial,
    // Применение сохранённой настройки VSync при входе в игру (первый кадр)
    pending_vsync: Option<bool>,
    // Сделка с Питером: конкурента можно выкупить за $300.
    peter_deal_paid: bool,
    peter_deal: Option<PeterDealDialog>,
    // Всплывающие уведомления о полученных достижениях.
    toasts: crate::ui::achievements::AchievementToasts,
}

struct PeterDealDialog {
    dim: specs::Entity,
    panel: specs::Entity,
    title: specs::Entity,
    body: specs::Entity,
    price: specs::Entity,
    buy_bg: specs::Entity,
    buy_label: specs::Entity,
    close_bg: specs::Entity,
    close_label: specs::Entity,
}

impl GameScene {
    pub fn new() -> Self {
        let config = crate::scripts::config::BalanceConfig::load();
        let mut day_night = DayNightCycle::new();
        day_night.reset(&config);
        let was_night = day_night.is_night(&config);
        GameScene {
            loaded: false,
            loading: false,
            slots: Vec::new(),
            act_slot: 0,
            mode: MODE_MOVE,
            map_size: 0.8,
            zoom_step: 0.1,
            cursor_entity: None,
            icon_mode: None,
            icons_slot_cursor: None,
            slot_entities: Vec::new(),
            inventory: Inventory::new(),
            npc_walkable: HashSet::new(),
            last_frame: std::time::Instant::now(),
            camera_offset_x: 0.0,
            camera_offset_y: 0.0,
            ilm_entity: None,
            ilm_timer: 0.0,
            ilm_cooldown: 0.0,
            no_money_entity: None,
            no_money_timer: 0.0,
            food_timer: 0.0,
            active: true,
            active_entity: None,
            settings: crate::ui::settings::Settings::new(),
            mods: crate::ui::mods::Mods::new(),
            shop: crate::ui::shop::Shop::new(),
            weather: crate::ui::weather::Weather::new(),
            shop_entity: None,
            weather_entity: None,
            inv_entity: None,
            current_level: 0,
            level_states: HashMap::new(),
            config,
            npc_script: Some(crate::scripts::npc::NpcScript::new()),
            hud: GameHud::new(),
            shoppers: ShopperManager::new(),
            background_shop: background::BackgroundShop::new(),
            day_night,
            was_night,
            food_pulses: Vec::new(),
            rent_timer: 0.0,
            bankrupt: false,
            world_id: None,
            settings_entity: None,
            console_entity: None,
            bankrupt_bg: None,
            bankrupt_title: None,
            bankrupt_hint: None,
            bankrupt_button: None,
            bankrupt_button_label: None,
            slot_pulse: 0.0,
            mode_pulse: 0.0,
            prev_act_slot: 0,
            prev_mode: MODE_MOVE,
            ui_scale: 1.0,
            bottom_dy: 0.0,
            top_dy: 0.0,
            weather_fx: weather_fx::WeatherFx::new(),
            particles: crate::ecs::particles::ParticleSystem::new(),
            music_season: None,
            tutorial: tutorial::Tutorial::new(),
            pending_vsync: None,
            peter_deal_paid: false,
            peter_deal: None,
            toasts: crate::ui::achievements::AchievementToasts::new(),
        }
    }

    fn show_loading(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        text_renderer: &mut crate::ui::text_renderer::TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        self.hud.show_loading(ecs, text_renderer, device, queue);
    }



    fn has_object_named(ecs: &crate::EcsAdapter, name: &str) -> bool {
        let groups = ecs.world.read_resource::<crate::ecs::components::GroupInfoResource>();
        groups
            .groups
            .values()
            .any(|g| g.name == name && g.origin == cys_engine::ecs::ObjectOrigin::Player)
    }

    fn has_player_objects(ecs: &crate::EcsAdapter) -> bool {
        let groups = ecs.world.read_resource::<crate::ecs::components::GroupInfoResource>();
        groups
            .groups
            .values()
            .any(|g| g.origin == cys_engine::ecs::ObjectOrigin::Player)
    }

    fn rack_has_food(ecs: &crate::EcsAdapter) -> bool {
        use specs::WorldExt;
        let groups = ecs.world.read_resource::<crate::ecs::components::GroupInfoResource>();
        let foods = ecs.world.read_storage::<crate::ecs::components::FoodStorage>();
        for g in groups.groups.values() {
            if g.name == "rack" {
                if let Some(&e) = g.entities.first() {
                    if let Some(f) = foods.get(e) {
                        if f.food_count > 0 { return true; }
                    }
                }
            }
        }
        false
    }

    fn tick_tutorial(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        text_renderer: &mut crate::ui::text_renderer::TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        input: &dyn crate::input::platform::InputSource,
        window_size: (f32, f32),
        dt: f32,
    ) {
        // Auto-show once on a fresh empty shop level.
        if !self.tutorial.is_done() && !self.tutorial.is_dismissed() && !self.tutorial.is_visible()
            && self.current_level == 0
            && !self.bankrupt && !self.settings.open && !self.mods.open && !self.shop.open && !self.weather.open
        {
            let has_player_objects = Self::has_player_objects(ecs);
            let total_food = ecs.world.read_resource::<crate::ecs::components::TotalFood>().0;
            if !has_player_objects && total_food == 0 {
                self.tutorial.show();
            }
        }

        if !self.tutorial.is_visible() {
            return;
        }

        // Handle card button clicks (do not block rest of game).
        // Когда поверх открыто окно/диалог, карточка-подсказка лежит под ним
        // и не должна перехватывать клики.
        let ui_above_tutorial = self.settings.open
            || self.mods.open
            || self.shop.open
            || self.weather.open
            || self.inventory.open
            || self.inventory.mode
            || self.peter_deal.is_some();
        if !ui_above_tutorial {
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                if input.mouse_pressed(winit::event::MouseButton::Left) {
                    if self.tutorial.handle_click(ecs, wx, wy) {
                        // persist "don't auto-show again" for skip/hide
                        if self.tutorial.is_dismissed() {
                            if let Some(id) = self.world_id { self.save_to_disk(ecs, id); }
                        }
                        return;
                    }
                }
            }
        }

        // Evaluate completion / auto-advance (skip already satisfied steps)
        if self.tutorial.current_step() != tutorial::Step::Done {
            let has_box = Self::has_object_named(ecs, "box");
            let has_rack = Self::has_object_named(ecs, "rack");
            let has_cassa = Self::has_object_named(ecs, "cassa");
            let total_food = ecs.world.read_resource::<crate::ecs::components::TotalFood>().0;
            let rack_fed = Self::rack_has_food(ecs);

            // determine first unmet step
            let next = if !has_box {
                tutorial::Step::PlaceBox
            } else if total_food <= 0 && !rack_fed && !has_cassa {
                // food not taken yet (and not already moved onward)
                tutorial::Step::TakeFood
            } else if !rack_fed && !has_cassa {
                // food taken but rack not fed (and no cassa yet as a strong hint still)
                tutorial::Step::FillRack
            } else if !has_cassa {
                // rack fed or player progressed; require cassa
                // but if rack never existed, nudge to place rack first via FillRack step text still makes sense only when rack exists
                if !has_rack && !rack_fed {
                    tutorial::Step::FillRack
                } else {
                    tutorial::Step::PlaceCassa
                }
            } else {
                tutorial::Step::Done
            };

            let prev = self.tutorial.current_step();
            if next == tutorial::Step::Done {
                self.tutorial.complete();
                self.tutorial.hide(ecs);
                crate::audio::play("coin");
                if let Some(id) = self.world_id { self.save_to_disk(ecs, id); }
                return;
            } else if next != prev {
                self.tutorial.set_step(next);
                crate::audio::play("click");
            }
        }

        // Render/update card
        self.tutorial.sync(ecs, text_renderer, device, queue);
        self.tutorial.tick_anim(ecs, dt);
    }

    fn hide_loading(&mut self, ecs: &mut crate::EcsAdapter) {
        self.hud.hide_loading(ecs);
    }

    /// Собирает контент сцены: UI и, для магазина (уровень 0), загрузку карты
    fn setup_content(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        text_renderer: &mut crate::ui::text_renderer::TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        self.setup_ui(ecs, text_renderer, device, queue);
        ecs.world
            .write_resource::<crate::ecs::components::PowerOn>()
            .0 = true;
        if self.current_level == 0 {
            crate::data::map::load_map_to_ecs(ecs);
            self.npc_walkable = crate::data::map::load_walkable_cells();
        }
    }

    /// Строит постоянный UI: слоты хотбара, иконки режимов, курсор, инфо-панель
    fn setup_ui(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        _text_renderer: &mut crate::ui::text_renderer::TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        self.slots = crate::data::get_slot_vec();

        let dy = self.bottom_dy;

        // Иконки режима игры, активного состояния и кнопки инвентаря
        let icon_mode = ecs.add_ui(
            ICON_MODE_X,
            SLOT_BAR_Y + dy,
            MODE_ICON_TEX[self.mode as usize],
        );
        let active_entity = ecs.add_ui(ACTIVE_X, SLOT_BAR_Y + dy, TEX_ACTIVE);
        self.active_entity = Some(active_entity);
        let inv_entity = ecs.add_ui(INV_BTN_X, SLOT_BAR_Y + dy, TEX_INV_BUTTON);
        self.inv_entity = Some(inv_entity);

        // Кнопка магазина — правее кнопки инвентаря
        let shop_entity = ecs.add_ui(SHOP_BTN_X, SLOT_BAR_Y + dy, TEX_SHOP);
        self.shop_entity = Some(shop_entity);

        let weather_entity = ecs.add_ui(WEATHER_BTN_X, WEATHER_BTN_Y + dy, TEX_WEATHER);
        self.weather_entity = Some(weather_entity);

        // Кнопка настроек (иконка gear) в левом нижнем углу, перед хотбаром
        let settings_entity = ecs.add_ui(SETTINGS_BTN_X, SETTINGS_BTN_Y + dy, TEX_SETTINGS);
        self.settings_entity = Some(settings_entity);
        let console_entity = ecs.add_ui(CONSOLE_BTN_X, CONSOLE_BTN_Y + dy, TEX_CONSOLE_BTN);
        self.console_entity = Some(console_entity);

        // Иконки всех слотов хотбара (сдвинуты на 1: кнопка настроек перед 1-м слотом)
        for (i, slot) in self.slots.iter().enumerate() {
            let icon_path = crate::core::util::slot_icon_path(slot.obj.name);
            let ent = ecs.add_ui(HOTBAR_X + i as f32, SLOT_BAR_Y + dy, &icon_path);
            ecs.update_transform_z(ent, Z_UI_HOTBAR);
            self.slot_entities.push(ent);
        }

        // Рамка выбора активного слота и игровой курсор
        let icons_slot_cursor = ecs.add_ui(HOTBAR_X, SLOT_BAR_Y + dy, SLOT_CURSOR_TEX);
        ecs.update_transform_z(icons_slot_cursor, Z_UI_HOTBAR_CURSOR);
        self.icon_mode = Some(icon_mode);
        self.icons_slot_cursor = Some(icons_slot_cursor);
        self.cursor_entity = Some(ecs.add_cursor(0.0, 0.0, CURSOR_TEX[self.mode as usize]));

        self.hud.create_info_panel(ecs, device, queue);
        self.npc_walkable = crate::data::map::load_walkable_cells();
    }

    /// Переставляет постоянные элементы UI по актуальным сдвигам краёв.
    /// Вызывается каждый кадр (после пересчёта масштаба), поэтому изменение
    /// размера окна/ориентации сразу прижимает хотбар и HUD к краям.
    pub fn apply_ui_layout(&mut self, ecs: &mut crate::EcsAdapter) {
        let dy = self.bottom_dy;
        if let Some(e) = self.settings_entity {
            ecs.update_transform_position(e, SETTINGS_BTN_X, SETTINGS_BTN_Y + dy);
        }
        if let Some(e) = self.console_entity {
            ecs.update_transform_position(e, CONSOLE_BTN_X, CONSOLE_BTN_Y + dy);
        }
        for (i, e) in self.slot_entities.iter().enumerate() {
            ecs.update_transform_position(*e, HOTBAR_X + i as f32, SLOT_BAR_Y + dy);
        }
        if let Some(e) = self.icons_slot_cursor {
            ecs.update_transform_position(e, HOTBAR_X + self.act_slot as f32, SLOT_BAR_Y + dy);
        }
        if let Some(e) = self.icon_mode {
            ecs.update_transform_position(e, ICON_MODE_X, SLOT_BAR_Y + dy);
        }
        if let Some(e) = self.active_entity {
            ecs.update_transform_position(e, ACTIVE_X, SLOT_BAR_Y + dy);
        }
        if let Some(e) = self.inv_entity {
            ecs.update_transform_position(e, INV_BTN_X, SLOT_BAR_Y + dy);
        }
        if let Some(e) = self.shop_entity {
            ecs.update_transform_position(e, SHOP_BTN_X, SLOT_BAR_Y + dy);
        }
        if let Some(e) = self.weather_entity {
            ecs.update_transform_position(e, WEATHER_BTN_X, WEATHER_BTN_Y + dy);
        }
        self.inventory.apply_layout(ecs);
        self.hud.apply_layout(ecs);
    }

    /// Двигает кадры анимации: у каждого спрайта свой fps и флаг зацикливания.
    fn update_animations(&mut self, ecs: &mut crate::EcsAdapter, dt: f64) {
        let mut sprites = ecs.world.write_storage::<crate::SpriteComponent>();
        for sprite in (&mut sprites).join() {
            if !sprite.animated || sprite.frame_paths.is_empty() {
                continue;
            }
            let n = sprite.frame_paths.len() as i32;
            let interval = 1.0 / sprite.anim_fps.max(0.01) as f64;
            sprite.anim_timer += dt;
            while sprite.anim_timer >= interval {
                sprite.anim_timer -= interval;
                if sprite.anim_loop {
                    sprite.current_frame = (sprite.current_frame + 1) % n;
                } else if sprite.current_frame + 1 < n {
                    sprite.current_frame += 1;
                } else {
                    sprite.anim_timer = 0.0;
                    break;
                }
            }
            if let Some(path) = sprite.frame_paths.get(sprite.current_frame as usize) {
                sprite.texture_path = std::sync::Arc::from(path.as_str());
            }
        }
    }

    /// Перебирает накопленные сценой/вводом события «еда добавлена» и запускает пульс объекта.
    fn drain_food_fx(&mut self, ecs: &mut crate::EcsAdapter) {
        let pending = std::mem::take(&mut ecs.pending_food_adds);
        for group_id in pending {
            self.food_pulses.push(FoodPulse {
                group_id,
                timer: 0.0,
                lifetime: 0.35,
            });
        }
    }

    /// Каждокадровая анимация «попа» объекта: масштаб растёт и возвращается.
    fn update_food_fx(&mut self, ecs: &mut crate::EcsAdapter, dt: f64) {
        let mut i = 0;
        while i < self.food_pulses.len() {
            self.food_pulses[i].timer += dt;
            let p = (self.food_pulses[i].timer / self.food_pulses[i].lifetime).min(1.0) as f32;
            let group_id = self.food_pulses[i].group_id;
            // Масштаб: 1.0 -> 1.25 -> 1.0 по синусоиде.
            let scale = 1.0 + 0.25 * (std::f32::consts::PI * p).sin();
            ecs.update_group_scale(group_id, scale);
            if p >= 1.0 {
                self.food_pulses.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Может ли магазин зарабатывать: есть касса и источник еды (ящик/стеллаж/
    /// витрина с остатком). Если нет объектов с едой или кассы — банкротство
    /// неизбежно, так как покупатели не могут ничего купить.
    fn shop_can_earn(&self, ecs: &crate::EcsAdapter) -> bool {
        let tags = ecs.world.read_storage::<ObjectTag>();
        let mut has_cassa = false;
        for tag in (&tags).join() {
            if tag.name == "cassa" {
                has_cassa = true;
                break;
            }
        }
        if !has_cassa {
            return false;
        }
        let foods = ecs.world.read_storage::<FoodStorage>();
        let mut has_food = false;
        for (tag, food) in (&tags, &foods).join() {
            if tag.name == "box"
                || (tag.name == "rack" && food.food_count > 0)
                || (tag.name == "candies" && food.food_count > 0)
            {
                has_food = true;
                break;
            }
        }
        has_food
    }

    /// Собрать содержимое каталога магазина: для каждого покупаемого
    /// объекта (все объекты кроме box/sign/rack/cassa) — имя, иконка,
    /// цена из баланса и флаг, куплен ли уже доступ в текущем мире (ShopOwned).
    fn shop_items(&self, ecs: &crate::EcsAdapter) -> Vec<crate::ui::shop::ShopItem> {
        let owned = &ecs.world.read_resource::<ShopOwned>().0;
        crate::data::ALL_OBJECTS
            .iter()
            .filter(|o| !crate::core::constants::SHOP_EXEMPT.contains(&o.name))
            .map(|o| {
                let is_owned = owned.iter().any(|a| a.as_str() == o.name);
                let price = crate::data::object_price(o.name, &self.config);
                let icon = crate::core::util::slot_icon_path(o.name);
                (o.name.to_string(), icon, price, is_owned)
            })
            .collect()
    }

    /// Минимальная сумма, чтобы снова сделать магазин зарабатывающим:
    /// цена отсутствующей кассы + цена самого дешёвого источника еды (box).
    /// Если оба уже есть — 0 (восстановление не нужно).
    fn recovery_cost(ecs: &crate::EcsAdapter, cfg: &crate::scripts::config::BalanceConfig) -> i32 {
        let tags = ecs.world.read_storage::<ObjectTag>();
        let foods = ecs.world.read_storage::<FoodStorage>();
        let has_cassa = (&tags).join().any(|t| t.name == "cassa");
        let has_food = (&tags, &foods).join().any(|(t, f)| {
            t.name == "box"
                || (t.name == "rack" && f.food_count > 0)
                || (t.name == "candies" && f.food_count > 0)
        });
        let mut cost = 0;
        if !has_cassa {
            cost += crate::data::object_price("cassa", cfg);
        }
        if !has_food {
            cost += crate::data::object_price("box", cfg);
        }
        cost
    }

    /// Пульс при смене активного слота/режима: рамка и иконка «подпрыгивают».
    /// Устанавливает пульс, если слот/режим изменились с прошлого кадра.
    fn update_slot_mode_pulse(&mut self, ecs: &mut crate::EcsAdapter, dt: f64) {
        if self.act_slot != self.prev_act_slot {
            self.prev_act_slot = self.act_slot;
            self.slot_pulse = UI_PULSE_SECS;
        }
        if self.mode != self.prev_mode {
            self.prev_mode = self.mode;
            self.mode_pulse = UI_PULSE_SECS;
        }
        if self.slot_pulse > 0.0 {
            self.slot_pulse -= dt;
            let p = 1.0 - (self.slot_pulse / UI_PULSE_SECS).clamp(0.0, 1.0);
            let scale = 1.0 + 0.3 * (std::f32::consts::PI * p as f32).sin();
            if let Some(e) = self.icons_slot_cursor {
                ecs.update_sprite_scale(e, scale);
            }
        } else if let Some(e) = self.icons_slot_cursor {
            ecs.update_sprite_scale(e, 1.0);
        }
        if self.mode_pulse > 0.0 {
            self.mode_pulse -= dt;
            let p = 1.0 - (self.mode_pulse / UI_PULSE_SECS).clamp(0.0, 1.0);
            let scale = 1.0 + 0.3 * (std::f32::consts::PI * p as f32).sin();
            if let Some(e) = self.icon_mode {
                ecs.update_sprite_scale(e, scale);
            }
        } else if let Some(e) = self.icon_mode {
            ecs.update_sprite_scale(e, 1.0);
        }
    }

    /// Сбрасывает активные эффекты (мир очищается при смене уровня).
    pub fn clear_food_fx(&mut self) {
        self.food_pulses.clear();
    }

    pub fn refresh_grass_tiles(&self, ecs: &mut crate::EcsAdapter) {
        let season = *ecs.world.read_resource::<crate::ecs::components::Season>();
        crate::data::map::set_map_season(ecs, season);
        let tokens = ecs.original_tokens.clone();
        for (pos, token) in &tokens {
            if let Some(&entity) = ecs.map_entities.get(pos) {
                let (tex, frame, count) = crate::data::map::token_to_texture(token, season);
                ecs.update_sprite_texture(entity, tex);
                let mut sprites = ecs
                    .world
                    .write_storage::<crate::ecs::components::SpriteComponent>();
                if let Some(sprite) = sprites.get_mut(entity) {
                    sprite.texture_frame = frame;
                    sprite.texture_count = count;
                }
            }
        }
        let step = ecs
            .world
            .read_resource::<crate::ecs::components::DoorProgress>()
            .step;
        ecs.update_door_textures(step);
    }

    /// Записывает текущие настройки из панели в глобальную копию и файл
    /// data/settings.json (VSync, зум, музыка, звуки).
    fn persist_settings(&self) {
        let s = crate::save::GameSettings {
            vsync: self.settings.vsync.checked,
            zoom_speed: self.settings.zoom_speed.value,
            music: self.settings.music.checked,
            sfx: self.settings.sfx.checked,
            texture_pack: self.settings.texture_pack_id(),
            shader: self.settings.shader_id(),
            mods: crate::scripts::mods::enabled_ids(),
            language: crate::i18n::current().code().to_string(),
        };
        *crate::save::SETTINGS.lock().unwrap() = s.clone();
        crate::save::save_settings(&s);
    }
}

impl Scene for GameScene {
    /// Вход в игру: полный сброс всех систем и ресурсов, запуск музыки.
    /// Построение карты откладывается до первого update().
    fn on_enter(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        _text_renderer: &mut crate::ui::text_renderer::TextRenderer,
    ) {
        self.loaded = false;
        self.loading = true;
        self.slots = Vec::new();
        self.act_slot = 0;
        self.mode = MODE_MOVE;
        self.map_size = 0.8;
        self.cursor_entity = None;
        self.icon_mode = None;
        self.icons_slot_cursor = None;
        self.slot_entities.clear();
        self.inventory.reset();
        self.npc_walkable.clear();
        // Логика модов применяется при входе в мир: перечитываем баланс и скрипт NPC.
        self.config = crate::scripts::config::BalanceConfig::load();
        self.npc_script = Some(crate::scripts::npc::NpcScript::new());
        // Переносим балансовые настройки в мир ECS для использования другими системами
        *ecs.world
            .write_resource::<crate::scripts::config::BalanceConfig>() = self.config.clone();
        self.last_frame = std::time::Instant::now();
        self.camera_offset_x = 0.0;
        self.camera_offset_y = 0.0;
        self.ilm_entity = None;
        self.ilm_timer = 0.0;
        self.ilm_cooldown = 0.0;
        self.no_money_entity = None;
        self.no_money_timer = 0.0;
        self.food_timer = 0.0;
        self.active = true;
        self.active_entity = None;
        self.inv_entity = None;
        self.settings_entity = None;
        self.console_entity = None;
        self.settings = crate::ui::settings::Settings::new();
        self.mods = crate::ui::mods::Mods::new();
        // Применяем сохранённые настройки (VSync, зум, звук) к панели настроек.
        let saved = crate::save::SETTINGS.lock().unwrap().clone();
        crate::save::apply_language_from_settings(&saved);
        self.settings.apply_saved(&saved);
        self.pending_vsync = if saved.vsync { None } else { Some(false) };
        self.hud.reset(ecs);
        self.shoppers.clear();
        self.background_shop.reset();
        self.day_night.reset(&self.config);
        self.was_night = self.day_night.is_night(&self.config);
        self.food_pulses.clear();
        ecs.world.write_resource::<TotalFood>().0 = 0;
        ecs.world.write_resource::<BusyCassas>().0.clear();
        ecs.world.write_resource::<Money>().0 = self.config.start_money;
        self.rent_timer = 0.0;
        self.bankrupt = false;
        self.bankrupt_bg = None;
        self.bankrupt_title = None;
        self.bankrupt_hint = None;
        self.bankrupt_button = None;
        self.bankrupt_button_label = None;
        self.slot_pulse = 0.0;
        self.mode_pulse = 0.0;
        self.prev_act_slot = 0;
        self.prev_mode = MODE_MOVE;
        self.weather_fx.reset();
        self.particles.reset(ecs);
        self.tutorial = tutorial::Tutorial::new();
        self.peter_deal_paid = false;
        self.peter_deal = None;
        self.toasts.clear();
        crate::audio::stop_ambient();
        let season = *ecs.world.read_resource::<crate::ecs::components::Season>();
        self.weather.selected = season;
        self.music_season = Some(season);
        crate::audio::play_music(season.music_track());
    }

    /// Автосохранение мира и настроек при выходе из игры (в меню или закрытие приложения).
    fn on_exit(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        _text_renderer: &mut crate::ui::text_renderer::TextRenderer,
    ) {
        self.persist_settings();
        if self.shop.open {
            self.shop.close(ecs);
        }
        if self.weather.open {
            self.weather.close(ecs);
        }
        if self.mods.open {
            self.mods.close(ecs);
        }
        self.shop_entity = None;
        self.weather_entity = None;
        if let Some(id) = self.world_id {
            self.save_to_disk(ecs, id);
            crate::save::touch_world(id);
        }
    }

    fn update(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        input: &dyn InputSource,
        window_size: (f32, f32),
        text_renderer: &mut crate::ui::text_renderer::TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> SceneAction {
        // Адаптивный масштаб UI под соотношение сторон: интерфейс целиком
        // (хотбар и иконки слева/справа, HUD сверху) должен помещаться в экран
        // на телефонах и планшетах, а не только по ширине.
        let aspect = if window_size.1 > 0.0 {
            window_size.0 / window_size.1
        } else {
            1.0
        };
        self.ui_scale = crate::core::util::ui_fit_scale(
            aspect,
            crate::core::constants::GAME_UI_HALF_W,
            crate::core::constants::GAME_UI_HALF_H,
        );
        // Прижимаем хотбар/кнопки к нижнему краю, а HUD-панель — к верхнему:
        // иначе на планшетах интерфейс «висит» полосами в центре экрана.
        self.bottom_dy = crate::core::util::ui_bottom_offset(self.ui_scale);
        self.top_dy = crate::core::util::ui_top_offset(self.ui_scale);
        self.inventory.set_bottom_offset(self.bottom_dy);
        self.hud.set_top_offset(self.top_dy);
        self.apply_ui_layout(ecs);

        // Пауза: пока открыты настройки, мир замирает — день/ночь, погода,
        // регенерация еды, покупатели и анимации не двигаются (как в обычном
        // мобильном меню паузы).
        let paused = self.settings.open || self.mods.open;
        let ui_block = self.inventory.open
            || self.inventory.mode
            || self.shop.open
            || self.weather.open
            || self.settings.open
            || self.mods.open
            || self.peter_deal.is_some();

        // Сохранённая настройка VSync применяется сразу при входе в игру
        if let Some(vsync) = self.pending_vsync.take() {
            return SceneAction::VsyncToggle(vsync);
        }

        // Отложенная загрузка: показываем "Loading..." на один кадр, затем строим контент
        if !self.loaded {
            if self.loading {
                self.loading = false;
                self.show_loading(ecs, text_renderer, device, queue);
                return SceneAction::None;
            }
            self.hide_loading(ecs);
            self.loaded = true;
            // Какой мир запустить — берём из глобальной статики (выставляет меню)
            let selection = {
                let g = crate::save::SELECTED_WORLD.lock().unwrap();
                g.clone()
            };
            *crate::save::SELECTED_WORLD.lock().unwrap() = crate::save::WorldSelection::None;
            match selection {
                crate::save::WorldSelection::New(id) => {
                    self.world_id = Some(id);
                    self.setup_content(ecs, text_renderer, device, queue);
                }
                crate::save::WorldSelection::Load(id) => {
                    self.world_id = Some(id);
                    if !self.load_from_disk(ecs, text_renderer, device, queue, id) {
                        self.setup_content(ecs, text_renderer, device, queue);
                    }
                }
                crate::save::WorldSelection::None => {
                    self.setup_content(ecs, text_renderer, device, queue);
                }
            }
            crate::core::jobs::prewarm_game_textures();
        }

        let now = std::time::Instant::now();
        // dt ограничиваем сверху: после возврата из фона (свёрнутое приложение)
        // первый кадр не должен «проскакивать» десятки секунд игрового времени.
        let dt = (now - self.last_frame).as_secs_f64().min(MAX_FRAME_DT);
        self.last_frame = now;

        self.toasts
            .tick(ecs, text_renderer, device, queue, dt);

        // --- Интерактивный туториал (без паузы) ---
        self.tick_tutorial(ecs, text_renderer, device, queue, input, window_size, dt as f32);

        // --- Аренда магазина (экономическая нагрузка; на паузе не списывается) ---
        if !self.bankrupt && !self.settings.open && !self.mods.open {
            self.rent_timer += dt;
            if self.rent_timer >= self.config.rent_interval_secs {
                self.rent_timer = 0.0;
                let money = ecs.world.read_resource::<Money>().0;
                let paid = money.min(self.config.rent_amount);
                ecs.world.write_resource::<Money>().0 = money - paid;
                crate::scripts::mods::emit(
                    crate::scripts::mods::EVENT_MONEY_CHANGED,
                    &[
                        (
                            "amount",
                            crate::scripts::mods::ModArg::Int(money as i64 - paid as i64),
                        ),
                        ("delta", crate::scripts::mods::ModArg::Int(-(paid as i64))),
                    ],
                    0.0,
                );
            }
        }

        // --- Банкротство: магазин не может зарабатывать и на восстановление не хватает денег ---
        if !self.bankrupt && self.current_level == 0 && !self.settings.open && !self.mods.open {
            if !self.shop_can_earn(ecs) {
                let money = ecs.world.read_resource::<Money>().0;
                let recovery = Self::recovery_cost(ecs, &self.config);
                if money < recovery {
                    self.bankrupt = true;
                    self.shoppers.set_active(false);
                    crate::audio::play("error");
                    let bg = ecs.add_ui_sized(
                        0.0,
                        0.0,
                        24.0,
                        16.0,
                        "assets/tex/dev_tools/black.png",
                        device,
                        queue,
                    );
                    ecs.update_sprite_alpha(bg, 0.75);
                    ecs.update_transform_z(bg, Z_UI_DIALOG_DIM);
                    self.bankrupt_bg = Some(bg);
                    let title = text_renderer.add_text(
                        ecs,
                        device,
                        queue,
                        crate::i18n::tr("bankrupt"),
                        FONT_SIZE_LOGO,
                        0.0,
                        2.0,
                        7.0,
                        1.0,
                        RED,
                    );
                    ecs.update_transform_z(title, Z_UI_DIALOG_TEXT);
                    self.bankrupt_title = Some(title);
                    let hint = text_renderer.add_text(
                        ecs,
                        device,
                        queue,
                        crate::i18n::tr("bankrupt_hint"),
                        FONT_SIZE_BTN,
                        0.0,
                        0.5,
                        9.0,
                        1.0,
                        WHITE,
                    );
                    ecs.update_transform_z(hint, Z_UI_DIALOG_TEXT);
                    self.bankrupt_hint = Some(hint);
                    // Кликабельная кнопка «В меню» (на телефоне нет клавиши R).
                    let btn = ecs.add_ui_sized(
                        crate::core::constants::BANKRUPT_BTN_X,
                        crate::core::constants::BANKRUPT_BTN_Y,
                        crate::core::constants::BANKRUPT_BTN_HALF_W * 2.0,
                        crate::core::constants::BANKRUPT_BTN_HALF_H * 2.0,
                        "assets/tex/dev_tools/black.png",
                        device,
                        queue,
                    );
                    ecs.update_sprite_alpha(btn, 0.85);
                    ecs.update_transform_z(btn, Z_UI_DIALOG);
                    self.bankrupt_button = Some(btn);
                    let btn_label = text_renderer.add_text(
                        ecs,
                        device,
                        queue,
                        crate::i18n::tr("back_to_menu"),
                        FONT_SIZE_BTN,
                        crate::core::constants::BANKRUPT_BTN_X,
                        crate::core::constants::BANKRUPT_BTN_Y,
                        3.2,
                        1.0,
                        WHITE,
                    );
                    ecs.update_transform_z(btn_label, Z_UI_DIALOG_TEXT);
                    self.bankrupt_button_label = Some(btn_label);
                }
            }
        }
        if self.bankrupt {
            if input.key_pressed(KeyCode::KeyR) {
                return SceneAction::Switch("menu".to_string());
            }
            // Кнопка «В меню» для телефонов (нет клавиши R): клик/тап по ней.
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                if input.mouse_pressed(winit::event::MouseButton::Left)
                    && (wx - crate::core::constants::BANKRUPT_BTN_X).abs()
                        <= crate::core::constants::BANKRUPT_BTN_HALF_W
                    && (wy - crate::core::constants::BANKRUPT_BTN_Y).abs()
                        <= crate::core::constants::BANKRUPT_BTN_HALF_H
                {
                    return SceneAction::Switch("menu".to_string());
                }
            }
            return SceneAction::None;
        }

        // --- Toggle settings / close shop/weather ---
        if input.key_pressed(winit::keyboard::KeyCode::Escape) {
            if self.peter_deal.is_some() {
                self.close_peter_deal(ecs);
            } else if self.weather.open {
                self.weather.close(ecs);
            } else if self.shop.open {
                if self.shop.confirming() {
                    self.shop.close_confirm(ecs);
                } else {
                    self.shop.close(ecs);
                }
            } else if self.mods.open {
                self.mods.reset(ecs);
            } else if self.settings.open {
                self.settings.close(ecs);
            } else {
                // Единственное окно из пары Settings/Mods: перед открытием
                // настроек Mods гарантированно закрывается.
                self.mods.reset(ecs);
                self.settings.open(ecs, text_renderer, device, queue);
            }
            crate::audio::play("click");
        }

        // Кнопка настроек (иконка gear) — неактивна, пока открыты магазин/погода/диалог;
        // при открытых Mods переключает на Settings, закрывая Mods.
        if !self.shop.open && !self.weather.open && self.peter_deal.is_none() {
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                if input.mouse_pressed(winit::event::MouseButton::Left)
                    && (wx - SETTINGS_BTN_X).abs() < TILE_HALF
                    && (wy - (SETTINGS_BTN_Y + self.bottom_dy)).abs() < TILE_HALF
                {
                    if self.settings.open {
                        self.settings.close(ecs);
                    } else {
                        self.mods.reset(ecs);
                        self.settings.open(ecs, text_renderer, device, queue);
                    }
                    crate::audio::play("click");
                    return SceneAction::None;
                }
                if input.mouse_pressed(winit::event::MouseButton::Left)
                    && (wx - CONSOLE_BTN_X).abs() < TILE_HALF
                    && (wy - (CONSOLE_BTN_Y + self.bottom_dy)).abs() < TILE_HALF
                {
                    crate::audio::play("click");
                    return SceneAction::ToggleConsole;
                }
            }
        }

        // Кнопка магазина — неактивна, пока открыты настройки/моды/погода
        if !self.settings.open && !self.mods.open && !self.weather.open && self.peter_deal.is_none() {
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                if input.mouse_pressed(winit::event::MouseButton::Left)
                    && (wx - SHOP_BTN_X).abs() < TILE_HALF
                    && (wy - (SLOT_BAR_Y + self.bottom_dy)).abs() < TILE_HALF
                {
                    if self.shop.open {
                        self.shop.close(ecs);
                        crate::audio::play("close");
                    } else {
                        if self.inventory.open {
                            self.inventory.exit(ecs);
                        }
                        let items = self.shop_items(ecs);
                        self.shop.open(ecs, text_renderer, device, queue, &items);
                        crate::audio::play("open");
                    }
                    return SceneAction::None;
                }
            }
        }

        // Кнопка погоды — неактивна, пока открыты настройки/моды/магазин
        if !self.settings.open && !self.mods.open && !self.shop.open && self.peter_deal.is_none() {
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                if input.mouse_pressed(winit::event::MouseButton::Left)
                    && (wx - WEATHER_BTN_X).abs() < TILE_HALF
                    && (wy - (WEATHER_BTN_Y + self.bottom_dy)).abs() < TILE_HALF
                {
                    if self.weather.open {
                        self.weather.close(ecs);
                        crate::audio::play("close");
                    } else {
                        self.weather.open(ecs, text_renderer, device, queue);
                        crate::audio::play("open");
                    }
                    return SceneAction::None;
                }
            }
        }

        // Закрыть сделку с Питером по Esc
        if input.key_pressed(winit::keyboard::KeyCode::Escape) && self.peter_deal.is_some() {
            self.close_peter_deal(ecs);
            crate::audio::play("click");
            return SceneAction::None;
        }

        // --- Ручное сохранение (Ctrl+S) в текущий мир ---
        if input.held_control() && input.key_pressed(KeyCode::KeyS) {
            if let Some(id) = self.world_id {
                self.save_to_disk(ecs, id);
                crate::save::touch_world(id);
            }
        }

        if self.settings.open {
            // Hover-анимация настроек (масштаб галочки/ползунка)
            self.settings.tick_hover(ecs, input, window_size, dt);
            // Закрытие по клику/тапу вне панели настроек (ПК и Android/тач).
            // Панель центрирована в (0,0) с размерами w×h, поэтому «снаружи» —
            // это выход за её половинные границы.
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                let p = &self.settings.panel;
                let inside = (wx - p.x).abs() <= p.w / 2.0 && (wy - p.y).abs() <= p.h / 2.0;
                if input.mouse_pressed(winit::event::MouseButton::Left) && !inside {
                    self.settings.close(ecs);
                    crate::audio::play("click");
                    return SceneAction::None;
                }
            }
            // Пока открыты настройки — обрабатываем только их ввод
            self.settings
                .handle_input(ecs, text_renderer, device, queue, input, window_size);
            if self.settings.mods_requested {
                self.settings.mods_requested = false;
                // Settings и Mods никогда не должны быть видны одновременно:
                // убираем настройки сразу (без анимации затухания), затем
                // открываем окно модов.
                self.settings.reset(ecs);
                self.mods.open(ecs, text_renderer, device, queue);
                return SceneAction::None;
            }
            if self.settings.vsync_toggled {
                self.settings.vsync_toggled = false;
                let enabled = self.settings.vsync.checked;
                self.persist_settings();
                return SceneAction::VsyncToggle(enabled);
            }
            if self.settings.zoom_speed_changed {
                self.settings.zoom_speed_changed = false;
                self.zoom_step = self.settings.zoom_speed.value;
                self.persist_settings();
            }
            if self.settings.music_toggled {
                self.settings.music_toggled = false;
                crate::audio::set_music_enabled(self.settings.music.checked);
                if self.settings.music.checked {
                    let season = *ecs.world.read_resource::<crate::ecs::components::Season>();
                    crate::audio::play_music(season.music_track());
                }
                self.persist_settings();
            }
            if self.settings.sfx_toggled {
                self.settings.sfx_toggled = false;
                crate::audio::set_sfx_enabled(self.settings.sfx.checked);
                if self.settings.sfx.checked {
                    self.weather_fx
                        .restart_ambient(self.current_level != -1);
                }
                self.persist_settings();
            }
            if self.settings.texture_pack_changed {
                self.settings.texture_pack_changed = false;
                let id = self.settings.texture_pack_id();
                crate::core::texture_pack::set_active(id.as_deref());
                ecs.apply_texture_pack();
                self.shoppers.refresh_pack(ecs);
                self.persist_settings();
            }
            if self.settings.shader_changed {
                self.settings.shader_changed = false;
                let id = self.settings.shader_id();
                crate::core::shader_pack::set_active(id.as_deref());
                self.persist_settings();
                return SceneAction::ShaderChanged;
            }
            if self.settings.menu_requested {
                self.settings.menu_requested = false;
                return SceneAction::Switch("menu".to_string());
            }
        } else if self.mods.open {
            // --- Окно модов: галочки вкл/выкл, статус, подсказка о перезапуске ---
            // Ветка завершает кадр через return, поэтому анимацию окна
            // прокручиваем здесь (иначе панель застревает на старте открытия).
            self.mods.tick(ecs, dt);
            self.mods.tick_hover(ecs, input, window_size, dt);
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                let p = &self.mods.panel;
                let inside = (wx - p.x).abs() <= p.w / 2.0 && (wy - p.y).abs() <= p.h / 2.0;
                if input.mouse_pressed(winit::event::MouseButton::Left) && !inside {
                    self.mods.close(ecs);
                    crate::audio::play("click");
                    return SceneAction::None;
                }
            }
            self.mods
                .handle_input(ecs, text_renderer, device, queue, input, window_size);
            if self.mods.changed {
                self.mods.changed = false;
                crate::scripts::mods::persist_enabled(&self.mods.enabled_ids());
                self.persist_settings();
                // Текстурные слои модов применяются сразу, логика — при входе в мир.
                ecs.apply_texture_pack();
                self.shoppers.refresh_pack(ecs);
                self.mods
                    .refresh_statuses(ecs, text_renderer, device, queue);
            }
            return SceneAction::None;
        }

        // --- Сделка с Питером: диалог подтверждения ---
        if self.peter_deal.is_some() {
            match self.peter_deal_action(input, window_size) {
                Some(true) => {
                    let money = ecs.world.read_resource::<Money>().0;
                    if money >= PETER_DEAL_PRICE {
                        ecs.world.write_resource::<Money>().0 = money - PETER_DEAL_PRICE;
                        crate::scripts::mods::emit(
                            crate::scripts::mods::EVENT_MONEY_CHANGED,
                            &[
                                ("amount", crate::scripts::mods::ModArg::Int((money - PETER_DEAL_PRICE) as i64)),
                                ("delta", crate::scripts::mods::ModArg::Int(-(PETER_DEAL_PRICE as i64))),
                            ],
                            0.0,
                        );
                        self.peter_deal_paid = true;
                        crate::achievements::unlock(
                            crate::achievements::Achievement::GoodbyePeter,
                        );
                        self.close_peter_deal(ecs);
                        crate::audio::play("buy");
                    } else {
                        self.close_peter_deal(ecs);
                        ecs.world.write_resource::<PlacementError>().0 = Some((money, PETER_DEAL_PRICE));
                    }
                }
                Some(false) => {
                    self.close_peter_deal(ecs);
                    crate::audio::play("close");
                }
                None => {}
            }
            return SceneAction::None;
        }

        if self.weather.open {
            // --- Окно погоды: выбор сезона ---
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                let p = &self.weather.panel;
                let inside = (wx - p.x).abs() <= p.w / 2.0 && (wy - p.y).abs() <= p.h / 2.0;
                if input.mouse_pressed(winit::event::MouseButton::Left) && !inside {
                    self.weather.close(ecs);
                    crate::audio::play("click");
                    return SceneAction::None;
                }
            }
            self.weather
                .handle_input(ecs, text_renderer, device, queue, input, window_size);
            if self.weather.season_changed {
                self.weather.season_changed = false;
                *ecs.world.write_resource::<crate::ecs::components::Season>() =
                    self.weather.selected;
                self.refresh_grass_tiles(ecs);
            }
        } else if self.shop.open {
            // --- Диалог подтверждения покупки: каталог не реагирует, пока он открыт ---
            if self.shop.confirming() {
                match self.shop.confirm_action(input, window_size) {
                    Some(crate::ui::shop::ConfirmAction::Buy) => {
                        if let Some((name, price)) = self.shop.pending_purchase() {
                            let money = ecs.world.read_resource::<Money>().0;
                            if money >= price {
                                ecs.world.write_resource::<Money>().0 = money - price;
                                crate::scripts::mods::emit(
                                    crate::scripts::mods::EVENT_MONEY_CHANGED,
                                    &[
                                        (
                                            "amount",
                                            crate::scripts::mods::ModArg::Int(
                                                money as i64 - price as i64,
                                            ),
                                        ),
                                        (
                                            "delta",
                                            crate::scripts::mods::ModArg::Int(-(price as i64)),
                                        ),
                                    ],
                                    0.0,
                                );
                                ecs.world.write_resource::<ShopOwned>().0.push(name);
                                crate::achievements::unlock(
                                    crate::achievements::Achievement::ThanksMark,
                                );
                                crate::audio::play("buy");
                                let items = self.shop_items(ecs);
                                self.shop.refresh(ecs, text_renderer, device, queue, &items);
                                self.shop.close_confirm(ecs);
                            } else {
                                // Денег не хватает: закрываем диалог и показываем
                                // ту же красную подсказку, что и раньше.
                                self.shop.close_confirm(ecs);
                                ecs.world.write_resource::<PlacementError>().0 =
                                    Some((money, price));
                            }
                        }
                    }
                    Some(crate::ui::shop::ConfirmAction::Close) => {
                        self.shop.close_confirm(ecs);
                        crate::audio::play("close");
                    }
                    None => {}
                }
                return SceneAction::None;
            }

            // --- Магазин открыт: скролл + клики по каталогу ---
            let items = self.shop_items(ecs);
            let prev_scroll = self.shop.scroll_offset;
            self.shop.scroll_input(input, items.len(), window_size);
            if (self.shop.scroll_offset - prev_scroll).abs() > 0.001 {
                self.shop.refresh(ecs, text_renderer, device, queue, &items);
            }
            let shop_names = crate::data::shop_item_names();
            if !self.shop.thumb_dragging {
                if let Some(idx) = self.shop.row_clicked(input, window_size) {
                    if let Some(name) = shop_names.get(idx) {
                        let owned = ecs
                            .world
                            .read_resource::<ShopOwned>()
                            .0
                            .iter()
                            .any(|o| o == name);
                        if !owned {
                            let price = crate::data::object_price(name, &self.config);
                            self.shop
                                .open_confirm(ecs, text_renderer, device, queue, name, price);
                            crate::audio::play("click");
                        }
                    }
                    return SceneAction::None;
                }
            }
            // Закрытие по клику вне панели магазина
            if let Some((mx, my)) = input.cursor() {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                let p = &self.shop.panel;
                let inside = (wx - p.x).abs() <= p.w / 2.0 && (wy - p.y).abs() <= p.h / 2.0;
                if input.mouse_pressed(winit::event::MouseButton::Left) && !inside {
                    self.shop.close(ecs);
                    crate::audio::play("click");
                    return SceneAction::None;
                }
            }
        } else {
            let cursor = self.cursor_entity.unwrap();
            let icon_mode = self.icon_mode.unwrap();
            let icons_slot_cursor = self.icons_slot_cursor.unwrap();

            // Основной игровой ввод: курсор, размещение/удаление/взаимодействие
            let result = crate::input::do_input(
                input,
                ecs,
                &mut self.slots,
                self.act_slot,
                self.mode,
                self.map_size,
                self.zoom_step,
                window_size,
                cursor,
                icon_mode,
                icons_slot_cursor,
                ui_block,
                self.camera_offset_x,
                self.camera_offset_y,
                self.bottom_dy,
            );
            self.act_slot = result.0;
            self.mode = result.1;
            self.map_size = result.2;
            let show_ilm = result.3;
            let switch_level = result.4;

            // --- Inv button (toggle inventory) ---
            if !ui_block && input.mouse_pressed(winit::event::MouseButton::Left) {
                if let Some((mx, my)) = input.cursor() {
                    let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                    if (wx - INV_BTN_X).abs() < TILE_HALF
                        && (wy - (SLOT_BAR_Y + self.bottom_dy)).abs() < TILE_HALF
                    {
                        if self.inventory.open {
                            self.inventory.exit(ecs);
                            crate::audio::play("close");
                        } else {
                            self.inventory.enter(ecs, device, queue);
                            crate::audio::play("open");
                        }
                    }
                }
            }

            // --- Toggle active/not active ---
            if !ui_block && input.mouse_pressed(winit::event::MouseButton::Left) && !self.inventory.mode {
                if let Some((mx, my)) = input.cursor() {
                    let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                    // Кнопка "открыт/закрыт": переключает доступность магазина для покупателей
                    if (wx - ACTIVE_X).abs() < TILE_HALF
                        && (wy - (SLOT_BAR_Y + self.bottom_dy)).abs() < TILE_HALF
                    {
                        self.active = !self.active;
                        let tex = if self.active {
                            TEX_ACTIVE
                        } else {
                            TEX_NO_ACTIVE
                        };
                        if let Some(entity) = self.active_entity {
                            ecs.update_sprite_texture(entity, tex);
                        }
                        self.shoppers.set_active(self.active);
                        crate::audio::play("bell");
                    }
                    // --- Клик по mode ---
                    if (wx - ICON_MODE_X).abs() < TILE_HALF
                        && (wy - (SLOT_BAR_Y + self.bottom_dy)).abs() < TILE_HALF
                    {
                        let cursor = self.cursor_entity.unwrap();
                        let icon_mode = self.icon_mode.unwrap();
                        self.mode =
                            crate::input::interact::cycle_mode(self.mode, ecs, cursor, icon_mode);
                    }
                }
            }

            // --- Switch level / Peter deal ---
            // Клик по спуску/выходу подвала: переключение между магазином и подвалом
            if switch_level == 2 {
                let new_level = if self.current_level == 0 { -1 } else { 0 };
                crate::audio::play("stair");
                self.load_level(ecs, text_renderer, device, queue, new_level, false);
                return SceneAction::None;
            }
            if switch_level == 3 && !self.peter_deal_paid && self.peter_deal.is_none() {
                self.open_peter_deal(ecs, text_renderer, device, queue);
                crate::audio::play("click");
                return SceneAction::None;
            }

            // Пасхалка: всплывающая надпись после установки магазина (с cooldown)
            if show_ilm && self.ilm_cooldown <= 0.0 && self.ilm_entity.is_none() {
                let ent = text_renderer.add_text(
                    ecs,
                    device,
                    queue,
                    "Minecraft",
                    48.0,
                    0.0,
                    -3.0 + self.bottom_dy,
                    2.0,
                    1.0,
                    WHITE,
                );
                self.ilm_entity = Some(ent);
                self.ilm_timer = 2.0;
                self.ilm_cooldown = 5.0;
            }

            self.handle_inventory_input(ecs, input, window_size, device, queue);
        }

        // --- Всплывающие подсказки (работают во всех режимах) ---
        // Не хватает денег: PlacementError содержит (деньги, цена).
        let placement_err = ecs.world.read_resource::<PlacementError>().0;
        if let Some((money, price)) = placement_err {
            ecs.world.write_resource::<PlacementError>().0 = None;
            if self.no_money_entity.is_none() {
                let msg = crate::i18n::tr("not_enough_money_detail")
                    .replacen("{}", &money.to_string(), 1)
                    .replacen("{}", &price.to_string(), 1);
                let ent = text_renderer.add_text(
                    ecs,
                    device,
                    queue,
                    &msg,
                    40.0,
                    0.0,
                    -3.0 + self.bottom_dy,
                    8.0,
                    1.0,
                    RED,
                );
                self.no_money_entity = Some(ent);
                self.no_money_timer = 2.0;
            }
        }
        // Светящийся предмет не куплен: ShopDenied выставляется при попытке
        // поставить объект, доступ к которому покупается в магазине.
        let shop_denied = ecs.world.read_resource::<ShopDenied>().0;
        if shop_denied {
            ecs.world.write_resource::<ShopDenied>().0 = false;
            if self.no_money_entity.is_none() {
                let ent = text_renderer.add_text(
                    ecs,
                    device,
                    queue,
                    crate::i18n::tr("buy_in_shop"),
                    40.0,
                    0.0,
                    -3.0,
                    8.0,
                    1.0,
                    RED,
                );
                self.no_money_entity = Some(ent);
                self.no_money_timer = 2.0;
            }
        }

        // Команда консоли "set time": переводим часы на запрошенное время.
        if let Some((hours, minutes)) = ecs
            .world
            .write_resource::<crate::ecs::components::SetTimeRequest>()
            .0
            .take()
        {
            self.day_night.set_time(hours, minutes, &self.config);
        }

        // Прогресс дня/ночи и события модов
        if !paused {
            self.day_night.tick(dt);
            let night = self.day_night.is_night(&self.config);
            if night != self.was_night {
                self.was_night = night;
                let event = if night {
                    crate::scripts::mods::EVENT_NIGHT_START
                } else {
                    crate::scripts::mods::EVENT_DAY_START
                };
                crate::scripts::mods::emit(event, &[], dt);
            }
            crate::scripts::mods::emit(crate::scripts::mods::EVENT_TICK, &[], dt);
        }

        self.update_camera(input, window_size, dt);

        // --- Погодные частицы (снег/дождь) и музыка по текущему сезону ---
        if !paused {
            let season = *ecs.world.read_resource::<crate::ecs::components::Season>();
            if self.music_season != Some(season) {
                self.music_season = Some(season);
                crate::audio::play_music(season.music_track());
            }
            self.weather_fx.tick(ecs, device, queue, season, dt);
        }

        // --- Обновление всех объектов по компонентам ---
        if !paused {
            // Пока игрок в подвале, магазин остаётся в LevelState и продолжает
            // работать: коробки пополняются, покупатели платят за еду.
            if self.current_level == -1 {
                if let Some(state) = self.level_states.get_mut(&0) {
                    let income =
                        self.background_shop
                            .tick(state, self.active, &self.config, dt);
                    if income > 0 {
                        let mut money = ecs.world.write_resource::<Money>();
                        money.0 = money.0.saturating_add(income);
                        crate::achievements::unlock(
                            crate::achievements::Achievement::SteadyIncome,
                        );
                    }
                }
            }
            // Периодическая регенерация еды в ящиках (box)
            self.food_timer += dt;
            if self.food_timer >= self.config.food_regen_tick {
                self.food_timer -= self.config.food_regen_tick;
                let amount = self.config.food_regen_amount;
                let mut adds = Vec::new();
                {
                    let tags = ecs.world.read_storage::<ObjectTag>();
                    let mut foods = ecs.world.write_storage::<FoodStorage>();
                    let groups = ecs.world.read_storage::<crate::GroupComponent>();
                    for (tag, storage, group) in (&tags, &mut foods, &groups).join() {
                        if tag.name == "box" && storage.food_count < storage.max_food {
                            storage.food_count += amount;
                            adds.push(group.group_id);
                        }
                    }
                }
                ecs.update_object_textures();
                ecs.pending_food_adds.extend(adds);
            }
            // Обрабатываем накопленные эффекты появления еды (ящики и стеллажи)
            self.drain_food_fx(ecs);
            self.update_food_fx(ecs, dt);
            for event in std::mem::take(&mut ecs.pending_placement_fx) {
                self.particles.burst(ecs, event);
            }
            self.particles.tick(dt as f32);
            self.particles.sync(ecs, device, queue);
            ecs.update_fence_textures();
            // Дверь магазина реагирует на покупателей: открывается, когда
            // кто-то подошёл, и закрывается, когда ушёл.
            crate::data::door::tick_door(ecs, dt);
        }
        // Покупатель под курсором (по мировым координатам мыши, ближайший живой).
        let npc_hover = if !paused && !ui_block {
            input.cursor().and_then(|(mx, my)| {
                let (wx, wy) = crate::core::util::ndc_to_world(
                    mx,
                    my,
                    window_size,
                    self.map_size,
                    self.camera_offset_x,
                    self.camera_offset_y,
                );
                self.shoppers.hit_test(wx, wy)
            })
        } else {
            None
        };
        let npc_thought = npc_hover.map(|hover| {
            let thought = hover.thought();
            ThoughtBubble {
                label: crate::i18n::tr(thought.text_key).to_string(),
                icon: thought.icon,
                world_pos: hover.pos,
                map_size: self.map_size,
                ui_scale: self.ui_scale,
                camera: (self.camera_offset_x, self.camera_offset_y),
                window_size,
            }
        });
        self.hud
            .update_npc_thought(ecs, text_renderer, device, queue, npc_thought);

        // Определяем объект под курсором для подсказки о запасах еды.
        // Мысль покупателя приоритетнее подсказки объекта.
        let cursor_pos = self.cursor_entity.map(|e| ecs.get_transform_position(e));
        let hovered_object = if npc_hover.is_some() {
            None
        } else {
            cursor_pos.and_then(|(cx, cy)| {
                let gx = cx as i32;
                let gy = cy as i32;
                if let Some(gid) = ecs.find_group_at_position(gx, gy) {
                    let groups = ecs.world.read_resource::<crate::GroupInfoResource>();
                    if let Some(info) = groups.groups.get(&gid) {
                        if let Some(first) = info.entities.first() {
                            let foods = ecs.world.read_storage::<FoodStorage>();
                            let tags = ecs.world.read_storage::<ObjectTag>();
                            if let Some(f) = foods.get(*first) {
                                let name = tags
                                    .get(*first)
                                    .map(|t| t.name.clone())
                                    .unwrap_or_else(|| crate::i18n::tr("object").to_string());
                                return Some((f.food_count, f.max_food, name));
                            }
                        }
                    }
                }
                None
            })
        };
        self.hud
            .update_hover(ecs, text_renderer, device, queue, hovered_object);

        // --- Tooltip для ячеек инвентаря ---
        let slot_tooltip = if self.inventory.mode {
            // Ищем предмет под курсором в сетке инвентаря
            input.cursor().and_then(|(mx, my)| {
                let (wx, wy) = crate::ui::system::ndc_to_ui(mx, my, window_size);
                let col = (wx - SLOT_BAR_X + TILE_HALF) as i32;
                let row = (wy - (INVENTORY_BASE_Y + self.bottom_dy) + TILE_HALF) as i32;
                if col >= 0 && col < INVENTORY_COLS && row >= 0 && row < INVENTORY_ROWS {
                    let item_idx = crate::core::util::inventory_index(row, col) as usize;
                    let items = self.inventory.items();
                    if item_idx < items.len() {
                        let name = items[item_idx];
                        let price = crate::data::object_price(name, &self.config);
                        Some((
                            name.to_string(),
                            price,
                            SLOT_BAR_X + col as f32,
                            INVENTORY_BASE_Y + row as f32 - 0.55 + self.bottom_dy,
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
        } else {
            None
        };
        self.hud
            .update_slot_tooltip(ecs, text_renderer, device, queue, slot_tooltip);

        // --- Статистика (еда / деньги) ---
        let total_food = ecs.world.read_resource::<TotalFood>().0;
        let money = ecs.world.read_resource::<Money>().0;
        self.hud
            .update_stats(ecs, text_renderer, device, queue, total_food, money);

        // --- Время на часах ---
        let time_str = self.day_night.time_string(&self.config);
        self.hud
            .update_time(ecs, text_renderer, device, queue, &time_str, dt);

        // Управление таймером пасхалки "Minecraft"
        if self.ilm_cooldown > 0.0 {
            self.ilm_cooldown -= dt;
        }
        if let Some(ent) = self.ilm_entity {
            self.ilm_timer -= dt;
            if self.ilm_timer <= 0.0 {
                ecs.delete_entity(ent);
                self.ilm_entity = None;
            }
        }

        // Управление таймером красной подсказки «не хватает денег»
        if let Some(ent) = self.no_money_entity {
            self.no_money_timer -= dt;
            if self.no_money_timer <= 0.0 {
                ecs.delete_entity(ent);
                self.no_money_entity = None;
            }
        }

        // --- Shopper NPCs и анимации спрайтов (замирают на паузе) ---
        if !paused {
            let is_night = self.day_night.is_night(&self.config);
            self.shoppers.tick(
                ecs,
                dt,
                &self.npc_walkable,
                self.active,
                &self.config,
                self.npc_script.as_ref(),
                self.peter_deal_paid,
                is_night,
            );
            self.update_animations(ecs, dt);
        }

        // --- UI-анимации: пульсы счётчиков, фейды подсказок, поп инвентаря ---
        self.hud.tick(ecs, dt);
        self.inventory.tick(ecs, dt);
        self.shop.tick(ecs, dt);
        self.weather.tick(ecs, dt);
        self.settings.tick(ecs, dt);
        self.mods.tick(ecs, dt);

        // --- Пульс активного слота и иконки режима при их смене ---
        self.update_slot_mode_pulse(ecs, dt);

        SceneAction::None
    }

    fn sprites(
        &self,
        ecs: &crate::EcsAdapter,
        visible_bounds: Option<(f32, f32, f32, f32)>,
    ) -> (
        Vec<crate::SpriteRenderData>,
        Vec<crate::SpriteRenderData>,
        Vec<crate::SpriteRenderData>,
        Vec<crate::SpriteRenderData>,
        Vec<crate::SpriteRenderData>,
        Vec<crate::SpriteRenderData>,
        Vec<crate::SpriteRenderData>,
        Vec<crate::SpriteRenderData>,
    ) {
        // Отдаём слои рендера с отсечением по видимой области
        ecs.get_sprites_by_layer(visible_bounds)
    }

    fn map_size(&self) -> f32 {
        self.map_size
    }

    fn ui_size(&self) -> f32 {
        self.ui_scale
    }

    fn ui_blur_z(&self) -> Option<f32> {
        if self.settings.is_visible() || self.mods.is_visible() {
            Some(Z_UI_MODAL_PANEL)
        } else if self.peter_deal.is_some() {
            Some(Z_UI_DIALOG_DIM)
        } else {
            None
        }
    }

    fn ui_top_offset(&self) -> f32 {
        self.top_dy
    }

    fn camera_offset(&self) -> (f32, f32) {
        (self.camera_offset_x, self.camera_offset_y)
    }

    /// Коэффициент затенения для шейдера (ночь затемняет мир)
    fn night_factor(&self) -> f32 {
        self.day_night
            .factor_for_level(&self.config, self.current_level)
    }

    fn lights(&self, ecs: &crate::EcsAdapter) -> Vec<crate::core::buffers::LightData> {
        if !ecs
            .world
            .read_resource::<crate::ecs::components::PowerOn>()
            .0
        {
            return Vec::new();
        }
        let transforms = ecs
            .world
            .read_storage::<crate::ecs::components::Transform>();
        let lights = ecs
            .world
            .read_storage::<crate::ecs::components::PointLight>();

        (&transforms, &lights)
            .join()
            .take(crate::core::constants::MAX_LIGHTS)
            .map(|(t, l)| crate::core::buffers::LightData {
                position: [t.position[0], t.position[1], t.position[2], 0.0],
                color: [l.color[0], l.color[1], l.color[2], l.intensity],
                radius: l.radius,
                _padding: [0.0; 7],
            })
            .collect()
    }
}

impl GameScene {
    fn open_peter_deal(
        &mut self,
        ecs: &mut crate::EcsAdapter,
        tr: &mut crate::ui::text_renderer::TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        self.close_peter_deal(ecs);
        let dim = ecs.add_ui_sized(0.0, 0.0, 24.0, 16.0, "assets/tex/dev_tools/black.png", device, queue);
        ecs.update_sprite_alpha(dim, 0.35);
        ecs.update_transform_z(dim, Z_UI_DIALOG_DIM);

        let panel = ecs.add_ui_sized(0.0, 0.0, 7.2, 3.8, "assets/tex/ui/confirm_panel.png", device, queue);
        ecs.update_transform_z(panel, Z_UI_DIALOG);

        let title = tr.add_text(ecs, device, queue, crate::i18n::tr("peter_deal_title"), 48.0, 0.0, 1.25, 4.5, 2.0, GOLD);
        ecs.update_transform_z(title, Z_UI_DIALOG_TEXT);
        let body = tr.add_text(
            ecs, device, queue,
            crate::i18n::tr("peter_deal_body"),
            30.0, 0.0, 0.45, 6.2, 1.4, WHITE,
        );
        ecs.update_transform_z(body, Z_UI_DIALOG_TEXT);
        let price = tr.add_text(
            ecs, device, queue,
            crate::i18n::tr("peter_deal_hint"),
            40.0, 0.0, -0.05, 6.4, 1.2, WHITE,
        );
        ecs.update_transform_z(price, Z_UI_DIALOG_TEXT);

        let buy_bg = ecs.add_ui_sized(-1.5, -1.2, 2.2, 0.8, "assets/tex/dev_tools/black.png", device, queue);
        ecs.update_sprite_alpha(buy_bg, 0.9);
        ecs.update_transform_z(buy_bg, Z_UI_DIALOG + 0.0004);
        let buy_label = tr.add_text(ecs, device, queue, crate::i18n::tr("pay_300"), 38.0, -1.5, -1.2, 1.8, 1.4, GREEN);
        ecs.update_transform_z(buy_label, Z_UI_DIALOG_TEXT);

        let close_bg = ecs.add_ui_sized(1.5, -1.2, 2.2, 0.8, "assets/tex/dev_tools/black.png", device, queue);
        ecs.update_sprite_alpha(close_bg, 0.9);
        ecs.update_transform_z(close_bg, Z_UI_DIALOG + 0.0004);
        let close_label = tr.add_text(ecs, device, queue, crate::i18n::tr("no"), 38.0, 1.5, -1.2, 1.2, 1.4, WHITE);
        ecs.update_transform_z(close_label, Z_UI_DIALOG_TEXT);

        self.peter_deal = Some(PeterDealDialog {
            dim, panel, title, body, price, buy_bg, buy_label, close_bg, close_label,
        });
    }

    fn close_peter_deal(&mut self, ecs: &mut crate::EcsAdapter) {
        let Some(d) = self.peter_deal.take() else { return; };
        for e in [d.dim, d.panel, d.title, d.body, d.price, d.buy_bg, d.buy_label, d.close_bg, d.close_label] {
            ecs.delete_entity(e);
        }
    }

    fn peter_deal_action(&self, input: &dyn InputSource, window_size: (f32, f32)) -> Option<bool> {
        self.peter_deal.as_ref()?;
        if is_clicked(input, window_size, -1.5, -1.2, 1.1, 0.4) {
            return Some(true);
        }
        if is_clicked(input, window_size, 1.5, -1.2, 1.1, 0.4) {
            return Some(false);
        }
        if input.mouse_pressed(winit::event::MouseButton::Left) {
            let (mx, my) = input.cursor()?;
            let (wx, wy) = ndc_to_ui(mx, my, window_size);
            if !is_inside(wx, wy, 0.0, 0.0, 3.6, 1.9) {
                return Some(false);
            }
        }
        None
    }
}
