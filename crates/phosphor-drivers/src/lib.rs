// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What the window and the terminal share.

pub mod bus;
pub mod connector;
pub mod notice;
pub mod report;
pub mod runner;
pub mod selftest;
pub mod settings;

pub const APP_ID: &str = "io.github.the_cate_tech.PhosphorDrivers";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BYLINE: &str = "By Dennis Godowsky, a.k.a. Cate-Tech";
pub const HOME_PAGE: &str = "https://github.com/The-Cate-Tech/phosphor-drivers";

/// The verdict and every part, for the window and the terminal.
pub struct Look {
    pub facts: drivers_core::facts::Facts,
    pub verdict: drivers_core::judge::Verdict,
    pub scan: drivers_core::parts::Scan,
}

impl Look {
    /// `updates`: also ask for news about the PC's built-in software, which takes longest.
    pub fn now(updates: bool) -> Look {
        let facts = drivers_core::demo::facts();
        let verdict = drivers_core::judge::judge(&facts);
        let scan = drivers_core::demo::scan(&facts, &verdict, updates);
        Look { facts, verdict, scan }
    }
    /// By its id, or by a piece of its id or name that fits only one.
    pub fn part(&self, id: &str) -> Result<&drivers_core::parts::Part, String> {
        let all = &self.scan.parts;
        if let Some(p) = all.iter().find(|p| p.id == id) {
            return Ok(p);
        }
        if id.trim().is_empty() {
            return Err("Which part? phosphor-drivers list shows them all.".into());
        }
        let want = id.to_lowercase();
        let v: Vec<_> = all.iter().filter(|p| p.id.contains(&want) || p.model.to_lowercase().contains(&want)).collect();
        match v[..] {
            [p] => Ok(p),
            [] => Err(format!("There's no part called {}. phosphor-drivers list shows them all.", drivers_core::text::tame(id))),
            _ => Err(format!("That fits more than one part: {}", v.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(", "))),
        }
    }
}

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
