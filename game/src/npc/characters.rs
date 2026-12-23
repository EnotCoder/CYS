// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  characters.rs — реестр типов покупателей (NpcKind).
//  Хранит для каждого типа id для текстур-паков, наборы кадров, характер,
//  множитель скорости и пул мыслей. Мысли выбираются детерминированно
//  по seed покупателя, типу и фазе состояния.
// ========================================================================

use crate::core::constants::*;
use crate::core::util::rand01;
use crate::scripts::config::BalanceConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcKind {
    Bob,
    Player,
    Sasha,
    Alice,
    Kate,
    Pavel,
    Mark,
}

/// Обычные типы, из которых случайно выбирается покупатель.
pub const REGULAR_NPC_KINDS: [NpcKind; 6] = [
    NpcKind::Bob,
    NpcKind::Player,
    NpcKind::Sasha,
    NpcKind::Alice,
    NpcKind::Kate,
    NpcKind::Pavel,
];

/// Готовая мысль: иконка-облачко и ключ локализации текста.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thought {
    pub icon: &'static str,
    pub text_key: &'static str,
}

impl NpcKind {
    pub fn id(self) -> &'static str {
        match self {
            NpcKind::Bob => "bob",
            NpcKind::Player => "player",
            NpcKind::Sasha => "sasha",
            NpcKind::Alice => "alice",
            NpcKind::Kate => "kate",
            NpcKind::Pavel => "pavel",
            NpcKind::Mark => "mark",
        }
    }

    pub fn textures(self) -> (&'static str, &'static str, &'static str) {
        match self {
            NpcKind::Bob => (TEX_BOB_IDLE, TEX_BOB_WALK_1, TEX_BOB_WALK_2),
            NpcKind::Player => (TEX_PLAYER_IDLE, TEX_PLAYER_WALK_1, TEX_PLAYER_WALK_2),
            NpcKind::Sasha => (TEX_SASHA_IDLE, TEX_SASHA_WALK_1, TEX_SASHA_WALK_2),
            NpcKind::Alice => (TEX_ALICE_IDLE, TEX_ALICE_WALK_1, TEX_ALICE_WALK_2),
            NpcKind::Kate => (TEX_KATE_IDLE, TEX_KATE_WALK_1, TEX_KATE_WALK_2),
            NpcKind::Pavel => (TEX_PAVEL_IDLE, TEX_PAVEL_WALK_1, TEX_PAVEL_WALK_2),
            NpcKind::Mark => (TEX_MARK_IDLE, TEX_MARK_WALK_1, TEX_MARK_WALK_2),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "bob" => Some(NpcKind::Bob),
            "player" => Some(NpcKind::Player),
            "sasha" => Some(NpcKind::Sasha),
            "alice" => Some(NpcKind::Alice),
            "kate" => Some(NpcKind::Kate),
            "pavel" => Some(NpcKind::Pavel),
            "mark" => Some(NpcKind::Mark),
            _ => None,
        }
    }

    /// Случайный обычный тип по seed (Марк выбирается отдельно по шансу).
    pub fn random_regular(seed: u32) -> Self {
        let mut state = (seed as u64) ^ 0xA24B_AED4_963E_E407;
        let idx = (rand01(&mut state) * REGULAR_NPC_KINDS.len() as f32) as usize;
        REGULAR_NPC_KINDS[idx.min(REGULAR_NPC_KINDS.len() - 1)]
    }

    /// Индивидуальный множитель скорости: кто-то спешит, кто-то не торопится.
    pub fn speed_multiplier(self) -> f32 {
        match self {
            NpcKind::Bob => 1.0,
            NpcKind::Player => 1.05,
            NpcKind::Sasha => 0.95,
            NpcKind::Alice => 1.1,
            NpcKind::Kate => 1.12,
            NpcKind::Pavel => 0.85,
            NpcKind::Mark => 1.0,
        }
    }

    pub fn is_mark(self) -> bool {
        matches!(self, NpcKind::Mark)
    }

    /// Характерные мысли типа (ключи локализации).
    fn flavor_keys(self) -> &'static [&'static str] {
        match self {
            NpcKind::Bob => &["think_bob_1", "think_bob_2", "think_bob_3"],
            NpcKind::Player => &["think_player_1", "think_player_2", "think_player_3"],
            NpcKind::Sasha => &["think_sasha_1", "think_sasha_2", "think_sasha_3"],
            NpcKind::Alice => &["think_alice_1", "think_alice_2", "think_alice_3"],
            NpcKind::Kate => &["think_kate_1", "think_kate_2", "think_kate_3"],
            NpcKind::Pavel => &["think_pavel_1", "think_pavel_2", "think_pavel_3"],
            NpcKind::Mark => &["think_mark_1", "think_mark_2", "think_mark_3"],
        }
    }

    /// Мысль для текущей фазы состояния. Выбор стабилен для пары (seed, тип, состояние).
    pub fn thought(self, seed: u32, state: i32, going_to_rival: bool) -> Thought {
        if going_to_rival || state == 11 {
            return Thought {
                icon: TEX_THINK_PETER_SHOP,
                text_key: "think_going_rival",
            };
        }
        let (icon, phase_key) = match state {
            1 => (TEX_THINK_RACK, "think_phase_rack"),
            2 => (TEX_THINK_CASSA, "think_phase_cassa_go"),
            3 => (TEX_THINK_CASSA, "think_phase_cassa_wait"),
            4 => (TEX_THINK_CANDY, "think_phase_candy_go"),
            5 => (TEX_THINK_CANDY, "think_phase_candy_eat"),
            7 => (TEX_THINK_CANDY, "think_phase_arcade_go"),
            8 => (TEX_THINK_CANDY, "think_phase_arcade_play"),
            9 => (TEX_THINK_CANDY, "think_phase_icecream_go"),
            10 => (TEX_THINK_CANDY, "think_phase_icecream_eat"),
            _ => (TEX_THINK_SAD, "think_phase_exit"),
        };

        // Выход и уход к конкуренту всегда показывают фазовую мысль,
        // остальные фазы чередуют фразу характера и фразу действия.
        let flavor_keys = self.flavor_keys();
        let mut rng = (seed as u64)
            ^ ((state as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ 0x5DEE_CE66_D1CE_4E5D;
        let pick_flavor = phase_key != "think_phase_exit" && rand01(&mut rng) < 0.55;
        let text_key = if pick_flavor {
            let idx = (rand01(&mut rng) * flavor_keys.len() as f32) as usize;
            flavor_keys[idx.min(flavor_keys.len() - 1)]
        } else {
            phase_key
        };
        Thought { icon, text_key }
    }
}

/// Персональная скорость покупателя: базовая скорость × множитель типа ×
/// детерминированный разброс ±npc_speed_jitter вокруг неё.
pub fn personal_speed(kind: NpcKind, cfg: &BalanceConfig, seed: u32) -> f32 {
    let base = (cfg.npc_speed * kind.speed_multiplier()).max(0.05);
    let jitter = cfg.npc_speed_jitter.clamp(0.0, 0.9);
    if jitter <= 0.0 {
        return base;
    }
    let mut state = (seed as u64) ^ 0xD1B5_4A32_D192_ED03;
    let factor = 1.0 + (rand01(&mut state) * 2.0 - 1.0) * jitter;
    (base * factor).max(0.05)
}

/// Уникальный seed для нового покупателя: время в наносекундах плюс
/// монотонный счётчик, чтобы спавнящиеся в один кадр NPC не совпадали.
pub(crate) fn activity_seed() -> u32 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let seq = NEXT.fetch_add(1, Ordering::Relaxed) as u32;
    (nanos ^ seq.wrapping_mul(0x9E37_79B9)).wrapping_add(0x7F4A_7C15)
}

/// Случайный интервал до следующего окна микропаузы.
pub(crate) fn roll_pause_interval(cfg: &BalanceConfig, rng: &mut u64) -> f64 {
    let lo = cfg.npc_micro_pause_interval_min_secs.max(0.0);
    let hi = cfg.npc_micro_pause_interval_max_secs.max(lo);
    lo + (hi - lo) * rand01(rng) as f64
}

/// Случайная длительность микропаузы.
pub(crate) fn roll_pause_duration(cfg: &BalanceConfig, rng: &mut u64) -> f64 {
    let lo = cfg.npc_micro_pause_min_secs.max(0.0);
    let hi = cfg.npc_micro_pause_max_secs.max(lo);
    lo + (hi - lo) * rand01(rng) as f64
}
