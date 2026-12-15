// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  ShopperNpc — покупатель: состояние-автомат (GoingToRack/Cassa/Candies/
//  Arcade/StreetIceCream/Exit...), спавн с фейдом, API для Lua
//  (state_int, take_food, ...), update (Lua npc.lua либо fallback-автомат на Rust).
// ========================================================================

use crate::core::constants::*;
use crate::core::util::rand01;
use crate::data::map::pathfinding::{find_path, Node};
use crate::ecs::components::{BusyCassas, Money};
use crate::EcsAdapter;
use specs::WorldExt;
use std::collections::HashSet;

mod interactions;
mod movement;

use movement::spawn_path_node;

enum ShopperState {
    GoingToRack,
    GoingToCassa,
    AtCassa,
    GoingToCandies,
    AtCandies,
    GoingToExit,
    GoingToArcade,
    AtArcade,
    GoingToStreetIceCream,
    AtStreetIceCream,
    GoingToRival,
}

pub struct ShopperNpc {
    pub entity: specs::Entity,
    pos: (f32, f32),
    path: Vec<Node>,
    path_index: usize,
    state: ShopperState,
    state_timer: f64,
    rack_pos: Node,
    cassa_pos: Node,
    candy_pos: Option<Node>,
    arcade_pos: Option<Node>,
    street_ice_cream_pos: Option<Node>,
    spot: Option<Node>,
    spot_reserved: bool,
    spawn_world: (f32, f32),
    exit_target: Option<(f32, f32)>,
    exiting: bool,
    food_taken: bool,
    walk_timer: f64,
    walk_frame: i32,
    tex_idle: Vec<String>,
    tex_walk: Vec<String>,
    npc_id: String,
    fps_override: Option<f32>,
    idle_frame: usize,
    idle_timer: f64,
    alpha: f32,
    despawning: bool,
    /// Уходит к конкуренту (синему магазину) и пропадает перед дверью.
    going_to_rival: bool,
}

impl ShopperNpc {
    pub fn spawn_rival(
        ecs: &mut EcsAdapter,
        walkable: &HashSet<Node>,
        spawn_pos: Node,
        rival_pos: Node,
        tex_idle: &'static str,
        tex_walk_1: &'static str,
        tex_walk_2: &'static str,
    ) -> Option<Self> {
        let path = find_path(walkable, spawn_pos, rival_pos)?;
        let npc_id = if tex_idle.contains("mark") {
            "mark"
        } else if tex_idle.contains("bob") {
            "bob"
        } else if tex_idle.contains("player") {
            "player"
        } else {
            "sasha"
        };
        let (idle, walk, fps_override) =
            crate::core::texture_pack::npc_textures(npc_id, tex_idle, tex_walk_1, tex_walk_2);
        let (sx, sy) = spawn_pos.to_world();
        let sy = sy + 0.5;
        let entity = crate::ecs::factory::create_sprite(
            &mut ecs.world,
            sx,
            sy,
            Z_NPC,
            &idle[0],
            [0, 0],
            [1, 1],
            NPC_SCALE,
            0.0,
        );
        ecs.world
            .write_storage::<crate::Rotation>()
            .insert(entity, crate::Rotation { rotation: [0.0; 3] })
            .ok();
        ecs.world
            .write_storage::<crate::ecs::components::ShopperTag>()
            .insert(entity, crate::ecs::components::ShopperTag)
            .ok();
        Some(ShopperNpc {
            entity,
            pos: (sx, sy),
            path,
            path_index: 1,
            state: ShopperState::GoingToRival,
            state_timer: 0.0,
            rack_pos: rival_pos,
            cassa_pos: rival_pos,
            candy_pos: None,
            arcade_pos: None,
            street_ice_cream_pos: None,
            spot: None,
            spot_reserved: false,
            spawn_world: (sx, sy),
            exit_target: Some(rival_pos.to_world()),
            exiting: true,
            food_taken: false,
            walk_timer: 0.0,
            walk_frame: 0,
            tex_idle: idle,
            tex_walk: walk,
            npc_id: npc_id.to_string(),
            fps_override,
            idle_frame: 0,
            idle_timer: 0.0,
            alpha: 0.0,
            despawning: false,
            going_to_rival: true,
        })
    }

    pub fn spawn(
        ecs: &mut EcsAdapter,
        walkable: &HashSet<Node>,
        spawn_pos: Node,
        rack_pos: Node,
        cassa_pos: Node,
        candy_pos: Option<Node>,
        arcade_pos: Option<Node>,
        street_ice_cream_pos: Option<Node>,
        tex_idle: &'static str,
        tex_walk_1: &'static str,
        tex_walk_2: &'static str,
    ) -> Option<Self> {
        let path = find_path(walkable, spawn_pos, rack_pos)?;
        let npc_id = if tex_idle.contains("mark") {
            "mark"
        } else if tex_idle.contains("bob") {
            "bob"
        } else if tex_idle.contains("player") {
            "player"
        } else {
            "sasha"
        };
        let (idle, walk, fps_override) =
            crate::core::texture_pack::npc_textures(npc_id, tex_idle, tex_walk_1, tex_walk_2);
        let (sx, sy) = spawn_pos.to_world();
        let sy = sy + 0.5;
        let entity = crate::ecs::factory::create_sprite(
            &mut ecs.world,
            sx,
            sy,
            Z_NPC,
            &idle[0],
            [0, 0],
            [1, 1],
            NPC_SCALE,
            0.0,
        );
        ecs.world
            .write_storage::<crate::Rotation>()
            .insert(entity, crate::Rotation { rotation: [0.0; 3] })
            .ok();
        // Маркер покупателя: по нему дверь магазина понимает, что пора открыться.
        ecs.world
            .write_storage::<crate::ecs::components::ShopperTag>()
            .insert(entity, crate::ecs::components::ShopperTag)
            .ok();
        Some(ShopperNpc {
            entity,
            pos: (sx, sy),
            path,
            path_index: 1,
            state: ShopperState::GoingToRack,
            state_timer: 0.0,
            rack_pos,
            cassa_pos,
            candy_pos,
            arcade_pos,
            street_ice_cream_pos,
            spot: None,
            spot_reserved: false,
            spawn_world: (sx, sy),
            exit_target: None,
            exiting: false,
            food_taken: false,
            walk_timer: 0.0,
            walk_frame: 0,
            tex_idle: idle,
            tex_walk: walk,
            npc_id: npc_id.to_string(),
            fps_override,
            idle_frame: 0,
            idle_timer: 0.0,
            alpha: 0.0,
            despawning: false,
            going_to_rival: false,
        })
    }

    pub fn set_exiting(&mut self, val: bool) {
        self.exiting = val;
    }

    pub fn is_mark(&self) -> bool {
        self.npc_id == "mark"
    }

    pub fn has_taken_food(&self) -> bool {
        self.food_taken
    }

    fn is_extra_state(&self) -> bool {
        matches!(
            self.state,
            ShopperState::GoingToArcade
                | ShopperState::AtArcade
                | ShopperState::GoingToStreetIceCream
                | ShopperState::AtStreetIceCream
        )
    }

    fn is_idle(&self) -> bool {
        matches!(
            self.state,
            ShopperState::AtCassa
                | ShopperState::AtCandies
                | ShopperState::AtArcade
                | ShopperState::AtStreetIceCream
        )
    }

    pub fn is_rival_visitor(&self) -> bool {
        self.going_to_rival
    }

    /// Кадры idle из пака могут быть набором файлов — крутим их с тем же fps.
    fn tick_idle_animation(&mut self, ecs: &mut EcsAdapter, dt: f64) {
        if self.tex_idle.len() < 2 {
            return;
        }
        let interval = 1.0 / self.fps_override.unwrap_or(1.0) as f64;
        self.idle_timer += dt;
        if self.idle_timer >= interval {
            self.idle_timer -= interval;
            self.idle_frame = (self.idle_frame + 1) % self.tex_idle.len();
            self.set_idle(ecs);
        }
    }

    /// При смене пака перерисовываем внешний вид уже живущего покупателя.
    pub(crate) fn refresh_pack(&mut self, ecs: &mut EcsAdapter) {
        let (base_idle, base_walk_1, base_walk_2) = match self.npc_id.as_str() {
            "mark" => (TEX_MARK_IDLE, TEX_MARK_WALK_1, TEX_MARK_WALK_2),
            "bob" => (TEX_BOB_IDLE, TEX_BOB_WALK_1, TEX_BOB_WALK_2),
            "player" => (TEX_PLAYER_IDLE, TEX_PLAYER_WALK_1, TEX_PLAYER_WALK_2),
            _ => (TEX_SASHA_IDLE, TEX_SASHA_WALK_1, TEX_SASHA_WALK_2),
        };
        let (idle, walk, fps) = crate::core::texture_pack::npc_textures(
            &self.npc_id,
            base_idle,
            base_walk_1,
            base_walk_2,
        );
        self.tex_idle = idle;
        self.tex_walk = walk;
        self.fps_override = fps;
        self.idle_frame = 0;
        self.idle_timer = 0.0;
        self.walk_frame = 0;
        self.walk_timer = 0.0;
        if self.is_idle() {
            self.set_idle(ecs);
        } else {
            self.set_walk(ecs);
        }
    }

    // ================================================================
    //  API для Lua-скриптов (src/scripts/npc.rs)
    // ================================================================

    pub fn state_int(&self) -> i32 {
        match self.state {
            ShopperState::GoingToRack => 1,
            ShopperState::GoingToCassa => 2,
            ShopperState::AtCassa => 3,
            ShopperState::GoingToCandies => 4,
            ShopperState::AtCandies => 5,
            ShopperState::GoingToExit => 6,
            ShopperState::GoingToArcade => 7,
            ShopperState::AtArcade => 8,
            ShopperState::GoingToStreetIceCream => 9,
            ShopperState::AtStreetIceCream => 10,
            ShopperState::GoingToRival => 11,
        }
    }

    pub fn set_state_int(&mut self, s: i32) {
        self.state = match s {
            2 => ShopperState::GoingToCassa,
            3 => ShopperState::AtCassa,
            4 => ShopperState::GoingToCandies,
            5 => ShopperState::AtCandies,
            6 => ShopperState::GoingToExit,
            7 => ShopperState::GoingToArcade,
            8 => ShopperState::AtArcade,
            9 => ShopperState::GoingToStreetIceCream,
            10 => ShopperState::AtStreetIceCream,
            _ => ShopperState::GoingToRack,
        };
    }

    pub fn path_done(&self) -> bool {
        self.path_index >= self.path.len()
    }

    pub fn state_timer(&self) -> f64 {
        self.state_timer
    }

    pub fn set_state_timer(&mut self, t: f64) {
        self.state_timer = t;
    }

    pub fn pos(&self) -> (f32, f32) {
        self.pos
    }

    pub fn rack_pos(&self) -> Node {
        self.rack_pos
    }

    pub fn cassa_pos(&self) -> Node {
        self.cassa_pos
    }

    pub fn candy_pos(&self) -> Option<Node> {
        self.candy_pos
    }

    pub fn arcade_pos(&self) -> Option<Node> {
        self.arcade_pos
    }

    pub fn street_ice_cream_pos(&self) -> Option<Node> {
        self.street_ice_cream_pos
    }

    pub fn is_food_taken(&self) -> bool {
        self.food_taken
    }

    pub fn is_exiting(&self) -> bool {
        self.exiting
    }

    /// Запускает деспавн (фейд-аут). Вызывается из Lua.
    pub(crate) fn request_despawn(&mut self) {
        self.despawning = true;
    }

    pub fn update(
        &mut self,
        ecs: &mut EcsAdapter,
        dt: f64,
        walkable: &HashSet<Node>,
        script: Option<&crate::scripts::npc::NpcScript>,
    ) -> bool {
        let fade = ecs
            .world
            .read_resource::<crate::scripts::config::BalanceConfig>()
            .npc_fade_speed;
        if self.despawning {
            self.release_spot(ecs);
            self.alpha = (self.alpha - dt as f32 * fade).max(0.0);
            ecs.update_sprite_alpha(self.entity, self.alpha);
            if self.alpha <= 0.0 {
                return true;
            }
            return false;
        }

        if self.alpha < 1.0 {
            self.alpha = (self.alpha + dt as f32 * fade).min(1.0);
            ecs.update_sprite_alpha(self.entity, self.alpha);
        }
        if self.is_idle() {
            self.tick_idle_animation(ecs, dt);
        }

        // Покупатель-конкурент: просто идёт к синему магазину и исчезает.
        if self.going_to_rival {
            if self.path_index >= self.path.len() {
                if let Some((ex, ey)) = self.exit_target {
                    let (cx, cy) = self.pos;
                    let step = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .npc_speed
                        * dt as f32;
                    let dx = ex - cx;
                    let dy = ey - cy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist <= step || dist < EPSILON {
                        self.despawning = true;
                        return false;
                    }
                    self.pos = (cx + dx / dist * step, cy + dy / dist * step);
                    let (nx, ny) = self.pos;
                    ecs.update_transform_position(self.entity, nx, ny);
                    return false;
                }
                self.despawning = true;
                return false;
            }
            self.walk_toward(ecs, dt);
            return false;
        }

        // Пытаемся использовать Lua-скрипт. При ошибке — fallback на Rust-автомат.
        if let Some(script) = script {
            if script.update(self, ecs, dt, walkable).is_err() {
                self.update_fallback(ecs, dt, walkable);
            }
            // Фейд-аут уже обрабатывается в начале update на следующих кадрах.
            return false;
        }

        self.update_fallback(ecs, dt, walkable)
    }

    fn roll(seed: u32, shift: u32, chance: f64) -> bool {
        if chance <= 0.0 {
            return false;
        }
        if chance >= 1.0 {
            return true;
        }
        let mut state = (seed as u64) ^ ((shift as u64) << 32);
        (rand01(&mut state) as f64) < chance
    }

    fn activity_seed() -> u32 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos()
    }

    /// Направляет покупателя после оплаты: к конфетам, аркаде, лавке
    /// мороженого или сразу к выходу. Один дополнительный визит за раз.
    fn choose_extra(
        &mut self,
        ecs: &mut EcsAdapter,
        walkable: &std::collections::HashSet<Node>,
        include_candy: bool,
        allow_arcade: bool,
        allow_ice_cream: bool,
    ) {
        if self.exiting {
            self.release_spot(ecs);
            if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                self.state = ShopperState::GoingToExit;
            }
            return;
        }

        let (candy_chance, arcade_chance, ice_cream_chance) = {
            let cfg = ecs
                .world
                .read_resource::<crate::scripts::config::BalanceConfig>();
            (
                cfg.candy_chance,
                cfg.arcade_chance,
                cfg.street_ice_cream_chance,
            )
        };
        let seed = Self::activity_seed();

        let want_candy = include_candy
            && self.candy_pos.is_some()
            && Self::roll(seed, 1, candy_chance)
            && self.candy_exists(ecs);
        if want_candy {
            if self.start_path(ecs, walkable, self.candy_pos.unwrap()) {
                self.state = ShopperState::GoingToCandies;
                return;
            }
        }

        if allow_arcade
            && !self.exiting
            && self.arcade_pos.is_some()
            && Self::roll(seed, 2, arcade_chance)
            && self.arcade_exists(ecs)
        {
            let pos = self.arcade_pos.unwrap();
            if self.is_spot_free(ecs, pos) && self.start_path(ecs, walkable, pos) {
                self.reserve_spot(ecs, pos);
                self.state = ShopperState::GoingToArcade;
                return;
            }
        }

        if allow_ice_cream
            && !self.exiting
            && self.street_ice_cream_pos.is_some()
            && Self::roll(seed, 3, ice_cream_chance)
            && self.street_ice_cream_exists(ecs)
        {
            let pos = self.street_ice_cream_pos.unwrap();
            if self.is_spot_free(ecs, pos) && self.start_path(ecs, walkable, pos) {
                self.reserve_spot(ecs, pos);
                self.state = ShopperState::GoingToStreetIceCream;
                return;
            }
        }

        if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
            self.state = ShopperState::GoingToExit;
        }
    }

    /// Оригинальный Rust-автомат (fallback, если не загружен/упал Lua-скрипт).
    fn update_fallback(&mut self, ecs: &mut EcsAdapter, dt: f64, walkable: &HashSet<Node>) -> bool {
        // Если касса удалена — переключиться на другую или уйти.
        // Дополнительные визиты (аркада/мороженое) уже оплачены, их не трогаем.
        if !self.is_extra_state()
            && !matches!(self.state, ShopperState::GoingToExit)
            && !self.cassa_exists(ecs)
        {
            if let Some(cassa) = Self::find_any_cassa(ecs) {
                if self.food_taken {
                    self.reroute_to_cassa(ecs, walkable, cassa);
                } else {
                    self.cassa_pos = cassa;
                }
            } else {
                // Касс нет — уходим
                if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                    self.state = ShopperState::GoingToExit;
                    return false;
                }
                self.despawning = true;
                return false;
            }
        }

        // Если стеллаж удалён или пуст — деспавн
        if !self.food_taken
            && matches!(self.state, ShopperState::GoingToRack)
            && !self.rack_exists(ecs)
        {
            self.despawning = true;
            return false;
        }

        // Если active=false и ещё не взял еду — уходим
        if self.exiting && !self.food_taken && matches!(self.state, ShopperState::GoingToRack) {
            if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                self.state = ShopperState::GoingToExit;
            }
        }
        // Если active=true и шёл на выход без покупки — возвращаемся к rack
        if !self.exiting && !self.food_taken && matches!(self.state, ShopperState::GoingToExit) {
            if self.start_path(ecs, walkable, self.rack_pos) {
                self.state = ShopperState::GoingToRack;
            }
        }
        // Магазин закрыли во время дополнительного визита — освобождаем место и уходим.
        if self.exiting && self.is_extra_state() {
            self.release_spot(ecs);
            if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                self.state = ShopperState::GoingToExit;
                return false;
            }
        }

        match self.state {
            ShopperState::GoingToRack => {
                if self.path_index >= self.path.len() {
                    self.set_idle(ecs);
                    if self.exiting {
                        self.despawning = true;
                        return false;
                    }
                    if !self.cassa_exists(ecs) {
                        ecs.world
                            .write_resource::<BusyCassas>()
                            .0
                            .remove(&(self.cassa_pos.x, self.cassa_pos.y));
                        if let Some(cassa) = Self::find_any_cassa(ecs) {
                            self.cassa_pos = cassa;
                        } else {
                            if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                                self.state = ShopperState::GoingToExit;
                            }
                            return false;
                        }
                    }
                    let cp = (self.cassa_pos.x, self.cassa_pos.y);
                    if ecs.world.read_resource::<BusyCassas>().0.contains(&cp) {
                        return false;
                    }
                    if !self.take_food(ecs) {
                        self.despawning = true;
                        return false;
                    }
                    ecs.world.write_resource::<BusyCassas>().0.insert(cp);
                    if self.start_path(ecs, walkable, self.cassa_pos) {
                        self.state = ShopperState::GoingToCassa;
                    }
                    return false;
                }
                self.walk_toward(ecs, dt);
            }

            ShopperState::GoingToCassa => {
                if self.path_index >= self.path.len() {
                    self.set_idle(ecs);
                    self.state = ShopperState::AtCassa;
                    self.state_timer = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .cassa_wait_secs;
                    return false;
                }
                self.walk_toward(ecs, dt);
            }

            ShopperState::AtCassa => {
                self.state_timer -= dt;
                self.set_idle(ecs);
                if self.state_timer <= 0.0 {
                    ecs.world
                        .write_resource::<BusyCassas>()
                        .0
                        .remove(&(self.cassa_pos.x, self.cassa_pos.y));
                    let income = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .money_at_cassa;
                    ecs.world.write_resource::<Money>().0 += income;
                    crate::audio::play("cash");
                    self.choose_extra(ecs, walkable, true, true, true);
                }
            }

            ShopperState::GoingToCandies => {
                // If candy was deleted or ran out, skip it and consider an extra visit
                if !self.candy_exists(ecs) {
                    self.choose_extra(ecs, walkable, false, true, true);
                    return false;
                }
                if self.path_index >= self.path.len() {
                    self.set_idle(ecs);
                    self.take_candy(ecs);
                    self.state = ShopperState::AtCandies;
                    self.state_timer = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .candy_wait_secs;
                    return false;
                }
                self.walk_toward(ecs, dt);
            }

            ShopperState::AtCandies => {
                self.state_timer -= dt;
                self.set_idle(ecs);
                if self.state_timer <= 0.0 {
                    let income = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .money_at_candy;
                    ecs.world.write_resource::<Money>().0 += income;
                    crate::audio::play("cash");
                    self.choose_extra(ecs, walkable, false, true, true);
                }
            }

            ShopperState::GoingToArcade => {
                if self.exiting || !self.arcade_exists(ecs) {
                    self.release_spot(ecs);
                    if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                        self.state = ShopperState::GoingToExit;
                    }
                    return false;
                }
                if self.path_index >= self.path.len() {
                    self.set_idle(ecs);
                    self.state = ShopperState::AtArcade;
                    self.state_timer = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .arcade_wait_secs;
                    return false;
                }
                self.walk_toward(ecs, dt);
            }

            ShopperState::AtArcade => {
                self.state_timer -= dt;
                self.set_idle(ecs);
                if self.state_timer <= 0.0 {
                    self.release_spot(ecs);
                    let income = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .money_at_arcade;
                    ecs.world.write_resource::<Money>().0 += income;
                    crate::audio::play("coin");
                    self.choose_extra(ecs, walkable, false, false, true);
                }
            }

            ShopperState::GoingToStreetIceCream => {
                if self.exiting || !self.street_ice_cream_exists(ecs) {
                    self.release_spot(ecs);
                    if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                        self.state = ShopperState::GoingToExit;
                    }
                    return false;
                }
                if self.path_index >= self.path.len() {
                    self.set_idle(ecs);
                    if !self.take_street_ice_cream(ecs) {
                        self.release_spot(ecs);
                        if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                            self.state = ShopperState::GoingToExit;
                        }
                        return false;
                    }
                    self.state = ShopperState::AtStreetIceCream;
                    self.state_timer = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .street_ice_cream_wait_secs;
                    return false;
                }
                self.walk_toward(ecs, dt);
            }

            ShopperState::AtStreetIceCream => {
                self.state_timer -= dt;
                self.set_idle(ecs);
                if self.state_timer <= 0.0 {
                    self.release_spot(ecs);
                    let income = ecs
                        .world
                        .read_resource::<crate::scripts::config::BalanceConfig>()
                        .money_at_street_ice_cream;
                    ecs.world.write_resource::<Money>().0 += income;
                    crate::audio::play("cash");
                    if self.start_path(ecs, walkable, spawn_path_node(ecs)) {
                        self.state = ShopperState::GoingToExit;
                    }
                }
            }

            ShopperState::GoingToRival => {
                if self.path_index >= self.path.len() {
                    if let Some((ex, ey)) = self.exit_target {
                        let (cx, cy) = self.pos;
                        let step = ecs
                            .world
                            .read_resource::<crate::scripts::config::BalanceConfig>()
                            .npc_speed
                            * dt as f32;
                        let dx = ex - cx;
                        let dy = ey - cy;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist <= step || dist < EPSILON {
                            self.despawning = true;
                            return false;
                        }
                        self.pos = (cx + dx / dist * step, cy + dy / dist * step);
                        let (nx, ny) = self.pos;
                        ecs.update_transform_position(self.entity, nx, ny);
                        return false;
                    }
                    self.despawning = true;
                    return false;
                }
                self.walk_toward(ecs, dt);
            }

            ShopperState::GoingToExit => {
                if self.path_index >= self.path.len() {
                    if let Some((ex, ey)) = self.exit_target {
                        let (cx, cy) = self.pos;
                        let step = ecs
                            .world
                            .read_resource::<crate::scripts::config::BalanceConfig>()
                            .npc_speed
                            * dt as f32;
                        let dx = ex - cx;
                        let dy = ey - cy;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist <= step || dist < EPSILON {
                            self.despawning = true;
                            return false;
                        }
                        self.pos = (cx + dx / dist * step, cy + dy / dist * step);
                        let (nx, ny) = self.pos;
                        ecs.update_transform_position(self.entity, nx, ny);
                        return false;
                    }
                    self.despawning = true;
                    return false;
                }
                self.walk_toward(ecs, dt);
            }
        }
        false
    }
}
