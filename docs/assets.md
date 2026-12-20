# Assets

Everything the game loads at runtime lives in `assets/`. There are 221 PNG
files and 27 OGG files at the time of writing, all addressed by paths that start
with `assets/`, for example `assets/tex/decor/regular/rack/rack_0.png`.

On Android these paths are packed into the APK; `core::asset::load_bytes`
strips the `assets/` prefix before asking `AAssetManager`, then falls back to
the app's internal storage so files copied there also load. Never build a path
from `std::env` or an absolute location — always go through `core::asset`.

`AAssetDir` lists only files, and APK packers drop names starting with a dot.
The `cys` build script therefore regenerates `index.txt` in every folder that
contains subfolders under `assets/mods/`, `assets/shaders/` and
`assets/texture_pack/` whenever the Android target is built; `core::asset::list_dir` reads those indexes so the
bundled subfolders appear in the Mods and Settings lists. Custom content copied
into internal storage is listed and loaded without a rebuild.

## Tree

| Path | Contents |
|---|---|
| `assets/tex/map/` | ground atlases: `grass.png` + seasonal variants, `floor.png`, `wall.png`, `water_shop_wall.png`, `dirt.png` |
| `assets/tex/decor/regular/` | racks, boxes, register, table, arcade machine, fences, shop door, `power_plant/` with `on`/`off` textures |
| `assets/tex/decor/carpets/` | carpet atlas |
| `assets/tex/decor/light/` | `lamp.png`, `big_lamp.png` |
| `assets/tex/decor/walldecor/` | wall posters, clock, welcome sign |
| `assets/tex/decor/outdoor/` | trees, benches, street fence, flowers |
| `assets/tex/decor/new_year/` | New Year decoration atlas (`new_year_tree.png`, `gifts.png`, `carpet.png`) |
| `assets/tex/characters/` | `player/`, `bob/`, `sasha/`, `mark_salesman/`, `peter_businessman/` — idle + two walk frames, plus face portraits for the salesmen |
| `assets/tex/cat_scene/` | intro planets and sea: `sun.png`, `earth.png`, `moon.png`, `continent.png`, `sea.png` |
| `assets/tex/ui/` | panels, mode icons, cursor, sliders, checkboxes, shop/weather/settings art |
| `assets/tex/ui/button/` | shared button background (`main.png`) used by menus and dialogs |
| `assets/tex/ui/scroll/` | scrollbar groove (`track.png`) and handle (`thumb.png`) used by the Mods list |
| `assets/tex/ui/icon_slots/` | inventory icons by category (`regular`, `carpets`, `light`, `walldecor`, `outdoor`, `new_year`) and `arrow_left.png`/`arrow_right.png` for tab paging |
| `assets/tex/ui/mini_icons/` | small HUD icons (food, money, clock) and `next_left.png`/`next_right.png` for the settings selectors |
| `assets/tex/ui/time_of_year/` | season buttons |
| `assets/tex/dev_tools/` | `null.png` (missing-texture fallback), `black.png` (dim overlays) |
| `assets/sounds/` | 27 `.ogg` effects and music (menu + four seasonal tracks) |
| `assets/scripts/` | `config.lua`, `items.lua`, `npc.lua`, `gen_sounds.py` |
| `assets/font.otf` | the only font; path comes from `config.lua` |
| `assets/map/*.png` | four 848×448 seasonal shop maps plus the 320×256 basement map, 16 px per cell (see [world-format.md](world-format.md)) |
| `assets/tile_map/` | Tiled sources (`*.tmx`, `*.tsx`) for the shop and basement maps |
| `assets/icon.png` | application icon source |
| `assets/texture_pack/<id>/` | player texture replacements mirroring `assets/tex/` |
| `assets/shaders/<id>/` | player WGSL with `shader.json` metadata |
| `assets/mods/<id>/` | player Lua mods (`mod.json`, `main.lua`, `textures/`) |

The three roots are read from `assets/` on both desktop and Android. On desktop
the player's `use` overrides and other writable copies go under the user data
directory. See [texture-packs.md](texture-packs.md), [shaders.md](shaders.md)
and [mods.md](mods.md).

## Atlases

A texture is either a single image or a grid. The grid size is stored as
`texture_count = [cols, rows]` and the current frame as
`texture_frame = [col, row]`; `0,0` is the top-left cell. Multi-frame atlas UVs
are shrunk by `TEXEL_EPSILON` texels (converted using the actual texture size)
to avoid sampling the neighbouring frame; full-frame textures keep exact UV
`0..1`.

Known atlas sizes:

| Texture | Grid |
|---|---|
| `map/grass.png` and seasonal variants | 4×6 |
| `map/floor.png` | 3×3 |
| `map/wall.png` | 5×5 |
| `map/dirt.png` | 2×2 |
| `decor/regular/shop_door/shop_door.png` | 2×2 |
| `decor/regular/rack/rack.png`, `box/box.png` | per-object animation frames |

Animation frames are ordinary atlas columns: the game advances
`current_frame` and reads `frame_paths[i]` when a texture consists of separate
files (`rack_0.png`, `rack_1.png`, …).

## Sized paths

One texture can cover several cells without being sliced: append `@WxH` to the
path, for example `assets/tex/decor/light/big_lamp.png@1x2`. `Sprite::
split_sized_path` takes the suffix after the **last** `@`, so a file name may
contain `@` itself. Invalid sizes (`@0x1`, `@2x`, `@-1x2`) are ignored and the
texture is drawn at its natural size.

## Characters

Each character directory contains three files: idle and two walk frames
(`player.png`, `player_walk_1.png`, `player_walk_2.png`). Shoppers use the same
pattern with `bob` and `sasha`; `ShopperManager` picks one of those three sets
at random and rarely uses `mark_salesman` instead. `mark_salesman/` also has
`mark_full_face.png`, used as the large bobbing portrait beside the item shop
panel. Walk frames are swapped every `walk_anim_interval` seconds unless a
texture pack supplies an `fps` override.

## Cursor and mode icons

`assets/tex/ui/cursor/` holds one cursor per mode (`move`, `interact`, `build`,
`delete`) plus an error variant. `CURSOR_TEX` and `MODE_ICON_TEX` in
`core/constants.rs` are indexed by the mode number, so adding a mode means
adding two textures and one constant.

## Sounds

`AudioEngine` scans `assets/sounds/` through `list_dir` and decodes the OGG
files with rodio. Names are used directly: `play("click")` looks for
`click.ogg`. Special cases:

- `play_music(name)` replaces the current track and loops it; `stop_music`
  stops it. The game uses `music_spring`, `music_summer`, `music_autumn` and
  `music_winter`, while the menu keeps `music.ogg`; if a seasonal track is
  missing, playback falls back to `music.ogg`;
- `play_ambient` for weather loops (`snow.ogg` in winter, `rain.ogg` in
  autumn), stopped with `stop_ambient`;
- `swish.ogg` accompanies the three fast zooms of the intro cutscene;
- `slot.ogg` confirms that an inventory item was assigned to the active hotbar
  slot; a rejected item plays `error.ogg` instead;
- missing files are skipped silently, so a missing sound never crashes a scene.

Sound effects and the four seasonal music loops are generated by
`assets/scripts/gen_sounds.py`.

## Weather particles

There are no snow/rain PNG files. `WeatherFx` creates 4×4 white pixels for snow
and 2×16 light-blue pixels for rain with `Texture::from_rgba` at runtime, and
caches the sprite by a synthetic key (`"weather/snow"`). The placement/removal
FX uses the same trick: `ParticleSystem` fills a 4×4 texture with one solid
colour and caches it under `fx/place/<rrggbb>` / `fx/remove/<rrggbb>`. That
colour is sampled from the item's own atlas frame (respecting texture packs and
mod layers), so the burst matches the object being placed or broken. Neither
effect adds a file to `assets/` or needs a texture-pack entry.

## Texture packs

Players can override any `assets/tex/` file by placing a replacement at the same
relative path under `assets/texture_pack/<id>/textures/`. An optional `pack.json` adds
explicit path aliases and animation overrides. Packs are selected in Settings
and applied without reloading the level. The format and precedence rules are in
[texture-packs.md](texture-packs.md).

## Mods

A mod may ship a `textures/` folder mirroring `assets/tex/`; those files layer
above the active texture pack as a mod-specific overlay. Mods also register
items with their own texture and icon paths, resolved inside the mod folder.
The manifest, Lua API, sandbox and load order are in [mods.md](mods.md).

## Adding an asset

1. Put the file under the right category directory, `snake_case` name.
2. If it is an object, add an entry to `ALL_OBJECTS` with the texture path,
   atlas size and price.
3. If it is an inventory item, add its icon to
   `assets/tex/ui/icon_slots/icon_slots_object/<category>/`.
4. Run `cargo test`: `every_catalog_object_has_a_resolvable_icon` checks that
   every catalogue object has a readable icon, and map token tests check atlases.
5. Update this page if you added a new directory.
