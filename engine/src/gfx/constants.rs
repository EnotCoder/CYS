// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  Все константы игры в одном месте — никаких магических чисел
// ========================================================================

// === World constants ===
pub const WORLD_OFFSET_X: f32 = -26.0;
pub const WORLD_OFFSET_Y: f32 = 14.0;

pub const TILE_HALF: f32 = 0.5;

// === Слои (z) ===
pub const Z_MAP: f32 = 0.0;
pub const Z_CARPET: f32 = 1.0;
pub const Z_LIGHT: f32 = 1.2;
pub const Z_DECOR: f32 = 1.5;
pub const Z_NPC: f32 = 1.8;
pub const Z_CURSOR: f32 = 2.0;
// Погода (снег/дождь) рисуется над декорациями и NPC, но под курсором и UI.
pub const Z_WEATHER: f32 = 1.9;
// Дверь магазина рисуется ПОД покупателями: створка и косяки не должны
// закрывать человека, который стоит перед магазином. Отдельных проходов
// рендера восемь, а по порядку отрисовки нужен слой ниже Z_NPC — это
// Z_DECOR (ковры/свет/декор). Именно Z_DECOR, а не Z_MAP: дверь стоит
// в прозрачном проходе, где альфа проёма смешивается с фоном, тогда как
// непрозрачный проход карты альфу игнорирует и проём открытой двери
// вышел бы чёрным прямоугольником.
pub const Z_DOOR: f32 = Z_DECOR;
/// Длина рампы затухания покупателя у дверного проёма (в клетках).
/// Ровно полтакта — столько между центром соседней клетки и краем проёма,
/// поэтому покупатель начинает гаснуть у самой кромки тротуара и полностью
/// возвращается на полу паркета. Меньше — будет заметный «щелчок» на границе
/// клеток, больше — начнёт гаснуть прямо посреди тротуара.
pub const DOOR_FADE_RAMP: f32 = 0.5;
// Полноэкранные затемнения и фон сплэша: ниже панелей, но выше мира/курсора.
pub const Z_UI_BACKDROP: f32 = 2.990;
// Базовый интерфейс: сетка инвентаря, иконки HUD и прочие элементы мира.
pub const Z_UI: f32 = 3.0;
// Слоты хотбара рисуются над базовыми панелями и сеткой инвентаря
pub const Z_UI_HOTBAR: f32 = 3.002;
// Рамка выбора активного слота — поверх самих слотов хотбара
pub const Z_UI_HOTBAR_CURSOR: f32 = 3.003;
// Подсказки (hover/tooltip): поверх инвентаря и хотбара, но ниже панелей
// (магазин, погода, диалоги) и модальных окон Settings/Mods.
pub const Z_UI_TOOLTIP_BG: f32 = 3.0035;
pub const Z_UI_TOOLTIP_TEXT: f32 = 3.0036;
// Облачко мысли над покупателем: под подсказками инвентаря и окнами.
pub const Z_UI_THOUGHT_BG: f32 = 3.0034;
pub const Z_UI_THOUGHT_ICON: f32 = 3.0035;
pub const Z_UI_THOUGHT_TEXT: f32 = 3.0036;
// Подложки окон и панелей: выше базового UI, но под своими элементами.
pub const Z_UI_PANEL: f32 = 3.004;
// Кнопки, чекбоксы, слайдеры и иконки внутри окон — поверх подложки.
pub const Z_UI_CONTROL: f32 = 3.0045;
// Бегунок прокрутки/слайдера — всегда поверх своего жёлоба.
pub const Z_UI_SCROLL_THUMB: f32 = 3.0046;
// Тексты UI всегда поверх панелей/инвентаря (панели живут на Z_UI_PANEL),
// иначе при пересоздании текста порядок может оказаться позади панели.
pub const Z_UI_TEXT: f32 = 3.005;
// Диалоги поверх обычных окон (Питер/подтверждения), но ниже Settings/Mods.
pub const Z_UI_DIALOG_DIM: f32 = 3.006;
pub const Z_UI_DIALOG: f32 = 3.007;
pub const Z_UI_DIALOG_TEXT: f32 = 3.008;
// Модальные окна верхнего уровня (Settings/Mods) — выше всех остальных окон.
pub const Z_UI_MODAL_PANEL: f32 = 3.020;
pub const Z_UI_MODAL_CONTROL: f32 = 3.021;
pub const Z_UI_MODAL_SCROLL_THUMB: f32 = 3.0215;
pub const Z_UI_MODAL_TEXT: f32 = 3.022;
// Уведомления о достижениях — поверх любых открытых окон и модальных панелей.
pub const Z_UI_TOAST_BG: f32 = 3.030;
pub const Z_UI_TOAST_TEXT: f32 = 3.031;

// Кнопка «В меню» на экране банкротства (координаты UI, мировые единицы).
pub const BANKRUPT_BTN_X: f32 = 0.0;
pub const BANKRUPT_BTN_Y: f32 = -1.0;
pub const BANKRUPT_BTN_HALF_W: f32 = 2.0;
pub const BANKRUPT_BTN_HALF_H: f32 = 0.5;

// === Шейдер ===
// Точное 2/9 (а не округлённое 0.223): при 16:9 и шаге зума 0.1 клетка
// ложится в целое число пикселей на 720p/1080p/1440p/2160p, поэтому
// nearest-фильтр не даёт неровных полос 4/5 px на границах тайлов.
pub const SHADER_SCALE: f32 = 2.0 / 9.0;

// === Опорные габариты UI (мировые единицы от центра экрана) ===
// По ним ui_fit_scale() подбирает масштаб так, чтобы интерфейс целиком —
// и по ширине, и по высоте — помещался на экране при любом соотношении
// сторон. Игра: кнопка консоли и слоты слева (-8.9), HUD и иконки режимов
// справа (+8.6), HUD сверху (+4.35), хотбар снизу (-4.5).
pub const GAME_UI_HALF_W: f32 = 9.0;
pub const GAME_UI_HALF_H: f32 = 4.5;
// Меню: заголовки/логотип сверху (+4.3), кнопки и «Назад» снизу (-3.6).
pub const MENU_UI_HALF_W: f32 = 3.6;
pub const MENU_UI_HALF_H: f32 = 4.4;
// Нижняя граница масштаба UI: защита от вырожденных (почти нулевых) окон.
pub const UI_MIN_SCALE: f32 = 0.20;

// === Зум ===
pub const ZOOM_MIN: f32 = 0.4;
pub const ZOOM_MAX: f32 = 0.8;
/// Подвал меньше магазина: камера стоит по центру его карты, зум отключён.
pub const BASEMENT_ZOOM: f32 = ZOOM_MIN * 1.5;
pub const BASEMENT_CAM_X: f32 = -16.5;
pub const BASEMENT_CAM_Y: f32 = 6.5;
pub const BASEMENT_LAMP_X: i32 = -17;
pub const BASEMENT_LAMP_Y: i32 = 6;

// === Камера ===
pub const CAMERA_SPEED: f32 = 5.0;
pub const CAMERA_MAP_MIN_X: f32 = -26.0;
pub const CAMERA_MAP_MAX_X: f32 = 18.0;
pub const CAMERA_MAP_MIN_Y: f32 = -13.0;
pub const CAMERA_MAP_MAX_Y: f32 = 13.0;

// === NPC ===
/// Масштаб спрайта покупателя (движение/анимация — в scripts/config.lua)
pub const NPC_SCALE: f32 = 1.5;
/// Половина стороны хитбокса покупателя в мировых координатах.
pub const NPC_HIT_HALF: f32 = NPC_SCALE * 0.5;

// === Текстовые текстуры игрока ===
pub const TEX_PLAYER_IDLE: &str = "assets/tex/characters/player/player.png";
pub const TEX_PLAYER_WALK_1: &str = "assets/tex/characters/player/player_walk_1.png";
pub const TEX_PLAYER_WALK_2: &str = "assets/tex/characters/player/player_walk_2.png";

pub const TEX_BOB_IDLE: &str = "assets/tex/characters/bob/bob.png";
pub const TEX_BOB_WALK_1: &str = "assets/tex/characters/bob/bob_walk_1.png";
pub const TEX_BOB_WALK_2: &str = "assets/tex/characters/bob/bob_walk_2.png";

pub const TEX_SASHA_IDLE: &str = "assets/tex/characters/sasha/sasha.png";
pub const TEX_SASHA_WALK_1: &str = "assets/tex/characters/sasha/sasha_walk_1.png";
pub const TEX_SASHA_WALK_2: &str = "assets/tex/characters/sasha/sasha_walk_2.png";

pub const TEX_ALICE_IDLE: &str = "assets/tex/characters/alice/alice.png";
pub const TEX_ALICE_WALK_1: &str = "assets/tex/characters/alice/alice_walk_1.png";
pub const TEX_ALICE_WALK_2: &str = "assets/tex/characters/alice/alice_walk_2.png";

pub const TEX_KATE_IDLE: &str = "assets/tex/characters/kate/kate.png";
pub const TEX_KATE_WALK_1: &str = "assets/tex/characters/kate/kate_walk_1.png";
pub const TEX_KATE_WALK_2: &str = "assets/tex/characters/kate/kate_walk_2.png";

pub const TEX_PAVEL_IDLE: &str = "assets/tex/characters/pavel/pavel.png";
pub const TEX_PAVEL_WALK_1: &str = "assets/tex/characters/pavel/pavel_walk_1.png";
pub const TEX_PAVEL_WALK_2: &str = "assets/tex/characters/pavel/pavel_walk_2.png";

pub const TEX_MARK_FACE: &str = "assets/tex/characters/mark_salesman/mark_full_face.png";
pub const TEX_MARK_IDLE: &str = "assets/tex/characters/mark_salesman/mark.png";
pub const TEX_MARK_WALK_1: &str = "assets/tex/characters/mark_salesman/mark_walk_1.png";
pub const TEX_MARK_WALK_2: &str = "assets/tex/characters/mark_salesman/mark_walk_2.png";

// === Shopping NPC ===
// (тайминги и экономика покупателя — в scripts/config.lua)

// === Питер (конкурент) ===
// Стоит у синего магазина слева и предлагает выкупить его бизнес.
pub const TEX_PETER: &str = "assets/tex/characters/peter_businessman/peter.png";

// === Мысли покупателей (облачка 16×16) ===
pub const TEX_THINK_RACK: &str = "assets/tex/ui/think_npc/think_rack.png";
pub const TEX_THINK_CASSA: &str = "assets/tex/ui/think_npc/think_cassa.png";
pub const TEX_THINK_CANDY: &str = "assets/tex/ui/think_npc/think_candy.png";
pub const TEX_THINK_PETER_SHOP: &str = "assets/tex/ui/think_npc/think_peter_shop.png";
pub const TEX_THINK_SAD: &str = "assets/tex/ui/think_npc/think_sad.png";
pub const PETER_X: i32 = -16;
pub const PETER_Y: i32 = -7;
/// Точка у двери синего магазина конкурента: сюда уходят "потерянные" покупатели.
pub const RIVAL_SHOP_X: i32 = -20;
pub const RIVAL_SHOP_Y: i32 = -7;
pub const PETER_DEAL_PRICE: i32 = 300;

// === Курсор ===
pub const CURSOR_MOVE_DELAY_MS: u64 = 150;
pub const EPSILON: f32 = 0.01;
// MouseButton теперь из winit::mouse

// === Время кадра ===
/// Верхний предел dt (сек): защита от скачка игрового времени после
/// возвращения приложения из фона (первый кадр после resume).
pub const MAX_FRAME_DT: f64 = 0.1;

// === Окно ===
pub const WINDOW_WIDTH: u32 = 1280;
pub const WINDOW_HEIGHT: u32 = 720;

// === Спрайты/анимация ===
// Доля текселя (не UV!): используется только для кадров многоячеистого
// атласа и переводится в UV через реальный размер текстуры.
pub const TEXEL_EPSILON: f32 = 0.001;

// === Слоты ===
pub const SLOT_COUNT: usize = 5;

// === Слот-бар ===
pub const SLOT_BAR_Y: f32 = -4.0;
pub const SLOT_BAR_X: f32 = -7.4;
// Нижняя кромка хотбара: по ней нижняя группа UI прижимается к краю экрана
// (см. ui_bottom_offset), чтобы на планшетах кнопки не «висели» в центре.
pub const HOTBAR_BOTTOM: f32 = SLOT_BAR_Y - TILE_HALF;
// Начало хотбара: кнопка настроек занимает позицию перед 1-м слотом
pub const HOTBAR_X: f32 = SLOT_BAR_X + 1.0;
pub const ICON_MODE_X: f32 = 7.0;
pub const INV_BTN_X: f32 = HOTBAR_X + SLOT_COUNT as f32;
pub const TEX_INV_BUTTON: &str = "assets/tex/ui/icon_slots/inv.png";

// === Магазин (покупка доступа к объектам) ===
// Каталог строится из ALL_OBJECTS; объекты из SHOP_EXEMPT доступны
// бесплатно, остальные требуют покупки в магазине.
pub const SHOP_EXEMPT: &[&str] = &["box", "sign", "rack", "table", "cassa"];
pub const TEX_SHOP: &str = "assets/tex/ui/shop.png";
// Кнопка магазина — правее кнопки инвентаря на хотбаре.
pub const SHOP_BTN_X: f32 = INV_BTN_X + 1.0;

// Кнопка погоды — 1 клетку правее и 1 клетку выше кнопки режима.
pub const WEATHER_BTN_X: f32 = ICON_MODE_X + 1.0;
pub const WEATHER_BTN_Y: f32 = SLOT_BAR_Y + 1.0;
pub const TEX_WEATHER: &str = "assets/tex/ui/weather.png";

// Подложка кнопок (меню, диалоги, панель настроек).
pub const TEX_BUTTON: &str = "assets/tex/ui/button/main.png";
// Полоса прокрутки: жёлоб и бегунок (список модов).
pub const TEX_SCROLL_TRACK: &str = "assets/tex/ui/scroll/track.png";
pub const TEX_SCROLL_THUMB: &str = "assets/tex/ui/scroll/thumb.png";

// === Текст (цвета, размеры) ===
pub const WHITE: [u8; 3] = [255, 255, 255];
pub const RED: [u8; 3] = [255, 60, 60];
pub const GRAY: [u8; 3] = [200, 200, 200];
pub const GREEN: [u8; 3] = [0, 255, 0];
pub const GOLD: [u8; 3] = [255, 215, 80];
pub const BTN_TEXT_COLOR: [u8; 3] = [220, 220, 220];

// === UI-анимации ===
// Длительность пульса счётчиков/рамок (сек) и скорость фейда подсказок.
pub const UI_PULSE_SECS: f64 = 0.3;
pub const UI_FADE_SPEED: f32 = 6.0;

// === Общие пути ===
pub const TEX_UI_ICON_SLOTS_OBJECT_DIR: &str = "assets/tex/ui/icon_slots/icon_slots_object/";
pub const TEX_UI_ICON_SLOTS_MAP_DIR: &str = "assets/tex/ui/icon_slots/";
pub const TEX_FALLBACK: &str = "assets/tex/dev_tools/null.png";

pub const MAP_FILE: &str = "assets/map/map.png";
pub const BASEMENT_FILE: &str = "assets/map/basement.png";
/// Позиция выхода из подвала внутри его карты (20×16 клеток).
pub const BASEMENT_EXIT_X: i32 = -22;
pub const BASEMENT_EXIT_Y: i32 = 8;

// === Дверь магазина ===
// Токен дверного проёма и клетки, которые он занимает (2x2). Дверь — активный
// объект, в готовой картинке карты её нет, поэтому она ставится отдельно.
// Проём стоит в южном фасаде, ведёт с тротуара на паркетный пол магазина.
pub const DOOR_TOKEN: &str = "E";
pub const DOOR_X_MIN: i32 = -1;
pub const DOOR_X_MAX: i32 = 0;
pub const DOOR_Y_MIN: i32 = -6;
pub const DOOR_Y_MAX: i32 = -5;
/// Линия тротуара перед магазином: по ней приходят и уходят покупатели.
pub const SIDEWALK_Y: i32 = -7;
/// Вход покупателей с улицы: правая кромка карты на линии тротуара.
/// Отсюда покупатель идёт вдоль фасада на запад к двери магазина.
pub const SHOPPER_SPAWN_X: i32 = 25;

/// Текстуры двери по состояниям. Порядок = цикл анимации:
/// закрыта -> открывается (3 шага) -> открыта.
pub const DOOR_TEX_CLOSED: &str = "assets/tex/decor/regular/shop_door/shop_door.png";
pub const DOOR_TEX_OPEN_1: &str = "assets/tex/decor/regular/shop_door/anim/shop_door_anim_1.png";
pub const DOOR_TEX_OPEN_2: &str = "assets/tex/decor/regular/shop_door/anim/shop_door_anim_2.png";
pub const DOOR_TEX_OPEN_3: &str = "assets/tex/decor/regular/shop_door/anim/shop_door_open_3.png";
pub const DOOR_TEX_OPEN: &str = "assets/tex/decor/regular/shop_door/shop_door_open.png";
/// Длительность одного шага анимации (сек) при открытии и закрытии.
pub const DOOR_STEP_OPEN_SECS: f64 = 0.12;
pub const DOOR_STEP_CLOSE_SECS: f64 = 0.10;
/// Радиус, в котором покупатель вызывает открывание двери (в клетках).
pub const DOOR_TRIGGER_RADIUS: f32 = 1.4;
/// Небольшое перекрытие квада двери по X поверх фоновой карты. Квад ровно
/// 2.0 клетки при дробном смещении камеры оставляет по бокам шов в один
/// пиксель — растеризатор не попадает в граничные пиксели. Старые четыре
/// тайла для этого имели масштаб 1.02; один спрайт должен перекрываться
/// так же, хотя логический footprint остаётся ровно 2×2.
pub const DOOR_QUAD_X_SCALE: f32 = 1.02;
/// Совсем небольшой сдвиг квада двери вниз (в клетках). Ноль оставляет
/// видимый шов у верхней перемычки, а старый -0.015 уже давал зазор сверху.
pub const DOOR_QUAD_Y_OFFSET: f32 = -0.004;

// === Электростанция ===
// Клик переключает питание здания: при выключении гаснут все лампы.
pub const POWER_PLANT_TEX_ON: &str = "assets/tex/decor/regular/power_plant/power_plant_on.png";
pub const POWER_PLANT_TEX_OFF: &str = "assets/tex/decor/regular/power_plant/power_plant_off.png";
pub const POWER_PLANT_X_MIN: i32 = 8;
pub const POWER_PLANT_Y_MIN: i32 = 0;
pub const POWER_PLANT_SIZE: [i32; 2] = [3, 2];

// === Инвентарь ===
pub const INVENTORY_BASE_Y: f32 = SLOT_BAR_Y + 1.0;
pub const INVENTORY_ROWS: i32 = 5;
pub const INVENTORY_COLS: i32 = 5;
pub const INV_NONE: i32 = INVENTORY_ROWS * (INVENTORY_COLS - 1);
pub const TAB_TEX: [&str; 6] = [
    "assets/tex/ui/icon_slots/icon_slots_object/regular/box.png",
    "assets/tex/ui/icon_slots/icon_slots_object/carpets/blue_carpet.png",
    "assets/tex/ui/icon_slots/icon_slots_object/walldecor/welcome.png",
    "assets/tex/ui/icon_slots/icon_slots_object/outdoor/tree.png",
    "assets/tex/ui/icon_slots/icon_slots_object/light/lamp.png",
    "assets/tex/ui/icon_slots/icon_slots_object/new_year/new_year_tree.png",
];
// Вкладки листаются страницами по 5 иконок; крайние кнопки-стрелки
// стоят слева от первой и справа от последней вкладки страницы.
pub const TAB_PAGE_SIZE: usize = 5;
pub const TAB_ARROW_LEFT_TEX: &str = "assets/tex/ui/icon_slots/arrow_left.png";
pub const TAB_ARROW_RIGHT_TEX: &str = "assets/tex/ui/icon_slots/arrow_right.png";
pub const TAB_ARROW_DISABLED_ALPHA: f32 = 0.25;
pub const SLOT_CURSOR_TEX: &str = "assets/tex/ui/icon_slots/cursor.png";
pub const INV_REGULAR: &[&str] = &[
    "box",
    "sign",
    "rack",
    "table",
    "cassa",
    "ice_cream",
    "arcade_machine",
    "candies",
    "fence",
    "basement",
];
pub const INV_LIGHT: &[&str] = &["lamp", "big_lamp"];
pub const INV_CARPETS: &[&str] = &[
    "blue_carpet",
    "red_carpet",
    "green_carpet",
    "white_carpet",
    "black_carpet",
    "iron_panel",
    "gold_panel",
    "diamond_panel",
];
pub const INV_WALLDECOR: &[&str] = &["welcome", "fnaf", "watch"];
pub const INV_OUTDOOR: &[&str] = &[
    "street_fence",
    "tree",
    "pink_flower",
    "blue_flower",
    "yellow_flower",
    "red_flower",
    "white_flower",
    "street_ice_cream",
    "trashcan",
    "bench",
];
pub const OUTDOOR_NAMES: [&str; 10] = [
    "street_fence",
    "tree",
    "pink_flower",
    "blue_flower",
    "yellow_flower",
    "red_flower",
    "white_flower",
    "street_ice_cream",
    "trashcan",
    "bench",
];
pub const FLOWER_NAMES: [&str; 5] = [
    "pink_flower",
    "blue_flower",
    "yellow_flower",
    "red_flower",
    "white_flower",
];
pub const INV_TAB_Y: f32 = 2.0;

// === Замок на некупленных предметах инвентаря/магазина ===
pub const TEX_LOCK: &str = "assets/tex/ui/mini_icons/lock.png";
// Размер значка замка и его смещение в правый нижний угол ячейки.
pub const LOCK_SIZE: f32 = 0.7;
pub const LOCK_OFFSET_X: f32 = 0.31;
pub const LOCK_OFFSET_Y: f32 = -0.31;

// === Режимы взаимодействия ===
// Сохраняем старые индексы миров: 0 — взаимодействие, 1 —build, 2 — удаление.
// Режим 3 перемещает камеру и включён по умолчанию.
pub const MODE_INTERACT: i32 = 0;
pub const MODE_BUILD: i32 = 1;
pub const MODE_DELETE: i32 = 2;
pub const MODE_MOVE: i32 = 3;
pub const MODE_COUNT: usize = 4;

// === Текстуры курсора по режимам ===
pub const CURSOR_TEX: [&str; MODE_COUNT] = [
    "assets/tex/ui/cursor/def_cursor.png", // mode 0: interact
    "assets/tex/ui/cursor/cursor.png",     // mode 1: build
    "assets/tex/ui/cursor/del_cursor.png", // mode 2: delete
    "assets/tex/ui/cursor/def_cursor.png", // mode 3: move
];
pub const CURSOR_ERR_TEX: &str = "assets/tex/ui/cursor/err cursor.png";

// === Active toggle ===
/// Позиция спрайта вкл/выкл NPC (левее mode)
pub const ACTIVE_X: f32 = ICON_MODE_X + 1.0;
pub const TEX_ACTIVE: &str = "assets/tex/ui/active/active.png";
pub const TEX_NO_ACTIVE: &str = "assets/tex/ui/active/no_active.png";

// === Кнопка настроек в игре (иконка gear) — перед 1-м слотом хотбара ===
pub const SETTINGS_BTN_X: f32 = SLOT_BAR_X;
pub const SETTINGS_BTN_Y: f32 = SLOT_BAR_Y;
pub const TEX_SETTINGS: &str = "assets/tex/ui/settings.png";

// === Кнопка консоли в игре — левее кнопки настроек ===
pub const CONSOLE_BTN_X: f32 = SLOT_BAR_X - 1.0;
pub const CONSOLE_BTN_Y: f32 = SLOT_BAR_Y;
pub const TEX_CONSOLE_BTN: &str = "assets/tex/ui/console.png";

// === Текстуры иконки режима ===
pub const MODE_ICON_TEX: [&str; MODE_COUNT] = [
    "assets/tex/ui/mode/standart_mode.png",
    "assets/tex/ui/mode/build_mode.png",
    "assets/tex/ui/mode/del_mode.png",
    "assets/tex/ui/mode/move.png",
];

// === Пути к текстурам ковров ===
pub const CARPET_NAMES: [&str; 8] = [
    "blue_carpet",
    "red_carpet",
    "green_carpet",
    "white_carpet",
    "black_carpet",
    "iron_panel",
    "gold_panel",
    "diamond_panel",
];

// === Меню ===
pub const BTN_X: f32 = 0.0;
pub const BTN_Y: f32 = 0.35;
pub const BTN_W: f32 = 2.0;
pub const BTN_H: f32 = 0.72;
// Кнопки идут подряд: Play → Settings → Mods → Achievements → Quit.
pub const MENU_SETTINGS_X: f32 = 0.0;
pub const MENU_SETTINGS_Y: f32 = -0.52;
pub const MENU_SETTINGS_W: f32 = 2.0;
pub const MENU_SETTINGS_H: f32 = 0.72;
pub const MODS_X: f32 = 0.0;
pub const MODS_Y: f32 = -1.39;
pub const MODS_W: f32 = 2.0;
pub const MODS_H: f32 = 0.72;
pub const ACHIEVEMENTS_X: f32 = 0.0;
pub const ACHIEVEMENTS_Y: f32 = -2.26;
pub const ACHIEVEMENTS_W: f32 = 2.0;
pub const ACHIEVEMENTS_H: f32 = 0.72;
pub const QUIT_X: f32 = 0.0;
pub const QUIT_Y: f32 = -3.13;
pub const QUIT_W: f32 = 2.0;
pub const QUIT_H: f32 = 0.72;
pub const MENU_MAP_SIZE: f32 = 0.8;
pub const LOGO_X: f32 = 0.0;
pub const LOGO_Y: f32 = 2.15;
pub const LOGO_W: f32 = 2.5;
pub const LOGO_H: f32 = 2.5;
// Синусоидальное покачивание логотипа в главном меню: амплитуда (в мировых
// единицах UI) и скорость (радианы в секунду).
pub const MENU_LOGO_AMPLITUDE: f32 = 0.15;
pub const MENU_LOGO_SPEED: f32 = 2.0;

// Синусоидальное покачивание панели обучения: амплитуда (в мировых
// единицах UI) и скорость (радианы в секунду).
pub const TUTORIAL_SWAY_AMPLITUDE: f32 = 0.08;
pub const TUTORIAL_SWAY_SPEED: f32 = 1.6;

// === Сплэш-экран (логотип при запуске) ===
// Размер логотипа в мировых единицах UI (квадратная текстура 512x512).
pub const SPLASH_LOGO_W: f32 = 6.0;
pub const SPLASH_LOGO_H: f32 = 6.0;
// Длительности фаз анимации сплэша (секунды): появление / удержание / уход
pub const SPLASH_FADE_IN: f64 = 0.8;
pub const SPLASH_HOLD: f64 = 1.1;
pub const SPLASH_FADE_OUT: f64 = 0.6;
pub const FONT_SIZE_BTN: f32 = 48.0;
pub const FONT_SIZE_LOGO: f32 = 64.0;
pub const FONT_SIZE_TOOLTIP: f32 = 23.0;

// === HUD счётчики в основной игре (мировые координаты UI, центр=(0,0)) ===
pub const HUD_PANEL_X: f32 = 7.8;
pub const HUD_PANEL_Y: f32 = 2.8;
pub const HUD_PANEL_W: f32 = 2.4;
pub const HUD_PANEL_H: f32 = 3.1;
pub const HUD_FOOD_X: f32 = 7.8;
pub const HUD_FOOD_Y: f32 = 3.2;
pub const HUD_MONEY_X: f32 = 7.8;
pub const HUD_MONEY_Y: f32 = 2.6;
pub const HUD_TIME_X: f32 = 7.8;
pub const HUD_TIME_Y: f32 = 1.9;
pub const HUD_FPS_X: f32 = 7.8;
pub const HUD_FPS_Y: f32 = 3.9;
pub const HUD_TEXT_FONT_SIZE: f32 = 28.0;
pub const HUD_TEXT_WIDTH: f32 = 1.8;
pub const HUD_TEXT_OUTLINE: f32 = 2.0;
// Верхняя кромка HUD-панели: по ней верхняя группа UI прижимается к краю
// экрана (см. ui_top_offset).
pub const HUD_PANEL_TOP: f32 = HUD_PANEL_Y + HUD_PANEL_H * 0.5;
// Поле между прижатой группой UI и краем экрана (в UI-единицах).
pub const UI_EDGE_MARGIN: f32 = 0.10;

// === Рендер ===
pub const DEPTH_CLEAR: f32 = 1.0;
pub const DESIRED_FRAME_LATENCY: u32 = 2;

// === Динамический storage buffer ===
/// Максимум спрайтов, которые могут быть записаны в dynamic storage buffer за кадр.
/// Увеличено: при сильном отдалении + большом окне видимых тайлов/объектов
/// может быть намного больше, и переполнение буфера роняло игру.
pub const MAX_DYNAMIC_SPRITES: usize = 65536;

/// Максимальное количество источников света в кадре.
pub const MAX_LIGHTS: usize = 128;

// === Индексный буфер квадрата ===
pub const QUAD_INDICES: [u16; 6] = [0, 1, 2, 2, 3, 0];
