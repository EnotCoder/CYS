# Build

## Requirements

- Rust with edition 2021 support (1.82 or newer is a safe baseline);
- a GPU with Vulkan (Linux/Android) or Dx12 (Windows);
- for Android: Android SDK, NDK, `cargo-apk`, and the target toolchains.

`Cargo.toml` pins `wgpu = "30"`, `winit = "0.30"`, `specs = "0.18"`,
`mlua = "0.10"` (vendored Lua 5.4) and `rodio = "0.22"`.

## Desktop

```sh
cargo build --release
cargo run --release -p cys
```

Debug builds work too and keep debug symbols, but the release profile is
tuned for shipping:

```toml
[profile.release]
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

`lto` and `codegen-units = 1` trade compile time for frame time; `strip` keeps
the binary small; `panic = "abort"` removes unwinding. There is no separate
`dev` tuning.

## Features and profiling

The optional `mt` feature is off by default. On desktop it enables the two
background workers described in [architecture.md](architecture.md); on Android
the same build stays sequential because the feature is gated by
`not(target_os = "android")`.

Set `CYS_PROFILE=1` to print per-stage frame timings to stderr once per second.
Without it the profiler is a no-op.

## Windows

The crate is normally built on Windows with the default Dx12 backend. For
cross-compiling from Linux with mingw, `Cargo.toml` already disables Vulkan and
keeps only Dx12 + WGSL:

```toml
[target.'cfg(target_os = "windows")'.dependencies]
wgpu = { version = "30", default-features = false, features = ["dx12", "wgsl"] }
```

`build/cargo/main.rs` embeds `build/icons/app.ico` into the `.exe` via `winres`.
The build script is compiled for the host, so it detects the target with
`CARGO_CFG_TARGET_OS` instead of `cfg(target_os)` — otherwise the icon silently
disappears during cross-compilation. `build/cargo/windows.rs` also selects
`x86_64-w64-mingw32-windres` (or the `i686` variant) when cross-compiling from
a non-Windows host.

## Packaging

All packaging tools live under `build/` (`linux/`, `windows/`, `icons/`). To
produce installable artifacts (`.deb`, a Linux tarball with `install.sh`, and a
Windows Inno Setup installer), see [packaging.md](packaging.md). It also
documents where the installed game looks for assets and writes saves.

## Android

The manifest contains the `cargo-apk` metadata:

| Setting | Value |
|---|---|
| package | `ru.enotcoder.createshop` |
| targets | `aarch64-linux-android`, `x86_64-linux-android` |
| assets | `assets/` packed into the APK, including `assets/mods/`, `assets/texture_pack/` and `assets/shaders/` |
| resources | `build/icons/android/` |
| min SDK / target SDK | 26 / 34 |
| orientation | landscape |
| theme | `Theme.NoTitleBar.Fullscreen` |
| label | `Create your shop (CYS)` |

Build:

```sh
cargo apk build --release -p cys --lib
```

Signing uses `release.keystore` (alias `cys-alias`). The keystore is listed in
the manifest; do not commit real release keys to a public repository — replace
the placeholder values before publishing a build.

On Android the entry point is `android_main` in `app/src/android.rs`, which
calls `cys::run()` and sets up the JNI `EditText` used for world names. Build the
app package explicitly: `cargo apk build --release -p cys --lib`. The package also
ships a desktop `cys` binary; `--lib` builds just the Android `cdylib`.

The build script regenerates `index.txt` in every folder with subfolders
under `assets/mods/`, `assets/shaders/` and `assets/texture_pack/` for Android,
because `AAssetDir` lists only files and the APK packer drops dot-files. This keeps every bundled
mod, texture pack and shader visible on the phone. A universal APK targeting
both `aarch64-linux-android` and `x86_64-linux-android` goes to
`target/release/apk/`; the full build and install recipe is in
[packaging.md](packaging.md). The system Back button is treated as `Esc`:
close a panel, or open settings/pause.

## Runtime configuration

- `assets/scripts/config.lua` — balance, font path, spawn point;
- `assets/scripts/items.lua` — inventory catalogue (sizes, textures, icons);
- `data/settings.json` — VSync, zoom, music, SFX and the selected texture pack
  and shader, created on first change;
- `data/worlds/` — user saves, created on demand;
- `assets/texture_pack/` — optional texture packs on both platforms, see
  [texture-packs.md](texture-packs.md);
- `assets/shaders/` — optional WGSL shaders, see [shaders.md](shaders.md);
- `assets/mods/` — optional Lua mods, see [mods.md](mods.md).

The font path must point at a file readable through `core::asset`; changing it
requires a restart because `TextRenderer` caches the font at startup.

## VSync

The settings panel switches the surface present mode at runtime:

- VSync on → `PresentMode::Fifo`;
- VSync off → the best unsynchronized mode the adapter reports: `Immediate`
  first on Android (where `Mailbox` is often missing), `Mailbox` first on
  desktop, then the other one, `FifoRelaxed`, and finally `Fifo` as a last
  resort.

No restart is needed; the scene returns `SceneAction::VsyncToggle(bool)` and
`App` reconfigures the surface. The saved value is also applied again whenever
the surface is recreated (for example, after Android returns from the
background), so the toggle stays effective.

## Fullscreen

On desktop, `F11` toggles borderless fullscreen on the current monitor. Leaving
fullscreen restores the windowed size, and the resulting resize reconfigures the
wgpu surface. Android stays fullscreen through its activity theme.

## Troubleshooting

| Symptom | Likely cause |
|---|---|
| black window, no panic | shader/pipeline validation error; run with `RUST_LOG=wgpu_core=warn` |
| `Failed to find ColorBuffer` on Android emulator | GPU context was recreated on resume; CYS reuses it and only recreates the surface |
| second light does not work | `LightData` size does not match the WGSL `std430` stride (64 bytes) |
| textures look blurry | a sampler was created with `Linear`; pixel art must use `Nearest` |
| font missing | `font_path` in `config.lua` points outside `assets/` or the file is absent |
| `audio stream error: Buffer underrun/overrun occurred` | the OS audio callback missed its deadline; CYS uses a 100 ms output buffer and suppresses this recoverable warning |
