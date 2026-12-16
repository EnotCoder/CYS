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
        (Lang::Ru, "new_world") => "Новый мир",
        (_, "new_world") => "New World",
        (Lang::Ru, "back") => "Назад",
        (_, "back") => "Back",
        (Lang::Ru, "create") => "Создать",
        (_, "create") => "Create",
        (Lang::Ru, "enter_world_name") => "Введите имя мира",
        (_, "enter_world_name") => "Enter world name",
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
        (Lang::Ru, "tut_done_hint") => "Теперь можно зарабатывать.",
        (_, "tut_done_hint") => "You can earn money now.",

        // Peter
        (Lang::Ru, "peters_shop") => "Магазин Питера",
        (_, "peters_shop") => "Peter's Shop",
        (Lang::Ru, "run_street") => "Теперь эта улица твоя.",
        (_, "run_street") => "You run this street now.",

        _ => "???",
    }
}
