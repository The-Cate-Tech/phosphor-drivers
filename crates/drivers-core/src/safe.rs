// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The "Safe Graphics" line in the list that shows when the PC starts: a copy of the running
//! kernel's own entry, with the switches that keep NVIDIA's driver out.

use crate::facts::{SAFE_ENTRY, SAFE_MARK};
use crate::plan::{SAFE_ARGS, SAFE_TITLE};
use std::path::{Path, PathBuf};

pub const ENTRIES: &str = "/boot/loader/entries";

fn field<'a>(t: &'a str, k: &str) -> Option<&'a str> {
    t.lines().find_map(|l| l.strip_prefix(k).filter(|r| r.starts_with([' ', '\t']))).map(str::trim)
}

/// The entry that starts this kernel, and its text.
pub fn entry_of(dir: &Path, kernel: &str) -> Result<(PathBuf, String), String> {
    let all = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut found: Vec<(PathBuf, String)> = all
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "conf") && !p.to_string_lossy().contains(SAFE_ENTRY))
        .filter_map(|p| Some((p.clone(), std::fs::read_to_string(p).ok()?)))
        .filter(|(_, t)| field(t, "linux").is_some_and(|l| l.rsplit('/').next() == Some(&format!("vmlinuz-{kernel}"))) && !t.contains(SAFE_MARK))
        .collect();
    // The plain one first; others are copies that somebody added.
    found.sort_by_key(|(p, _)| !p.to_string_lossy().ends_with(&format!("-{kernel}.conf")));
    if found.is_empty() {
        return Err(format!("the start list has no entry for kernel {kernel}, so Safe Graphics can't be made from it"));
    }
    Ok(found.remove(0))
}

/// The same entry, without NVIDIA's driver and with the start-up messages in sight.
pub fn text(from: &str, kernel: &str) -> String {
    let mut out = String::new();
    for l in from.lines() {
        let (k, v) = l.split_once([' ', '\t']).unwrap_or((l, ""));
        match k {
            "title" => out.push_str(&format!("title {SAFE_TITLE} (without NVIDIA's driver, {kernel})\n")),
            "version" => out.push_str(&format!("version 0-{SAFE_ENTRY}\n")),
            "options" => {
                let keep: Vec<&str> = v
                    .split_whitespace()
                    .filter(|w| {
                        !matches!(*w, "quiet" | "rhgb")
                            && !w.starts_with("nvidia")
                            && !w.starts_with("modprobe.blacklist=")
                            && !w.starts_with("module_blacklist=")
                    })
                    .collect();
                out.push_str(&format!("options {} {SAFE_ARGS} {SAFE_MARK}\n", keep.join(" ")));
            }
            "id" => {}
            _ => out.push_str(&format!("{l}\n")),
        }
    }
    out
}

/// `0-` sorts below every kernel, next to Rocky's own rescue line, so it never becomes the usual start.
pub fn name(entry: &Path, kernel: &str) -> String {
    let n = entry.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let machine = n.split(&format!("-{kernel}")).next().unwrap_or("").to_string();
    format!("{machine}-0-{SAFE_ENTRY}.conf")
}

#[cfg(test)]
mod tests {
    use super::*;

    const E: &str = "title Rocky Linux (6.12.0-9.el10.x86_64) 10.3 (Red Quartz)\nversion 6.12.0-9.el10.x86_64\nlinux /vmlinuz-6.12.0-9.el10.x86_64\ninitrd /initramfs-6.12.0-9.el10.x86_64.img\noptions root=UUID=x ro quiet rhgb nvidia-drm.modeset=1 $tuned_params\ngrub_users $grub_users\n";

    #[test]
    fn a_copy_without_the_driver() {
        let t = text(E, "6.12.0-9.el10.x86_64");
        assert!(t.contains("linux /vmlinuz-6.12.0-9.el10.x86_64\ninitrd /initramfs-6.12.0-9.el10.x86_64.img\n"));
        assert!(t.contains(&format!("options root=UUID=x ro $tuned_params {SAFE_ARGS} {SAFE_MARK}\n")));
        assert!(t.starts_with("title Safe Graphics"));
        assert!(!SAFE_ENTRY.contains('-'), "GRUB would sort it above the kernels");
        assert_eq!(name(Path::new("/b/abc-6.12.0-9.el10.x86_64.conf"), "6.12.0-9.el10.x86_64"), "abc-0-phosphor_safe_graphics.conf");
    }

    #[test]
    fn finds_the_right_one() {
        let d = std::env::temp_dir().join(format!("phosphor-drivers-entries-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a-6.12.0-9.el10.x86_64~custom.conf"), E).unwrap();
        std::fs::write(d.join("a-6.12.0-9.el10.x86_64.conf"), E).unwrap();
        assert!(entry_of(&d, "6.12.0-9.el10.x86_64").unwrap().0.ends_with("a-6.12.0-9.el10.x86_64.conf"));
        assert!(entry_of(&d, "6.12.0-10.el10.x86_64").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
