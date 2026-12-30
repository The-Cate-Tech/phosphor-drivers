// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What the window, the terminal and the root helper share: what is in this PC, what it
//! needs, and the plan for getting there. Nothing here asks for permission, changes
//! anything or draws anything.

pub mod cards;
pub mod demo;
pub mod facts;
pub mod judge;
pub mod parts;
pub mod plan;
pub mod run;
pub mod safe;
pub mod state;
pub mod tables;
pub mod text;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn sha(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
}
