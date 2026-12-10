# Bundled mods

Mods live in `assets/mods/` on both desktop and Android. This folder is packed
into the APK; installed desktop builds read the same path from their assets
and keep player overrides under the user data directory. In a source checkout
the overrides go directly into these files.

- `double_money/` — doubles the payout at the cash register and for candies.
- `big_shop/` — raises starting money.
- `happy_hour/` — raises payouts and candy, arcade and street ice-cream chances.
- `swift_shoppers/` — faster spawns and movement, shorter shopper waits.
- `budget_store/` — cheaper objects, lower rent and a larger starting budget.
- `long_day/` — longer day/night cycle with logged phase changes.
- `neon_box/` — adds the `neon_box` item with a custom texture and icon.

`double_money` and `big_shop` ship with `"use": true` and are enabled by
default. The other examples ship with `"use": false` and can be enabled in the
Mods window.
Toggling a checkbox writes `use` to the user-data copy on an installed build
(`<user data>/assets/mods/<id>/mod.json`), or to this file in a source
checkout. Android assets are read-only, so there the choice is kept in
`data/settings.json`. See [docs/mods.md](../../docs/mods.md) for the Lua API,
sandbox rules and load order.
