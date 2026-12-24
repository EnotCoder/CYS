// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  achievements — глобальные достижения игрока.
//  Прогресс хранится в data/achievements.json (не привязан к миру),
//  новые открытия складываются в очередь для всплывающих уведомлений.
// ========================================================================

use serde::{Deserialize, Serialize};
#[cfg(not(test))]
use std::sync::Mutex;

#[cfg(not(test))]
const ACHIEVEMENTS_FILE: &str = "achievements.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Achievement {
    HelloWorld,
    SteadyIncome,
    InTheBowels,
    ThanksMark,
    GoodbyePeter,
}

impl Achievement {
    pub const ALL: [Achievement; 5] = [
        Achievement::HelloWorld,
        Achievement::SteadyIncome,
        Achievement::InTheBowels,
        Achievement::ThanksMark,
        Achievement::GoodbyePeter,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Achievement::HelloWorld => "hello_world",
            Achievement::SteadyIncome => "steady_income",
            Achievement::InTheBowels => "in_the_bowels",
            Achievement::ThanksMark => "thanks_mark",
            Achievement::GoodbyePeter => "goodbye_peter",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Achievement::HelloWorld => "ach_hello_world_name",
            Achievement::SteadyIncome => "ach_steady_income_name",
            Achievement::InTheBowels => "ach_in_the_bowels_name",
            Achievement::ThanksMark => "ach_thanks_mark_name",
            Achievement::GoodbyePeter => "ach_goodbye_peter_name",
        }
    }

    pub fn description_key(self) -> &'static str {
        match self {
            Achievement::HelloWorld => "ach_hello_world_desc",
            Achievement::SteadyIncome => "ach_steady_income_desc",
            Achievement::InTheBowels => "ach_in_the_bowels_desc",
            Achievement::ThanksMark => "ach_thanks_mark_desc",
            Achievement::GoodbyePeter => "ach_goodbye_peter_desc",
        }
    }

    pub fn title(self) -> &'static str {
        crate::i18n::tr(self.title_key())
    }

    pub fn description(self) -> &'static str {
        crate::i18n::tr(self.description_key())
    }
}

#[derive(Serialize, Deserialize, Default)]
struct AchievementFile {
    #[serde(default)]
    unlocked: Vec<String>,
}

#[derive(Default)]
struct State {
    loaded: bool,
    unlocked: Vec<Achievement>,
    pending: Vec<Achievement>,
}

#[cfg(not(test))]
static STATE: Mutex<State> = Mutex::new(State {
    loaded: false,
    unlocked: Vec::new(),
    pending: Vec::new(),
});

#[cfg(test)]
thread_local! {
    static TEST_STATE: std::cell::RefCell<State> = std::cell::RefCell::new(State::default());
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    #[cfg(test)]
    {
        TEST_STATE.with(|state| f(&mut state.borrow_mut()))
    }
    #[cfg(not(test))]
    {
        let mut state = STATE.lock().unwrap();
        f(&mut state)
    }
}

fn decode(bytes: &[u8]) -> Vec<Achievement> {
    serde_json::from_slice::<AchievementFile>(bytes)
        .map(|file| {
            let mut out = Vec::new();
            for id in file.unlocked {
                if let Some(a) = Achievement::from_id(&id) {
                    if !out.contains(&a) {
                        out.push(a);
                    }
                }
            }
            out
        })
        .unwrap_or_default()
}

fn encode(unlocked: &[Achievement]) -> String {
    let mut ids = Vec::new();
    for a in Achievement::ALL {
        if unlocked.contains(&a) {
            ids.push(a.id().to_string());
        }
    }
    serde_json::to_string_pretty(&AchievementFile { unlocked: ids }).unwrap_or_default()
}

fn read_saved() -> Vec<Achievement> {
    #[cfg(test)]
    {
        Vec::new()
    }
    #[cfg(not(test))]
    {
        crate::core::asset::load_data(ACHIEVEMENTS_FILE)
            .map(|bytes| decode(&bytes))
            .unwrap_or_default()
    }
}

fn write_saved(unlocked: &[Achievement]) {
    #[cfg(test)]
    {
        let _ = unlocked;
    }
    #[cfg(not(test))]
    {
        let _ = crate::core::asset::save_data(ACHIEVEMENTS_FILE, encode(unlocked).as_bytes());
    }
}

fn ensure_loaded(state: &mut State) {
    if !state.loaded {
        state.loaded = true;
        state.unlocked = read_saved();
    }
}

/// Открывает достижение, если оно ещё не получено. Возвращает true при
/// первом открытии; достижение попадает в очередь уведомлений.
pub fn unlock(achievement: Achievement) -> bool {
    with_state(|state| {
        ensure_loaded(state);
        if state.unlocked.contains(&achievement) {
            return false;
        }
        state.unlocked.push(achievement);
        state.pending.push(achievement);
        write_saved(&state.unlocked);
        true
    })
}

pub fn is_unlocked(achievement: Achievement) -> bool {
    with_state(|state| {
        ensure_loaded(state);
        state.unlocked.contains(&achievement)
    })
}

pub fn unlocked_count() -> usize {
    with_state(|state| {
        ensure_loaded(state);
        state.unlocked.len()
    })
}

/// Забирает новые достижения для показа всплывающих уведомлений.
pub fn take_pending() -> Vec<Achievement> {
    with_state(|state| std::mem::take(&mut state.pending))
}

#[cfg(test)]
pub fn reset_for_tests() {
    with_state(|state| {
        state.loaded = true;
        state.unlocked.clear();
        state.pending.clear();
    });
}

/// Достижения, которые можно задним числом определить по старому сохранению.
pub fn achievements_from_save(
    basement_placed: bool,
    shop_owned: &[String],
    peter_deal_paid: bool,
) -> Vec<Achievement> {
    let mut out = Vec::new();
    if basement_placed {
        out.push(Achievement::InTheBowels);
    }
    if !shop_owned.is_empty() {
        out.push(Achievement::ThanksMark);
    }
    if peter_deal_paid {
        out.push(Achievement::GoodbyePeter);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn achievement_ids_are_unique_and_parse_both_ways() {
        let mut seen = Vec::new();
        for a in Achievement::ALL {
            assert!(!seen.contains(&a.id()), "дублирующийся id {}", a.id());
            seen.push(a.id());
            assert_eq!(Achievement::from_id(a.id()), Some(a));
        }
        assert_eq!(Achievement::from_id("unknown"), None);
        assert_ne!(
            Achievement::HelloWorld.title_key(),
            Achievement::HelloWorld.description_key()
        );
    }

    #[test]
    fn achievement_file_roundtrip_ignores_unknown_and_duplicates() {
        let unlocked = [Achievement::ThanksMark, Achievement::HelloWorld];
        let json = encode(&unlocked);
        assert_eq!(
            decode(json.as_bytes()),
            vec![Achievement::HelloWorld, Achievement::ThanksMark]
        );

        let dirty = br#"{"unlocked":["hello_world","hello_world","nope","steady_income"]}"#;
        assert_eq!(
            decode(dirty),
            vec![Achievement::HelloWorld, Achievement::SteadyIncome]
        );
        assert!(decode(b"not json").is_empty());
    }

    #[test]
    fn achievements_from_save_maps_progress_flags() {
        assert!(achievements_from_save(false, &[], false).is_empty());
        assert_eq!(
            achievements_from_save(true, &["candies".to_string()], true),
            vec![
                Achievement::InTheBowels,
                Achievement::ThanksMark,
                Achievement::GoodbyePeter,
            ]
        );
    }

    #[test]
    fn every_achievement_has_name_and_description_in_both_languages() {
        let previous = crate::i18n::current();
        for lang in [Lang::En, Lang::Ru] {
            crate::i18n::set_current(lang);
            for a in Achievement::ALL {
                assert_ne!(a.title(), "???", "{}: {}", lang.code(), a.title_key());
                assert_ne!(
                    a.description(),
                    "???",
                    "{}: {}",
                    lang.code(),
                    a.description_key()
                );
            }
        }
        crate::i18n::set_current(previous);
    }
}
