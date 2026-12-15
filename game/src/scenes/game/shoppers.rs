// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::core::constants::*;
use crate::core::util::rand01;
use crate::data::map::pathfinding::Node;
use crate::ecs::components::{FoodStorage, ObjectTag, Transform};
use crate::GroupInfoResource;
use crate::npc::ShopperNpc;
use crate::scripts::config::BalanceConfig;
use crate::scripts::npc::NpcScript;
use crate::EcsAdapter;
use specs::Join;
use specs::WorldExt;
use std::collections::HashSet;

// ========================================================================
//  ShopperManager — менеджер покупателей
// ========================================================================
//  Периодически спавнит покупателей (ShopperNpc) в точке входа магазина,
//  пока есть стеллажи с едой и открытая касса. Направляет их к случайным
//  стеллажам, кассе, аркаде, уличной лавке мороженого и выходу. Управляет
//  таймингами спавна и паузой после ухода покупателя. Редко спавнится Марк,
//  при этом одновременно в магазине может находиться только один Марк.

fn roll_mark(seed: u32, chance: f64) -> bool {
    if chance <= 0.0 {
        return false;
    }
    if chance >= 1.0 {
        return true;
    }
    let mut state = seed as u64;
    (rand01(&mut state) as f64) < chance
}

pub struct ShopperManager {
    shoppers: Vec<ShopperNpc>,
    timer: f64,
    index: usize,
    exit_cooldown: f64,
}

impl ShopperManager {
    pub fn new() -> Self {
        Self {
            shoppers: Vec::new(),
            timer: 0.0,
            index: 0,
            exit_cooldown: 0.0,
        }
    }

    /// Полный сброс (новый уровень/вход в игру): убирает всех покупателей
    pub fn clear(&mut self) {
        self.shoppers.clear();
        self.timer = 0.0;
        self.index = 0;
        self.exit_cooldown = 0.0;
    }

    /// Включает/выключает магазин: при выключении все покупатели уходят
    pub fn set_active(&mut self, active: bool) {
        for shopper in &mut self.shoppers {
            if active {
                // Возвращаем к покупкам только тех, кто ещё не взял товар
                if !shopper.has_taken_food() {
                    shopper.set_exiting(false);
                }
            } else {
                shopper.set_exiting(true);
            }
        }
    }

    /// Создаёт одного нового покупателя: выбирает случайные стеллаж и кассу
    /// с едой, затем спавнит NPC на точке входа. Если сделка с Питером не
    /// закрыта, часть покупателей уходит к конкуренту.
    fn spawn_shopper(
        &mut self,
        ecs: &mut EcsAdapter,
        walkable: &HashSet<Node>,
        config: &BalanceConfig,
        rival_deal_paid: bool,
    ) {
        // Собираем позиции всех касс, стеллажей/витрин и дополнительных целей
        let (all_racks, all_cassas, all_candies, all_arcades, all_ice_creams) = {
            let tags = ecs.world.read_storage::<ObjectTag>();
            let foods = ecs.world.read_storage::<FoodStorage>();
            let transforms = ecs.world.read_storage::<Transform>();
            let mut racks = Vec::new();
            let mut cassas = Vec::new();
            let mut candies = Vec::new();
            let mut arcades = Vec::new();
            let mut ice_creams = Vec::new();
            for (tag, transform) in (&tags, &transforms).join() {
                if tag.name == "cassa" {
                    cassas.push(Node::new(
                        transform.position[0] as i32,
                        transform.position[1] as i32,
                    ));
                }
            }
            for (tag, food, transform) in (&tags, &foods, &transforms).join() {
                if tag.name == "rack" && food.food_count > 0 {
                    // Клетка перед стеллажом, куда подходят покупатели
                    racks.push(Node::new(
                        transform.position[0] as i32,
                        transform.position[1] as i32 + 1,
                    ));
                }
                if tag.name == "candies" && food.food_count > 0 {
                    candies.push(Node::new(
                        transform.position[0] as i32,
                        transform.position[1] as i32,
                    ));
                }
            }
            // Дополнительные цели: клетки, куда покупатель подходит.
            let groups = ecs.world.read_resource::<GroupInfoResource>();
            for group in groups.groups.values() {
                if group.name == "arcade_machine" {
                    let access = Node::new(group.pos_x, group.pos_y + 1);
                    if walkable.contains(&access) {
                        arcades.push(access);
                    }
                } else if group.name == "street_ice_cream" {
                    let access = Node::new(group.pos_x + 1, group.pos_y + 2);
                    if walkable.contains(&access) {
                        ice_creams.push(access);
                    }
                }
            }
            (racks, cassas, candies, arcades, ice_creams)
        };
        if !all_racks.is_empty() && !all_cassas.is_empty() {
            // Случайный выбор целей через время системы (играет роль seed)
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos();
            let rack = all_racks[(seed as usize) % all_racks.len()];
            let cassa = all_cassas[((seed >> 16) as usize) % all_cassas.len()];
            let candy_pos = if !all_candies.is_empty() {
                Some(all_candies[((seed >> 8) as usize) % all_candies.len()])
            } else {
                None
            };
            let arcade_pos = if !all_arcades.is_empty() {
                Some(all_arcades[((seed >> 24) as usize) % all_arcades.len()])
            } else {
                None
            };
            let ice_cream_pos = if !all_ice_creams.is_empty() {
                Some(all_ice_creams[(seed.wrapping_mul(31) as usize) % all_ice_creams.len()])
            } else {
                None
            };
            let spawn_node = crate::data::map::shopper_spawn_point();
            // Пока сделка с Питером не закрыта, половина покупателей уходит к конкуренту.
            let go_rival = !rival_deal_paid && (seed & 1 == 0);
            // Марк приходит редко и не должен дублироваться, пока первый ещё в магазине.
            let mark = !go_rival
                && !self.shoppers.iter().any(ShopperNpc::is_mark)
                && roll_mark(seed, config.mark_chance);
            let (tex_idle, tex_walk_1, tex_walk_2) = if mark {
                (TEX_MARK_IDLE, TEX_MARK_WALK_1, TEX_MARK_WALK_2)
            } else {
                // Обычный внешний вид меняется по кругу (3 набора текстур).
                let tex_set = self.index % 3;
                self.index += 1;
                match tex_set {
                    0 => (TEX_BOB_IDLE, TEX_BOB_WALK_1, TEX_BOB_WALK_2),
                    1 => (TEX_PLAYER_IDLE, TEX_PLAYER_WALK_1, TEX_PLAYER_WALK_2),
                    _ => (TEX_SASHA_IDLE, TEX_SASHA_WALK_1, TEX_SASHA_WALK_2),
                }
            };
            let shopper = if go_rival {
                ShopperNpc::spawn_rival(
                    ecs,
                    walkable,
                    spawn_node,
                    Node::new(RIVAL_SHOP_X, RIVAL_SHOP_Y),
                    tex_idle,
                    tex_walk_1,
                    tex_walk_2,
                )
            } else {
                ShopperNpc::spawn(
                    ecs,
                    walkable,
                    spawn_node,
                    rack,
                    cassa,
                    candy_pos,
                    arcade_pos,
                    ice_cream_pos,
                    tex_idle,
                    tex_walk_1,
                    tex_walk_2,
                )
            };
            if let Some(shopper) = shopper {
                self.shoppers.push(shopper);
            }
        }
    }

    /// Применяет новый пак к уже spawned покупателям.
    pub fn refresh_pack(&mut self, ecs: &mut EcsAdapter) {
        for shopper in &mut self.shoppers {
            shopper.refresh_pack(ecs);
        }
    }

    /// Ежекадровая логика: спавн по таймеру до лимита, обновление всех NPC,
    /// удаление ушедших и установка паузы перед следующим спавном
    pub fn tick(
        &mut self,
        ecs: &mut EcsAdapter,
        dt: f64,
        walkable: &HashSet<Node>,
        active: bool,
        config: &BalanceConfig,
        npc_script: Option<&NpcScript>,
        rival_deal_paid: bool,
    ) {
        self.timer += dt;
        // После ухода покупателя ждём cooldown, затем разрешаем спавн
        if self.exit_cooldown > 0.0 {
            self.exit_cooldown -= dt;
            if self.exit_cooldown <= 0.0 && active && self.shoppers.len() < config.max_shoppers {
                self.timer = 0.0;
                self.spawn_shopper(ecs, walkable, config, rival_deal_paid);
            }
        }
        // Обычный спавн: магазин активен и прошло время между появлениями
        if active
            && self.timer >= config.shopper_spawn_interval
            && self.shoppers.len() < config.max_shoppers
            && self.exit_cooldown <= 0.0
        {
            self.timer = 0.0;
            self.spawn_shopper(ecs, walkable, config, rival_deal_paid);
        }
        // Обновляем всех покупателей; закончивших покупку удаляем из мира
        let prev_len = self.shoppers.len();
        self.shoppers.retain_mut(|shopper| {
            let done = shopper.update(ecs, dt, walkable, npc_script);
            if done {
                shopper.despawn(ecs);
            }
            !done
        });
        if self.shoppers.len() < prev_len {
            self.exit_cooldown = config.shopper_spawn_cooldown;
        }
    }

    /// Заново населяет магазин после возвращения с другого уровня: мир был
    /// очищен, поэтому покупатели создаются с нуля, чтобы не казалось, что
    /// все посетители разом ушли.
    pub fn refill(
        &mut self,
        ecs: &mut EcsAdapter,
        walkable: &HashSet<Node>,
        config: &BalanceConfig,
        count: usize,
        rival_deal_paid: bool,
    ) {
        self.clear();
        for _ in 0..count.min(config.max_shoppers) {
            self.spawn_shopper(ecs, walkable, config, rival_deal_paid);
        }
    }

    #[cfg(test)]
    fn mark_count(&self) -> usize {
        self.shoppers.iter().filter(|s| s.is_mark()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::map::load_walkable_cells;
    use crate::tests::helpers::{add_object, ecs_with_map, set_food};

    fn ready_shop() -> EcsAdapter {
        let mut ecs = ecs_with_map();
        let rack = add_object(&mut ecs, "rack", -1, -3);
        set_food(&mut ecs, rack, 5, 15);
        add_object(&mut ecs, "cassa", 2, -3);
        ecs
    }

    fn fast_config(mark_chance: f64) -> BalanceConfig {
        let mut config = BalanceConfig::default();
        config.shopper_spawn_interval = 0.0;
        config.shopper_spawn_cooldown = 0.0;
        config.mark_chance = mark_chance;
        config
    }

    #[test]
    fn mark_roll_respects_bounds() {
        for seed in 0..64 {
            assert!(!roll_mark(seed, 0.0));
            assert!(roll_mark(seed, 1.0));
        }
    }

    #[test]
    fn two_marks_cannot_be_in_the_same_shop() {
        let mut ecs = ready_shop();
        let walkable = load_walkable_cells();
        let config = fast_config(1.0);
        let mut manager = ShopperManager::new();

        manager.tick(&mut ecs, 0.1, &walkable, true, &config, None, true);
        assert_eq!(manager.mark_count(), 1);

        manager.tick(&mut ecs, 0.1, &walkable, true, &config, None, true);
        assert_eq!(manager.mark_count(), 1);
    }

    #[test]
    fn zero_chance_never_spawns_mark() {
        let mut ecs = ready_shop();
        let walkable = load_walkable_cells();
        let config = fast_config(0.0);
        let mut manager = ShopperManager::new();

        for _ in 0..3 {
            manager.tick(&mut ecs, 0.1, &walkable, true, &config, None, true);
        }
        assert_eq!(manager.mark_count(), 0);
    }

    #[test]
    fn refill_fills_an_empty_shop_after_a_level_switch() {
        let mut ecs = ready_shop();
        let walkable = load_walkable_cells();
        let config = fast_config(0.0);
        let mut manager = ShopperManager::new();

        manager.refill(&mut ecs, &walkable, &config, 4, true);

        assert_eq!(manager.shoppers.len(), 4);
    }

    #[test]
    fn refill_never_exceeds_the_shopper_limit() {
        let mut ecs = ready_shop();
        let walkable = load_walkable_cells();
        let mut config = fast_config(0.0);
        config.max_shoppers = 2;
        let mut manager = ShopperManager::new();

        manager.refill(&mut ecs, &walkable, &config, 10, true);

        assert_eq!(manager.shoppers.len(), 2);
    }
}
