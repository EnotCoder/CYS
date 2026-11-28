// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectOrigin {
    Player,
    Level,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObjectRules {
    pub placeable: bool,
    pub removable: bool,
}

impl ObjectRules {
    pub const fn player() -> Self {
        Self {
            placeable: true,
            removable: true,
        }
    }

    pub const fn fixed() -> Self {
        Self {
            placeable: false,
            removable: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectHandle(pub u32);

impl ObjectHandle {
    pub const fn group_id(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for ObjectHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObjectHandle({})", self.0)
    }
}

#[derive(Clone, Debug)]
pub struct ObjectDef {
    pub name: String,
    pub origin: ObjectOrigin,
    pub rules: ObjectRules,
    pub pos: [i32; 2],
    pub size: [i32; 2],
    pub texture: String,
    pub frame: [i32; 2],
    pub atlas: [i32; 2],
    pub offset: [f32; 2],
    pub z: f32,
    pub is_carpet: bool,
    pub is_light: bool,
    pub animated: bool,
    pub frame_paths: Vec<String>,
}
