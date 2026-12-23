// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  movement.rs — движение покупателя по пути
// ========================================================================
//  Содержит логику перемещения покупателя вдоль найденного пути:
//  движение к следующему узлу, анимация ходьбы, поворот по направлению,
//  и финальный шаг к выходу без навигации.
// ========================================================================

use super::characters::{roll_pause_duration, roll_pause_interval};
use super::ShopperNpc;
use crate::core::constants::*;
use crate::core::util::rand01;
use crate::data::map::pathfinding::{find_path, Node};
use crate::scripts::config::BalanceConfig;
use crate::EcsAdapter;
use specs::WorldExt;

pub(crate) fn spawn_path_node(ecs: &EcsAdapter) -> Node {
    let cfg = ecs.world.read_resource::<BalanceConfig>();
    Node::new(cfg.spawn_x, cfg.spawn_y)
}

impl ShopperNpc {
    pub(crate) fn set_texture(&self, ecs: &mut EcsAdapter, texture_path: &str) {
        ecs.update_sprite_texture(self.entity, texture_path);
    }

    pub(crate) fn set_idle(&self, ecs: &mut EcsAdapter) {
        if let Some(path) = self
            .tex_idle
            .get(self.idle_frame)
            .or_else(|| self.tex_idle.first())
        {
            self.set_texture(ecs, path);
        }
    }

    pub(crate) fn set_walk(&self, ecs: &mut EcsAdapter) {
        let index = (self.walk_frame as usize) % self.tex_walk.len().max(1);
        if let Some(path) = self.tex_walk.get(index) {
            self.set_texture(ecs, path);
        }
    }

    pub(crate) fn start_path(
        &mut self,
        ecs: &EcsAdapter,
        walkable: &std::collections::HashSet<Node>,
        to: Node,
    ) -> bool {
        let from = Node::from_world(self.pos.0, self.pos.1);
        if let Some(path) = find_path(walkable, from, to) {
            self.path = path;
            self.path_index = 0;
            self.walk_timer = 0.0;
            self.walk_frame = 0;
            if to == spawn_path_node(ecs) {
                self.exit_target = Some(self.spawn_world);
            }
            true
        } else {
            false
        }
    }

    /// Тикает таймер микропаузы. Возвращает true, пока покупатель стоит
    /// (короткая остановка в пути). Общий для Lua-примитивов и Rust-фолбэка.
    pub(crate) fn tick_micro_pause(&mut self, cfg: &BalanceConfig, dt: f64) -> bool {
        if self.pause_left > 0.0 {
            self.pause_left = (self.pause_left - dt).max(0.0);
            return self.pause_left > 0.0;
        }
        self.pause_timer -= dt;
        if self.pause_timer > 0.0 {
            return false;
        }
        let chance = cfg.npc_micro_pause_chance.clamp(0.0, 1.0) as f32;
        if chance > 0.0
            && cfg.npc_micro_pause_max_secs > 0.0
            && rand01(&mut self.pause_rng) < chance
        {
            self.pause_left = roll_pause_duration(cfg, &mut self.pause_rng);
            self.pause_timer = roll_pause_interval(cfg, &mut self.pause_rng);
            return self.pause_left > 0.0;
        }
        self.pause_timer = roll_pause_interval(cfg, &mut self.pause_rng);
        false
    }

    pub(crate) fn walk_toward(&mut self, ecs: &mut EcsAdapter, dt: f64) {
        if self.path_index >= self.path.len() {
            return;
        }
        let (anim_interval, paused) = {
            let cfg = ecs.world.read_resource::<BalanceConfig>();
            let anim_interval = self.fps_override.map(|fps| 1.0 / fps.max(0.01) as f64).unwrap_or_else(|| {
                // Быстрее идёт — чаще перебирает кадрами; медленнее — реже.
                let ratio = if self.speed > 0.01 {
                    (cfg.npc_speed / self.speed).clamp(0.5, 2.0) as f64
                } else {
                    1.0
                };
                cfg.walk_anim_interval * ratio
            });
            let paused = self.tick_micro_pause(&cfg, dt);
            (anim_interval, paused)
        };
        if paused {
            self.set_idle(ecs);
            return;
        }
        let speed = self.speed;
        self.walk_timer += dt;
        if self.walk_timer > anim_interval {
            self.walk_timer = 0.0;
            self.walk_frame = ((self.walk_frame + 1) as usize % self.tex_walk.len().max(1)) as i32;
        }
        self.set_walk(ecs);

        let target = self.path[self.path_index];
        let (tx, ty) = target.to_world();
        let (cx, cy) = self.pos;

        let step = speed * dt as f32;
        let dx = tx - cx;
        let dy = ty - cy;
        let dist = (dx * dx + dy * dy).sqrt();

        if dist <= step || dist < EPSILON {
            self.pos = (tx, ty);
            self.path_index += 1;
        } else {
            self.pos = (cx + dx / dist * step, cy + dy / dist * step);
        }

        let (nx, ny) = self.pos;
        ecs.update_transform_position(self.entity, nx, ny);

        if dx.abs() > 0.01 {
            let facing = if dx > 0.0 { 0.0 } else { std::f32::consts::PI };
            if let Some(rot) = ecs
                .world
                .write_storage::<crate::Rotation>()
                .get_mut(self.entity)
            {
                rot.rotation = [0.0, facing, 0.0];
            }
        }
    }

    /// Финал пути к выходу: движение к точке спавна без навигации.
    /// Возвращает true, когда достигнут выход (нужен деспавн).
    pub(crate) fn walk_to_exit(&mut self, ecs: &mut EcsAdapter, dt: f64) -> bool {
        let Some((ex, ey)) = self.exit_target else {
            return true;
        };
        let paused = {
            let cfg = ecs.world.read_resource::<BalanceConfig>();
            self.tick_micro_pause(&cfg, dt)
        };
        if paused {
            self.set_idle(ecs);
            return false;
        }
        let (cx, cy) = self.pos;
        let step = self.speed * dt as f32;
        let dx = ex - cx;
        let dy = ey - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist <= step || dist < EPSILON {
            return true;
        }
        self.pos = (cx + dx / dist * step, cy + dy / dist * step);
        let (nx, ny) = self.pos;
        ecs.update_transform_position(self.entity, nx, ny);
        false
    }
}
