// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The setup, step by step. The same steps are shown before the app does them and in "Show
//! me how", so what you read is what happens.

use crate::cards::Needs;
use crate::facts::{Facts, Key, ELREPO_CERT, SAFE_MARK};
use crate::text::{count, size};
use serde::Serialize;

/// Added to the kernel's command line by the Safe Graphics entry.
/// `module_blacklist` is the kernel's own no: nothing can load these, not even by name.
/// `modprobe.blacklist` would only stop the automatic way, and NVIDIA's tools ask by name.
pub const SAFE_ARGS: &str = "nomodeset module_blacklist=nvidia,nvidia_drm,nvidia_modeset,nvidia_uvm,nouveau,nova_core";
pub const SAFE_TITLE: &str = "Safe Graphics";
pub const VIDEO: &str = "libva-nvidia-driver";
/// Fingerprints of the keys that sign ELRepo's and EPEL's packages. Both files come in
/// packages signed by Rocky; they are compared with these all the same.
pub const SIGNERS: [(&str, &str, &str); 2] = [
    ("elrepo-release", "/etc/pki/rpm-gpg/RPM-GPG-KEY-v2-elrepo.org", "B8A755874DA240C9DAC4E71551600989EAA31D4A"),
    ("epel-release", "/etc/pki/rpm-gpg/RPM-GPG-KEY-EPEL-10", "7D8D15CBFC4E62688591FB2633D98517E37ED158"),
];
/// ELRepo's Secure Boot key.
pub const CERT_SHA256: &str = "8614be58462864707824d63818f07c4d2007572aeca877faf3d92275c1440b89";
pub const LICENCE: &str = "https://www.nvidia.com/en-us/drivers/nvidia-license/linux/";

const NEED_ROOT: u64 = 4_000_000_000;
/// The start files grow from about 70 to 170 MB each, and a new kernel may come along.
const NEED_BOOT: u64 = 450_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Branch {
    Current,
    Older,
}

impl Branch {
    pub fn packages(self) -> [&'static str; 2] {
        match self {
            Branch::Current => ["kmod-nvidia-open", "nvidia-x11-drv"],
            Branch::Older => ["kmod-nvidia-580xx", "nvidia-x11-drv-580xx"],
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub title: String,
    pub why: String,
    pub commands: Vec<String>,
    /// What to do that no command can.
    pub by_you: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    pub branch: Branch,
    /// The kernel that Safe Graphics starts.
    pub kernel: String,
    pub packages: Vec<String>,
    /// Release packages of the sources that aren't there yet.
    pub sources: Vec<String>,
    /// A password for the blue screen is needed.
    pub key: bool,
    pub steps: Vec<Step>,
    pub notes: Vec<String>,
    pub blocked: Vec<String>,
}

/// The blue screen, for the phone and for paper. No password in it, ever.
pub const BLUE_SCREEN: [&str; 6] = [
    "A blue screen appears and waits for you. If it says \"Press any key\", press one.",
    "Go down to \"Enroll MOK\" with the arrow keys and press Enter.",
    "Go down to \"Continue\" and press Enter.",
    "Go down to \"Yes\" and press Enter.",
    "Type the password for the blue screen, press Enter. Nothing shows while you type.",
    "Press Enter on \"Reboot\".",
];

/// What the QR code says. Plain text, so a phone needs no internet to show it.
pub fn phone(key: bool) -> String {
    let mut t = String::from("Phosphor Drivers: after the restart\n");
    if key {
        for (i, s) in BLUE_SCREEN.iter().enumerate() {
            t.push_str(&format!("{}. {s}\n", i + 1));
        }
        t.push_str("Missed it? The PC starts anyway. Open Phosphor Drivers and try again.\n");
    }
    t.push_str("Screen stays black? Hold the power button to switch off, switch on, tap Esc until a list shows, choose \"Safe Graphics\", then open Phosphor Drivers.");
    t
}

/// Which driver fits every NVIDIA card in this PC? There can only be one.
pub fn branch(f: &Facts) -> Result<Branch, String> {
    let n: Vec<Needs> = f.nvidia().filter_map(|c| c.needs.clone()).filter(|n| !matches!(n, Needs::TooOld(_))).collect();
    if n.is_empty() {
        return Err("There's no driver for this card on Rocky 10.".into());
    }
    if n.contains(&Needs::Unknown) {
        return Err("One of the cards isn't in this app's list, so it doesn't guess.".into());
    }
    if n.contains(&Needs::TooNew) {
        return Err("One of the cards needs a newer driver than the package source has.".into());
    }
    match (n.contains(&Needs::Older), n.contains(&Needs::Open)) {
        (false, _) => Ok(Branch::Current),
        (true, false) => Ok(Branch::Older),
        (true, true) => Err("Your cards need two different drivers: the older one only works with NVIDIA's 580 driver, the newer one only with a later one. Linux can run just one of them at a time, so one card has to go.".into()),
    }
}

/// The oldest kernel, if neither the one that runs, nor the newest, nor the last one seen
/// working would be missed.
fn old_kernel(f: &Facts) -> Option<&str> {
    let k = &f.kernels.iter().skip(1).last()?.0;
    (*k != f.kernel && f.last_good.as_ref().is_none_or(|g| g.kernel != *k)).then_some(k)
}

/// `Err`: this app has no way to do it on this system at all.
pub fn plan(f: &Facts, video: bool) -> Result<Plan, String> {
    if f.image {
        return Err("This system is an image that isn't changed package by package, so this app can't add a driver to it.".into());
    }
    if !f.rocky10() {
        return Err(format!(
            "This app knows the way on Rocky Linux 10. This is {}, and it doesn't guess.",
            if f.os_name.is_empty() { "another system" } else { &f.os_name }
        ));
    }
    if f.arch != "x86_64" {
        return Err(format!("The package source this app uses has no driver for this kind of processor ({}).", f.arch));
    }
    let b = branch(f)?;
    let mut packages: Vec<String> = b.packages().iter().map(|s| s.to_string()).collect();
    if video {
        packages.push(VIDEO.into());
    }
    let sources: Vec<String> = SIGNERS.iter().map(|s| s.0).filter(|s| !f.packages.contains_key(*s)).map(String::from).collect();
    let key = f.secure_boot == Some(true) && !matches!(f.key, Some((_, Key::Trusted)));
    let k = &f.kernel;

    let mut blocked = vec![];
    if f.route.is_some() {
        blocked.push("A driver is already installed.".to_string());
    }
    if f.free_root < NEED_ROOT {
        blocked.push(format!("The driver needs about {} of room on the system drive, and {} are free.", size(NEED_ROOT), size(f.free_root)));
    }
    if f.free_boot < NEED_BOOT {
        blocked.push(format!(
            "/boot needs about {} of room, and {} are free. {}",
            size(NEED_BOOT),
            size(f.free_boot),
            match old_kernel(f) {
                Some(o) => format!("Removing the oldest kernel helps: sudo dnf remove kernel-core-{o}"),
                None => "There's no old kernel to spare, so ask someone who knows this PC before you delete anything there.".into(),
            }
        ));
    }
    if !f.kernels.iter().any(|x| &x.0 == k) {
        blocked.push("The kernel that's running isn't installed any more. Restart first.".into());
    }

    let mut steps = vec![Step {
        title: "Make a way back".into(),
        why: "Adds \"Safe Graphics\" to the list that shows when the PC starts. It starts this same kernel without NVIDIA's driver, so there's a picture even if something goes wrong.".into(),
        commands: vec![format!("sudo grubby --add-kernel=/boot/vmlinuz-{k} --initrd=/boot/initramfs-{k}.img --copy-default --title='{SAFE_TITLE}' --args='{SAFE_ARGS} {SAFE_MARK}'")],
        by_you: vec![],
    }];
    if !sources.is_empty() {
        steps.push(Step {
            title: format!("Add {}", count(sources.len(), "package source")),
            why: "ELRepo makes ready-built, signed NVIDIA drivers for Rocky and other RHEL systems. EPEL has a few small parts they need. Rocky itself offers both.".into(),
            commands: vec![format!("sudo dnf install {}", sources.join(" "))],
            by_you: vec![],
        });
    }
    steps.push(Step {
        title: "Install the driver".into(),
        why: format!(
            "NVIDIA's {} driver, ready built, so kernel updates don't have to rebuild it.{} The download is about 300 MB, more if parts of the desktop are updated along with it.",
            if b == Branch::Older { "580" } else { "current" },
            if video { " Also lets browsers and players use the card to play video." } else { "" }
        ),
        commands: vec![format!("sudo dnf install {}", packages.join(" "))],
        by_you: if sources.is_empty() {
            vec![]
        } else {
            let new: Vec<String> = SIGNERS
                .iter()
                .filter(|s| sources.iter().any(|x| x == s.0))
                .map(|s| format!("{} key: {}", if s.0.starts_with("el") { "ELRepo's" } else { "EPEL's" }, spaced(s.2)))
                .collect();
            let ask = if new.len() == 1 { "dnf asks whether to trust a signing key. Compare it before you say yes." } else { "dnf asks whether to trust two signing keys. Compare them before you say yes." };
            std::iter::once(ask.to_string()).chain(new).collect()
        },
    });
    if key {
        steps.push(Step {
            title: "Hand over the driver's key".into(),
            why: "Secure Boot is on, so the PC only runs drivers signed with a key it trusts. This hands over ELRepo's. A password goes with it, and you type it once after the restart; it proves it's you at the keyboard.".into(),
            commands: vec![format!("sudo mokutil --import {ELREPO_CERT}"), "sudo mokutil --timeout -1".into()],
            by_you: vec![
                "Use only digits, 8 or more: the blue screen may have a different keyboard layout.".into(),
                "The second command makes the blue screen wait for you. Without it, it's gone after ten seconds.".into(),
            ],
        });
    }
    steps.push(Step {
        title: "Restart".into(),
        why: "The new driver takes over when the PC starts.".into(),
        commands: vec!["systemctl reboot".into()],
        by_you: if key { BLUE_SCREEN.iter().enumerate().map(|(i, s)| format!("{}. {s}", i + 1)).collect() } else { vec![] },
    });
    steps.push(Step {
        title: "See that it works".into(),
        why: "Shows a table with your card in it. After the restart, Phosphor Drivers looks by itself, too.".into(),
        commands: vec!["nvidia-smi".into()],
        by_you: vec![
            "Screen stays black? Hold the power button to switch off, switch on, tap Esc until a list shows, and choose \"Safe Graphics\".".into()
        ],
    });

    let mut notes = vec![];
    if b == Branch::Older {
        notes.push("580 is the last NVIDIA driver for this card. It still gets fixes for a while, but no new features.".to_string());
    }
    let old: Vec<&str> = f.nvidia().filter(|c| matches!(c.needs, Some(Needs::TooOld(_)))).map(|c| c.name.as_str()).collect();
    if !old.is_empty() {
        notes.push(format!("{} is too old for any driver on Rocky 10 and will do nothing once the others use NVIDIA's.", old.join(", ")));
    }
    if f.secure_boot == Some(true) && !key {
        notes.push("Secure Boot is on, and this PC already trusts the driver's key.".into());
    }
    Ok(Plan { branch: b, kernel: k.clone(), packages, sources, key, steps, notes, blocked })
}

/// Four by four, the way dnf shows a fingerprint.
pub fn spaced(fp: &str) -> String {
    fp.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ")
}

impl Plan {
    /// What was agreed to. The helper works the plan out again and compares.
    pub fn digest(&self) -> String {
        crate::sha(format!("{:?}|{}|{:?}|{:?}|{}", self.branch, self.kernel, self.packages, self.sources, self.key).as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn the_whole_way() {
        let p = plan(&demo::missing(), true).unwrap();
        assert!(p.blocked.is_empty() && p.key);
        assert_eq!(p.packages, ["kmod-nvidia-open", "nvidia-x11-drv", VIDEO]);
        assert_eq!(p.sources, ["elrepo-release", "epel-release"]);
        let t: Vec<&str> = p.steps.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            t,
            ["Make a way back", "Add 2 package sources", "Install the driver", "Hand over the driver's key", "Restart", "See that it works"]
        );
        assert_ne!(p.digest(), plan(&demo::missing(), false).unwrap().digest());
        let mut f = demo::missing();
        f.secure_boot = Some(false);
        assert!(plan(&f, true).unwrap().steps.iter().all(|s| !s.commands.iter().any(|c| c.contains("mokutil"))));
    }

    #[test]
    fn one_driver_for_all_cards() {
        let mut f = demo::missing();
        let set = |f: &mut Facts, a: Needs, b: Needs| {
            f.cards[0].needs = Some(a);
            f.cards[1].needs = Some(b);
        };
        set(&mut f, Needs::Both, Needs::Older);
        assert_eq!(branch(&f), Ok(Branch::Older));
        set(&mut f, Needs::Both, Needs::Open);
        assert_eq!(branch(&f), Ok(Branch::Current));
        set(&mut f, Needs::Open, Needs::Older);
        assert!(branch(&f).unwrap_err().contains("two different drivers"));
        set(&mut f, Needs::Both, Needs::TooOld("470".into()));
        assert_eq!(branch(&f), Ok(Branch::Current));
        assert!(plan(&f, true).unwrap().notes[0].contains("too old"));
    }

    #[test]
    fn it_says_no_when_it_should() {
        let mut f = demo::missing();
        f.free_boot = 9;
        assert_eq!(plan(&f, true).unwrap().blocked.len(), 1);
        assert!(plan(&f, true).unwrap().blocked[0].contains("dnf remove kernel-core-6.12.0-264.14.1"), "never the running one");
        f.kernels.truncate(1);
        assert!(!plan(&f, true).unwrap().blocked[0].contains("dnf"));
        f.os_version = "9.6".into();
        assert!(plan(&f, true).is_err());
    }

    #[test]
    fn systems_built_from_rocky_get_rockys_way() {
        let mut f = demo::missing();
        assert!(plan(&f, false).is_ok());
        (f.os_id, f.os_like, f.os_name) = ("phosphor-os".into(), "rocky rhel centos fedora".into(), "Phosphor OS 10.3".into());
        assert!(plan(&f, false).is_ok());
        f.os_version = "11.0".into();
        assert!(plan(&f, false).is_err());
        (f.os_id, f.os_like, f.os_version) = ("almalinux".into(), "rhel centos fedora".into(), "10.3".into());
        assert!(plan(&f, false).is_err(), "like Rocky, but not built from it");
    }

    #[test]
    fn the_phone_never_gets_a_password() {
        assert!(phone(true).len() < 1200);
        assert!(!phone(false).contains("MOK"));
        assert_eq!(spaced("AABBCCDDEE"), "AABB CCDD EE");
    }
}
