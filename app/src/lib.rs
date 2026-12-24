// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  CYS — Create your Shop: точка входа приложения
//  Корень крейта (src/main/main.rs, см. [[bin]] в Cargo.toml):
//  объявляет 12 папок src/, создаёт окно, GPU-контекст и запускает
//  главный цикл событий.
// ========================================================================

#![doc = include_str!("../../README.md")]

// Оркестратор кадра: окно, surface и вызовы game/engine.
use cys_engine::core::constants::*;
use cys_engine::input::platform::{DesktopInput, InputSource};
use cys_engine::profiler::StageId;
use cys_engine::ui::fps::FpsCounter;
use cys_engine::{Size, UiUniforms, WgpuApp};
use cys_game::scenes::{SceneAction, SceneManager};
use cys_game::ui::text_renderer::TextRenderer;

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, StartCause, Touch, TouchPhase, WindowEvent};
#[cfg(not(target_os = "android"))]
use winit::event::MouseScrollDelta;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};
#[cfg(not(target_os = "android"))]
use winit::{
    event::{ElementState, KeyEvent, MouseButton},
    keyboard::{KeyCode, PhysicalKey},
    window::Fullscreen,
};

struct App {
    // Окно используется в течение всей жизни приложения (leak в 'static)
    window: Option<&'static Window>,
    // GPU-контекст: устройство, очередь, пайплайны, буферы
    wgpu_app: Option<WgpuApp>,
    // Поверхность вывода (привязана к окну)
    surface: Option<wgpu::Surface<'static>>,
    // Рендер текста (меню, подсказки, FPS)
    text_renderer: TextRenderer,
    // Менеджер сцен: хранит ECS, переключение между меню и игрой
    scene_manager: SceneManager,
    // Накопитель ввода: десктоп (мышь/клавиши) или тач (Android) через единый трейт
    input: Box<dyn InputSource>,
    fps_counter: FpsCounter,
    frame_profiler: cys_engine::profiler::FrameProfiler,
    // Флаг выхода из приложения
    quit_requested: bool,
    // Последнее применённое состояние IME (чтобы не дёргать окно каждый кадр)
    ime_active: bool,
    console: cys_game::ui::console::Console,
    // Свайп по консоли (Android/тач): листает историю или вывод.
    console_touch: Option<ConsoleTouch>,
    // Накопленное колесо мыши над консолью, в «строках».
    #[cfg(not(target_os = "android"))]
    console_wheel: f32,
}

struct ConsoleTouch {
    id: u64,
    last_y: f32,
    accum: f32,
    zone: cys_game::ui::console::TouchZone,
}

impl App {
    // Единый конструктор для десктопа и Android: источник ввода передаётся
    // снаружи (DesktopInput для ПК, TouchInput для мобильных).
    pub fn new(input: Box<dyn InputSource>) -> Self {
        cys_engine::audio::init();
        // Применяем сохранённые в data/settings.json настройки звука: музыка в меню
        // и эффекты в игре должны уважать выбор пользователя с самого старта.
        {
            let s = cys_game::save::load_settings();
            *cys_game::save::SETTINGS.lock().unwrap() = s.clone();
            cys_game::save::apply_language_from_settings(&s);
            cys_engine::audio::set_music_enabled(s.music);
            cys_engine::audio::set_sfx_enabled(s.sfx);
            // on_enter у стартовой сцены не вызывается, поэтому музыку меню
            // запускаем здесь, сразу после применения настроек.
            cys_engine::audio::play_music("music");
            // Моды, текстур-пак и шейдер применяются до первой отрисовки меню.
            cys_game::scripts::mods::init();
            cys_game::core::init();
        }
        let config = cys_game::scripts::config::BalanceConfig::load();
        let font_path = config.font_path.clone();
        Self {
            window: None,
            wgpu_app: None,
            surface: None,
            text_renderer: TextRenderer::new(&font_path),
            scene_manager: SceneManager::new(),
            input,
            fps_counter: FpsCounter::new(),
            frame_profiler: cys_engine::profiler::FrameProfiler::new(),
            quit_requested: false,
            ime_active: false,
            console: cys_game::ui::console::Console::new(),
            console_touch: None,
            #[cfg(not(target_os = "android"))]
            console_wheel: 0.0,
        }
    }

    /// Колесо мыши над открытой консолью листает скроллбек вывода.
    #[cfg(not(target_os = "android"))]
    fn handle_console_wheel(&mut self, delta: MouseScrollDelta) {
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(pos) => pos.y as f32 / 40.0,
        };
        self.console_wheel += lines;
        while self.console_wheel >= 1.0 {
            self.console_wheel -= 1.0;
            self.console.scroll_output_up();
        }
        while self.console_wheel <= -1.0 {
            self.console_wheel += 1.0;
            self.console.scroll_output_down();
        }
    }

    /// Тач-свайп по консоли: в поле ввода — история команд, выше — вывод.
    fn handle_console_touch(&mut self, touch: &Touch) {
        // Порог в физических пикселях: один «шаг» на каждые ~48 px свайпа.
        const STEP_PX: f32 = 48.0;
        match touch.phase {
            TouchPhase::Started => {
                if self.console_touch.is_some() {
                    return;
                }
                let Some(window) = self.window else { return };
                let size = window.inner_size();
                let window_size = (size.width as f32, size.height as f32);
                let (wx, wy) = cys_game::ui::system::ndc_to_ui(
                    touch.location.x as f32,
                    touch.location.y as f32,
                    window_size,
                );
                // Тап по кнопке-стрелке прокручивает вывод и не начинает свайп.
                if self.console.tap_scroll_button(wx, wy) {
                    return;
                }
                let Some(zone) = self.console.touch_zone(wx, wy) else {
                    return;
                };
                self.console_touch = Some(ConsoleTouch {
                    id: touch.id,
                    last_y: touch.location.y as f32,
                    accum: 0.0,
                    zone,
                });
            }
            TouchPhase::Moved => {
                let (zone, steps) = {
                    let Some(gesture) = self.console_touch.as_mut() else {
                        return;
                    };
                    if gesture.id != touch.id {
                        return;
                    }
                    let y = touch.location.y as f32;
                    gesture.accum += y - gesture.last_y;
                    gesture.last_y = y;
                    let mut steps = 0i32;
                    while gesture.accum >= STEP_PX {
                        gesture.accum -= STEP_PX;
                        steps += 1;
                    }
                    while gesture.accum <= -STEP_PX {
                        gesture.accum += STEP_PX;
                        steps -= 1;
                    }
                    (gesture.zone, steps)
                };
                // Палец вниз тянет содержимое вниз — показываем более старые
                // строки/команды, палец вверх — более новые.
                for _ in 0..steps.unsigned_abs() {
                    match (zone, steps > 0) {
                        (cys_game::ui::console::TouchZone::History, true) => {
                            self.console.history_prev()
                        }
                        (cys_game::ui::console::TouchZone::History, false) => {
                            self.console.history_next()
                        }
                        (cys_game::ui::console::TouchZone::Output, true) => {
                            self.console.scroll_output_up()
                        }
                        (cys_game::ui::console::TouchZone::Output, false) => {
                            self.console.scroll_output_down()
                        }
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.console_touch.as_ref().map(|g| g.id) == Some(touch.id) {
                    self.console_touch = None;
                }
            }
        }
    }

    // Один кадр: обновить сцену -> применить действие сцены -> отрисовать
    fn render(&mut self) {
        self.frame_profiler.begin_frame();
        cys_engine::core::jobs::poll();
        let Some(surface) = &self.surface else { return };
        let Some(ref window) = self.window else {
            return;
        };

        let window_size = (
            window.inner_size().width as f32,
            window.inner_size().height as f32,
        );

        #[cfg(target_os = "android")]
        crate::android::poll_text_input();

        // Шаг 1: update сцены — временно берём wgpu_app immutably
        // (внутри обрабатываются ввод, логика игры и возвращается действие сцены)
        let update_start = self.frame_profiler.stamp();
        let action = {
            let Some(ref wgpu_app) = self.wgpu_app else {
                return;
            };
            if self.console.open {
                self.console.handle_text(&mut self.scene_manager.ecs);
                if self.console.open {
                    self.console.sync(
                        &mut self.scene_manager.ecs,
                        &mut self.text_renderer,
                        &wgpu_app.device,
                        &wgpu_app.queue,
                    );
                }
                SceneAction::None
            } else {
                let scene = self
                    .scene_manager
                    .scenes
                    .get_mut(&self.scene_manager.current)
                    .unwrap();
                scene.update(
                    &mut self.scene_manager.ecs,
                    &*self.input,
                    window_size,
                    &mut self.text_renderer,
                    &wgpu_app.device,
                    &wgpu_app.queue,
                )
            }
        };
        self.frame_profiler.record(StageId::Update, update_start);

        // Шаг 2: обрабатываем action — borrow wgpu_app освобождён
        match action {
            SceneAction::Switch(name) => {
                // Запрос на смену сцены (например, из меню в игру)
                self.scene_manager.switch_to(&name, &mut self.text_renderer);
                if self.console.open && name != "game" {
                    self.console.close(&mut self.scene_manager.ecs);
                } else {
                    self.console.on_world_cleared();
                }
            }
            SceneAction::ToggleConsole => {
                if self.scene_manager.current == "game" {
                    self.console.toggle(&mut self.scene_manager.ecs);
                }
            }
            SceneAction::Quit => {
                if let Some(scene) = self
                    .scene_manager
                    .scenes
                    .get_mut(&self.scene_manager.current)
                {
                    scene.on_exit(&mut self.scene_manager.ecs, &mut self.text_renderer);
                }
                self.quit_requested = true;
            }
            SceneAction::VsyncToggle(enabled) => {
                // Переключение вертикальной синхронизации на лету
                if let Some(ref mut wgpu_app) = self.wgpu_app {
                    if let Some(ref surface) = self.surface {
                        wgpu_app.set_vsync(surface, enabled);
                    }
                }
            }
            SceneAction::ShaderChanged => {
                if let Some(ref mut wgpu_app) = self.wgpu_app {
                    if let Err(error) = wgpu_app.reload_shader() {
                        eprintln!("shader switch failed, using Vanilla: {error}");
                    }
                }
            }
            SceneAction::None => {}
        }

        // Кат-сцена владеет surface целиком: обычный sprite-рендер не вызываем.
        let custom_rendered = {
            let Some(ref wgpu_app) = self.wgpu_app else {
                return;
            };
            let scene = self
                .scene_manager
                .scenes
                .get_mut(&self.scene_manager.current)
                .unwrap();
            if scene.uses_custom_render() {
                Some(scene.render_custom(
                    &mut self.scene_manager.ecs,
                    wgpu_app,
                    surface,
                    window_size,
                    &mut self.text_renderer,
                ))
            } else {
                None
            }
        };
        if custom_rendered == Some(true) {
            return;
        }

        // focus_requested повторно вызывает showSoftInput после системного скрытия.
        let ime_wanted = cys_engine::text::text_input::TEXT_INPUT.is_active();
        let focus_requested = cys_engine::text::text_input::TEXT_INPUT.take_focus_request();
        if ime_wanted != self.ime_active || (ime_wanted && focus_requested) {
            window.set_ime_allowed(ime_wanted);
            self.ime_active = ime_wanted;
        }
        #[cfg(target_os = "android")]
        crate::android::sync_text_input(ime_wanted, focus_requested);

        // Шаг 3: рендер — снова берём wgpu_app immutably
        let Some(ref wgpu_app) = self.wgpu_app else {
            return;
        };

        let fps = self.fps_counter.tick();
        self.scene_manager.update_fps(
            fps,
            &mut self.text_renderer,
            &wgpu_app.device,
            &wgpu_app.queue,
        );

        let ms = self
            .scene_manager
            .scenes
            .get(&self.scene_manager.current)
            .unwrap()
            .map_size();
        let (cam_x, cam_y) = self
            .scene_manager
            .scenes
            .get(&self.scene_manager.current)
            .unwrap()
            .camera_offset();
        let nf = self
            .scene_manager
            .scenes
            .get(&self.scene_manager.current)
            .unwrap()
            .night_factor();
        let aspect = window_size.0 / window_size.1;

        // Видимая область мира (для culling спрайтов за кадром)
        let vis_w = 2.0 * aspect / (SHADER_SCALE * ms);
        let vis_h = 2.0 / (SHADER_SCALE * ms);
        let bounds = Some((
            cam_x - vis_w / 2.0,
            cam_x + vis_w / 2.0,
            cam_y - vis_h / 2.0,
            cam_y + vis_h / 2.0,
        ));
        // Сбор спрайтов по слоям (z-order: карта, ковры, декорации, персонажи, курсор, UI)
        let sprites_start = self.frame_profiler.stamp();
        let scene = self
            .scene_manager
            .scenes
            .get(&self.scene_manager.current)
            .unwrap();
        let (
            map_sprites,
            carpet_sprites,
            light_sprites,
            decor_sprites,
            npc_sprites,
            weather_sprites,
            cursor_sprites,
            ui_sprites,
        ) = scene.sprites(&self.scene_manager.ecs, bounds);
        let lights = scene.lights(&self.scene_manager.ecs);
        let ui_blur_z = scene.ui_blur_z();
        self.frame_profiler.record(StageId::Sprites, sprites_start);

        // Обновляем количество источников света в Size uniform
        let light_count = lights.len() as u32;

        // World uniforms: map, camera and lighting for world shaders
        let uniforms_start = self.frame_profiler.stamp();
        let size_data = Size {
            map_size: ms,
            aspect,
            offset_x: cam_x,
            offset_y: cam_y,
            night_factor: nf,
            light_count,
            _padding: [0.0; 2],
        };
        wgpu_app
            .queue
            .write_buffer(&wgpu_app.size_buffer, 0, bytemuck::cast_slice(&[size_data]));

        // Uniform'ы для UI-слоя (UI рендерится без камеры/ночи)
        let ui_data = UiUniforms {
            size: scene.ui_size(),
            aspect,
            _padding1: [0.0; 2],
            night_factor: 0.0,
            light_count: 0,
            _padding2: [0.0; 2],
        };
        // Зеркалим в глобальную переменную для хит-тестов UI (ndc_to_ui)
        unsafe {
            cys_engine::core::init::UI_UNIFORMS = ui_data;
        }
        wgpu_app.queue.write_buffer(
            &wgpu_app.ui_uniform_buffer,
            0,
            bytemuck::cast_slice(&[ui_data]),
        );
        self.frame_profiler.record(StageId::Uniforms, uniforms_start);

        cys_engine::core::render::render(
            surface,
            &wgpu_app.device,
            &wgpu_app.queue,
            &wgpu_app.render_pipeline,
            &wgpu_app.transparent_pipeline,
            &wgpu_app.depth_buffer.view,
            &map_sprites,
            &carpet_sprites,
            &light_sprites,
            &decor_sprites,
            &npc_sprites,
            &weather_sprites,
            &cursor_sprites,
            &ui_sprites,
            &wgpu_app.size_bind_group,
            &wgpu_app.ui_bind_group,
            &mut self.scene_manager.ecs.sprite_cache,
            &mut self.scene_manager.ecs.texture_cache,
            &wgpu_app.dynamic_uniform_buffer,
            &wgpu_app.dynamic_bind_group,
            wgpu_app.dynamic_alignment,
            &lights,
            &wgpu_app.light_buffer,
            Some(&wgpu_app.blur),
            ui_blur_z,
            Some(&mut self.frame_profiler),
        );
    }
}

impl ApplicationHandler for App {
    // Начало кадра: накапливаем ввод за текущий кадр
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: StartCause) {
        self.input.step();
    }

    // Окно готово к работе: создаём окно, GPU-контекст и поверхность
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window_attr = Window::default_attributes()
            .with_title("Create your shop (CYS)")
            .with_inner_size(PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT));
        let window = event_loop.create_window(window_attr).unwrap();
        // Окно живёт всё время работы приложения, поэтому его можно утечь в 'static
        let window: &'static Window = Box::leak(Box::new(window));

        // GPU-контекст (Instance+Adapter+Device+Queue+пайплайны) создаём ОДИН раз и
        // переиспользуем при каждом последующем resume. На Android `resumed` вызывается
        // повторно при смене поверхности/жизненном цикле; пересоздание всего wgpu-контекста
        // каждый раз уничтожает и заново создаёт VkInstance/VkDevice — из-за этого эмулятор
        // сыплет "Failed to find ColorBuffer", а на устройствах это лишняя задержка и риск
        // потери контекста.
        if self.wgpu_app.is_none() {
            self.wgpu_app = Some(WgpuApp::new(window));
        }
        let wgpu_app = self.wgpu_app.as_mut().unwrap();

        // Поверхность привязана к нативному окну и пересоздаётся при каждом resume.
        let surface = wgpu_app
            .instance
            .create_surface(window)
            .expect("Failed to create surface");
        let size = window.inner_size();
        wgpu_app.config.width = size.width;
        wgpu_app.config.height = size.height;
        // Настройка VSync из data/settings.json применяется и после возврата из
        // фона: на Android поверхность пересоздаётся, и режим показа нужно
        // выставить заново, иначе он снова станет Fifo.
        let vsync = cys_game::save::SETTINGS.lock().unwrap().vsync;
        wgpu_app.set_vsync(&surface, vsync);
        wgpu_app.resize_targets(size);

        self.window = Some(window);
        self.surface = Some(surface);
        self.ime_active = false;
    }

    // Переход в фон / уничтожение нативного окна: сбрасываем только поверхность.
    // Instance/Device/пайплайны оставляем живыми, чтобы не пересоздавать GPU-контекст.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.surface = None;
        self.ime_active = false;
    }

    // Оконные события: передаём их в накопитель ввода
    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        #[cfg(not(target_os = "android"))]
        if matches!(
            &event,
            WindowEvent::KeyboardInput {
                event: KeyEvent {
                    state: ElementState::Pressed,
                    physical_key: PhysicalKey::Code(KeyCode::Backquote),
                    repeat: false,
                    ..
                },
                ..
            }
        ) {
            let text_input_active = cys_engine::text::text_input::TEXT_INPUT.is_active();
            let in_game = self.scene_manager.current == "game";
            if self.console.open {
                self.console.toggle(&mut self.scene_manager.ecs);
            } else if in_game && !text_input_active {
                self.console.toggle(&mut self.scene_manager.ecs);
            }
            return;
        }

        #[cfg(not(target_os = "android"))]
        if self.console.open
            && matches!(
                &event,
                WindowEvent::KeyboardInput {
                    event: KeyEvent {
                        state: ElementState::Pressed,
                        physical_key: PhysicalKey::Code(KeyCode::Escape),
                        repeat: false,
                        ..
                    },
                    ..
                }
            )
        {
            self.console.close(&mut self.scene_manager.ecs);
            return;
        }

        if self.console.open {
            if let WindowEvent::Touch(touch) = &event {
                self.handle_console_touch(touch);
                return;
            }
        }

        #[cfg(not(target_os = "android"))]
        if self.console.open {
            if let WindowEvent::MouseWheel { delta, .. } = &event {
                self.handle_console_wheel(*delta);
                return;
            }
            // Клик мышью по стрелкам прокрутки в панели консоли.
            if matches!(
                &event,
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button: MouseButton::Left,
                    ..
                }
            ) {
                if let (Some((mx, my)), Some(window)) = (self.input.cursor(), self.window) {
                    let size = window.inner_size();
                    let window_size = (size.width as f32, size.height as f32);
                    let (wx, wy) =
                        cys_game::ui::system::ndc_to_ui(mx, my, window_size);
                    if self.console.tap_scroll_button(wx, wy) {
                        return;
                    }
                }
            }
            let handled = match &event {
                WindowEvent::KeyboardInput {
                    event:
                        KeyEvent {
                            state: ElementState::Pressed,
                            physical_key: PhysicalKey::Code(KeyCode::ArrowUp),
                            ..
                        },
                    ..
                } => {
                    self.console.history_prev();
                    true
                }
                WindowEvent::KeyboardInput {
                    event:
                        KeyEvent {
                            state: ElementState::Pressed,
                            physical_key: PhysicalKey::Code(KeyCode::ArrowDown),
                            ..
                        },
                    ..
                } => {
                    self.console.history_next();
                    true
                }
                WindowEvent::KeyboardInput {
                    event:
                        KeyEvent {
                            state: ElementState::Pressed,
                            physical_key: PhysicalKey::Code(KeyCode::PageUp),
                            ..
                        },
                    ..
                } => {
                    self.console.scroll_output_up();
                    true
                }
                WindowEvent::KeyboardInput {
                    event:
                        KeyEvent {
                            state: ElementState::Pressed,
                            physical_key: PhysicalKey::Code(KeyCode::PageDown),
                            ..
                        },
                    ..
                } => {
                    self.console.scroll_output_down();
                    true
                }
                _ => false,
            };
            if handled {
                return;
            }
        }

        #[cfg(not(target_os = "android"))]
        if matches!(
            &event,
            WindowEvent::KeyboardInput {
                event: KeyEvent {
                    state: ElementState::Pressed,
                    physical_key: PhysicalKey::Code(KeyCode::F11),
                    repeat: false,
                    ..
                },
                ..
            }
        ) {
            if let Some(window) = self.window {
                let target = if window.fullscreen().is_some() {
                    None
                } else {
                    Some(Fullscreen::Borderless(None))
                };
                window.set_fullscreen(target);
            }
            return;
        }

        self.input.process_window_event(&event);

        match &event {
            // Запрос на отрисовку кадра — запускаем полный цикл render
            WindowEvent::RedrawRequested => {
                self.render();
            }
            // Окно изменило размер: пересоздаём конфиг и буфер глубины
            WindowEvent::Resized(new_size) if new_size.width > 0 && new_size.height > 0 => {
                if let Some(ref mut wgpu_app) = self.wgpu_app {
                    if let Some(ref surface) = self.surface {
                        wgpu_app.config.width = new_size.width;
                        wgpu_app.config.height = new_size.height;
                        surface.configure(&wgpu_app.device, &wgpu_app.config);
                        wgpu_app.resize_targets(*new_size);
                    }
                }
            }
            _ => {}
        }
    }

    // События клавиатуры на уровне устройства (например, переключение раскладки)
    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        self.input.process_device_event(&event);
    }

    // Между кадрами: завершаем обработку ввода и решаем, продолжать ли работу
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.input.end_step();

        // Выход по запросу закрытия окна или по действию сцены
        if self.input.close_requested() || self.quit_requested {
            event_loop.exit();
            return;
        }
        if let (Some(ref window), Some(_)) = (self.window.as_ref(), self.surface.as_ref()) {
            // Запрашиваем следующий кадр (непрерывный рендер), только когда
            // поверхность готова (в фоне surface=None — рендерить нечего).
            self.frame_profiler.end_frame();
            window.request_redraw();
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn run() {
    // Путь к шрифту берём из scripts/config.lua (поле font_path).
    // Создаём цикл событий winit
    let event_loop = EventLoop::new().unwrap();

    // Собираем приложение (окно и GPU появятся в resumed)
    let mut app = App::new(Box::new(DesktopInput::new()));

    // Запуск главного цикла приложения (блокирует до выхода)
    let _ = event_loop.run_app(&mut app);
}

// Android-точка входа (компилируется только под android-таргет)
#[cfg(target_os = "android")]
pub(crate) mod android;
