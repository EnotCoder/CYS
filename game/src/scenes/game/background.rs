// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  background.rs — экономика магазина, пока игрок находится в подвале
// ========================================================================
//  Магазин не хранится в ECS, пока открыт подвал, поэтому его состояние
//  живёт в LevelState. Здесь оно продолжает жить: коробки пополняются едой,
//  а очередь покупателей приносит деньги и расходует запасы стеллажей,
//  конфет и уличной лавки. Все изменения попадают в сохранённый уровень и
//  восстанавливаются при возвращении в магазин.
// ========================================================================

use super::level::LevelState;
use crate::core::util::rand01;
use crate::scripts::config::BalanceConfig;

pub struct BackgroundShop {
    food_timer: f64,
    sale_timer: f64,
    seed: u64,
}

impl BackgroundShop {
    pub fn new() -> Self {
        Self {
            food_timer: 0.0,
            sale_timer: 0.0,
            seed: 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Обновляет отложенный магазин на `dt` секунд и возвращает заработок.
    /// Пока магазин закрыт, покупатели не приходят, но еда в коробках
    /// продолжает появляться.
    pub fn tick(
        &mut self,
        level: &mut LevelState,
        active: bool,
        cfg: &BalanceConfig,
        dt: f64,
    ) -> i32 {
        self.tick_food(level, cfg, dt);
        if !active || dt <= 0.0 {
            self.sale_timer = 0.0;
            return 0;
        }
        self.tick_shoppers(level, cfg, dt)
    }

    fn tick_food(&mut self, level: &mut LevelState, cfg: &BalanceConfig, dt: f64) {
        let tick = cfg.food_regen_tick.max(0.001);
        self.food_timer += dt;
        let ticks = (self.food_timer / tick).floor();
        if ticks < 1.0 {
            return;
        }
        self.food_timer -= ticks * tick;

        let amount = cfg.food_regen_amount.max(0) as i64;
        if amount == 0 {
            return;
        }
        let total = (ticks as i64).saturating_mul(amount).min(i32::MAX as i64) as i32;

        for obj in &mut level.objects {
            if obj.slot_name != "box" {
                continue;
            }
            let max = if obj.max_food > 0 {
                obj.max_food
            } else {
                cfg.max_food_box
            };
            obj.max_food = max;
            obj.food_count = obj.food_count.saturating_add(total).min(max);
        }
    }

    fn tick_shoppers(&mut self, level: &mut LevelState, cfg: &BalanceConfig, dt: f64) -> i32 {
        let interval = cfg.shopper_spawn_interval.max(0.01);
        self.sale_timer += dt;
        let sales = (self.sale_timer / interval).floor();
        if sales < 1.0 {
            return 0;
        }
        self.sale_timer -= sales * interval;

        let mut income: i32 = 0;
        for _ in 0..(sales as u64).min(10_000) {
            if !Self::has_object(level, "cassa") {
                self.sale_timer = 0.0;
                break;
            }
            let want = crate::npc::interactions::roll_food_count(
                &mut self.seed,
                cfg.shopper_take_food_max,
            );
            let taken = Self::take_food_up_to(level, "rack", want);
            if taken == 0 {
                self.sale_timer = 0.0;
                break;
            }
            let base = cfg.money_at_cassa.saturating_mul(taken);
            income = income.saturating_add(crate::npc::interactions::roll_payment(
                &mut self.seed,
                base,
                cfg.money_random_bonus_max,
            ));
            income = income.saturating_add(self.extra_visit(level, cfg));
        }
        income
    }

    /// Один дополнительный визит после кассы: конфеты, аркада или лавка
    /// мороженого — как в `ShopperNpc::choose_extra`.
    fn extra_visit(&mut self, level: &mut LevelState, cfg: &BalanceConfig) -> i32 {
        let pay = |seed: &mut u64, base: i32| {
            crate::npc::interactions::roll_payment(seed, base, cfg.money_random_bonus_max)
        };
        if cfg.candy_chance > 0.0
            && Self::has_food(level, "candies")
            && self.roll(cfg.candy_chance)
            && Self::take_food(level, "candies")
        {
            return pay(&mut self.seed, cfg.money_at_candy);
        }
        if cfg.arcade_chance > 0.0
            && Self::has_object(level, "arcade_machine")
            && self.roll(cfg.arcade_chance)
        {
            return pay(&mut self.seed, cfg.money_at_arcade);
        }
        if cfg.street_ice_cream_chance > 0.0
            && Self::has_food(level, "street_ice_cream")
            && self.roll(cfg.street_ice_cream_chance)
            && Self::take_food(level, "street_ice_cream")
        {
            return pay(&mut self.seed, cfg.money_at_street_ice_cream);
        }
        0
    }

    fn roll(&mut self, chance: f64) -> bool {
        if chance <= 0.0 {
            return false;
        }
        if chance >= 1.0 {
            return true;
        }
        (rand01(&mut self.seed) as f64) < chance
    }

    fn has_object(level: &LevelState, name: &str) -> bool {
        level.objects.iter().any(|obj| obj.slot_name == name)
    }

    fn has_food(level: &LevelState, name: &str) -> bool {
        level
            .objects
            .iter()
            .any(|obj| obj.slot_name == name && obj.food_count > 0)
    }

    fn take_food(level: &mut LevelState, name: &str) -> bool {
        Self::take_food_up_to(level, name, 1) > 0
    }

    fn take_food_up_to(level: &mut LevelState, name: &str, want: i32) -> i32 {
        for obj in &mut level.objects {
            if obj.slot_name == name && obj.food_count > 0 {
                let taken = want.max(1).min(obj.food_count);
                obj.food_count -= taken;
                return taken;
            }
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::game::level::SavedObject;

    fn object(name: &str, food: i32, max: i32) -> SavedObject {
        SavedObject {
            slot_name: name.to_string(),
            x: 0,
            y: 0,
            food_count: food,
            max_food: max,
            is_carpet: false,
        }
    }

    fn level(objects: Vec<SavedObject>) -> LevelState {
        LevelState {
            map_grid: Vec::new(),
            original_tokens: Default::default(),
            objects,
        }
    }

    fn config() -> BalanceConfig {
        let mut cfg = BalanceConfig::default();
        cfg.food_regen_tick = 1.0;
        cfg.food_regen_amount = 1;
        cfg.shopper_spawn_interval = 1.0;
        cfg.candy_chance = 0.0;
        cfg.arcade_chance = 0.0;
        cfg.street_ice_cream_chance = 0.0;
        cfg.money_random_bonus_max = 0;
        cfg.shopper_take_food_max = 1;
        cfg
    }

    #[test]
    fn boxes_regenerate_food_while_the_shop_is_away() {
        let cfg = config();
        let mut shop = level(vec![object("box", 2, 20)]);
        let mut sim = BackgroundShop::new();

        sim.tick(&mut shop, false, &cfg, 3.5);

        assert_eq!(shop.objects[0].food_count, 5);
    }

    #[test]
    fn regen_does_not_overflow_the_box() {
        let cfg = config();
        let mut shop = level(vec![object("box", 19, 20)]);
        let mut sim = BackgroundShop::new();

        sim.tick(&mut shop, false, &cfg, 10.0);

        assert_eq!(shop.objects[0].food_count, 20);
    }

    #[test]
    fn shoppers_pay_and_consume_rack_food_when_the_shop_is_active() {
        let cfg = config();
        let mut shop = level(vec![
            object("cassa", 0, 0),
            object("rack", 5, 15),
            object("box", 0, 20),
        ]);
        let mut sim = BackgroundShop::new();

        let income = sim.tick(&mut shop, true, &cfg, 2.0);

        assert_eq!(income, cfg.money_at_cassa * 2);
        assert_eq!(shop.objects[1].food_count, 3);
    }

    #[test]
    fn shoppers_stop_when_the_racks_are_empty() {
        let cfg = config();
        let mut shop = level(vec![
            object("cassa", 0, 0),
            object("rack", 1, 15),
            object("box", 0, 20),
        ]);
        let mut sim = BackgroundShop::new();

        let income = sim.tick(&mut shop, true, &cfg, 5.0);

        assert_eq!(income, cfg.money_at_cassa);
        assert_eq!(shop.objects[1].food_count, 0);
    }

    #[test]
    fn a_shopper_can_buy_candy_after_paying() {
        let mut cfg = config();
        cfg.candy_chance = 1.0;
        let mut shop = level(vec![
            object("cassa", 0, 0),
            object("rack", 5, 15),
            object("candies", 4, 10),
        ]);
        let mut sim = BackgroundShop::new();

        let income = sim.tick(&mut shop, true, &cfg, 1.0);

        assert_eq!(income, cfg.money_at_cassa + cfg.money_at_candy);
        assert_eq!(shop.objects[2].food_count, 3);
    }

    #[test]
    fn a_closed_shop_sells_nothing() {
        let cfg = config();
        let mut shop = level(vec![object("cassa", 0, 0), object("rack", 5, 15)]);
        let mut sim = BackgroundShop::new();

        let income = sim.tick(&mut shop, false, &cfg, 5.0);

        assert_eq!(income, 0);
        assert_eq!(shop.objects[1].food_count, 5);
    }

    #[test]
    fn a_shop_without_a_register_sells_nothing() {
        let cfg = config();
        let mut shop = level(vec![object("rack", 5, 15)]);
        let mut sim = BackgroundShop::new();

        let income = sim.tick(&mut shop, true, &cfg, 5.0);

        assert_eq!(income, 0);
        assert_eq!(shop.objects[0].food_count, 5);
    }

    #[test]
    fn background_sales_randomize_food_taken_and_income() {
        let mut cfg = config();
        cfg.money_at_cassa = 5;
        cfg.shopper_take_food_max = 3;
        cfg.money_random_bonus_max = 2;
        cfg.candy_chance = 0.0;
        cfg.arcade_chance = 0.0;
        cfg.street_ice_cream_chance = 0.0;
        let mut shop = level(vec![
            object("cassa", 0, 0),
            object("rack", 1000, 1000),
        ]);
        let mut sim = BackgroundShop::new();

        let mut incomes = Vec::new();
        for _ in 0..60 {
            let before_food = shop.objects[1].food_count;
            let income = sim.tick(&mut shop, true, &cfg, 1.0);
            let food_taken = before_food - shop.objects[1].food_count;
            assert!((1..=3).contains(&food_taken), "food_taken={food_taken}");
            assert!(
                (cfg.money_at_cassa * food_taken
                    ..=cfg.money_at_cassa * food_taken + cfg.money_random_bonus_max)
                    .contains(&income),
                "income={income} for food_taken={food_taken}"
            );
            incomes.push(income);
        }
        incomes.sort_unstable();
        incomes.dedup();
        assert!(incomes.len() >= 2, "доход должен зависеть от рандома");
    }
}
