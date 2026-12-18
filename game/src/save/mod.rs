// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  save — система миров (как в Minecraft)
// ========================================================================
//  Каждый мир хранится в отдельном файле data/worlds/world_{id}.json, а список
//  миров и их мета-данные — в data/worlds/manifest.json. Ввод имени мира
//  осуществляется через системную экранную клавиатуру (IME), поэтому
//  сохранение/загрузка привязаны не к Ctrl+S/Ctrl+L, а к выбору мира в
//  меню и автосохранению при выходе из игры.

use serde::{Deserialize, Serialize};

/// Мета-данные одного мира (для отображения в меню выбора).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WorldMeta {
    pub id: u32,
    pub name: String,
    pub created: i64,
    pub updated: i64,
}

/// Внутренний манифест: следующий свободный id и список миров.
#[derive(Serialize, Deserialize, Default)]
struct WorldManifest {
    next_id: u32,
    worlds: Vec<WorldMeta>,
}

const MANIFEST: &str = "worlds/manifest.json";

/// Путь к файлу сохранения мира относительно каталога данных `data/`
/// (дошивается к save_dir внутри asset::save_data/load_data).
pub fn world_save_path(id: u32) -> String {
    format!("worlds/world_{}.json", id)
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn read_manifest() -> WorldManifest {
    match crate::core::asset::load_data(MANIFEST) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => WorldManifest::default(),
        },
        Err(_) => WorldManifest::default(),
    }
}

fn write_manifest(m: &WorldManifest) {
    if let Ok(json) = serde_json::to_string_pretty(m) {
        let _ = crate::core::asset::save_data(MANIFEST, json.as_bytes());
    }
}

/// Список существующих миров, отсортированный от недавно обновлённых к старым.
pub fn list_worlds() -> Vec<WorldMeta> {
    let mut worlds = read_manifest().worlds;
    worlds.sort_by(|a, b| b.updated.cmp(&a.updated));
    worlds
}

/// Создаёт новый мир с заданным именем: резервирует уникальный id,
/// подбирает не совпадающее с другими мирами имя (при коллизии добавляет
/// суффикс "(N)", например "World" -> "World(1)"), обновляет манифест.
/// Файл сохранения появится при первом автосохранении.
pub fn create_world_with_name(desired: &str) -> WorldMeta {
    let mut m = read_manifest();
    let id = m.next_id;
    m.next_id += 1;
    let name = unique_world_name(&m.worlds, desired);
    let meta = WorldMeta {
        id,
        name,
        created: now(),
        updated: now(),
    };
    m.worlds.push(meta.clone());
    write_manifest(&m);
    meta
}

/// Подбирает уникальное имя: если базовое занято, добавляет "(1)", "(2)", ...
pub(crate) fn unique_world_name(worlds: &[WorldMeta], desired: &str) -> String {
    let base = desired.trim();
    let base = if base.is_empty() { "World" } else { base }.to_string();
    if !worlds.iter().any(|w| w.name == base) {
        return base;
    }
    let mut n = 1u32;
    loop {
        let cand = format!("{}({})", base, n);
        if !worlds.iter().any(|w| w.name == cand) {
            return cand;
        }
        n += 1;
    }
}

/// Обновляет метку времени мира при сохранении.
pub fn touch_world(id: u32) {
    let mut m = read_manifest();
    if let Some(w) = m.worlds.iter_mut().find(|w| w.id == id) {
        w.updated = now();
    }
    write_manifest(&m);
}

/// Удаляет мир: убирает запись из манифеста и стирает файл сохранения.
/// Следующий id не переиспользуется (миры получают только возрастающие id).
pub fn delete_world(id: u32) {
    let mut m = read_manifest();
    m.worlds.retain(|w| w.id != id);
    write_manifest(&m);
    let _ = crate::core::asset::delete_data(&world_save_path(id));
}

/// Какой мир запустить при входе в игру. Выставляется меню перед Switch("game").
#[derive(Clone)]
pub enum WorldSelection {
    None,
    New(u32),
    Load(u32),
}

/// Глобальный выбор мира (аналог UI_UNIFORMS в init.rs): сцены не могут
/// передавать параметры через SceneAction, поэтому используем статику.
pub static SELECTED_WORLD: std::sync::Mutex<WorldSelection> =
    std::sync::Mutex::new(WorldSelection::None);

// ========================================================================
//  Пользовательские настройки (data/settings.json) — сохраняются между запусками
// ========================================================================

fn default_language() -> String {
    "en".to_string()
}

/// Настройки приложения, которые пишутся в data/settings.json.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GameSettings {
    /// Вертикальная синхронизация (VSync)
    pub vsync: bool,
    /// Скорость зума камеры (шаг колеса/щипка)
    pub zoom_speed: f32,
    /// Фоновая музыка (music.ogg)
    pub music: bool,
    /// Звуковые эффекты (клики, касса, погода)
    pub sfx: bool,
    /// Активный текстур-пак; None — ванильные текстуры.
    #[serde(default)]
    pub texture_pack: Option<String>,
    /// Активный шейдер; None — встроенный WGSL.
    #[serde(default)]
    pub shader: Option<String>,
    /// Включённые моды в порядке загрузки.
    #[serde(default)]
    pub mods: Vec<String>,
    /// Язык интерфейса: "en" / "ru".
    #[serde(default = "default_language")]
    pub language: String,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            vsync: true,
            zoom_speed: 0.1,
            music: true,
            sfx: true,
            texture_pack: None,
            shader: None,
            mods: Vec::new(),
            language: default_language(),
        }
    }
}

const SETTINGS_FILE: &str = "settings.json";

/// Читает сохранённые настройки; при отсутствии/порче файла — дефолтные.
pub fn load_settings() -> GameSettings {
    match crate::core::asset::load_data(SETTINGS_FILE) {
        Ok(bytes) => String::from_utf8(bytes)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default(),
        Err(_) => GameSettings::default(),
    }
}

/// Записывает настройки в data/settings.json (ошибки игнорируем — это не критично).
pub fn save_settings(s: &GameSettings) {
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let _ = crate::core::asset::save_data(SETTINGS_FILE, json.as_bytes());
    }
}

/// Глобальная копия настроек: грузится при старте приложения (App::new),
/// обновляется из панели настроек и читается сценой при входе в игру.
pub static SETTINGS: std::sync::Mutex<GameSettings> = std::sync::Mutex::new(GameSettings {
    vsync: true,
    zoom_speed: 0.1,
    music: true,
    sfx: true,
    texture_pack: None,
    shader: None,
    mods: Vec::new(),
    language: String::new(),
});

pub fn apply_language_from_settings(s: &GameSettings) {
    crate::i18n::set_current(crate::i18n::Lang::from_code(&s.language));
}

/// Single entry point for a language switch: apply it to the active i18n
/// state, update the global settings copy and persist it immediately.
pub fn set_language(lang: crate::i18n::Lang) {
    crate::i18n::set_current(lang);
    let mut settings = SETTINGS.lock().unwrap();
    settings.language = lang.code().to_string();
    let snapshot = settings.clone();
    drop(settings);
    save_settings(&snapshot);
}
