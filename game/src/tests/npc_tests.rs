// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  npc_tests — покупатель: автомат состояний, движение, еда/конфеты,
//  кассы, маршрутизация и фейд-аут.
// ========================================================================

use specs::WorldExt;

use crate::data::map::pathfinding::Node;
use crate::data::map::{load_walkable_cells, shopper_spawn_point};
use crate::ecs::components::{BusyCassas, BusySpots, FoodStorage, Money, Transform};
use crate::npc::characters::{
    personal_speed, NpcKind, REGULAR_NPC_KINDS,
};
use crate::npc::ShopperNpc;
use crate::scripts::config::BalanceConfig;
use crate::tests::helpers::{add_object, ecs_with_map, first_entity, set_food};
use crate::EcsAdapter;

fn spawn(ecs: &mut EcsAdapter, rack: Node, cassa: Node, candy: Option<Node>) -> ShopperNpc {
    spawn_with_extras(ecs, rack, cassa, candy, None, None)
}

fn spawn_with_extras(
    ecs: &mut EcsAdapter,
    rack: Node,
    cassa: Node,
    candy: Option<Node>,
    arcade: Option<Node>,
    ice_cream: Option<Node>,
) -> ShopperNpc {
    spawn_kind_with_extras(
        ecs,
        NpcKind::Bob,
        shopper_spawn_point(),
        rack,
        cassa,
        candy,
        arcade,
        ice_cream,
    )
}

fn spawn_kind_with_extras(
    ecs: &mut EcsAdapter,
    kind: NpcKind,
    spawn_pos: Node,
    rack: Node,
    cassa: Node,
    candy: Option<Node>,
    arcade: Option<Node>,
    ice_cream: Option<Node>,
) -> ShopperNpc {
    let walkable = load_walkable_cells();
    ShopperNpc::spawn(
        ecs,
        &walkable,
        spawn_pos,
        rack,
        cassa,
        candy,
        arcade,
        ice_cream,
        kind,
    )
    .expect("нет пути от входа до стеллажа")
}

fn configure(ecs: &mut EcsAdapter, update: impl FnOnce(&mut BalanceConfig)) {
    let mut cfg = (*ecs.world.read_resource::<BalanceConfig>()).clone();
    update(&mut cfg);
    *ecs.world.write_resource::<BalanceConfig>() = cfg;
}

fn food_of(ecs: &EcsAdapter, entity: specs::Entity) -> Option<(i32, i32)> {
    ecs.world
        .read_storage::<FoodStorage>()
        .get(entity)
        .map(|f| (f.food_count, f.max_food))
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

#[test]
fn state_int_roundtrips_for_all_states() {
    let mut ecs = ecs_with_map();
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);

    for state in 1..=10 {
        npc.set_state_int(state);
        assert_eq!(npc.state_int(), state);
    }
    // Неизвестное значение сбрасывает в «идёт к стеллажу».
    npc.set_state_int(99);
    assert_eq!(npc.state_int(), 1);
    npc.set_state_int(-1);
    assert_eq!(npc.state_int(), 1);
}

#[test]
fn mark_textures_are_recognized_as_a_separate_shopper() {
    let mut ecs = ecs_with_map();
    let walkable = load_walkable_cells();
    let mark = ShopperNpc::spawn(
        &mut ecs,
        &walkable,
        shopper_spawn_point(),
        Node::new(0, -3),
        Node::new(2, -3),
        None,
        None,
        None,
        NpcKind::Mark,
    )
    .expect("нет пути от входа до стеллажа");

    assert!(mark.is_mark());
    assert!(!spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None).is_mark());
}

#[test]
fn take_food_with_max_one_takes_one_item_per_call() {
    let mut ecs = ecs_with_map();
    configure(&mut ecs, |cfg| cfg.shopper_take_food_max = 1);
    let gid = add_object(&mut ecs, "rack", -1, -3);
    set_food(&mut ecs, gid, 2, 15);
    let rack_entity = first_entity(&ecs, gid);
    let mut npc = spawn(&mut ecs, Node::new(-1, -2), Node::new(2, -3), None);

    assert_eq!(food_of(&ecs, rack_entity), Some((2, 15)));
    assert!(npc.take_food(&mut ecs));
    assert_eq!(food_of(&ecs, rack_entity), Some((1, 15)));
    assert_eq!(npc.food_taken_count(), 1);
    assert!(npc.has_taken_food());
    assert!(npc.is_food_taken());

    assert!(npc.take_food(&mut ecs));
    assert_eq!(food_of(&ecs, rack_entity), Some((0, 15)));
    assert!(!npc.take_food(&mut ecs), "пустой стеллаж не отдаёт еду");
    assert_eq!(food_of(&ecs, rack_entity), Some((0, 15)));
}

#[test]
fn take_food_takes_random_amount_bounded_by_max_and_stock() {
    let mut ecs = ecs_with_map();
    configure(&mut ecs, |cfg| cfg.shopper_take_food_max = 3);
    let gid = add_object(&mut ecs, "rack", -1, -3);
    set_food(&mut ecs, gid, 500, 500);
    let rack_entity = first_entity(&ecs, gid);

    let mut seen = std::collections::HashSet::new();
    for _ in 0..40 {
        let mut npc = spawn(&mut ecs, Node::new(-1, -2), Node::new(2, -3), None);
        let before = food_of(&ecs, rack_entity).unwrap().0;
        assert!(npc.take_food(&mut ecs));
        let after = food_of(&ecs, rack_entity).unwrap().0;
        let taken = npc.food_taken_count();
        assert!((1..=3).contains(&taken), "ожидали 1..=3, получили {taken}");
        assert_eq!(before - after, taken);
        assert_eq!(npc.food_taken_count(), taken);
        seen.insert(taken);
    }
    assert!(seen.len() >= 2, "количество взятой еды должно быть случайным");

    // Остаток меньше желаемого: покупатель забирает сколько есть, но не больше max.
    set_food(&mut ecs, gid, 2, 60);
    let mut npc = spawn(&mut ecs, Node::new(-1, -2), Node::new(2, -3), None);
    assert!(npc.take_food(&mut ecs));
    assert!((1..=2).contains(&npc.food_taken_count()));
    assert_eq!(food_of(&ecs, rack_entity).unwrap().0, 2 - npc.food_taken_count());
}

#[test]
fn take_food_accepts_the_lower_cell_of_a_two_tall_rack() {
    let mut ecs = ecs_with_map();
    let gid = add_object(&mut ecs, "rack", 0, -4);
    // Еда лежит на верхней клетке (y = -4), а покупатель стоит на нижней (y = -3).
    let upper = first_entity(&ecs, gid);
    ecs.world
        .write_storage::<FoodStorage>()
        .insert(
            upper,
            FoodStorage {
                food_count: 1,
                max_food: 15,
            },
        )
        .ok();

    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    assert!(npc.take_food(&mut ecs));
    assert_eq!(food_of(&ecs, upper), Some((0, 15)));
}

#[test]
fn take_candy_requires_a_position_and_food() {
    let mut ecs = ecs_with_map();
    let gid = add_object(&mut ecs, "candies", 1, -3);
    set_food(&mut ecs, gid, 1, 10);
    let candy_entity = first_entity(&ecs, gid);

    let mut npc = spawn(
        &mut ecs,
        Node::new(0, -3),
        Node::new(2, -3),
        Some(Node::new(1, -3)),
    );
    assert!(npc.candy_exists(&ecs));
    assert!(npc.take_candy(&mut ecs));
    assert_eq!(food_of(&ecs, candy_entity), Some((0, 10)));
    assert!(!npc.candy_exists(&ecs));
    assert!(!npc.take_candy(&mut ecs));

    // Без candy_pos конфет нет, даже если объект стоит.
    set_food(&mut ecs, gid, 5, 10);
    let mut no_candy = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    assert!(!no_candy.candy_exists(&ecs));
    assert!(!no_candy.take_candy(&mut ecs));
}

#[test]
fn cassa_exists_checks_the_exact_cell() {
    let mut ecs = ecs_with_map();
    let npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    assert!(!npc.cassa_exists(&ecs));
    assert!(ShopperNpc::find_any_cassa(&ecs).is_none());

    add_object(&mut ecs, "cassa", 2, -3);
    assert!(npc.cassa_exists(&ecs));
    assert_eq!(ShopperNpc::find_any_cassa(&ecs), Some(Node::new(2, -3)));

    let no_cassa = spawn(&mut ecs, Node::new(0, -3), Node::new(5, 0), None);
    assert!(
        !no_cassa.cassa_exists(&ecs),
        "касса на другой клетке не считается"
    );
}

#[test]
fn reroute_to_cassa_moves_the_busy_marker_and_state() {
    let mut ecs = ecs_with_map();
    add_object(&mut ecs, "cassa", 2, -3);
    add_object(&mut ecs, "cassa", 4, -3);
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    ecs.world.write_resource::<BusyCassas>().0.insert((2, -3));

    let walkable = load_walkable_cells();
    npc.reroute_to_cassa(&mut ecs, &walkable, Node::new(4, -3));

    assert_eq!(npc.cassa_pos(), Node::new(4, -3));
    assert_eq!(npc.state_int(), 2);
    let busy = &ecs.world.read_resource::<BusyCassas>().0;
    assert!(busy.contains(&(4, -3)));
    assert!(!busy.contains(&(2, -3)));
}

#[test]
fn walk_toward_never_moves_faster_than_speed_per_frame() {
    let mut ecs = ecs_with_map();
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    let speed = npc.personal_speed();

    for dt in [0.001, 0.01, 0.05] {
        let before = npc.pos();
        npc.walk_toward(&mut ecs, dt);
        let moved = dist(before, npc.pos());
        assert!(
            moved <= speed * dt as f32 + 1e-4,
            "шаг {moved} больше {speed}*{dt}"
        );
    }
}

#[test]
fn walk_toward_reaches_the_rack_and_updates_the_sprite() {
    let mut ecs = ecs_with_map();
    let rack = Node::new(0, -3);
    let mut npc = spawn(&mut ecs, rack, Node::new(2, -3), None);

    for _ in 0..4000 {
        if npc.path_done() {
            break;
        }
        npc.walk_toward(&mut ecs, 0.05);
    }

    assert!(npc.path_done(), "покупатель не дошёл до конца пути");
    let pos = npc.pos();
    assert!(dist(pos, (rack.x as f32, rack.y as f32)) < 1e-4);
    let transforms = ecs.world.read_storage::<Transform>();
    let t = transforms.get(npc.entity).unwrap();
    assert!((t.position[0] - pos.0).abs() < 1e-4);
    assert!((t.position[1] - pos.1).abs() < 1e-4);
}

#[test]
fn walk_to_exit_returns_true_only_at_the_target() {
    let mut ecs = ecs_with_map();
    let walkable = load_walkable_cells();
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    let exit = shopper_spawn_point();

    assert!(npc.start_path(&ecs, &walkable, exit));
    let mut done = false;
    for _ in 0..4000 {
        done = npc.walk_to_exit(&mut ecs, 0.05);
        if done {
            break;
        }
    }

    assert!(done, "не дошёл до выхода");
    let pos = npc.pos();
    let (ex, ey) = exit.to_world();
    assert!((pos.0 - ex).abs() < 1e-4);
    assert!((pos.1 - (ey + 0.5)).abs() < 1e-4, "позиция выхода: {pos:?}");
}

#[test]
fn update_fades_in_then_out_before_despawn() {
    let mut ecs = ecs_with_map();
    let walkable = load_walkable_cells();
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    let fade = ecs.world.read_resource::<BalanceConfig>().npc_fade_speed;
    let dt = 0.25;

    // Появление: alpha 0 -> 1 за 1/fade секунд.
    assert!(!npc.update(&mut ecs, dt, &walkable, None));
    assert!(!npc.update(&mut ecs, dt, &walkable, None));

    npc.request_despawn();
    // Исчезновение: нужно ещё 1/fade секунд, затем update вернёт true.
    let mut ticks = 0;
    let mut despawned = false;
    while ticks < 100 {
        despawned = npc.update(&mut ecs, dt as f64, &walkable, None);
        ticks += 1;
        if despawned {
            break;
        }
    }
    assert!(
        despawned,
        "покупатель не деспавнится после фейда (fade={fade})"
    );
    assert!(ticks >= 2);
    let alpha = ecs
        .world
        .read_storage::<crate::ecs::components::SpriteComponent>()
        .get(npc.entity)
        .unwrap()
        .alpha;
    assert_eq!(alpha, 0.0);
}

#[test]
fn no_cassa_sends_the_shopper_to_the_exit() {
    let mut ecs = ecs_with_map();
    let walkable = load_walkable_cells();
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);

    assert!(!npc.update(&mut ecs, 0.1, &walkable, None));

    assert_eq!(npc.state_int(), 6, "без кассы покупатель должен уходить");
}

#[test]
fn exiting_toggles_between_exit_and_rack() {
    let mut ecs = ecs_with_map();
    let rack_gid = add_object(&mut ecs, "rack", 0, -3);
    set_food(&mut ecs, rack_gid, 5, 15);
    add_object(&mut ecs, "cassa", 2, -3);
    let walkable = load_walkable_cells();
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);

    npc.set_exiting(true);
    assert!(!npc.update(&mut ecs, 0.05, &walkable, None));
    assert_eq!(npc.state_int(), 6);

    npc.set_exiting(false);
    assert!(!npc.update(&mut ecs, 0.05, &walkable, None));
    assert_eq!(npc.state_int(), 1, "active=true возвращает к стеллажу");
}

#[test]
fn paid_cassa_increases_money_and_releases_busy_marker() {
    let mut ecs = ecs_with_map();
    add_object(&mut ecs, "rack", 0, -3);
    add_object(&mut ecs, "cassa", 2, -3);
    configure(&mut ecs, |cfg| cfg.money_random_bonus_max = 0);
    let cfg = ecs.world.read_resource::<BalanceConfig>();
    let wait = cfg.cassa_wait_secs;
    let income = cfg.money_at_cassa;
    drop(cfg);

    let walkable = load_walkable_cells();
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    // Покупатель уже стоит у кассы с едой и занятой клеткой.
    npc.set_state_int(3);
    npc.set_state_timer(wait);
    npc.set_exiting(false);
    ecs.world.write_resource::<BusyCassas>().0.insert((2, -3));
    let money_before = ecs.world.read_resource::<Money>().0;

    assert!(!npc.update(&mut ecs, wait * 2.0, &walkable, None));

    assert_eq!(ecs.world.read_resource::<Money>().0, money_before + income);
    assert!(!ecs.world.read_resource::<BusyCassas>().0.contains(&(2, -3)));
}

#[test]
fn arcade_and_street_ice_cream_targets_have_stock_and_helpers() {
    let mut ecs = ecs_with_map();
    let spawn = shopper_spawn_point();
    add_object(&mut ecs, "arcade_machine", 0, -4);
    let ice_cream = add_object(
        &mut ecs,
        "street_ice_cream",
        spawn.x - 1,
        spawn.y - 2,
    );
    set_food(&mut ecs, ice_cream, 3, 12);
    let entity = first_entity(&ecs, ice_cream);
    let arcade_target = Node::new(0, -3);
    let ice_target = Node::new(spawn.x, spawn.y);
    let mut npc = spawn_with_extras(
        &mut ecs,
        Node::new(0, -3),
        Node::new(2, -3),
        None,
        Some(arcade_target),
        Some(ice_target),
    );

    assert!(npc.arcade_exists(&ecs));
    assert!(npc.street_ice_cream_exists(&ecs));
    assert!(npc.take_street_ice_cream(&mut ecs));
    assert_eq!(food_of(&ecs, entity), Some((2, 12)));
}

#[test]
fn paid_cassa_can_send_shopper_to_the_arcade() {
    let mut ecs = ecs_with_map();
    add_object(&mut ecs, "arcade_machine", 0, -4);
    add_object(&mut ecs, "cassa", 2, -3);
    configure(&mut ecs, |cfg| {
        cfg.candy_chance = 0.0;
        cfg.arcade_chance = 1.0;
        cfg.street_ice_cream_chance = 0.0;
        cfg.money_random_bonus_max = 0;
    });
    let arcade_target = Node::new(0, -3);
    let walkable = load_walkable_cells();
    let mut npc = spawn_with_extras(
        &mut ecs,
        Node::new(0, -3),
        Node::new(2, -3),
        None,
        Some(arcade_target),
        None,
    );
    assert!(npc.start_path(&ecs, &walkable, Node::new(2, -3)));
    for _ in 0..4000 {
        if npc.path_done() {
            break;
        }
        npc.walk_toward(&mut ecs, 0.05);
    }
    npc.set_state_int(3);
    npc.set_state_timer(0.0);
    ecs.world.write_resource::<BusyCassas>().0.insert((2, -3));
    assert!(npc.arcade_exists(&ecs));
    assert!(npc.is_spot_free(&ecs, arcade_target));

    assert!(!npc.update(&mut ecs, 0.05, &walkable, None));
    assert_eq!(npc.state_int(), 7, "после кассы покупатель идёт к автомату");
    assert!(ecs
        .world
        .read_resource::<BusySpots>()
        .0
        .contains(&(arcade_target.x, arcade_target.y)));

    npc.set_state_int(8);
    npc.set_state_timer(0.0);
    let income = ecs
        .world
        .read_resource::<BalanceConfig>()
        .money_at_arcade;
    let money = ecs.world.read_resource::<Money>().0;
    assert!(!npc.update(&mut ecs, 0.05, &walkable, None));
    assert_eq!(ecs.world.read_resource::<Money>().0, money + income);
    assert!(!ecs
        .world
        .read_resource::<BusySpots>()
        .0
        .contains(&(arcade_target.x, arcade_target.y)));
}

#[test]
fn street_ice_cream_visit_consumes_stock_and_pays() {
    let mut ecs = ecs_with_map();
    let spawn = shopper_spawn_point();
    let stall = add_object(&mut ecs, "street_ice_cream", spawn.x - 1, spawn.y - 2);
    set_food(&mut ecs, stall, 2, 12);
    configure(&mut ecs, |cfg| {
        cfg.candy_chance = 0.0;
        cfg.arcade_chance = 0.0;
        cfg.street_ice_cream_chance = 1.0;
        cfg.money_random_bonus_max = 0;
    });
    let ice_target = Node::new(spawn.x, spawn.y);
    let walkable = load_walkable_cells();
    let mut npc = spawn_with_extras(
        &mut ecs,
        Node::new(0, -3),
        Node::new(2, -3),
        None,
        None,
        Some(ice_target),
    );
    npc.reserve_spot(&mut ecs, ice_target);
    assert!(npc.take_street_ice_cream(&mut ecs));
    assert_eq!(food_of(&ecs, first_entity(&ecs, stall)), Some((1, 12)));
    npc.set_state_int(10);
    npc.set_state_timer(
        ecs.world
            .read_resource::<BalanceConfig>()
            .street_ice_cream_wait_secs,
    );

    let income = ecs
        .world
        .read_resource::<BalanceConfig>()
        .money_at_street_ice_cream;
    let wait = ecs
        .world
        .read_resource::<BalanceConfig>()
        .street_ice_cream_wait_secs;
    let money = ecs.world.read_resource::<Money>().0;
    assert!(!npc.update(&mut ecs, wait * 2.0, &walkable, None));
    assert_eq!(ecs.world.read_resource::<Money>().0, money + income);
    assert_eq!(npc.state_int(), 6);
    assert!(!ecs
        .world
        .read_resource::<BusySpots>()
        .0
        .contains(&(ice_target.x, ice_target.y)));
}

#[test]
fn closing_shop_after_payment_sends_shopper_to_the_exit() {
    let mut ecs = ecs_with_map();
    add_object(&mut ecs, "cassa", 2, -3);
    configure(&mut ecs, |cfg| {
        cfg.candy_chance = 1.0;
        cfg.arcade_chance = 1.0;
        cfg.street_ice_cream_chance = 1.0;
    });
    let walkable = load_walkable_cells();
    let mut npc = spawn(
        &mut ecs,
        Node::new(0, -3),
        Node::new(2, -3),
        Some(Node::new(0, -3)),
    );

    npc.set_state_int(3);
    npc.set_state_timer(0.0);
    npc.set_exiting(true);
    ecs.world.write_resource::<BusyCassas>().0.insert((2, -3));

    assert!(!npc.update(&mut ecs, 0.05, &walkable, None));
    assert_eq!(npc.state_int(), 6);
    assert!(ecs.world.read_resource::<BusySpots>().0.is_empty());
}

#[test]
fn missing_candy_can_lead_to_the_arcade() {
    let mut ecs = ecs_with_map();
    add_object(&mut ecs, "arcade_machine", 0, -4);
    add_object(&mut ecs, "cassa", 2, -3);
    configure(&mut ecs, |cfg| {
        cfg.candy_chance = 0.0;
        cfg.arcade_chance = 1.0;
        cfg.street_ice_cream_chance = 0.0;
        cfg.money_random_bonus_max = 0;
    });
    let arcade_target = Node::new(0, -3);
    let walkable = load_walkable_cells();
    let mut npc = spawn_with_extras(
        &mut ecs,
        Node::new(0, -3),
        Node::new(2, -3),
        Some(Node::new(0, -3)),
        Some(arcade_target),
        None,
    );

    npc.set_state_int(4);
    assert!(!npc.update(&mut ecs, 0.05, &walkable, None));
    assert_eq!(npc.state_int(), 7);
    assert!(ecs
        .world
        .read_resource::<BusySpots>()
        .0
        .contains(&(arcade_target.x, arcade_target.y)));
}


#[test]
fn regular_kind_pool_has_six_characters_and_never_mark_or_peter() {
    let mut seen = std::collections::HashSet::new();
    for seed in 0..512 {
        let kind = NpcKind::random_regular(seed);
        assert!(!kind.is_mark(), "Марк не должен попадать в обычный пул");
        assert_ne!(kind.id(), "peter", "Питер не входит в пул покупателей");
        seen.insert(kind.id());
    }
    for kind in REGULAR_NPC_KINDS {
        assert!(seen.contains(kind.id()), "тип {} так и не выбрался", kind.id());
        assert_eq!(NpcKind::from_id(kind.id()), Some(kind));
    }
    assert_eq!(REGULAR_NPC_KINDS.len(), 6);
    assert!(seen.contains("alice") && seen.contains("kate") && seen.contains("pavel"));
    assert_eq!(NpcKind::from_id("peter"), None);
}

#[test]
fn personal_speed_uses_kind_multiplier_and_deterministic_jitter() {
    let mut cfg = BalanceConfig::default();
    cfg.npc_speed = 3.0;
    cfg.npc_speed_jitter = 0.0;
    for kind in REGULAR_NPC_KINDS {
        let speed = personal_speed(kind, &cfg, 7);
        let expected = 3.0 * kind.speed_multiplier();
        assert!(
            (speed - expected).abs() < 1e-5,
            "{}: {speed} != {expected}",
            kind.id()
        );
    }
    assert!(
        NpcKind::Pavel.speed_multiplier() < NpcKind::Kate.speed_multiplier(),
        "характеры должны ходить с разной скоростью"
    );

    cfg.npc_speed_jitter = 0.15;
    let mut distinct = std::collections::HashSet::new();
    for seed in 0..128 {
        let a = personal_speed(NpcKind::Alice, &cfg, seed);
        let b = personal_speed(NpcKind::Alice, &cfg, seed);
        assert_eq!(a.to_bits(), b.to_bits(), "разброс должен быть стабилен");
        let base = 3.0 * NpcKind::Alice.speed_multiplier();
        assert!(a >= base * 0.85 - 1e-4 && a <= base * 1.15 + 1e-4);
        distinct.insert(a.to_bits());
    }
    assert!(distinct.len() > 32, "seed должен менять личную скорость");
}

#[test]
fn spawned_shopper_keeps_personal_speed_after_config_changes() {
    let mut ecs = ecs_with_map();
    configure(&mut ecs, |cfg| {
        cfg.npc_speed = 3.0;
        cfg.npc_speed_jitter = 0.0;
        cfg.npc_micro_pause_chance = 0.0;
        cfg.npc_micro_pause_max_secs = 0.0;
    });
    let mut npc = spawn_kind_with_extras(
        &mut ecs,
        NpcKind::Kate,
        shopper_spawn_point(),
        Node::new(0, -3),
        Node::new(2, -3),
        None,
        None,
        None,
    );
    let personal = npc.personal_speed();
    assert!((personal - 3.0 * NpcKind::Kate.speed_multiplier()).abs() < 1e-5);

    configure(&mut ecs, |cfg| cfg.npc_speed = 30.0);
    let before = npc.pos();
    npc.walk_toward(&mut ecs, 0.05);
    let moved = dist(before, npc.pos());
    assert!(moved > 0.0, "покупатель должен двигаться");
    assert!(
        moved <= personal * 0.05 + 1e-4,
        "движение использует личную, а не изменённую скорость: {moved}"
    );
}

#[test]
fn micro_pause_holds_shopper_then_resumes_walking() {
    let mut ecs = ecs_with_map();
    configure(&mut ecs, |cfg| {
        cfg.npc_speed = 3.0;
        cfg.npc_speed_jitter = 0.0;
        cfg.npc_micro_pause_chance = 1.0;
        cfg.npc_micro_pause_min_secs = 0.5;
        cfg.npc_micro_pause_max_secs = 0.5;
        cfg.npc_micro_pause_interval_min_secs = 0.4;
        cfg.npc_micro_pause_interval_max_secs = 0.4;
    });
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);

    let before = npc.pos();
    npc.walk_toward(&mut ecs, 0.5);
    assert_eq!(npc.pos(), before, "на старте паузы покупатель стоит на месте");

    let mut paused_ticks = 0;
    for _ in 0..10 {
        let prev = npc.pos();
        npc.walk_toward(&mut ecs, 0.1);
        if npc.pos() == prev {
            paused_ticks += 1;
        } else {
            break;
        }
    }
    assert!(
        paused_ticks >= 4,
        "микропауза должна удерживать покупателя несколько тиков, а не {paused_ticks}"
    );

    let prev = npc.pos();
    for _ in 0..3 {
        npc.walk_toward(&mut ecs, 0.1);
    }
    assert!(
        dist(prev, npc.pos()) > 0.01,
        "после микропаузы покупатель обязан продолжить путь"
    );
}

#[test]
fn micro_pause_can_be_disabled_by_config() {
    let mut ecs = ecs_with_map();
    configure(&mut ecs, |cfg| {
        cfg.npc_speed = 3.0;
        cfg.npc_speed_jitter = 0.0;
        cfg.npc_micro_pause_chance = 0.0;
        cfg.npc_micro_pause_interval_min_secs = 0.0;
        cfg.npc_micro_pause_interval_max_secs = 0.0;
    });
    let mut npc = spawn(&mut ecs, Node::new(0, -3), Node::new(2, -3), None);
    let before = npc.pos();
    npc.walk_toward(&mut ecs, 0.1);
    assert!(
        dist(before, npc.pos()) > 0.2,
        "при chance=0 микропаузы не должно быть"
    );
}

#[test]
fn thoughts_are_stable_by_kind_seed_and_state_and_are_localized() {
    use crate::npc::characters::NpcKind;
    use std::collections::HashSet;

    let mut icons = HashSet::new();
    let all_kinds = [
        NpcKind::Bob,
        NpcKind::Player,
        NpcKind::Sasha,
        NpcKind::Alice,
        NpcKind::Kate,
        NpcKind::Pavel,
        NpcKind::Mark,
    ];
    for kind in all_kinds {
        for state in 1..=11 {
            for seed in 0..8 {
                let going = state == 11;
                let a = kind.thought(seed, state, going);
                let b = kind.thought(seed, state, going);
                assert_eq!(a, b, "мысль должна быть детерминированной");
                assert_ne!(crate::i18n::tr(a.text_key), "???", "{}", a.text_key);
                assert!(a.icon.starts_with("assets/tex/ui/think_npc/"));
                icons.insert(a.icon);
            }
        }
        let rack = kind.thought(1, 1, false);
        let cassa = kind.thought(2, 2, false);
        let candy = kind.thought(3, 5, false);
        let exit = kind.thought(4, 6, false);
        let rival = kind.thought(5, 11, true);
        assert_eq!(rack.icon, crate::core::constants::TEX_THINK_RACK);
        assert_eq!(cassa.icon, crate::core::constants::TEX_THINK_CASSA);
        assert_eq!(candy.icon, crate::core::constants::TEX_THINK_CANDY);
        assert_eq!(exit.icon, crate::core::constants::TEX_THINK_SAD);
        assert_eq!(rival.icon, crate::core::constants::TEX_THINK_PETER_SHOP);
        assert_eq!(rival.text_key, "think_going_rival");
    }
    assert_eq!(icons.len(), 5, "должны использоваться все 5 иконок мыслей");
    let alice = NpcKind::Alice.thought(5, 1, false);
    let pavel = NpcKind::Pavel.thought(5, 1, false);
    assert_ne!(alice.text_key, pavel.text_key, "у типов разные характеры");
}
