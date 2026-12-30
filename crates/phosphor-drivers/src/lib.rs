// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What the window and the terminal share.

pub mod bus;
pub mod connector;
pub mod demo;
pub mod pending;
pub mod report;
pub mod runner;
pub mod selftest;
pub mod settings;
pub mod text;

pub const APP_ID: &str = "io.github.the_cate_tech.PhosphorDrivers";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BYLINE: &str = "By Dennis Godowsky, a.k.a. Cate-Tech";
pub const HOME_PAGE: &str = "https://github.com/The-Cate-Tech/phosphor-drivers";

/// The window's program, when there is a desktop to show it on.
pub fn window() -> Option<std::path::PathBuf> {
    ["WAYLAND_DISPLAY", "DISPLAY"].iter().find(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()))?;
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("phosphor-drivers-window")));
    [Some("/usr/libexec/phosphor-drivers-window".into()), beside].into_iter().flatten().find(|p: &std::path::PathBuf| p.exists())
}

/// Start the window beside this program. If it's already open, this brings it to the front.
pub fn open_window() -> Option<std::process::Child> {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    let mut c = std::process::Command::new(window()?);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().ok()
}

/// What to do on the blue screen. Short, because it's read from a phone. The code is
/// never part of it (D17).
pub const BLUE_SCREEN: [&str; 5] = [
    "If it asks you to press a key, press any key.",
    "Choose Enroll MOK, then Continue, then Yes. Use the arrow keys and Enter.",
    "Type your code and press Enter. Nothing shows while you type; that's normal.",
    "Choose Reboot.",
    "Missed it? Nothing is broken. Open Drivers and do this step again.",
];

pub fn phone_text() -> String {
    let steps: Vec<String> = BLUE_SCREEN.iter().enumerate().map(|(i, s)| format!("{}. {s}", i + 1)).collect();
    format!(
        "THE BLUE SCREEN\n{}\n\nSCREEN STAYS BLACK?\nHold the power button until the PC is off. Start it. No menu? Tap Esc. Choose Safe Graphics.",
        steps.join("\n")
    )
}

/// Eight digits from the kernel's own random numbers. Only digits, because the blue
/// screen always has an American keyboard.
pub fn new_code() -> Result<String, String> {
    use std::io::Read;
    let mut f = std::fs::File::open("/dev/urandom").map_err(|e| e.to_string())?;
    let mut out = String::new();
    while out.len() < 8 {
        let mut b = [0u8; 1];
        f.read_exact(&mut b).map_err(|e| e.to_string())?;
        // 250 is the last multiple of ten: above it, some digits would come up more often.
        if b[0] < 250 {
            out.push((b'0' + b[0] % 10) as char);
        }
    }
    Ok(out)
}
