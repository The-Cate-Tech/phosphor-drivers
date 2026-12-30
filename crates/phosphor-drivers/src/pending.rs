// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Remembers, over one restart, that there's something to look at. Drivers then opens by
//! itself once and says whether it worked (D18).

use crate::settings::{data_dir, write};
use crate::APP_ID;
use drivers_engine::{Host, Real};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    pub fix: String,
    /// Which start of the PC it was. Another one means it was restarted.
    pub boot: String,
}

fn file() -> PathBuf {
    data_dir().join("pending.json")
}
fn autostart() -> PathBuf {
    let set = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let base = set.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/root".into())).join(".config"));
    base.join(format!("autostart/{APP_ID}.after-restart.desktop"))
}

pub fn set(fix: &str) {
    let p = Pending { fix: fix.into(), boot: Real.read("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().into() };
    let _ = std::fs::create_dir_all(data_dir());
    let _ = write(&file(), &serde_json::to_string(&p).unwrap_or_default());
    let a = autostart();
    let _ = std::fs::create_dir_all(a.parent().unwrap());
    let _ = write(&a, &format!("[Desktop Entry]\nType=Application\nName=Phosphor Drivers\nComment=Says once whether the new driver works\nExec=phosphor-drivers --after-restart\nIcon={APP_ID}\nX-GNOME-Autostart-Delay=5\n"));
}

pub fn get() -> Option<Pending> {
    serde_json::from_str(&std::fs::read_to_string(file()).ok()?).ok()
}

pub fn clear() {
    let _ = std::fs::remove_file(file());
    let _ = std::fs::remove_file(autostart());
}
