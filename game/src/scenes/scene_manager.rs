// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::core::constants::*;
use crate::scenes::scene_trait::Scene;
use std::collections::HashMap;

// ========================================================================
//  SceneManager — реестр сцен и переключение между ними
// ========================================================================
//  Хранит единый мир EcsAdapter и все зарегистрированные сцены.
//  При переключении сцены мир полностью очищается (все сущности, кэш
//  спрайтов, панели/курсоры), затем вызывается on_enter новой сцены,
//  поэтому каждая сцена строит свои дочерние ресурсы с нуля.

pub struct SceneManager {
    pub ecs: crate::EcsAdapter,
    pub scenes: HashMap<String, Box<dyn Scene>>,
    pub current: String,
    // Ресурсы счётчика FPS: пересоздаются из кэша при изменении значения
    fps_entity: Option<specs::Entity>,
    fps_sprite_key: Option<u64>,
    last_fps: u32,
    last_clear_count: u64,
    // Последний сдвиг верхней группы UI: при его изменении (ресайз окна)
    // строку FPS нужно пересоздать, иначе она останется на старом месте.
    last_top_offset: f32,
    last_lang: crate::i18n::Lang,
}

impl SceneManager {
    pub fn new() -> Self {
        let ecs = crate::EcsAdapter::new();
        let mut scenes: HashMap<String, Box<dyn Scene>> = HashMap::new();

        // Регистрируем доступные сцены; стартуем с главного меню
        scenes.insert(
            "menu".to_string(),
            Box::new(crate::scenes::MenuScene::new()),
        );
        scenes.insert(
            "game".to_string(),
            Box::new(crate::scenes::GameScene::new()),
        );
        scenes.insert(
            "intro".to_string(),
            Box::new(crate::scenes::IntroScene::new()),
        );

        SceneManager {
            ecs,
            scenes,
            current: "menu".to_string(),
            fps_entity: None,
            fps_sprite_key: None,
            last_fps: 0,
            last_clear_count: 0,
            last_top_offset: 0.0,
            last_lang: crate::i18n::current(),
        }
    }

    /// Переключает активную сцену: останавливает музыку, очищает мир,
    /// вызывает on_enter новой сцены
    pub fn switch_to(
        &mut self,
        name: &str,
        text_renderer: &mut crate::ui::text_renderer::TextRenderer,
    ) {
        // Автосохранение/очистка исходящей сцены (например, сохранение мира)
        if let Some(scene) = self.scenes.get_mut(&self.current) {
            scene.on_exit(&mut self.ecs, text_renderer);
        }
        crate::audio::stop_music();
        crate::audio::stop_ambient();
        self.clear_ecs_world();
        if let Some(scene) = self.scenes.get_mut(name) {
            scene.on_enter(&mut self.ecs, text_renderer);
            self.current = name.to_string();
        }
    }

    /// Обновляет строку FPS в углу экрана только когда значение изменилось,
    /// чтобы не создавать сущность на каждом кадре
    pub fn update_fps(
        &mut self,
        fps: u32,
        text_renderer: &mut crate::ui::text_renderer::TextRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        // В меню и вступлении счётчик не нужен: убираем уже созданную строку.
        if !self
            .scenes
            .get(&self.current)
            .is_some_and(|scene| scene.shows_fps())
        {
            if let Some(entity) = self.fps_entity.take() {
                self.ecs.delete_entity(entity);
            }
            if let Some(key) = self.fps_sprite_key.take() {
                self.ecs.sprite_cache.remove(&key);
            }
            self.last_fps = 0;
            return;
        }
        let cleared = self.last_clear_count != self.ecs.clear_count;
        let top_dy = self
            .scenes
            .get(&self.current)
            .map_or(0.0, |s| s.ui_top_offset());
        let top_moved = (top_dy - self.last_top_offset).abs() > 1e-4;
        let lang = crate::i18n::current();
        let lang_changed = lang != self.last_lang;
        if !cleared && fps == self.last_fps && !top_moved && !lang_changed {
            return;
        }
        self.last_clear_count = self.ecs.clear_count;
        self.last_fps = fps;
        self.last_top_offset = top_dy;
        self.last_lang = lang;

        let fps_text = format!("{}: {}", crate::i18n::tr("fps"), fps);

        // Удаляем старые спрайт и сущность перед вставкой новых
        if let Some(entity) = self.fps_entity.take() {
            self.ecs.delete_entity(entity);
        }
        if let Some(key) = self.fps_sprite_key.take() {
            self.ecs.sprite_cache.remove(&key);
        }

        let entity = text_renderer.add_text(
            &mut self.ecs,
            device,
            queue,
            &fps_text,
            HUD_TEXT_FONT_SIZE,
            HUD_FPS_X,
            HUD_FPS_Y + top_dy,
            HUD_TEXT_WIDTH,
            HUD_TEXT_OUTLINE,
            WHITE,
        );

        self.fps_entity = Some(entity);
        self.fps_sprite_key = Some(crate::ui::text_renderer::TextRenderer::sprite_cache_key(
            &fps_text,
            HUD_TEXT_FONT_SIZE,
            HUD_TEXT_OUTLINE,
            WHITE,
        ));
    }

    /// Полностью очищает мир ECS и сбрасывает FPS-счётчик.
    /// Делегирует очистку в EcsAdapter, чтобы сцены не расходились в логике.
    pub(crate) fn clear_ecs_world(&mut self) {
        self.ecs.clear_world();
        self.fps_entity = None;
        self.fps_sprite_key = None;
        self.last_fps = 0;
        self.last_clear_count = self.ecs.clear_count;
        self.last_top_offset = 0.0;
    }
}
