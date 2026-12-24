// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    En,
    Ru,
}

impl Default for Lang {
    fn default() -> Self {
        Lang::En
    }
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "ru" | "ru_RU" | "ru-UA" => Lang::Ru,
            _ => Lang::En,
        }
    }
}

static LANG: Mutex<Lang> = Mutex::new(Lang::En);

pub fn current() -> Lang {
    *LANG.lock().unwrap()
}

pub fn set_current(lang: Lang) {
    *LANG.lock().unwrap() = lang;
}

pub fn item_name(name: &str) -> String {
    let key = format!("item_{}", name);
    let t = tr(&key);
    if t == "???" {
        let mut display = name.replace('_', " ");
        if let Some(c) = display.get_mut(0..1) {
            c.make_ascii_uppercase();
        }
        display
    } else {
        t.to_string()
    }
}

pub fn tr(key: &str) -> &'static str {
    match (current(), key) {
        // Menu
        (Lang::Ru, "play") => "Играть",
        (_, "play") => "Play",
        (Lang::Ru, "settings") => "Настройки",
        (_, "settings") => "Settings",
        (Lang::Ru, "mods") => "Моды",
        (_, "mods") => "Mods",
        (Lang::Ru, "quit") => "Выход",
        (_, "quit") => "Quit",
        (Lang::Ru, "achievements") => "Достижения",
        (_, "achievements") => "Achievements",
        (Lang::Ru, "achievements_menu") => "Награды",
        (_, "achievements_menu") => "Awards",
        (Lang::Ru, "ach_unlocked") => "Получено",
        (_, "ach_unlocked") => "Unlocked",
        (Lang::Ru, "ach_locked") => "Закрыто",
        (_, "ach_locked") => "Locked",
        (Lang::Ru, "achievement_unlocked") => "Достижение получено",
        (_, "achievement_unlocked") => "Achievement unlocked",
        (Lang::Ru, "ach_hello_world_name") => "Привет мир",
        (_, "ach_hello_world_name") => "Hello World",
        (Lang::Ru, "ach_hello_world_desc") => "Создайте новый мир",
        (_, "ach_hello_world_desc") => "Create a new world",
        (Lang::Ru, "ach_steady_income_name") => "Стабильный заработок",
        (_, "ach_steady_income_name") => "Steady Income",
        (Lang::Ru, "ach_steady_income_desc") => "Получите первый доход",
        (_, "ach_steady_income_desc") => "Earn your first income",
        (Lang::Ru, "ach_in_the_bowels_name") => "В недрах земли",
        (_, "ach_in_the_bowels_name") => "In the Bowels of the Earth",
        (Lang::Ru, "ach_in_the_bowels_desc") => "Поставьте подвал на карту",
        (_, "ach_in_the_bowels_desc") => "Place a basement on the map",
        (Lang::Ru, "ach_thanks_mark_name") => "Спасибо Марк",
        (_, "ach_thanks_mark_name") => "Thanks, Mark",
        (Lang::Ru, "ach_thanks_mark_desc") => "Купите что-нибудь у Марка",
        (_, "ach_thanks_mark_desc") => "Buy something from Mark",
        (Lang::Ru, "ach_goodbye_peter_name") => "Прощай Петр",
        (_, "ach_goodbye_peter_name") => "Goodbye, Peter",
        (Lang::Ru, "ach_goodbye_peter_desc") => "Купите магазин у Питера",
        (_, "ach_goodbye_peter_desc") => "Buy Peter's shop",
        (Lang::Ru, "new_world") => "Новый мир",
        (_, "new_world") => "New World",
        (Lang::Ru, "back") => "Назад",
        (_, "back") => "Back",
        (Lang::Ru, "create") => "Создать",
        (_, "create") => "Create",
        (Lang::Ru, "enter_world_name") => "Введите имя мира",
        (_, "enter_world_name") => "Enter world name",
        (Lang::Ru, "select_world") => "Выбор мира",
        (_, "select_world") => "Select World",
        (Lang::Ru, "no_save_files") => "Нет сохранений",
        (_, "no_save_files") => "No save files",
        (Lang::Ru, "delete_world") => "Удалить мир?",
        (_, "delete_world") => "Delete world?",
        (Lang::Ru, "delete") => "Удалить",
        (_, "delete") => "Delete",
        (Lang::Ru, "cancel") => "Отмена",
        (_, "cancel") => "Cancel",
        (Lang::Ru, "world") => "Мир",
        (_, "world") => "World",

        // Settings
        (Lang::Ru, "vertical_sync") => "Верт. синхронизация",
        (_, "vertical_sync") => "Vertical Sync",
        (Lang::Ru, "zoom_speed") => "Скорость зума",
        (_, "zoom_speed") => "Zoom Speed",
        (Lang::Ru, "texture_pack") => "Текстур-пак",
        (_, "texture_pack") => "Texture Pack",
        (Lang::Ru, "shader") => "Шейдер",
        (_, "shader") => "Shader",
        (Lang::Ru, "game_music") => "Музыка",
        (_, "game_music") => "Game music",
        (Lang::Ru, "sound_effects") => "Звуки",
        (_, "sound_effects") => "Sound Effects",
        (Lang::Ru, "mods_button") => "Моды...",
        (_, "mods_button") => "Mods...",
        (Lang::Ru, "mods_subtitle") => "Контент игроков и скрипты Lua",
        (_, "mods_subtitle") => "Player content & Lua scripts",
        (Lang::Ru, "back_to_menu") => "В меню",
        (_, "back_to_menu") => "Back to menu",
        (Lang::Ru, "language") => "Язык",
        (_, "language") => "Language",

        // Common / game
        (Lang::Ru, "loading") => "Загрузка...",
        (_, "loading") => "Loading...",
        (Lang::Ru, "bankrupt") => "БАНКРОТ",
        (_, "bankrupt") => "BANKRUPT",
        (Lang::Ru, "bankrupt_hint") => "Нажмите кнопку, чтобы выйти в меню",
        (_, "bankrupt_hint") => "Tap the button to return to menu",
        (Lang::Ru, "shop") => "Магазин",
        (_, "shop") => "Shop",
        (Lang::Ru, "owned") => "— Куплено",
        (_, "owned") => "— Owned",
        (Lang::Ru, "buy") => "Купить",
        (_, "buy") => "Buy",
        (Lang::Ru, "close") => "Закрыть",
        (_, "close") => "Close",
        (Lang::Ru, "no_money") => "Не хватает денег!",
        (_, "no_money") => "Not enough money!",
        (Lang::Ru, "buy_in_shop") => "Купите это в магазине",
        (_, "buy_in_shop") => "Buy this in the Shop",

        // Weather
        (Lang::Ru, "spring") => "Весна",
        (_, "spring") => "Spring",
        (Lang::Ru, "summer") => "Лето",
        (_, "summer") => "Summer",
        (Lang::Ru, "autumn") => "Осень",
        (_, "autumn") => "Autumn",
        (Lang::Ru, "winter") => "Зима",
        (_, "winter") => "Winter",

        // Tutorial
        (Lang::Ru, "tut_place_box") => "Поставьте коробку",
        (_, "tut_place_box") => "Place a Box",
        (Lang::Ru, "tut_place_box_hint") => "Выберите Box и поставьте (ЛКМ)",
        (_, "tut_place_box_hint") => "Select Box and place it (LMB)",
        (Lang::Ru, "tut_take_food") => "Возьмите еду",
        (_, "tut_take_food") => "Take Food",
        (Lang::Ru, "tut_take_food_hint") => "Кликните по Box в режиме взаимодействия",
        (_, "tut_take_food_hint") => "Click the Box in interact mode",
        (Lang::Ru, "tut_fill_rack") => "Заполните стеллаж",
        (_, "tut_fill_rack") => "Fill a Rack",
        (Lang::Ru, "tut_fill_rack_hint") => "Кликните по Rack, чтобы переложить еду",
        (_, "tut_fill_rack_hint") => "Click a Rack to move Food onto it",
        (Lang::Ru, "tut_place_cassa") => "Поставьте кассу",
        (_, "tut_place_cassa") => "Place a Cassa",
        (Lang::Ru, "tut_place_cassa_hint") => "Поставьте Cassa, чтобы покупатели платили",
        (_, "tut_place_cassa_hint") => "Place a Cassa so shoppers can pay",
        (Lang::Ru, "hide") => "Скрыть",
        (_, "hide") => "Hide",
        (Lang::Ru, "skip") => "Пропуск",
        (_, "skip") => "Skip",
        (Lang::Ru, "tut_done") => "Магазин готов!",
        (_, "tut_done") => "Store is ready!",
        (Lang::Ru, "done") => "Готово",
        (_, "done") => "Done",
        (Lang::Ru, "tut_done_hint") => "Теперь можно зарабатывать.",
        (_, "tut_done_hint") => "You can earn money now.",

        // Peter
        (Lang::Ru, "peters_shop") => "Магазин Питера",
        (_, "peters_shop") => "Peter's Shop",
        (Lang::Ru, "run_street") => "Теперь эта улица твоя.",
        (_, "run_street") => "You run this street now.",

        // Item names
        (Lang::Ru, "item_box") => "Коробка",
        (_, "item_box") => "Box",
        (Lang::Ru, "item_box2") => "Коробка 2",
        (_, "item_box2") => "Box 2",
        (Lang::Ru, "item_cassa") => "Касса",
        (_, "item_cassa") => "Cassa",
        (Lang::Ru, "item_rack") => "Стеллаж",
        (_, "item_rack") => "Rack",
        (Lang::Ru, "item_sink") => "Раковина",
        (_, "item_sink") => "Sink",
        (Lang::Ru, "item_bedside_table") => "Тумбочка",
        (_, "item_bedside_table") => "Bedside table",
        (Lang::Ru, "item_table") => "Стол",
        (_, "item_table") => "Table",
        (Lang::Ru, "item_fridge") => "Холодильник",
        (_, "item_fridge") => "Fridge",
        (Lang::Ru, "item_conditioner") => "Кондиционер",
        (_, "item_conditioner") => "Conditioner",
        (Lang::Ru, "item_floor") => "Пол",
        (_, "item_floor") => "Floor",
        (Lang::Ru, "item_carpet_blue") => "Синий ковёр",
        (_, "item_carpet_blue") => "Blue carpet",
        (Lang::Ru, "item_carpet_white") => "Белый ковёр",
        (_, "item_carpet_white") => "White carpet",
        (Lang::Ru, "item_carpet_black") => "Чёрный ковёр",
        (_, "item_carpet_black") => "Black carpet",
        (Lang::Ru, "item_carpet_red") => "Красный ковёр",
        (_, "item_carpet_red") => "Red carpet",
        (Lang::Ru, "item_carpet_green") => "Зелёный ковёр",
        (_, "item_carpet_green") => "Green carpet",
        (Lang::Ru, "item_carpet_funny_1") => "Весёлый ковёр 1",
        (_, "item_carpet_funny_1") => "Funny carpet 1",
        (Lang::Ru, "item_carpet_funny_2") => "Весёлый ковёр 2",
        (_, "item_carpet_funny_2") => "Funny carpet 2",
        (Lang::Ru, "item_wall_blue") => "Синяя стена",
        (_, "item_wall_blue") => "Blue wall",
        (Lang::Ru, "item_wall_white") => "Белая стена",
        (_, "item_wall_white") => "White wall",
        (Lang::Ru, "item_wall_red") => "Красная стена",
        (_, "item_wall_red") => "Red wall",
        (Lang::Ru, "item_wall_green") => "Зелёная стена",
        (_, "item_wall_green") => "Green wall",
        (Lang::Ru, "item_lamp_1") => "Лампа",
        (_, "item_lamp_1") => "Lamp",
        (Lang::Ru, "item_lamp_2") => "Лампа 2",
        (_, "item_lamp_2") => "Lamp 2",
        (Lang::Ru, "item_pink_clock") => "Розовые часы",
        (_, "item_pink_clock") => "Pink clock",
        (Lang::Ru, "item_chair_blue") => "Синий стул",
        (_, "item_chair_blue") => "Blue chair",
        (Lang::Ru, "item_grafity") => "Граффити",
        (_, "item_grafity") => "Graffiti",
        (Lang::Ru, "item_palette") => "Палитра",
        (_, "item_palette") => "Palette",
        (Lang::Ru, "item_picture") => "Картина",
        (_, "item_picture") => "Picture",
        (Lang::Ru, "item_trash") => "Мусорка",
        (_, "item_trash") => "Trash can",
        (Lang::Ru, "item_big_plant") => "Большое растение",
        (_, "item_big_plant") => "Big plant",
        (Lang::Ru, "item_small_plant") => "Маленькое растение",
        (_, "item_small_plant") => "Small plant",
        (Lang::Ru, "item_tv") => "Телевизор",
        (_, "item_tv") => "TV",
        (Lang::Ru, "item_water_dispenser") => "Кулер",
        (_, "item_water_dispenser") => "Water dispenser",

        (Lang::Ru, "think_bob_1") => "Хочется перекусить...",
        (_, "think_bob_1") => "I'm feeling peckish...",
        (Lang::Ru, "think_bob_2") => "Где тут еда?",
        (_, "think_bob_2") => "Where's the food?",
        (Lang::Ru, "think_bob_3") => "Пахнет вкусно!",
        (_, "think_bob_3") => "Smells tasty!",
        (Lang::Ru, "think_player_1") => "Быстрее бы!",
        (_, "think_player_1") => "Can't wait!",
        (Lang::Ru, "think_player_2") => "Так, где касса?",
        (_, "think_player_2") => "Now, where's the register?",
        (Lang::Ru, "think_player_3") => "Неплохой магазин",
        (_, "think_player_3") => "Nice little shop",
        (Lang::Ru, "think_sasha_1") => "Всё по плану",
        (_, "think_sasha_1") => "Everything's on plan",
        (Lang::Ru, "think_sasha_2") => "Проверю цены",
        (_, "think_sasha_2") => "Let me check the prices",
        (Lang::Ru, "think_sasha_3") => "Мне бы поскорее",
        (_, "think_sasha_3") => "In and out, quick",
        (Lang::Ru, "think_alice_1") => "Хочу сладкого!",
        (_, "think_alice_1") => "I want something sweet!",
        (Lang::Ru, "think_alice_2") => "Конфетки...",
        (_, "think_alice_2") => "Candies...",
        (Lang::Ru, "think_alice_3") => "Ммм, вкусняшки",
        (_, "think_alice_3") => "Mmm, treats",
        (Lang::Ru, "think_kate_1") => "Так, по списку...",
        (_, "think_kate_1") => "Checking my list...",
        (Lang::Ru, "think_kate_2") => "Только необходимое",
        (_, "think_kate_2") => "Just the essentials",
        (Lang::Ru, "think_kate_3") => "Сколько это стоит?",
        (_, "think_kate_3") => "How much is this?",
        (Lang::Ru, "think_pavel_1") => "Можно не спеша",
        (_, "think_pavel_1") => "No need to rush",
        (Lang::Ru, "think_pavel_2") => "Осмотрюсь...",
        (_, "think_pavel_2") => "Just browsing...",
        (Lang::Ru, "think_pavel_3") => "Хороший выбор",
        (_, "think_pavel_3") => "Good selection",
        (Lang::Ru, "think_mark_1") => "Я тут по делу",
        (_, "think_mark_1") => "I'm here on business",
        (Lang::Ru, "think_mark_2") => "Только одним глазком",
        (_, "think_mark_2") => "Just a quick peek",
        (Lang::Ru, "think_mark_3") => "Всё под контролем",
        (_, "think_mark_3") => "Everything's under control",
        (Lang::Ru, "think_phase_rack") => "К стеллажу...",
        (_, "think_phase_rack") => "To the rack...",
        (Lang::Ru, "think_phase_cassa_go") => "Оплатить бы...",
        (_, "think_phase_cassa_go") => "Time to pay...",
        (Lang::Ru, "think_phase_cassa_wait") => "Считаю монетки...",
        (_, "think_phase_cassa_wait") => "Counting my coins...",
        (Lang::Ru, "think_phase_candy_go") => "К конфетам!",
        (_, "think_phase_candy_go") => "Off to the candies!",
        (Lang::Ru, "think_phase_candy_eat") => "Сладенькое...",
        (_, "think_phase_candy_eat") => "Something sweet...",
        (Lang::Ru, "think_phase_arcade_go") => "Сыграть разок!",
        (_, "think_phase_arcade_go") => "One quick game!",
        (Lang::Ru, "think_phase_arcade_play") => "Ещё одну партию...",
        (_, "think_phase_arcade_play") => "Just one more round...",
        (Lang::Ru, "think_phase_icecream_go") => "Мороженое!",
        (_, "think_phase_icecream_go") => "Ice cream!",
        (Lang::Ru, "think_phase_icecream_eat") => "Как вкусно!",
        (_, "think_phase_icecream_eat") => "So good!",
        (Lang::Ru, "think_phase_exit") => "Пора уходить...",
        (_, "think_phase_exit") => "Time to leave...",
        (Lang::Ru, "think_going_rival") => "Пойду к Питеру",
        (_, "think_going_rival") => "Off to Peter's shop",

        _ => "???",
    }
}
