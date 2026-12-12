// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::scripts::config::BalanceConfig;

// ========================================================================
//  DayNightCycle — цикл день/ночь
// ========================================================================
//  Считает прошедшее время и возвращает коэффициент затенения сцены (0 — день,
//  1 — ночь) с плавными переходами на рассвете и закате. Длительности фаз
//  берутся из BalanceConfig. Этот коэффициент подаётся в шейдер в
//  GameScene::night_factor() и затемняет картинку.

pub struct DayNightCycle {
    elapsed: f64,
}

impl DayNightCycle {
    pub fn new() -> Self {
        Self { elapsed: 0.0 }
    }

    /// Сброс цикла (новый заход в сцену)
    pub fn reset(&mut self) {
        self.elapsed = 0.0;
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
    /// В течение дня — 0, ночью — 1, между ними — линейный плавный переход.
    pub fn factor(&self, config: &BalanceConfig) -> f32 {
        let cycle_sec = self.elapsed % config.day_cycle_secs;
        let fade = config.fade_secs;
        if cycle_sec < config.day_secs {
            0.0
        } else if cycle_sec < config.night_start_secs {
            // Закат: плавно светлеет к полной ночи
            ((cycle_sec - config.day_secs) / fade) as f32
        } else if cycle_sec < config.night_secs {
            1.0
        } else {
            // Рассвет: плавно возвращается к дню
            (1.0 - (cycle_sec - config.night_secs) / fade) as f32
        }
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

    /// Игровое время в формате "T:  ЧЧ:ММ" (24 часа = полный игровой цикл)
    pub fn time_string(&self, config: &BalanceConfig) -> String {
        let cycle = config.day_cycle_secs;
        let total_sec = self.elapsed % cycle;
        // Небольшая поправка, чтобы 23:59 не показывалось как 23:58
        // из-за погрешности деления с плавающей точкой.
        let total_min = (total_sec / cycle * 24.0 * 60.0 + 1e-6).floor() as i32;
        let hours = (total_min / 60) % 24;
        let minutes = total_min % 60;
        format!("T:  {:02}:{:02}", hours, minutes)
    }
}
