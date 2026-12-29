// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::core::constants::*;
use crate::core::util::rand01;
use crate::data::map::pathfinding::Node;
use crate::ecs::components::{FoodStorage, ObjectTag, Transform};
use crate::GroupInfoResource;
use crate::npc::characters::{NpcKind, Thought};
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

/// Краткая информация о покупателе под курсором (для облачка мысли).
#[derive(Debug, Clone, Copy)]
pub struct NpcHover {
    pub kind: NpcKind,
    pub seed: u32,
    pub state: i32,
    pub going_to_rival: bool,
    pub pos: (f32, f32),
}

impl NpcHover {
    pub fn thought(&self) -> Thought {
        self.kind.thought(self.seed, self.state, self.going_to_rival)
    }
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
            let kind = if mark {
                NpcKind::Mark
            } else {
                // Обычный тип случаен; счётчик спавнов добавляет разнообразие seed.
                let mixed = seed ^ (self.index as u32).wrapping_mul(0x9E37_79B9);
                self.index = self.index.wrapping_add(1);
                NpcKind::random_regular(mixed)
            };
            let shopper = if go_rival {
                ShopperNpc::spawn_rival(
                    ecs,
                    walkable,
                    spawn_node,
                    Node::new(RIVAL_SHOP_X, RIVAL_SHOP_Y),
                    kind,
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
                    kind,
                )
            };
            if let Some(shopper) = shopper {
                self.shoppers.push(shopper);
            }
        }
    }

    /// Ближайший живой покупатель под мировой точкой (без `despawning`).
    pub fn hit_test(&self, wx: f32, wy: f32) -> Option<NpcHover> {
        let mut best: Option<(f32, NpcHover)> = None;
        for shopper in &self.shoppers {
            if shopper.is_despawning() {
                continue;
            }
            let (px, py) = shopper.pos();
            let dx = wx - px;
            let dy = wy - py;
            if dx.abs() > NPC_HIT_HALF || dy.abs() > NPC_HIT_HALF {
                continue;
            }
            let d2 = dx * dx + dy * dy;
            if best.as_ref().map_or(true, |(best_d, _)| d2 < *best_d) {
                best = Some((
                    d2,
                    NpcHover {
                        kind: shopper.kind(),
                        seed: shopper.seed(),
                        state: shopper.state_int(),
                        going_to_rival: shopper.is_rival_visitor(),
                        pos: (px, py),
                    },
                ));
            }
        }
        best.map(|(_, hover)| hover)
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
        is_night: bool,
    ) {
        let spawn_interval = if is_night {
            config.shopper_spawn_interval_night.max(0.0)
        } else {
            config.shopper_spawn_interval.max(0.0)
        };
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
            && self.timer >= spawn_interval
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

        manager.tick(&mut ecs, 0.1, &walkable, true, &config, None, true, false);
        assert_eq!(manager.mark_count(), 1);

        manager.tick(&mut ecs, 0.1, &walkable, true, &config, None, true, false);
        assert_eq!(manager.mark_count(), 1);
    }

    #[test]
    fn zero_chance_never_spawns_mark() {
        let mut ecs = ready_shop();
        let walkable = load_walkable_cells();
        let config = fast_config(0.0);
        let mut manager = ShopperManager::new();

        for _ in 0..3 {
            manager.tick(&mut ecs, 0.1, &walkable, true, &config, None, true, false);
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
    fn night_spawn_is_slower_than_day() {
        let mut day_ecs = ready_shop();
        let mut night_ecs = ready_shop();
        let walkable = load_walkable_cells();
        let mut config = fast_config(0.0);
        config.shopper_spawn_interval = 1.0;
        config.shopper_spawn_interval_night = 5.0;
        config.shopper_spawn_cooldown = 0.0;
        config.max_shoppers = 10;

        let mut day = ShopperManager::new();
        let mut night = ShopperManager::new();

        // 3.2s with interval 1.0 (day) vs 5.0 (night): day should spawn, night should not.
        for _ in 0..32 {
            day.tick(&mut day_ecs, 0.1, &walkable, true, &config, None, true, false);
            night.tick(&mut night_ecs, 0.1, &walkable, true, &config, None, true, true);
        }

        assert!(day.shoppers.len() > night.shoppers.len(), "day should spawn more than night: day={} night={}", day.shoppers.len(), night.shoppers.len());
        assert_eq!(night.shoppers.len(), 0, "night should not spawn yet within 3.2s interval=5.0");
    }

    #[test]
    fn regular_spawns_include_new_characters_and_never_peter_or_mark() {
        let mut ecs = ready_shop();
        let walkable = load_walkable_cells();
        let config = fast_config(0.0);
        let mut manager = ShopperManager::new();

        manager.refill(&mut ecs, &walkable, &config, 22, true);

        assert_eq!(manager.shoppers.len(), 22);
        let mut ids = HashSet::new();
        for shopper in &manager.shoppers {
            let id = shopper.kind().id();
            assert!(!shopper.is_mark(), "при mark_chance=0 Марка быть не должно");
            assert_ne!(id, "peter", "Питер не спавнится как покупатель");
            assert!(matches!(
                shopper.kind(),
                NpcKind::Bob
                    | NpcKind::Player
                    | NpcKind::Sasha
                    | NpcKind::Alice
                    | NpcKind::Kate
                    | NpcKind::Pavel
            ));
            ids.insert(id);
        }
        assert!(ids.len() >= 2, "обычные типы должны перемешиваться: {ids:?}");
    }

    #[test]
    fn hit_test_picks_the_nearest_live_shopper_and_skips_despawning() {
        let mut ecs = ready_shop();
        let walkable = load_walkable_cells();
        let alice = ShopperNpc::spawn(
            &mut ecs,
            &walkable,
            Node::new(0, -3),
            Node::new(0, -3),
            Node::new(2, -3),
            None,
            None,
            None,
            NpcKind::Alice,
        )
        .expect("Алиса не заспавнилась");
        let pavel = ShopperNpc::spawn(
            &mut ecs,
            &walkable,
            Node::new(1, -3),
            Node::new(0, -3),
            Node::new(2, -3),
            None,
            None,
            None,
            NpcKind::Pavel,
        )
        .expect("Павел не заспавнился");
        let p1 = alice.pos();
        let p2 = pavel.pos();
        assert!((p2.0 - p1.0 - 1.0).abs() < 1e-4);

        let mut manager = ShopperManager::new();
        manager.shoppers.push(alice);
        manager.shoppers.push(pavel);

        // Обе точки в пределах хитбокса: ближе к (0.6, y) стоит Павел.
        let hover = manager
            .hit_test(p1.0 + 0.6, p1.1)
            .expect("под курсором должен быть покупатель");
        assert_eq!(hover.kind, NpcKind::Pavel);
        assert_eq!(hover.pos, p2);
        assert_eq!(hover.thought(), NpcKind::Pavel.thought(hover.seed, hover.state, hover.going_to_rival));

        // Ушедший (despawning) покупатель не ловится курсором.
        manager.shoppers[1].request_despawn();
        assert!(manager.hit_test(p2.0, p2.1).is_none());
        let hover = manager
            .hit_test(p1.0 + 0.3, p1.1)
            .expect("живая Алиса остаётся под курсором");
        assert_eq!(hover.kind, NpcKind::Alice);

        // Мимо хитбокса — nil.
        assert!(manager.hit_test(p1.0 + 0.8, p1.1).is_none());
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
