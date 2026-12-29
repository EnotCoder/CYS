// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  achievements_tests — проверка триггеров достижений без GPU.
//  Глобальное состояние изолировано thread-local и сбрасывается в каждом тесте.
// ========================================================================

use specs::WorldExt;

use crate::achievements::{self, Achievement};
use crate::data::map::pathfinding::Node;
use crate::data::map::{load_walkable_cells, shopper_spawn_point};
use crate::data::{add, get_slot_vec, make_slot};
use crate::ecs::components::{BasementPlaced, BusyCassas, Money, ShopOwned};
use crate::npc::characters::NpcKind;
use crate::npc::ShopperNpc;
use crate::scripts::config::BalanceConfig;
use crate::scripts::npc::apply_add_money;
use crate::tests::helpers::add_object;
use crate::EcsAdapter;

fn place(ecs: &mut EcsAdapter, name: &str, x: i32, y: i32) {
    let mut slots = get_slot_vec();
    slots[0] = make_slot(name);
    add(ecs, &mut slots, 0, x, y);
}

fn configure(ecs: &mut EcsAdapter, update: impl FnOnce(&mut BalanceConfig)) {
    let mut cfg = (*ecs.world.read_resource::<BalanceConfig>()).clone();
    update(&mut cfg);
    *ecs.world.write_resource::<BalanceConfig>() = cfg;
}

fn spawn_shopper(
    ecs: &mut EcsAdapter,
    rack: Node,
    cassa: Node,
) -> ShopperNpc {
    let walkable = load_walkable_cells();
    ShopperNpc::spawn(
        ecs,
        &walkable,
        shopper_spawn_point(),
        rack,
        cassa,
        None,
        None,
        None,
        NpcKind::Bob,
    )
    .expect("нет пути от входа до стеллажа")
}

#[test]
fn unlock_is_global_deduplicated_and_queues_notifications() {
    achievements::reset_for_tests();

    assert!(!achievements::is_unlocked(Achievement::HelloWorld));
    assert_eq!(achievements::unlocked_count(), 0);

    assert!(achievements::unlock(Achievement::HelloWorld));
    assert!(!achievements::unlock(Achievement::HelloWorld));
    assert!(achievements::is_unlocked(Achievement::HelloWorld));
    assert_eq!(achievements::unlocked_count(), 1);
    assert_eq!(
        achievements::take_pending(),
        vec![Achievement::HelloWorld]
    );

    assert!(achievements::take_pending().is_empty());
    assert!(achievements::unlock(Achievement::ThanksMark));
    assert_eq!(
        achievements::take_pending(),
        vec![Achievement::ThanksMark]
    );
}

#[test]
fn basement_placement_unlocks_achievement_only_on_success() {
    achievements::reset_for_tests();
    let mut ecs = crate::tests::helpers::ecs_with_map();
    ecs.world.write_resource::<Money>().0 = 0;
    ecs.world
        .write_resource::<ShopOwned>()
        .0
        .push("basement".to_string());

    place(&mut ecs, "basement", 0, 0);
    assert!(!ecs.world.read_resource::<BasementPlaced>().0);
    assert!(!achievements::is_unlocked(Achievement::InTheBowels));
    assert!(achievements::take_pending().is_empty());

    let mut ecs = crate::tests::helpers::ecs_with_map();
    ecs.world
        .write_resource::<ShopOwned>()
        .0
        .push("basement".to_string());
    place(&mut ecs, "basement", 0, 0);

    assert!(ecs.world.read_resource::<BasementPlaced>().0);
    assert!(achievements::is_unlocked(Achievement::InTheBowels));
    assert_eq!(
        achievements::take_pending(),
        vec![Achievement::InTheBowels]
    );

    place(&mut ecs, "basement", 2, 0);
    assert!(achievements::take_pending().is_empty());
}

#[test]
fn shopper_cassa_income_unlocks_steady_income() {
    achievements::reset_for_tests();
    let mut ecs = crate::tests::helpers::ecs_with_map();
    add_object(&mut ecs, "rack", 0, -3);
    add_object(&mut ecs, "cassa", 2, -3);
    configure(&mut ecs, |cfg| {
        cfg.candy_chance = 0.0;
        cfg.arcade_chance = 0.0;
        cfg.street_ice_cream_chance = 0.0;
        cfg.money_random_bonus_max = 0;
    });
    let (wait, income) = {
        let cfg = ecs.world.read_resource::<BalanceConfig>();
        (cfg.cassa_wait_secs, cfg.money_at_cassa)
    };
    assert!(income > 0);

    let walkable = load_walkable_cells();
    let mut npc = spawn_shopper(&mut ecs, Node::new(0, -3), Node::new(2, -3));
    npc.set_state_int(3);
    npc.set_state_timer(wait);
    npc.set_exiting(false);
    ecs.world.write_resource::<BusyCassas>().0.insert((2, -3));
    let money_before = ecs.world.read_resource::<Money>().0;

    assert!(!npc.update(&mut ecs, wait * 2.0, &walkable, None));

    assert_eq!(ecs.world.read_resource::<Money>().0, money_before + income);
    assert!(achievements::is_unlocked(Achievement::SteadyIncome));
    assert_eq!(
        achievements::take_pending(),
        vec![Achievement::SteadyIncome]
    );
}

#[test]
fn zero_cassa_income_does_not_unlock_steady_income() {
    achievements::reset_for_tests();
    let mut ecs = crate::tests::helpers::ecs_with_map();
    add_object(&mut ecs, "rack", 0, -3);
    add_object(&mut ecs, "cassa", 2, -3);
    configure(&mut ecs, |cfg| {
        cfg.money_at_cassa = 0;
        cfg.candy_chance = 0.0;
        cfg.arcade_chance = 0.0;
        cfg.street_ice_cream_chance = 0.0;
    });
    let wait = ecs
        .world
        .read_resource::<BalanceConfig>()
        .cassa_wait_secs;
    let walkable = load_walkable_cells();
    let mut npc = spawn_shopper(&mut ecs, Node::new(0, -3), Node::new(2, -3));
    npc.set_state_int(3);
    npc.set_state_timer(wait);
    npc.set_exiting(false);
    ecs.world.write_resource::<BusyCassas>().0.insert((2, -3));

    assert!(!npc.update(&mut ecs, wait * 2.0, &walkable, None));

    assert!(!achievements::is_unlocked(Achievement::SteadyIncome));
    assert!(achievements::take_pending().is_empty());
}

#[test]
fn lua_add_money_unlocks_steady_income_only_when_positive() {
    achievements::reset_for_tests();
    let mut ecs = crate::tests::helpers::ecs_with_map();
    let money_before = ecs.world.read_resource::<Money>().0;

    apply_add_money(&mut ecs, -10);
    assert_eq!(ecs.world.read_resource::<Money>().0, money_before - 10);
    assert!(!achievements::is_unlocked(Achievement::SteadyIncome));
    assert!(achievements::take_pending().is_empty());

    apply_add_money(&mut ecs, 25);
    assert_eq!(ecs.world.read_resource::<Money>().0, money_before + 15);
    assert!(achievements::is_unlocked(Achievement::SteadyIncome));
    assert_eq!(
        achievements::take_pending(),
        vec![Achievement::SteadyIncome]
    );
}
