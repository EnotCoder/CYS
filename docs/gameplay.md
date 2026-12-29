# Gameplay

The loop is: place a food source and a register, open the shop, keep it stocked,
pay rent, expand. Everything numeric is in
`assets/scripts/config.lua`; this page explains what each system does.

## Modes

`Tab` cycles `move → interact → build → delete → move`. The mode changes the
cursor texture and the icon in the hotbar.

| Mode | Left click / `F` |
|---|---|
| `move` | nothing on the map; drag moves the camera |
| `interact` | use an object: sell food from a box, refill a rack, enter the basement, refund an arcade machine, toggle the power plant |
| `build` | place the active hotbar item into the hovered cell |
| `delete` | remove the object, refund half its price |

A successful `build` or `delete` also emits a short burst at the object's
centre. Every particle is a crisp pixel-art square coloured with the item's own
dominant texture colour, so a wooden rack throws brown chips both when placed
and when broken; only the motion preset differs (upward sparkle vs. falling
crumble). The presets live as constants in `ecs/particles.rs`; the particles are
ordinary sprites on `Z_WEATHER` and freeze with the rest of the world while a
modal is open.

`move` is the default on touch devices, because one-finger drag is reserved for
the camera there. On desktop the default is `interact`.

## Objects and placement

`data::ALL_OBJECTS` is the catalogue. Each object has a name, a size in cells
(1×1, 2×2, 1×2…), a texture, an atlas frame and a price. Multi-cell objects are
split into one entity per cell with an offset into the atlas (`rack`, `cassa`,
`candies`, `arcade_machine`, `basement`).

Placement rules (`ecs::placement::can_place_at`):

| Category | Needs | Examples |
|---|---|---|
| floor / regular | floor tile | rack, box, register, table, arcade |
| carpet | floor tile | 5 carpets |
| light | floor tile | lamp, big lamp |
| wall decor | wall tile | welcome sign, FNAF poster, clock |
| outdoor | grass tile | fence, bench, tree |
| flowers | grass tile | flowers |

An object cannot be placed on top of an object of the same category; decor
beats light, light beats carpet for hit-testing, so layering works. Some objects
require a shop purchase first (`data::placement::requires_shop`), others are
free so a new game is playable (`SHOP_EXEMPT`: box, sign, rack, table,
register).

## Economy

| Value | Default | Meaning |
|---|---|---|
| `start_money` | 150 | starting capital |
| `rent_amount` | 15 | deducted every `rent_interval_secs` |
| `rent_interval_secs` | 60 | rent period |
| `money_at_cassa` | 5 | price per food item sold at the register (multiplied by items taken, plus random bonus) |
| `money_at_candy` | 1 | base income per candy (plus random bonus) |
| `money_random_bonus_max` | 2 | random extra `0..=N` coins added to each positive payment |
| `shopper_take_food_max` | 3 | max food units a shopper takes from a rack (`1..=N`) |
| `candy_chance` | 0.2 | chance a shopper also visits the candy display |
| `arcade_chance` | 0.15 | chance a shopper plays the arcade after paying |
| `arcade_wait_secs` | 2.5 | time spent at the arcade |
| `money_at_arcade` | 2 | income per game |
| `street_ice_cream_chance` | 0.25 | chance a shopper visits the outdoor ice cream stall |
| `street_ice_cream_wait_secs` | 2.0 | time spent at the stall |
| `money_at_street_ice_cream` | 3 | income per portion |
| `mark_chance` | 0.05 | chance a spawned shopper is Mark instead of a regular character |

Shopper food amounts and payments are random. At a stocked rack a shopper takes
`1..=shopper_take_food_max` units, clamped to the remaining stock (candy and
street ice cream stay 1 unit per visit). At the register they pay
`food_taken × money_at_cassa` plus a random `0..=money_random_bonus_max` bonus;
candy, arcade and street ice cream payments also add `0..=money_random_bonus_max`
to their base price. A non-positive base price (`money_at_cassa = 0`, etc.) stays
unchanged, so free goods still pay nothing. Background shop sales simulated while
the player is in the basement use the same food and payment rolls.

Rent is subtracted as `min(money, rent)` — the balance never goes negative.
Bankruptcy triggers when the shop cannot earn (no register, or no food source:
a box, a non-empty rack, or a non-empty candy display) **and** the money left is
less than the cost of buying the missing basics. Then the world pauses, a
`BANKRUPT` screen appears, and `R` (or the Menu button on touch) returns to the
menu.

Removing an object refunds half its price. Buying a shop item deducts the price
once and records it in `ShopOwned`, which is saved per world.

Food flows: a box regenerates `food_regen_amount` every `food_regen_tick`
seconds up to `max_food_box`. Interacting with a box puts food into the active
slot's storage; a rack holds `max_food_rack`, candies hold `max_food_candies`
and start with `candies_start_food`. The outdoor ice cream stall holds
`max_food_street_ice_cream` portions and starts with
`street_ice_cream_start_food`. Shoppers take food from racks and candies and
pay at the register; a shopper visiting the stall takes one portion and pays
for it.

## Shoppers

`ShopperManager` spawns shoppers while the shop is open, at most one per
`shopper_spawn_interval` during the day and `shopper_spawn_interval_night` at
night, up to `max_shoppers`, with `shopper_spawn_cooldown` after a shopper
leaves. A shopper spawns on the sidewalk at `spawn_x/spawn_y`, picks a random
non-empty rack, a free register and optionally the candy display, an arcade
machine and an ice cream stall, then:

```
GoingToRack → GoingToCassa → AtCassa → [GoingToCandies → AtCandies]
            → [GoingToArcade → AtArcade]
            → [GoingToStreetIceCream → AtStreetIceCream]
            → GoingToExit
```

The brackets are optional visits, always in that order: candy is rolled after
the register, the arcade after candy (or the register), and the stall after the
arcade (or candy/register). Each roll picks at most one destination; the stall
never leads back to the arcade. The arcade and the stall are extra visits after
a purchase, so a shopper still needs a stocked rack and a register to spawn.
Both use a reserved approach cell (`BusySpots`) so two shoppers cannot stand
there at once; the reservation is released when the visit ends, the shop
closes, the object disappears, or the shopper despawns. The stall skips a
shopper when its portions run out.

Movement is A* on walkable cells, 4-directional, with `npc_speed` cells per
second. Walk frames come from the season-independent character sets and are
swapped every `walk_anim_interval` seconds, unless a texture pack overrides the
fps. With `mark_chance`, a spawn uses Mark's `mark_salesman` textures and the
same state machine; `ShopperManager` allows only one Mark in the shop at a
time, so the next one can enter only after the previous one leaves. The door at
the shop front opens when a `ShopperTag` entity is near and
closes after it leaves; the shopper fades to alpha 0 inside the doorway so the
wall opening does not look like a hole. Empty racks or deleted registers reroute
the shopper; a closed shop sends shoppers without food straight to the exit.

The state machine exists twice: `game/src/npc/mod.rs` (`update_fallback`) and
`assets/scripts/npc.lua`. If the script is missing or fails to load, the Rust
version runs. Both read the same `CONFIG` values.

## Day, night and weather

`DayNightCycle` runs a `day_cycle_secs` loop (24 in-game hours; by default
1 real second = 5 in-game minutes). Day lasts from `day_start_secs` (04:00) to
`night_start_secs` (18:00), night from 18:00 to 04:00 across midnight. A fade of
`fade_secs` (1 in-game hour by default) darkens the scene before 18:00 and
brightens it before 04:00. `factor()` returns 0..1 dimming for the shader;
`time_string()` shows the in-game clock; a new game starts at 08:00. The basement ignores the clock:
`factor_for_level()` returns `1.0` there, so it is always dark.

The fixed power plant east of the shop toggles the building's power on click.
While it is off, no point lights are submitted — lamps, arcade machines and
even the basement lamp stop glowing — but the day/night cycle keeps working as
before. The on/off state is part of the world save and defaults to on in older
saves.

`Season` is a resource and defaults to winter, so a new game starts with snow.
The weather panel changes it, and the whole map image follows
(`map.png`, `spring_map.png`, `autumn_map.png`, `winter_map.png` in
`assets/map/`). Cell categories come from the default image, so gameplay never
changes with the season. `WeatherFx`
adds particles: snow in winter, rain with thunder in autumn, nothing in spring
and summer. Particles are ordinary sprites on `Z_WEATHER`, recycled when they
leave the map. Each season also swaps the background track (`music_spring`,
`music_summer`, `music_autumn`, `music_winter`), and winter/autumn additionally
loop `snow.ogg`/`rain.ogg` as weather ambience. Precipitation is disabled in the
basement: entering it removes the particles and stops the ambience loop, and
returning to the shop restores them.

## Main menu

On the first launch, the logo splash is followed by a short intro cutscene:
darkness, procedural stars, then three quick zooms to the solar system, a
continent and the shop, with `swish.ogg` on each jump. Any click or key skips
it; the skip press is consumed and cannot activate a menu button. The timeline
starts only after the first frame is actually rendered, and skips are ignored
for the first 0.35 s, so a slow mobile surface or the tap that dismissed the
splash cannot swallow the cutscene. Returning from the game to the menu never
replays the splash or the intro.

After the cutscene the main menu shows the game logo and five buttons:
**Play** (world selection), **Settings**, **Mods**, **Awards** and **Quit**.
The logo and buttons fade in with a slight upward slide and a small scale
settle, staggered from top to bottom. **Settings** opens the same panel as the
in-game settings, minus **Back to menu** (there is nowhere to go back to);
`Escape` or a click outside closes it. **Mods** opens the same scrollable
enable/disable panel as **Settings → Mods...** in game; `Escape` or **Close**
returns to the menu. See [mods.md](mods.md).

**Awards** (the achievements button) opens a window listing all five
achievements with their unlocked/locked status and a `N/5` counter.
`Escape`, Back, the button or a click outside the panel closes it. Progress
is global rather than per-world and is stored in `data/achievements.json`:

| Achievement | Id | Unlocked when |
|---|---|---|
| Hello World | `hello_world` | a new world is created |
| Steady Income | `steady_income` | a shopper pays at the cash register (Rust or Lua path) or the background shop earns income while the basement is open |
| In the Bowels of the Earth | `in_the_bowels` | the basement entrance is successfully placed |
| Thanks, Mark | `thanks_mark` | anything is bought from Mark in the shop |
| Goodbye, Peter | `goodbye_peter` | Peter's shop is bought out |

New unlocks appear as queued transient toasts at the top of the screen
(`Achievement unlocked: …`), automatically fading after a short delay and
never blocking input. Loading an older save retroactively grants basement,
shop-purchase and Peter-deal achievements when its saved state proves they were
completed. See [world-format.md](world-format.md) for the JSON format.

## Shop, settings, tutorial

- **Shop** (`game/src/ui/shop.rs`) lists every catalogue object except `SHOP_EXEMPT`,
  with a scrollbar and a confirmation dialog. A large portrait of Mark stands
  just left of the panel and bobs gently on a sine wave. Buying adds the name to
  `ShopOwned`; the object then becomes placeable in this world.
- **Settings** (`Esc`, or the gear icon) pauses gameplay: rent, day/night,
  shoppers and weather stop, and the background is blurred behind the modal
  panel. It holds VSync, zoom speed, music, SFX, a **Texture Pack** selector,
  a **Shader** selector and a **Mods...** button, and writes
  `data/settings.json` immediately. The menu Settings, Mods and in-game Peter
  deal panels use the same background blur; see [rendering.md](rendering.md). Pack and shader changes are
  applied live; see [texture-packs.md](texture-packs.md) and
  [shaders.md](shaders.md). Mods are enabled in
  [mods.md](mods.md); logic changes apply on the next world entry or restart.
- **Tutorial** opens once per session when the shop is still empty, and can be
  closed with `Esc` or its button. It sways slightly with a sine wave, like the
  shop's Mark portrait.
- **Pause** is implicit: any open modal (shop, weather, settings, mods) freezes
  the world. Only UI input is processed.

## Basement

The basement is a second level (`current_level = -1`) with its own image map
(`assets/map/basement.png`, 20×16 cells) and its own object list, cached in
`LevelState`. Like the shop, the map is drawn as one background sprite, but the
camera is locked to its centre: panning and zooming (wheel and `K`/`L`) are
disabled, and entry always resets the scale to `BASEMENT_ZOOM` (`0.6`), which
frames a centred crop of the map. A fixed `big_lamp` at `BASEMENT_LAMP_X/Y`
lights the centre with a warm point light; it is level-owned, so it is not saved
or removable. The stairs object switches levels in both directions. Its
basement copy has fixed rules, so delete mode cannot remove it there; the shop
entrance stays removable. `BasementPlaced` remembers whether the player has
built the entrance, so it survives a reload.

The shop keeps running while the player is in the basement. Its last `LevelState`
is updated by `BackgroundShop` every frame: boxes still regenerate food, and, if
the shop is open and has a register, simulated shoppers consume rack/candy/stall
stock and add their payments to the money counter. Returning to the shop restores
those updated food counts and the accumulated box food, so no income or
regeneration is lost during the visit, and the store is repopulated with a fresh
group of shoppers so it does not look abandoned. Closing the shop stops the
simulated shoppers but not box regeneration; rent and the day/night cycle
continue as before.

## Input summary

| Action | Desktop | Touch |
|---|---|---|
| place / use / delete | LMB or `F` | tap |
| change mode | `Tab` or mode icon | mode icon |
| inventory | `E` |
| inventory tab | `←` / `→` or a tab icon |
| inventory tab page | arrows beside the tab row | bag icon |
| camera | drag in `move`, arrows | one-finger drag in `move` |
| zoom | wheel, `K`/`L`, pinch | two-finger pinch |
| settings / pause | `Esc` | gear icon, Back button |
| toggle fullscreen | `F11` | — |
| quick save | `Ctrl+S` | autosave on exit |
| menu (after bankruptcy) | `R` | Menu button |
