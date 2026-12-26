// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::scripts::config::BalanceConfig;

// ========================================================================
//  DayNightCycle — цикл день/ночь
// ========================================================================
//  Считает прошедшее время и возвращает коэффициент затенения сцены (0 — день,
//  1 — ночь) с плавными переходами на рассвете и закате. Границы фаз задаются
//  в BalanceConfig в секундах от полуночи и могут переходить через 00:00
//  (в дефолтах день 04:00–18:00, ночь 18:00–04:00). Этот коэффициент подаётся
//  в шейдер в GameScene::night_factor() и затемняет картинку.

/// Стартовое время при входе в игру и при сбросе дня.
const START_HOURS: u8 = 8;
const START_MINUTES: u8 = 0;

pub struct DayNightCycle {
    elapsed: f64,
}

impl DayNightCycle {
    pub fn new() -> Self {
        Self { elapsed: 0.0 }
    }

    /// Сброс цикла к стартовому времени 08:00 (новый заход в сцену)
    pub fn reset(&mut self, config: &BalanceConfig) {
        self.elapsed = 0.0;
        self.set_time(START_HOURS, START_MINUTES, config);
    }

    /// Накапливает игровое время
    pub fn tick(&mut self, dt: f64) {
        self.elapsed += dt;
    }

    /// Переводит часы на заданное время внутри текущего игрового цикла.
    pub fn set_time(&mut self, hours: u8, minutes: u8, config: &BalanceConfig) {
        let cycle = config.day_cycle_secs;
        if cycle <= 0.0 {
            return;
        }
        let day = (self.elapsed / cycle).floor();
        let target = (hours as f64 * 60.0 + minutes as f64) / (24.0 * 60.0) * cycle;
        self.elapsed = day * cycle + target;
    }

    /// Коэффициент затенения 0..1 в текущий момент времени.
    /// День — от `day_start_secs` до `night_start_secs`, ночь — остаток цикла;
    /// за `fade_secs` до каждой границы фазы проходит линейный переход.
    pub fn factor(&self, config: &BalanceConfig) -> f32 {
        let cycle = config.day_cycle_secs;
        if cycle <= 0.0 {
            return 0.0;
        }
        let fade = config.fade_secs.clamp(1e-6, cycle);
        let day_start = config.day_start_secs.rem_euclid(cycle);
        let night_start = config.night_start_secs.rem_euclid(cycle);
        let day_len = (night_start - day_start).rem_euclid(cycle);
        let phase = (self.elapsed - day_start).rem_euclid(cycle);

        let value = if phase < day_len - fade {
            0.0
        } else if phase < day_len {
            // Закат: плавно темнеет к полной ночи к night_start_secs
            (phase - (day_len - fade)) / fade
        } else if phase < cycle - fade {
            1.0
        } else {
            // Рассвет: плавно светлеет к дню к day_start_secs
            1.0 - (phase - (cycle - fade)) / fade
        };
        value.clamp(0.0, 1.0) as f32
    }

    /// Подвал всегда тёмный, независимо от времени суток на улице.
    pub(crate) fn factor_for_level(&self, config: &BalanceConfig, level: i32) -> f32 {
        if level == -1 {
            1.0
        } else {
            self.factor(config)
        }
    }

    /// true, когда сцена уже затемнена больше чем наполовину.
    pub fn is_night(&self, config: &BalanceConfig) -> bool {
        self.factor(config) > 0.5
    }

    /// Игровое время в формате "ЧЧ:ММ" (24 часа = полный игровой цикл)
    pub fn time_string(&self, config: &BalanceConfig) -> String {
        let cycle = config.day_cycle_secs;
        let total_sec = self.elapsed % cycle;
        // Небольшая поправка, чтобы 23:59 не показывалось как 23:58
        // из-за погрешности деления с плавающей точкой.
        let total_min = (total_sec / cycle * 24.0 * 60.0 + 1e-6).floor() as i32;
        let hours = (total_min / 60) % 24;
        let minutes = total_min % 60;
        format!("{:02}:{:02}", hours, minutes)
    }
}
