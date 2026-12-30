// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Safe Graphics: one extra entry in the start menu that starts the same system with the
//! graphics drivers left out. The screen then uses what the PC's firmware set up.
//!
//! It doesn't use `nomodeset`: NVIDIA's own setup takes that word out of every entry, at
//! the install and again at each update (D13). `module_blacklist` is the kernel's own
//! switch, and nothing touches it.

use drivers_engine::nvidia::SAFE_MARK;
use drivers_engine::Host;
use petra_checks::checks::kernel;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

const DIR: &str = "/boot/loader/entries";
const TITLE: &str = "Safe Graphics - choose this if the screen stays black";
const WITHOUT: &str = "module_blacklist=nvidia,nvidia_drm,nvidia_modeset,nvidia_uvm,nouveau,nova_core";

/// The first entry is the default when nothing else was chosen, so this one must never sort
/// first. GRUB and grubby sort differently, and the id in front isn't always this PC's own.
/// So it's named like Rocky's rescue entry: what the kernel's entry starts with, then `-0-`.
/// Both put version 0 below that kernel, and "phosphor" below "rescue" (D13).
const END: &str = "-0-phosphor.conf";

fn name(from: &str, k: &str) -> Option<String> {
    from.strip_suffix(&format!("-{k}.conf")).filter(|p| !p.is_empty()).map(|p| format!("{p}{END}"))
}

/// Ours, by name and by what's in it.
fn ours(h: &dyn Host) -> Vec<String> {
    let all = h.list(DIR).unwrap_or_default().into_iter().filter(|f| f.ends_with(END)).map(|f| format!("{DIR}/{f}"));
    all.filter(|f| h.read(f).is_some_and(|t| t.contains(SAFE_MARK))).collect()
}

/// The normal entry for this kernel, with the switches added.
fn text(from: &str) -> Result<String, String> {
    let get = |k: &str| from.lines().find_map(|l| l.strip_prefix(k).filter(|r| r.starts_with([' ', '\t']))).map(str::trim);
    let (linux, initrd) = (get("linux").ok_or("the start entry has no kernel")?, get("initrd").ok_or("the start entry has no start file")?);
    let options: Vec<&str> = get("options")
        .unwrap_or("")
        .split_whitespace()
        .filter(|w| !matches!(*w, "rhgb" | "quiet") && *w != SAFE_MARK && !w.starts_with("module_blacklist="))
        .collect();
    Ok(format!(
        "title {TITLE}\nversion 0-safe\nlinux {linux}\ninitrd {initrd}\noptions {} {WITHOUT} {SAFE_MARK}\ngrub_users $grub_users\ngrub_arg --unrestricted\ngrub_class rocky\n",
        options.join(" ")
    ))
}

fn write(h: &dyn Host, k: &str) -> Result<String, String> {
    let all = h.list(DIR).ok_or("the start menu's folder can't be read")?;
    let (from, to) = all.iter().find_map(|f| Some((f, name(f, k)?))).ok_or(format!("kernel {k} has no entry in the start menu"))?;
    let to = format!("{DIR}/{to}");
    let t = text(&h.read(&format!("{DIR}/{from}")).ok_or("the start entry can't be read")?)?;
    let new = format!("{to}.new");
    let _ = std::fs::remove_file(&new);
    let mut f = std::fs::OpenOptions::new().create_new(true).write(true).mode(0o644).open(&new).map_err(|e| e.to_string())?;
    f.write_all(t.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
    std::fs::rename(&new, &to).map_err(|e| e.to_string())?;
    if h.read(&to).as_deref() != Some(t.as_str()) {
        return Err("it was written, but reads back differently".into());
    }
    // Trust the start menu's own word for it, not the file name.
    match h.run(&["grubby", "--default-title"]) {
        Ok(o) if o.ok() && !o.out.trim().is_empty() && !o.out.contains(TITLE) => {
            // One is enough, also after the kernels' entries got another name.
            ours(h).into_iter().filter(|f| *f != to).for_each(|f| drop(std::fs::remove_file(f)));
            Ok(format!("Safe Graphics starts kernel {k}\n"))
        }
        _ => {
            let _ = std::fs::remove_file(&to);
            Err("it might have become what the PC starts by default, so it was taken out again".into())
        }
    }
}

pub fn add(h: &dyn Host, k: &str) -> Result<String, String> {
    write(h, k)
}

pub fn remove() -> Result<String, String> {
    let all = ours(&petra_checks::Real);
    for f in &all {
        std::fs::remove_file(f).map_err(|e| format!("Safe Graphics couldn't be taken out of the start menu: {e}"))?;
    }
    Ok(if all.is_empty() { String::new() } else { "Safe Graphics was taken out of the start menu\n".into() })
}

/// Old kernels get removed. Keep pointing at one that's really there.
pub fn follow(h: &dyn Host) -> Result<String, String> {
    let Some(now) = ours(h).first().and_then(|f| h.read(f)) else { return Ok(String::new()) };
    let file = |k: &str| {
        now.lines().find_map(|l| l.strip_prefix(k)).map(|v| format!("/boot{}", v.trim().split(' ').next().unwrap_or("").trim_start_matches("/boot")))
    };
    if [file("linux "), file("initrd ")].iter().all(|f| f.as_ref().is_some_and(|f| h.exists(f))) {
        return Ok(String::new());
    }
    let entries = h.list(DIR).unwrap_or_default();
    let whole = |k: &String| {
        entries.iter().any(|e| e.ends_with(&format!("-{k}.conf")))
            && h.exists(&format!("/boot/initramfs-{k}.img"))
            && h.exists(&format!("/boot/vmlinuz-{k}"))
    };
    // The one that's running is known to start.
    let k = kernel::running(h).into_iter().chain(kernel::installed(h)).find(whole).ok_or("no kernel is left for Safe Graphics")?;
    write(h, &k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name() {
        assert_eq!(name("4cb6-6.12.0-9.el10.x86_64.conf", "6.12.0-9.el10.x86_64").as_deref(), Some("4cb6-0-phosphor.conf"));
        assert_eq!(name("4cb6-0-rescue.conf", "6.12.0-9.el10.x86_64"), None);
        assert_eq!(name("-6.12.conf", "6.12"), None);
    }

    #[test]
    fn the_entry() {
        let from = "title Rocky Linux\nversion 6.12\nlinux /vmlinuz-6.12\ninitrd /initramfs-6.12.img $tuned_initrd\noptions root=UUID=1 ro rhgb quiet rd.driver.blacklist=nouveau\ngrub_users $grub_users\n";
        let t = text(from).unwrap();
        assert!(t.contains("linux /vmlinuz-6.12\n") && t.contains("initrd /initramfs-6.12.img $tuned_initrd\n"));
        assert!(t.contains("options root=UUID=1 ro rd.driver.blacklist=nouveau module_blacklist=nvidia,"));
        assert!(t.contains(SAFE_MARK) && !t.contains("quiet"));
        // The words NVIDIA's setup strips from every entry.
        for w in ["nomodeset", "nouveau.modeset=0", "nvidia-drm.modeset=1", "nvidia-drm.fbdev=1", "modprobe.blacklist=nouveau"] {
            assert!(!t.contains(w), "{w} would be taken out again");
        }
        assert_eq!(text(&t.replace("0-safe", "x")).unwrap().matches(SAFE_MARK).count(), 1);
        assert!(text("title x\n").is_err());
    }
}
