// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What the window and the terminal share.

pub mod bus;
pub mod connector;
pub mod notice;
pub mod runner;
pub mod selftest;
pub mod settings;

pub const APP_ID: &str = "io.github.the_cate_tech.PhosphorDrivers";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BYLINE: &str = "By Dennis Godowsky, a.k.a. Cate-Tech";
pub const HOME_PAGE: &str = "https://github.com/The-Cate-Tech/phosphor-drivers";

/// The words on a button, for what the engine suggests.
pub fn label(a: &drivers_core::judge::Action) -> String {
    use drivers_core::judge::Action::*;
    match a {
        Setup => "Set it up for me\u{2026}".into(),
        How => "Show me how".into(),
        Trust => "Hand the key over again\u{2026}".into(),
        Restart => "Restart\u{2026}".into(),
        UseKernel(_) => "Start the kernel that works\u{2026}".into(),
        Remove => "Take the driver out\u{2026}".into(),
    }
}

/// The same as a command.
pub fn command(a: &drivers_core::judge::Action) -> String {
    use drivers_core::judge::Action::*;
    match a {
        Setup => "phosphor-drivers setup".into(),
        How => "phosphor-drivers how".into(),
        Trust => "phosphor-drivers trust".into(),
        Restart => "systemctl reboot".into(),
        UseKernel(k) => format!("phosphor-drivers use-kernel {k}"),
        Remove => "phosphor-drivers remove".into(),
    }
}
