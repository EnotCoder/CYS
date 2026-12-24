# Rendering

CYS renders with `wgpu 30` directly: no engine, no sprite-batch crate. The
whole renderer is about a thousand lines in `engine/src/gfx/`, and its shape is
deliberately boring: one GPU context, two pipelines, three passes.

## GPU context

`WgpuApp` (in `engine/src/gfx/init.rs`) owns everything long-lived:

- `Instance`, `Surface`, `Adapter`, `Device`, `Queue`;
- `Size` uniform buffer (world) and `UiUniforms` buffer (UI);
- one dynamic storage buffer for per-sprite uniforms;
- light buffer and `DepthBuffer`;
- both render pipelines and their bind groups;
- `BlurResources`: offscreen scene target, two blur ping-pong targets, fullscreen
  blur pipeline, linear sampler and three uniform buffers (horizontal, vertical,
  zero-direction composite).

It is created once in `resumed`. On Android `resumed` can fire again after the
app returns from the background; the context is reused and only the surface is
recreated. Rebuilding the whole context there used to break the emulator with
`Failed to find ColorBuffer`.

## Pipelines

| Pipeline | Used for | Blending | Depth compare |
|---|---|---|---|
| `render_pipeline` | map tiles | alpha blend | `LessEqual` |
| `transparent_pipeline` | carpets, light, decor, door, NPC, weather, placement particles, cursor | `ALPHA_BLENDING` | `Always` |

Both share the same vertex layout: position `[x, y, z]` and `uv`. Depth is
`Depth32Float`, recreated on resize. The transparent pipeline ignores depth on
purpose: gameplay layers are already ordered by `z`, and alpha-cut sprites must
not occlude each other by depth.

Both modules come from `core::shader_pack`: the vanilla WGSL is embedded at
build time, while a player pack replaces it at startup and on a Settings change.
`WgpuApp::reload_shader` recreates **both** pipelines with the same layouts
inside a wgpu validation error scope; a failed custom shader keeps the previous
game state, rebuilds vanilla pipelines and shows the reason in Settings. See
[shaders.md](shaders.md).

## Intro cutscene

The logo splash hands over to `IntroScene`, which temporarily owns the whole
surface through the `Scene::render_custom` hook. It uses four private WGSL
modules under `game/src/scenes/cutscene/shaders/`: instanced star quads, procedural
solar-system and continent planes, a two-target radial-blur composite, and a
small alpha-blended skip hint. The nine-stage schedule and jump focus points
live in `timeline.rs`; changing the artwork happens in the WGSL files, not in
the sprite renderer. Holds are deliberately long and jumps stay short, so the
cutscene reads as a series of sharp zooms with pauses, not a continuous flight.

The five `cat_scene` textures are pixel art: they use a `NonFiltering` sampler
and `FilterMode::Nearest`, while only the offscreen composite and the skip hint
use linear sampling. The composite has no film grain or bloom — those effects
smeared pixel edges — and the radial blur is confined to jumps.

The solar plane is pure black with the same 296 instanced stars as the opening
star scene — same count, palette, sizes and twinkle — drawn by the same
pipeline before the Sun, Moon and Earth composite over them. The Sun is just
its pixel-art disc with no glow, rays or dust. Both planet planes hold at
zoom 1.0 centered on the frame, so the composite never samples outside the
offscreen texture and `ClampToEdge` cannot smear an edge. The continent plane uses
`sea.png` tiled four times horizontally and once vertically, so the sea stays
a crisp repeating pattern. The shop focus point is only a zoom target in
`timeline.rs` — the old pulsing ring marker was removed.

The shop plan is not a new image. On entry the intro rebuilds the same map and
decor as the main menu, and `CutsceneRenderer::capture_shop` renders that state
once into an offscreen target in `wgpu_app.surface_format` with
`render_to_view`. Every other plane is drawn into reusable targets of the same
format and size, so resize only
recreates those targets and their bind groups. The normal sprite pass resumes
when the scene switches back to `menu`.

## One frame, three passes

1. **Map** — `render_pipeline`, depth cleared. Map tiles are opaque and cover
   the screen.
2. **Transparent** — `transparent_pipeline`, one draw per batched layer in
   z-order. Sprites with `alpha == 0` (for example a shopper inside the doorway)
   are skipped entirely.
3. **UI** — separate uniforms with `night_factor = 0`, so the HUD is never
   darkened by the day/night cycle.

## Modal background blur

`Scene::ui_blur_z()` returns an optional z threshold. When a template scene
returns `Some(z)`, `engine/src/gfx/render.rs` splits the frame:

1. map, transparent world layers (excluding the cursor) and UI sprites with
   `z < threshold` render into `BlurResources::scene` — an offscreen texture in
   `surface_format` — using the normal pipelines and depth buffer;
2. `blur.wgsl` runs a fullscreen 9-tap separable Gaussian horizontal pass into
   `blur_a` and a vertical pass into `blur_b`; a zero-direction pass composites
   `blur_b` onto the surface;
3. the cursor, UI sprites with `z >= threshold`, and everything above the
   threshold render crisp on top.

Menu Settings/Mods use `Z_UI_MODAL_PANEL`, so the modal panel, controls, text
and achievement toasts stay sharp under the blur. In game, Settings/Mods use
the same threshold, while Peter's deal panel uses `Z_UI_DIALOG_DIM`, keeping its
dark dim, panel, buttons and text crisp over the blurred shop. The menu
Achievements window and all other panels do not blur. Blur targets and depth
are recreated together by `WgpuApp::resize_targets` on every window resize or
Android surface resume, and the blur pipeline is independent of custom shader
packs, so `reload_shader` never touches it.

## Layers

Lower `z` draws first. Values live in `engine/src/gfx/constants.rs`:

```
Z_MAP=0.0 → Z_CARPET=1.0 → Z_LIGHT=1.2 → Z_DECOR=1.5 (Z_DOOR)
→ Z_NPC=1.8 → Z_WEATHER=1.9 → Z_CURSOR=2.0
→ Z_UI_BACKDROP=2.99
→ Z_UI=3.0 → Z_UI_HOTBAR=3.002 → Z_UI_HOTBAR_CURSOR=3.003
→ Z_UI_TOOLTIP_BG=3.0035 → Z_UI_TOOLTIP_TEXT=3.0036
→ Z_UI_PANEL=3.004 → Z_UI_CONTROL=3.0045 → Z_UI_SCROLL_THUMB=3.0046
→ Z_UI_TEXT=3.005 → Z_UI_DIALOG_DIM=3.006 → Z_UI_DIALOG=3.007
→ Z_UI_DIALOG_TEXT=3.008 → Z_UI_MODAL_PANEL=3.020
→ Z_UI_MODAL_CONTROL=3.021 → Z_UI_MODAL_SCROLL_THUMB=3.0215
→ Z_UI_MODAL_TEXT=3.022 → Z_UI_TOAST_BG=3.030 → Z_UI_TOAST_TEXT=3.031
```

The door lives at `Z_DECOR` (not `Z_MAP`) because its open texture is
transparent; putting it into the opaque pass would render a black hole. It must
stay below `Z_NPC` so the leaf never covers a shopper standing in front of it.
It is one fixed sprite with a `path@2x2` footprint, not four atlas tiles.
Placement/removal particles share `Z_WEATHER` with snow and rain: they are the
same kind of short-lived sprite, so they need no new layer or pipeline.

UI sub-layers: backdrops `Z_UI_BACKDROP` 2.99, base UI `Z_UI` 3.0,
`Z_UI_HOTBAR` 3.002, `Z_UI_HOTBAR_CURSOR` 3.003, hover and tutorial hints
`Z_UI_TOOLTIP_BG` 3.0035 / `Z_UI_TOOLTIP_TEXT` 3.0036, window backgrounds
`Z_UI_PANEL` 3.004, controls inside windows `Z_UI_CONTROL` 3.0045,
scroll/slider handles `Z_UI_SCROLL_THUMB` 3.0046, `Z_UI_TEXT` 3.005,
dialog dim/panel/text 3.006/3.007/3.008, and the top-level modal windows
(Settings and Mods) `Z_UI_MODAL_PANEL` 3.020 / `Z_UI_MODAL_CONTROL` 3.021 /
`Z_UI_MODAL_SCROLL_THUMB` 3.0215 / `Z_UI_MODAL_TEXT` 3.022. Achievement
toasts sit above every modal at `Z_UI_TOAST_BG` 3.030 / `Z_UI_TOAST_TEXT`
3.031 so a newly unlocked achievement is visible even while a panel is open.

Hints and tooltips sit above the base inventory/hotbar layers so item prices
are never hidden behind inventory cells, but below window panels and dialogs so
they never cover other windows or modal Settings/Mods.

Window panels sit above base UI so the inventory and hotbar cannot bleed
through a modal, but below `Z_UI_CONTROL` so their own buttons always draw on
top. This matters because UI is drawn in ascending `z` with a stable sort, so
equal values keep ECS entity order; specs reuses freed entity indices, and
after a window is reopened its panel could otherwise end up drawn over its own
buttons. Scroll and slider handles use the dedicated `Z_UI_SCROLL_THUMB`
sublayer for the same reason: a handle is recreated while scrolling and must
never fall behind its groove.

## Batching and the sprite cache

Gameplay does not create GPU objects. `get_sprites_by_layer` returns flat
`SpriteRenderData` (position, rotation, texture path, frame, atlas count, scale,
alpha). `render_group` then:

1. builds a cache key with `sprite_cache_key` = layer + path + frame + atlas +
   scale (float hashed by `to_bits`);
2. takes a ready `Sprite` from `EcsAdapter::sprite_cache` or builds it once;
   text sprites are cached with `scale = 1.0` because their "path" is a virtual
   raster key, so UI animations may only change their alpha and position —
   scaling them makes the renderer fall back to `null.png`;
3. writes all `Uniforms` for the batch into one `queue.write_buffer` call,
   padding each 32-byte struct to `min_storage_buffer_offset_alignment`;
4. issues one draw per sprite with a dynamic offset.

Transparent sprites, sorted UI and the uniform byte buffer live in
thread-local scratch vectors that are cleared and reused each frame, so a
steady-state frame does not allocate three temporary collections. With
`CYS_PROFILE=1`, `render_cache` measures cache misses (texture/sprite creation)
and `render_encode` measures the rest of the sprite loop.

The vertex and index buffers are shared (`QUAD_INDICES`), so a sprite costs one
32-byte uniform slot, not four vertices. A texture-pack switch clears the
asset-backed part of both caches and keeps generated text/weather sprites; see
[texture-packs.md](texture-packs.md).

`MAX_DYNAMIC_SPRITES` is 65,536, but the real limit is
`max_storage_buffer_binding_size / alignment`. On AMD RADV the binding limit is
64 KiB, so the game may allocate far fewer sprites per frame; `init.rs` clamps
the count with `min` and `render_group` stops when the buffer is full instead of
panicking. Weather can submit up to 170 dynamic sprites, leaving room for only a
small burst budget: `ecs::particles::MAX_ACTIVE_PARTICLES` is 64, and older
bursts are evicted first. Particle sprites are cached under virtual paths
`fx/place/<rrggbb>` and `fx/remove/<rrggbb>`, where the hex is the item's
dominant pixel colour; only position and alpha change per frame — scale is part
of `sprite_cache_key`, so animating it would miss the cache. Each sprite is a
solid 4×4 RGBA square sampled with `Nearest` so it stays a crisp pixel-art
block instead of a soft radial dot.

## Textures

`Texture` = `wgpu::Texture` + view + sampler. Two constructors matter:

- `from_path` — resolve the logical path through enabled mod texture layers and
  the active texture pack, consume a decoded raster from `core::jobs` when one
  is ready, otherwise decode PNG/JPEG with `Texture::decode_rgba`, retry lower
  layers and the vanilla path if a file is unreadable or undecodable, then fall
  back to `dev_tools/null.png` (a broken asset is visible, not fatal);
- `from_rgba` — raw pixels for text, UI and generated FX sprites (weather and
  placement particles).

`Texture::decode_rgba` is the pure decoder used by both paths. The optional
`mt` feature moves that work to `cys-decode`, but texture creation still
happens on the main thread so wgpu resources are never shared across threads.

Atlases are plain grids: `texture_count = [cols, rows]` and `texture_frame =
[col, row]`. A multi-frame atlas shrinks UVs by `TEXEL_EPSILON` **texels**
(converted to UV via the real texture size) to avoid bleeding between
neighbouring frames. Full-frame sprites — single-frame textures and `path@WxH`
such as the 848×448 map drawn as `map.png@53x28` — use exact UV `0..1` with no
inset, so the map is never subtly compressed relative to the cell grid where
objects are placed. Sampling is `Nearest` on purpose: this is pixel art, and
linear filtering turns it into soap. `SHADER_SCALE` is the exact `2/9` so at
16:9 and the 0.1 zoom steps one cell maps to an integer number of pixels on
720p/1080p/1440p/2160p screens.

Virtual paths `tex.png@WxH` stretch one texture over W×H cells; `Sprite::
split_sized_path` parses the suffix after the **last** `@` and ignores invalid
sizes. The suffix is removed before pack lookup but remains in the sprite cache
key, so pack replacements do not change sizing.

## Lighting and day/night

World uniforms carry `map_size` (zoom), `aspect`, camera offset,
`night_factor`, and `light_count`. Lights are `LightData` entries
(`position`, `color + intensity`, `radius`) in a storage buffer. The shader
adds a radial term per light and mixes the result with `night_factor`.
`DayNightCycle::factor_for_level()` forces `night_factor = 1.0` in the
basement, so its ambient stays at 0.2; `load_basement_to_ecs()` places a
level-owned `big_lamp` at the map centre on `Z_LIGHT` to provide the warm
falloff. The UI pass still uses `night_factor = 0`, so the HUD is unaffected.
With the power plant switched off, `GameScene::lights` submits no lights, so
lamps, arcade machines and the basement lamp lose their radial falloff.
`night_factor` and the UI pass are unchanged.

`LightData` must be exactly 64 bytes to match the WGSL `std430` stride. A smaller
Rust struct makes `lights[1..]` read garbage — the classic "second lamp does not
light" bug.

The UI pass uses `UiUniforms` with `night_factor = 0` and `light_count = 0`, so
the interface stays readable at night. The same struct is mirrored into the
global `UI_UNIFORMS`, which UI hit-testing reads to convert NDC to UI units.

## Culling and UI fitting

`sprites(bounds)` receives the visible world rectangle and drops everything
outside it before batching. Both scenes pass it: the game with its scrolling
camera, and the menu with its fixed camera. The shop map itself is one
virtual-sized sprite; culling uses its real half-extent (parsed from the
`@WxH` path suffix), so it stays visible when the camera moves away from the
map centre and disappears only once the whole map is off-screen. `ui_fit_scale`
and `ui_visible_half_h` compute a
scale in `[UI_MIN_SCALE, 1.0]` so the whole UI box fits any aspect ratio from
4:3 to 20:9; `ui_top_offset`/`ui_bottom_offset` pin the HUD and hotbar to the
screen edges with `UI_EDGE_MARGIN`.

## Common pitfalls

- **New layer** — add a constant, a `SpriteRenderData` list, a bind in
  `Scene::sprites`, and pass it through `render`; forgetting one leaves sprites
  invisible with no error.
- **Atlas frame** — an out-of-range `[col, row]` samples outside the texture.
  The `every_map_token_resolves_to_an_in_bounds_atlas_frame` test catches map
  tokens.
- **Transparent object below `Z_MAP`** — it will be drawn in the opaque pass
  and lose its alpha.
- **Uniform size** — any struct shared with WGSL must match `std430` padding,
  not just field order.
