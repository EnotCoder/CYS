// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Компоненты и ресурсы ECS: Transform, SpriteComponent, GroupComponent,
//  Rotation, ObjectTag, FoodStorage, FenceComponent; ресурсы мира
//  GroupInfoResource, TotalFood, Money, BusyCassas, BusySpots, BasementPlaced, PowerOn.
// ========================================================================

use cys_engine::ecs::{ObjectOrigin, ObjectRules};
use specs::{Component, VecStorage};
use std::collections::{HashMap, HashSet};

pub use cys_engine::ecs::components::{SpriteComponent, Transform};

// GroupComponent
// Привязка сущности к группе: один многоклеточный объект (стол, ковёр)
// состоит из нескольких сущностей с одинаковым group_id.
#[derive(Debug)]
pub struct GroupComponent {
    pub group_id: u32,
}

impl Component for GroupComponent {
    type Storage = VecStorage<Self>;
}

// GroupInfo
// Ресурс-реестр всех групп объектов: хранит сущности и размеры группы,
// чтобы можно было искать объекты по позиции и удалять их целиком.
#[derive(Debug, Clone)]
pub struct GroupInfoResource {
    pub groups: HashMap<u32, GroupInfo>,
}

#[derive(Debug, Clone)]
pub struct GroupInfo {
    pub entities: Vec<specs::Entity>,
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub pos_x: i32,
    pub pos_y: i32,
    pub is_carpet: bool,
    pub is_light: bool,
    pub origin: ObjectOrigin,
    pub rules: ObjectRules,
}

// Углы поворота сущности вокруг осей (опциональный компонент).
#[derive(Debug)]
pub struct Rotation {
    pub rotation: [f32; 3],
}

impl Component for Rotation {
    type Storage = VecStorage<Self>;
}

// ========================================================================
//  Система компонентов объектов — каждое свойство = отдельный компонент
// ========================================================================

/// Маркер с именем объекта (box, table, rack...)
/// Позволяет отличить тип объекта по компоненту, а не по пути к текстуре.
#[derive(Debug, Clone)]
pub struct ObjectTag {
    pub name: String,
}

impl Component for ObjectTag {
    type Storage = VecStorage<Self>;
}

/// Хранилище еды (для box)
/// Счётчик заполненности: используется для смены текстуры/вместимости.
#[derive(Debug)]
pub struct FoodStorage {
    pub food_count: i32,
    pub max_food: i32,
}

impl Component for FoodStorage {
    type Storage = VecStorage<Self>;
}

// Глобальная сумма еды на всех складах (ресурс мира).
pub struct TotalFood(pub i32);

/// Деньги игрока
/// Глобальный ресурс мира, доступный любой системе.
pub struct Money(pub i32);

/// Запрос на установку игрового времени из консоли: (часы, минуты).
/// Консоль записывает сюда значение, сцена применяет его к DayNightCycle
/// и сбрасывает обратно в None.
pub struct SetTimeRequest(pub Option<(u8, u8)>);

/// Ошибка размещения объекта: если игрок попытался поставить объект,
/// но не хватило денег, сюда записывается (текущие деньги, цена объекта).
/// Сцена читает ресурс за кадр и показывает красную подсказку.
pub struct PlacementError(pub Option<(i32, i32)>);

/// Какие «необычные» (светящиеся) предметы куплены в текущем мире.
/// Хранится в сохранении мира; размещать такие объекты можно только
/// после покупки доступа в магазине.
pub struct ShopOwned(pub Vec<String>);

/// Флаг: игрок попытался поставить светящийся предмет, не купив доступ.
/// Сцена показывает красную подсказку «Buy this in the Shop».
pub struct ShopDenied(pub bool);

/// Ресурс: какие кассы заняты (по позициям)
/// Множество клеток, на которых уже установлены кассы, — запрет повторной установки.
pub struct BusyCassas(pub HashSet<(i32, i32)>);

/// Ресурс: какие дополнительные места заняты (аркадные автоматы, лавки мороженого).
pub struct BusySpots(pub HashSet<(i32, i32)>);

/// Ресурс: установлен ли подвал (максимум 1 на магазин)
pub struct BasementPlaced(pub bool);

/// Питание здания: при `false` все источники света гаснут, в том числе в подвале.
pub struct PowerOn(pub bool);

/// Маркер для забора — текстура зависит от соседей
/// Имя определяет вариант забора; итоговый кадр выбирается по соседним
/// заборам (см. update_fence_textures), а не по атласу.
#[derive(Debug)]
pub struct FenceComponent {
    pub name: String,
}

impl Component for FenceComponent {
    type Storage = VecStorage<Self>;
}

/// Состояние анимации двери магазина. Цикл: Closed -> Opening -> Open ->
/// Closing -> Closed. Пока дверь не меняет состояние, покупатель не может
/// заставить её открыться.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorState {
    Closed,
    Opening,
    Open,
    Closing,
}

/// Прогресс анимации двери магазина (ресурс мира).
/// Дверь — не объект, а четыре тайла карты, поэтому состояние живёт здесь,
/// а на спрайты тайлов его отражает update_door_textures.
/// `step` — сколько шагов анимации уже отыграно (0 = закрыта, 3 = открыта),
/// `timer` — время в текущем шаге, сек.
#[derive(Debug)]
pub struct DoorProgress {
    pub state: DoorState,
    pub step: i32,
    pub timer: f64,
}

impl DoorProgress {
    pub fn new() -> Self {
        Self {
            state: DoorState::Closed,
            step: 0,
            timer: 0.0,
        }
    }
}

impl Default for DoorProgress {
    fn default() -> Self {
        Self::new()
    }
}

/// Маркер покупателя. Нужен, чтобы дверь могла реагировать на приход
/// NPC: дверь открывается, если рядом с проёмом стоит покупатель.
/// Работает одинаково для ShopperNpc и для покупателей конкурента.
#[derive(Debug)]
pub struct ShopperTag;

impl Component for ShopperTag {
    type Storage = VecStorage<Self>;
}

/// Текущий сезон (погода): определяет текстуру готовой карты.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Season {
    Summer,
    Spring,
    Autumn,
    Winter,
}

impl Season {
    pub fn grass_texture(&self) -> &'static str {
        match self {
            Season::Summer => "assets/tex/map/grass.png",
            Season::Spring => "assets/tex/map/spring_grass.png",
            Season::Autumn => "assets/tex/map/autumn_grass.png",
            Season::Winter => "assets/tex/map/winter_grass.png",
        }
    }

    /// Готовое изображение карты на 16 px/клетку для текущего сезона.
    pub fn map_texture(&self) -> &'static str {
        match self {
            Season::Summer => "assets/map/map.png",
            Season::Spring => "assets/map/spring_map.png",
            Season::Autumn => "assets/map/autumn_map.png",
            Season::Winter => "assets/map/winter_map.png",
        }
    }

    pub fn all() -> &'static [Season] {
        &[
            Season::Spring,
            Season::Summer,
            Season::Autumn,
            Season::Winter,
        ]
    }

    /// Имя фонового трека сезона в assets/sounds (без расширения).
    pub fn music_track(&self) -> &'static str {
        match self {
            Season::Spring => "music_spring",
            Season::Summer => "music_summer",
            Season::Autumn => "music_autumn",
            Season::Winter => "music_winter",
        }
    }
}

impl Default for Season {
    fn default() -> Self {
        Season::Winter
    }
}

/// Источник света для динамического освещения.
/// color: RGB, intensity: яркость, radius: радиус затухания.
#[derive(Debug, Clone, Copy)]
pub struct PointLight {
    pub color: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
}

impl Component for PointLight {
    type Storage = VecStorage<Self>;
}
