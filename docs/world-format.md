# World and save format

There are three kinds of user data: map images (shipped assets), world saves
(written by the game) and `data/settings.json` (written by the settings panel).
Both levels use PNG images; only saves and settings are plain text.

## Where files live

| File | Desktop | Android |
|---|---|---|
| `assets/map/*.png` | project / next to the binary | packed into the APK |
| `data/worlds/manifest.json` | `./data/worlds/` relative to the working directory | internal app data |
| `data/worlds/world_{id}.json` | `./data/worlds/` | internal app data |
| `data/settings.json` | `./data/settings.json` | internal app data |
| `assets/texture_pack/<id>/` | `./assets/texture_pack/<id>/`; overrides under user data | packed into the APK |
| `assets/shaders/<id>/` | `./assets/shaders/<id>/`; overrides under user data | packed into the APK |
| `assets/mods/<id>/` | `./assets/mods/<id>/`; overrides under user data | packed into the APK |

`core::asset` hides the difference: `load_bytes` reads project assets (on
Android through `AAssetManager`, stripping the `assets/` prefix), while
`save_data` / `load_data` / `delete_data` always target the user data directory
(`data/` on desktop, `internal_data/data/` on Android).

The whole `data/` directory is in `.gitignore`: worlds, the manifest and
`settings.json` are created locally and never land in a commit. Player content
is separate: the manifests under `assets/texture_pack/` and `assets/shaders/`
are committed, as are `assets/mods/*/mod.json` with the shipped `use` flag.
On an installed desktop build, toggling a mod writes an override under the
user data directory instead of changing these files. See
[texture-packs.md](texture-packs.md), [shaders.md](shaders.md) and
[mods.md](mods.md).

## Map files

The main map is a single PNG image, not a text grid. It is 16 px per cell, so
the shipped 848×448 image is 53×28 cells. Row `j` maps to world
`y = WORLD_OFFSET_Y - j`; column `i` maps to `x = WORLD_OFFSET_X + i`
(`WORLD_OFFSET_X = -26`, `WORLD_OFFSET_Y = 14`). The first image row is the top
of the map.

| File | Season |
|---|---|
| `assets/map/map.png` | Summer (default) |
| `assets/map/spring_map.png` | Spring |
| `assets/map/autumn_map.png` | Autumn |
| `assets/map/winter_map.png` | Winter |

All four have the same cell categories; only the grass pixels differ. The
image is rendered as one virtual-sized sprite (`...png@53x28`) at `Z_MAP`, and
`Season::map_texture()` / `set_map_season()` swap the texture when the weather
changes. The shop doorway is a separate fixed object drawn as one quad.

`image_map.rs` derives gameplay categories by comparing each 16×16 tile with
the frames of `grass.png`, `stone_road.png`, `floor.png`, `wall.png`,
`water_shop_wall.png` and `dirt.png` (all flips included). Overlapping layers
are resolved by priority `dirt > water_wall > wall > floor > road > grass`.
The result is reduced to four tokens so the existing placement and pathfinding
logic keeps working:

| Token | Source categories | Meaning |
|---|---|---|
| `.` | grass, road | outdoor, walkable, plantable |
| `0` | floor | walkable, items can be placed |
| `W` | wall, water wall, dirt | solid, wall decor only |
| `E` | door override | walkable shop passage |

The door is not part of the image: `DOOR_X_MIN..=DOOR_X_MAX` ×
`DOOR_Y_MIN..=DOOR_Y_MAX` (2×2) is forced to `E` after classification. Those
tokens are only used for pathfinding and the NPC doorway fade. The visible
door is the fixed object `door_shop`, drawn as a single
`shop_door.png@2.04x2` quad at `Z_DOOR = Z_DECOR`, centred on the 2×2 opening
with a tiny `DOOR_QUAD_Y_OFFSET = -0.004` downward nudge. The old `-0.015`
offset left a visible gap above the doorway. The `DOOR_QUAD_X_SCALE = 1.02`
overlap keeps the sides covered when the camera sits at a fractional offset.
Its animation swaps the texture path; no atlas frames are involved. The
`power_plant` fixed object is a 3×2 quad at `x=8..10`, `y=0..1`, immediately
east of the shop's right wall. Clicking it toggles the world-wide `power_on`
flag and swaps its texture between `power_plant_on.png` and
`power_plant_off.png`; the flag is saved globally, while the sprite is
recreated from it on level load. Fixed objects are never written to `objects`.
Baked walls are static: `recompute_wall_token` only touches generated wall
tokens, which neither map image contains.

Valid cells for walking are computed by `load_walkable_cells` from the parsed
shop image; `W` is not walkable, `.`, `0` and `E` are. The
`image_map_classifies_all_tiles_and_overrides_door` test guards the 53×28 size,
the category counts and the door override;
`every_map_token_resolves_to_an_in_bounds_atlas_frame` guards the token-to-texture
mapping for both maps.

### Basement map

`assets/map/basement.png` is a second single-sprite map: 320×256 px, i.e.
20×16 cells at the same 16 px scale and with the same `WORLD_OFFSET_X/Y`
origin as the shop. `load_basement_to_ecs` draws it as one virtual-sized sprite
(`basement.png@20x16`) at `Z_MAP`, classifies its cells with the same atlas
matching, and stores the resulting tokens in `ecs.map_grid` /
`ecs.original_tokens`. Dirt tiles become `W`, floor tiles become `0`; there is
no door override and no seasonal texture swap. It also spawns a level-owned
`basement_lamp` (a `big_lamp` sprite on `Z_LIGHT` with a warm `PointLight`) at
`BASEMENT_LAMP_X/Y = (-17, 6)`; because its origin is `Level`, it is excluded
from saves and cannot be removed. The stairs entrance is placed
at `BASEMENT_EXIT_X/Y = (-22, 8)`, inside the floor. `place_basement_exit`
marks its group with `ObjectRules::fixed()`, so delete mode leaves the exit in
the basement; the shop copy remains removable and is still saved. Because the
level is smaller than the shop, `load_level` fixes the camera at
`BASEMENT_CAM_X/Y = (-16.5, 6.5)` (the map centre) and resets the scale to
`BASEMENT_ZOOM = ZOOM_MIN * 1.5` (`0.6`), which shows a centred crop rather than
all 16 rows. `update_camera` ignores drag and arrow keys there, and `do_input`
ignores wheel/`K`/`L`, so zoom is completely disabled until the player returns
to the shop. The
`basement_image_map_classifies_floor_and_walls_without_door` and
`basement_camera_constants_center_the_map_and_use_fixed_zoom` tests guard the
map dimensions, categories, exit position and camera setup.

## World manifest

`data/worlds/manifest.json` is the Minecraft-style index. `next_id` only grows, ids
are never reused, and the list is sorted by `updated` when displayed.

```json
{
  "next_id": 3,
  "worlds": [
    {
      "id": 0,
      "name": "Shop",
      "created": 1760000000,
      "updated": 1760003600
    }
  ]
}
```

Names are unique: `create_world_with_name` appends `(1)`, `(2)`… on collision,
and an empty name becomes `World`.

## World save

`data/worlds/world_{id}.json` is written by `GameScene::save_to_disk`, on exit, on
`Ctrl+S` and when leaving to the menu. It is a full snapshot, not a diff.

```json
{
  "levels": {
    "0": {
      "map_grid": [[".", "."], [".", "."]],
      "original_tokens": [],
      "objects": []
    }
  },
  "current_level": 0,
  "money": 150,
  "total_food": 0,
  "slots": ["box", "sign", "rack", "table", "cassa"],
  "act_slot": 0,
  "mode": 0,
  "camera_offset_x": 0.0,
  "camera_offset_y": 0.0,
  "map_size": 0.6,
  "active": true,
  "basement_placed": false,
  "power_on": true,
  "busy_cassas": [],
  "shop_owned": []
}
```

| Field | Meaning |
|---|---|
| `levels` | level id → snapshot (`0` shop, `-1` basement) |
| `map_grid` | current per-cell tokens, so rebuilt walls/floors survive |
| `original_tokens` | `[x, y, token]` of cells changed from the source map |
| `objects` | player-placed objects only; fixed objects such as `door_shop` and `power_plant` are rebuilt on load |
| `current_level` | which level to load first |
| `money`, `total_food` | economy resources |
| `slots`, `act_slot`, `mode` | hotbar contents, active slot, current mode |
| `camera_offset_x/y`, `map_size` | camera position and zoom |
| `active` | shop open/closed state |
| `basement_placed` | whether the basement entrance was built |
| `power_on` | whether the power plant supplies the lamps; defaults to `true` when missing, so older saves keep their lights |
| `busy_cassas` | registers reserved by shoppers (restored as free) |
| `shop_owned` | purchased shop items (`#[serde(default)]`, older saves load fine) |

A corrupt or missing world file makes `load_from_disk` return `false`; the game
falls back to a fresh level instead of crashing. Unknown JSON fields are ignored
by `serde`, and missing optional fields fall back to defaults where declared.

## Achievements

`data/achievements.json` stores global player achievements separately from
world saves:

```json
{
  "unlocked": ["hello_world", "steady_income"]
}
```

Known ids are `hello_world`, `steady_income`, `in_the_bowels`,
`thanks_mark` and `goodbye_peter`. Unknown ids and duplicates are ignored on
load. A missing or broken file starts with no unlocked achievements. Loading an
older world retroactively adds `in_the_bowels`, `thanks_mark` and
`goodbye_peter` when its saved basement, owned items or Peter-deal flag show
that they were already completed; `hello_world` and `steady_income` are not
inferred from old saves.

## Settings

`data/settings.json` is separate from worlds: it applies to the application, not to a
save.

```json
{
  "vsync": true,
  "zoom_speed": 0.08955699,
  "music": true,
  "sfx": true,
  "texture_pack": "new_year",
  "shader": "crt",
  "mods": ["double_money", "big_shop"]
}
```

| Field | Default | Meaning |
|---|---|---|
| `vsync` | `true` | present mode `Fifo` vs the best unsynchronized mode |
| `zoom_speed` | `0.1` | wheel/pinch zoom step |
| `music` | `true` | background music |
| `sfx` | `true` | sound effects |
| `texture_pack` | `null` | active pack id; `null` means Vanilla |
| `shader` | `null` | active shader id; `null` means the built-in WGSL |
| `mods` | `[]` | enabled mod ids **in load order**; later mods win |

The file is rewritten on every settings change and on exit. A missing or
unparsable file silently falls back to `GameSettings::default()`. Older files
without `texture_pack`, `shader` or `mods` load as Vanilla / no mods because the
fields have `#[serde(default)]`. An id that no longer has a pack or mod folder is
ignored; a shader that fails to load or compile keeps vanilla pipelines and
reports the reason in Settings. Mods toggled in the menu or in
**Settings → Mods...** are saved here and in each mod's `mod.json` as `use`
(desktop only). When `use` is present it overrides this array for that mod;
mods without the field follow the saved list. See [mods.md](mods.md) for load
order and when changes take effect.

### Mod manifests

Each mod folder has a `mod.json`. The `use` field is a boolean enable flag;
the desktop Mods panel rewrites it when a checkbox is toggled:

```json
{
  "name": "Double Money",
  "version": "1.0.0",
  "entry": "main.lua",
  "use": false
}
```

On Android the bundled manifests under `assets/mods/` are read-only, so the flag
cannot be written there and the choice stays in `settings.json`. A mod without
`use` is enabled only if its id appears in the `mods` array. See
[mods.md](mods.md) for the full field list.

## Compatibility notes

- Adding a field with `#[serde(default)]` keeps old saves loadable; adding a
  required field breaks them. Prefer defaults.
- `map_grid` stores tokens, not editor objects: if a token is removed from
  `token_to_texture`, old saves render it as default floor.
- `data/worlds/manifest.json` is the source of truth for the world list. Deleting a
  `world_{id}.json` manually leaves a menu entry that loads as a new world.
- `next_id` is never derived from existing files, so restoring an old manifest
  can produce duplicate ids. Keep the manifest with the world files.
