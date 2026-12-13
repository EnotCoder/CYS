// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// Точка входа build-скрипта (Cargo: package.build = "build/cargo/main.rs").
// Скрипт компилируется под ХОСТ, поэтому цель сборки определяем по
// CARGO_CFG_TARGET_OS, а не через cfg(target_os): иначе при кросс-сборке
// с Linux под mingw иконка молча не встраивается.

use std::fs;
use std::path::Path;

mod windows;

/// Файл с именами вложенных папок. aapt2 выбрасывает имена, начинающиеся
/// с точки, поэтому индекс называется index.txt и попадает в APK.
const INDEX_FILE: &str = "index.txt";

/// Деревья, которые игра перечисляет через core::asset::list_dir.
const INDEX_ROOTS: [&str; 3] = [
    "../assets/mods",
    "../assets/shaders",
    "../assets/texture_pack",
];

fn main() {
    println!("cargo:rerun-if-changed=../build");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "android" {
        for root in INDEX_ROOTS {
            println!("cargo:rerun-if-changed={root}");
            write_indices(Path::new(root));
        }
    }

    if target_os != "windows" {
        return;
    }
    windows::embed_icon();
}

/// Пишет index.txt в каталоги с вложенными папками (AAssetDir перечисляет
/// только файлы). Каталоги из одних файлов не нуждаются в индексе.
fn write_indices(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut children: Vec<(String, bool)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let is_dir = entry.file_type().ok()?.is_dir();
            Some((name, is_dir))
        })
        .collect();
    children.sort_by(|a, b| a.0.cmp(&b.0));

    let mut body = String::new();
    for (name, _) in &children {
        if name != INDEX_FILE && name != ".index" && !name.starts_with('.') {
            body.push_str(name);
            body.push('\n');
        }
    }
    let path = dir.join(INDEX_FILE);
    let has_subdirs = children
        .iter()
        .any(|(name, is_dir)| *is_dir && name != INDEX_FILE && !name.starts_with('.'));
    if !has_subdirs {
        if path.exists() {
            let _ = fs::remove_file(path);
        }
    } else if fs::read_to_string(&path).ok().as_deref() != Some(body.as_str()) {
        let _ = fs::write(&path, body);
    }

    for (name, is_dir) in children {
        if is_dir && !name.starts_with('.') {
            write_indices(&dir.join(name));
        }
    }
}
