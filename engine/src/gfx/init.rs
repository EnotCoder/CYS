// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use crate::core::pipeline::{create_render_pipeline, create_transparent_pipeline};
use crate::DepthBuffer;
use wgpu::util::DeviceExt;
use wgpu::*;
use winit::window::Window;

// ========================================================================
//  init: создание WgpuApp — вершины всего wgpu-пайплайна.
//
//  Настраивает instance -> surface -> adapter -> device/queue,
//  создаёт буферы, bind group'ы и два render pipeline
//  (обычный и прозрачный), затем конфигурирует surface.
// ========================================================================

// Uniform'ы-константы для WORLD-матрицы карты (передаются в шейдер).
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Size {
    pub map_size: f32,
    pub aspect: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub night_factor: f32,
    pub light_count: u32,
    pub _padding: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiUniforms {
    pub size: f32,
    pub aspect: f32,
    pub _padding1: [f32; 2],
    pub night_factor: f32,
    pub light_count: u32,
    pub _padding2: [f32; 2],
}

/// Глобальное зеркало UI-uniform'а: обновляется каждый кадр в render() и
/// читается хит-тестами (ndc_to_ui), чтобы попадания по UI совпадали с
/// текущим масштабом интерфейса при любом соотношении сторон.
pub static mut UI_UNIFORMS: UiUniforms = UiUniforms {
    size: 1.0,
    aspect: 1.0,
    _padding1: [0.0; 2],
    night_factor: 0.0,
    light_count: 0,
    _padding2: [0.0; 2],
};

// Главная структура приложения: держит всё "железо" wgpu на протяжении жизни.
pub struct WgpuApp {
    // Базовые объекты wgpu, с которыми работает пайплайн.
    pub instance: wgpu::Instance,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,

    // Связанное с динамическим storage-буфером спрайтов (group 0).
    pub dynamic_uniform_buffer: wgpu::Buffer,
    pub dynamic_bind_group: wgpu::BindGroup,
    pub dynamic_alignment: u64,
    pub depth_buffer: DepthBuffer,

    // Готовые пайплайны + состояние, нужное для их пересоздания при смене шейдера.
    pub render_pipeline: wgpu::RenderPipeline,
    pub transparent_pipeline: wgpu::RenderPipeline,
    pub surface_format: wgpu::TextureFormat,
    pub pipeline_layout: wgpu::PipelineLayout,
    pub depth_stencil: wgpu::DepthStencilState,
    pub transparent_depth_stencil: wgpu::DepthStencilState,
    pub config: wgpu::SurfaceConfiguration,
    pub surface_caps: wgpu::SurfaceCapabilities,

    // Uniform'ы-константы карты (Size) с их bind group (group 2).
    pub size_buffer: wgpu::Buffer,
    pub size_bind_group: wgpu::BindGroup,

    // Uniform'ы UI (UiUniforms) с bind group.
    pub ui_uniform_buffer: wgpu::Buffer,
    pub ui_bind_group: wgpu::BindGroup,

    // Буфер света (MAX_LIGHTS источников).
    pub light_buffer: wgpu::Buffer,

    // Ресурсы фонового размытия модальных окон.
    pub blur: crate::gfx::blur::BlurResources,
}

impl WgpuApp {
    // Полный путь инициализации wgpu: вызывается один раз при старте приложения.
    pub fn new(window: &Window) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            // PRIMARY — Vulkan (на Linux), без fallback на другие API.
            backends: wgpu::Backends::PRIMARY,
            flags: wgpu::InstanceFlags::default(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: wgpu::BackendOptions::default(),
            display: None,
        });
        let surface = instance
            .create_surface(window)
            .expect("Failed to create surface");

        // pollster::block_on — превращает async wgpu API в синхронный вызов.
        let adapter = pollster::block_on(Self::request_adapter(&instance, &surface));
        let (device, queue) = pollster::block_on(Self::request_device(&adapter));
        let surface_format = Self::pick_format(&surface, &adapter);
        let surface_caps = surface.get_capabilities(&adapter);

        let window_size = window.inner_size();

        let buffers = crate::init_buffers(window_size, &device);

        // Uniform (Size) для карты — постоянный буфер, обновляется извне.
        let size_buffer = Self::create_size_buffer(&device);
        let size_bind_group_layout =
            Self::create_single_bind_group_layout(&device, "Size Bind Group Layout");

        // Uniform (UiUniforms) для UI-слоя.
        let ui_uniform_buffer = Self::create_ui_buffer(&device);

        // Буфер для хранения данных об освещении.
        let light_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Light Storage Buffer"),
            size: (std::mem::size_of::<crate::core::buffers::LightData>()
                * crate::core::constants::MAX_LIGHTS) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let size_bind_group = Self::create_bind_group_with_lights(
            &device,
            &size_bind_group_layout,
            &size_buffer,
            &light_buffer,
            "Size Bind Group",
        );
        let ui_bind_group = Self::create_bind_group_with_lights(
            &device,
            &size_bind_group_layout,
            &ui_uniform_buffer,
            &light_buffer,
            "UI Bind Group",
        );

        // Dynamic storage buffer — 1 write_buffer вместо N per-sprite

        // Dynamic storage buffer — 1 write_buffer вместо N per-sprite
        // Подсчитываем, сколько спрайтов войдёт в лимит storage-буфера.
        let alignment = device.limits().min_storage_buffer_offset_alignment as u64;
        let max_binding = device.limits().max_storage_buffer_binding_size as u64;
        let max_sprites_by_limit = (max_binding / alignment) as usize;
        let max_dynamic = crate::core::constants::MAX_DYNAMIC_SPRITES.min(max_sprites_by_limit);
        let dynamic_buffer_size = max_dynamic as u64 * alignment;
        let dynamic_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Dynamic Storage Buffer"),
            // STORAGE — читается шейдерами, COPY_DST — пишется из CPU.
            size: dynamic_buffer_size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Binding size = alignment (один слот). С dynamic offset = i * alignment
        // шейдер читает sizeof(Uniforms) = 32 байта, что < alignment.
        let dynamic_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Dynamic Bind Group"),
            layout: &buffers.dynamic_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                // Связываем весь буфер целиком, а конкретный спрайт
                // выбираем offset'ом при set_bind_group во время рендера.
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &dynamic_uniform_buffer,
                    offset: 0,
                    size: Some(wgpu::BufferSize::new(alignment).unwrap()),
                }),
            }],
        });

        // Layout пайплайна: порядок групп 0, 1, 2 должен совпадать
        // с set_bind_group(0/1/2, ...) во время рендера.
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Pipeline Layout"),
            bind_group_layouts: &[
                Some(&buffers.dynamic_bind_group_layout),
                Some(&buffers.texture_bind_group_layout),
                Some(&size_bind_group_layout),
            ],
            immediate_size: 0,
        });
        let shader_source = crate::core::shader_pack::source();
        let (render_pipeline, transparent_pipeline) = match Self::build_pipelines(
            &device,
            &pipeline_layout,
            surface_format,
            &buffers.depth_stencil,
            &buffers.transparent_depth_stencil,
            shader_source.as_deref(),
        ) {
            Ok(pipelines) => pipelines,
            Err(error) => {
                let message = format!("custom shader failed, using Vanilla: {error}");
                eprintln!("{message}");
                crate::core::shader_pack::set_error(message);
                Self::build_pipelines(
                    &device,
                    &pipeline_layout,
                    surface_format,
                    &buffers.depth_stencil,
                    &buffers.transparent_depth_stencil,
                    None,
                )
                .expect("vanilla shader must always compile")
            }
        };

        let config = surface_config(surface_format, window_size.width, window_size.height);
        surface.configure(&device, &config);
        let blur = crate::gfx::blur::BlurResources::new(
            &device,
            &queue,
            surface_format,
            (window_size.width, window_size.height),
        );

        Self {
            instance,
            device,
            queue,
            dynamic_uniform_buffer,
            dynamic_bind_group,
            dynamic_alignment: alignment,
            depth_buffer: buffers.depth_buffer,
            render_pipeline,
            transparent_pipeline,
            surface_format,
            pipeline_layout,
            depth_stencil: buffers.depth_stencil,
            transparent_depth_stencil: buffers.transparent_depth_stencil,
            config,
            surface_caps,
            size_buffer,
            size_bind_group,
            ui_uniform_buffer,
            ui_bind_group,
            light_buffer,
            blur,
        }
    }

    /// Recreates resize-dependent GPU targets: depth buffer and blur textures.
    pub fn resize_targets(&mut self, size: winit::dpi::PhysicalSize<u32>) {
        self.depth_buffer.resize(&self.device, size);
        self.blur
            .resize(&self.device, &self.queue, (size.width, size.height));
    }

    pub fn write_size_uniform(&self, size: &Size) {
        self.queue
            .write_buffer(&self.size_buffer, 0, bytemuck::bytes_of(size));
    }

    pub fn write_ui_uniform(&self, ui: &UiUniforms) {
        unsafe {
            UI_UNIFORMS = *ui;
        }
        self.queue
            .write_buffer(&self.ui_uniform_buffer, 0, bytemuck::bytes_of(ui));
    }

    pub fn ui_uniforms() -> UiUniforms {
        unsafe { UI_UNIFORMS }
    }

    /// Включает или выключает вертикальную синхронизацию и сразу
    /// перенастраивает поверхность. Без VSync выбирается лучший доступный
    /// режим без ожидания кадров, поэтому переключатель работает и на Android,
    /// где `Mailbox` часто отсутствует.
    pub fn set_vsync(&mut self, surface: &wgpu::Surface<'_>, enabled: bool) {
        self.config.present_mode = pick_present_mode(&self.surface_caps.present_modes, enabled);
        surface.configure(&self.device, &self.config);
    }

    // --- Приватные helper'ы ---

    // Находит совместимый с поверхностью GPU-адаптер (графическую карту).
    async fn request_adapter(
        instance: &wgpu::Instance,
        surface: &wgpu::Surface<'_>,
    ) -> wgpu::Adapter {
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                compatible_surface: Some(surface),
                ..Default::default()
            })
            .await
            .unwrap();
        println!("{}", adapter.get_info().name);
        adapter
    }

    // Запрашивает устройство (логический объект GPU) и очередь команд.
    async fn request_device(adapter: &wgpu::Adapter) -> (wgpu::Device, wgpu::Queue) {
        adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                // Стандартные лимиты: не требуем редких расширений.
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
                experimental_features: wgpu::ExperimentalFeatures::default(),
                trace: wgpu::Trace::Off,
            })
            .await
            .unwrap()
    }

    // Берём первый поддерживаемый surface-формат из списка возможностей.
    fn pick_format(surface: &wgpu::Surface, adapter: &wgpu::Adapter) -> wgpu::TextureFormat {
        surface.get_capabilities(adapter).formats[0]
    }

    // Собирает оба пайплайна из WGSL. Ошибки компиляции и валидации ловятся
    // error scope, чтобы битый пользовательский шейдер не ронял игру.
    fn build_pipelines(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        format: wgpu::TextureFormat,
        depth_stencil: &wgpu::DepthStencilState,
        transparent_depth_stencil: &wgpu::DepthStencilState,
        source: Option<&str>,
    ) -> Result<(wgpu::RenderPipeline, wgpu::RenderPipeline), String> {
        let code = source.unwrap_or(crate::core::shader_pack::VANILLA_SOURCE);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(code.into()),
        });
        let render = create_render_pipeline(device, layout, &module, format, depth_stencil);
        let transparent =
            create_transparent_pipeline(device, layout, &module, format, transparent_depth_stencil);
        match pollster::block_on(scope.pop()) {
            Some(error) => Err(error.to_string()),
            None => Ok((render, transparent)),
        }
    }

    /// Пересоздаёт пайплайны с текущим активным шейдером. При ошибке возвращает
    /// причину, но оставляет игру работающей на встроенном шейдере.
    pub fn reload_shader(&mut self) -> Result<(), String> {
        let source = crate::core::shader_pack::source();
        match Self::build_pipelines(
            &self.device,
            &self.pipeline_layout,
            self.surface_format,
            &self.depth_stencil,
            &self.transparent_depth_stencil,
            source.as_deref(),
        ) {
            Ok((render, transparent)) => {
                self.render_pipeline = render;
                self.transparent_pipeline = transparent;
                Ok(())
            }
            Err(error) => {
                let message = format!("custom shader failed, using Vanilla: {error}");
                crate::core::shader_pack::set_error(message);
                let (render, transparent) = Self::build_pipelines(
                    &self.device,
                    &self.pipeline_layout,
                    self.surface_format,
                    &self.depth_stencil,
                    &self.transparent_depth_stencil,
                    None,
                )
                .expect("vanilla shader must always compile");
                self.render_pipeline = render;
                self.transparent_pipeline = transparent;
                Err(error)
            }
        }
    }

    // Общий layout для постоянного (non-dynamic) uniform-буфера:
    // один unbind binding без динамических offset.
    fn create_single_bind_group_layout(
        device: &wgpu::Device,
        label: &str,
    ) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        })
    }

    // Связывает постоянный буфер с layout'ом в bind group (группа 2 для Size / UI).
    fn create_bind_group_with_lights(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        size_buffer: &wgpu::Buffer,
        light_buffer: &wgpu::Buffer,
        label: &str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: size_buffer.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: light_buffer.as_entire_binding(),
                },
            ],
        })
    }

    // Создаёт буфер с дефолтными uniform'ами карты (заполняется позже из кода).
    fn create_size_buffer(device: &wgpu::Device) -> wgpu::Buffer {
        let size = Size {
            map_size: 1.0,
            aspect: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            night_factor: 0.0,
            light_count: 0,
            _padding: [0.0; 2],
        };
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Size Buffer"),
            contents: bytemuck::bytes_of(&size),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        })
    }

    // Создаёт буфер дефолтных uniform'ов UI.
    fn create_ui_buffer(device: &wgpu::Device) -> wgpu::Buffer {
        let data = unsafe { crate::core::init::UI_UNIFORMS };
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("UI_Buffer"),
            contents: bytemuck::cast_slice(&[data]),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        })
    }
}

// ========================================================================
//  Вспомогательные функции на уровне модуля
// ========================================================================

/// Выбирает режим показа поверхности для нужного состояния VSync.
/// Включённый всегда `Fifo` (он поддерживается везде). Без VSync на Android
/// сначала пробуем `Immediate` — настоящий «без синхронизации»; `Mailbox`
/// там часто не поддерживается, и старый код откатывался на `Fifo`, из-за
/// чего выключение VSync не давало эффекта. На десктопе предпочитается
/// `Mailbox` (без разрывов), затем `Immediate`, `FifoRelaxed` и `Fifo`
/// как последний резерв.
pub(crate) fn pick_present_mode(
    available: &[wgpu::PresentMode],
    enabled: bool,
) -> wgpu::PresentMode {
    if enabled {
        return wgpu::PresentMode::Fifo;
    }
    let preferred = if cfg!(target_os = "android") {
        [
            wgpu::PresentMode::Immediate,
            wgpu::PresentMode::Mailbox,
            wgpu::PresentMode::FifoRelaxed,
            wgpu::PresentMode::Fifo,
        ]
    } else {
        [
            wgpu::PresentMode::Mailbox,
            wgpu::PresentMode::Immediate,
            wgpu::PresentMode::FifoRelaxed,
            wgpu::PresentMode::Fifo,
        ]
    };
    preferred
        .into_iter()
        .find(|mode| available.contains(mode))
        .unwrap_or(wgpu::PresentMode::Fifo)
}

// Конфигурация поверхности (размер, формат, порядок кадров Fifo).
// Используется и на старте, и при изменении размера окна.
pub fn surface_config(
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width,
        height,
        // Fifo = вертикальная синхронизация (VSync), без разрывов кадров.
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: vec![],
        color_space: wgpu::SurfaceColorSpace::Srgb,
        desired_maximum_frame_latency: crate::core::constants::DESIRED_FRAME_LATENCY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vsync_always_uses_fifo() {
        let available = [wgpu::PresentMode::Immediate, wgpu::PresentMode::Fifo];
        assert_eq!(
            pick_present_mode(&available, true),
            wgpu::PresentMode::Fifo
        );
    }

    #[test]
    fn no_vsync_falls_back_when_the_preferred_mode_is_missing() {
        let available = [wgpu::PresentMode::Fifo];
        assert_eq!(
            pick_present_mode(&available, false),
            wgpu::PresentMode::Fifo
        );
    }

    #[test]
    fn no_vsync_never_gets_stuck_on_fifo_when_an_unsynced_mode_exists() {
        let available = [
            wgpu::PresentMode::Fifo,
            wgpu::PresentMode::Mailbox,
            wgpu::PresentMode::Immediate,
        ];
        let mode = pick_present_mode(&available, false);
        assert_ne!(mode, wgpu::PresentMode::Fifo);
    }
}
