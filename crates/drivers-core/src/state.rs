// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Root's own notes in /var/lib/phosphor-drivers. Everyone may read them, only root writes.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

pub const DIR: &str = "/var/lib/phosphor-drivers";

/// What the setup did, so it can be checked after the restart and taken back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub time: u64,
    /// `/proc/sys/kernel/random/boot_id` when it ran.
    pub boot: String,
    pub packages: Vec<String>,
    /// Package sources that weren't there before.
    pub sources: Vec<String>,
    /// The restart after it has been looked at.
    pub checked: bool,
}

/// The kernel and driver that were last seen working together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LastGood {
    pub time: u64,
    pub kernel: String,
    pub driver: String,
}

/// What was seen at the last start of the PC. Only root may read the kernel's log.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Boot {
    pub boot: String,
    /// PCI or USB address, and the firmware file the kernel couldn't find for it.
    pub firmware: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub time: u64,
    pub uid: u32,
    pub job: String,
    pub what: String,
    pub worked: bool,
}

pub fn read<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(format!("{DIR}/{name}.json")).ok()?).ok()
}

/// Whole or not at all.
pub fn write<T: Serialize>(name: &str, v: &T) -> Result<(), String> {
    let to = format!("{DIR}/{name}.json");
    let go = || -> std::io::Result<()> {
        let new = format!("{to}.new");
        let _ = std::fs::remove_file(&new);
        let mut f = OpenOptions::new().create_new(true).write(true).mode(0o644).open(&new)?;
        f.write_all((serde_json::to_string_pretty(v)? + "\n").as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&new, &to)
    };
    go().map_err(|e| format!("{to}: {e}"))
}

pub fn journal() -> Vec<Entry> {
    let t = std::fs::read_to_string(format!("{DIR}/journal.jsonl")).unwrap_or_default();
    t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub fn add(e: &Entry) -> std::io::Result<()> {
    let mut f = OpenOptions::new().create(true).append(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(format!("{DIR}/journal.jsonl"))?;
    f.write_all((serde_json::to_string(e)? + "\n").as_bytes())?;
    f.sync_all()
}
