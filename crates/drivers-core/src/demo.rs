// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Made-up PCs, for the tests, for the pictures and for `PHOSPHOR_DRIVERS_DEMO`. With that
//! set, nothing is ever changed.

use crate::cards::look_up;
use crate::facts::*;
use crate::state::{LastGood, Setup};
use std::collections::BTreeMap;

const K: &str = "6.12.0-264.29.1.el10_3.x86_64";

pub fn on() -> bool {
    std::env::var_os("PHOSPHOR_DRIVERS_DEMO").is_some()
}

/// This PC, or the made-up one.
pub fn facts() -> Facts {
    match std::env::var("PHOSPHOR_DRIVERS_DEMO").as_deref() {
        Err(_) => Facts::read(),
        Ok("installed") => installed(),
        Ok("working") => working(),
        Ok("safe") => {
            let mut f = working();
            (f.running, f.smi) = (None, None);
            f.cards.iter_mut().for_each(|c| c.driver = None);
            f.cmdline = SAFE_MARK.into();
            f
        }
        Ok("broken") => {
            let mut f = working();
            f.kernels.insert(0, ("6.12.0-311.el10_4.x86_64".into(), false));
            f.kernel = f.kernels[0].0.clone();
            (f.running, f.smi) = (None, None);
            f.cards.iter_mut().for_each(|c| c.driver = None);
            f
        }
        Ok("older") => {
            let mut f = missing();
            f.cards.truncate(1);
            f.cards[0] = card("0000:01:00.0", "1b80", "nouveau", true);
            f.secure_boot = Some(false);
            f
        }
        _ => missing(),
    }
}

fn card(at: &str, id: &str, driver: &str, screen: bool) -> Card {
    let (needs, name) = look_up(id);
    Card {
        at: at.into(),
        vendor: "10de".into(),
        id: id.into(),
        name: format!("NVIDIA {}", name.unwrap_or("?")),
        driver: Some(driver.into()),
        screen: Some(screen),
        first: screen,
        needs: Some(needs),
    }
}

pub fn missing() -> Facts {
    let dev = |at: &str, kind: &str, name: &str, driver: &str| Device {
        at: at.into(),
        kind: kind.into(),
        name: name.into(),
        driver: Some(driver.into()),
        works: Works::Yes,
        firmware: vec![],
    };
    Facts {
        os_id: "rocky".into(),
        os_version: "10.3".into(),
        os_name: "Rocky Linux 10.3 (Red Quartz)".into(),
        arch: "x86_64".into(),
        kernel: K.into(),
        kernels: vec![(K.into(), false), ("6.12.0-264.14.1.el10_3.x86_64".into(), false)],
        cmdline: "ro quiet rhgb".into(),
        boot_time: 1_798_500_000,
        boot_id: "demo".into(),
        cards: vec![card("0000:0a:00.0", "2705", "nouveau", true), card("0000:0b:00.0", "2582", "nouveau", false)],
        devices: vec![
            dev("0000:05:00.0", "Network", "Realtek RTL8125 2.5GbE Controller", "r8169"),
            dev("0000:06:00.0", "Wi-Fi", "Intel Wi-Fi 6E AX210", "iwlwifi"),
            dev("1-7", "Bluetooth", "Intel AX210 Bluetooth", "btusb"),
            dev("0000:0d:00.4", "Sound", "AMD Starship/Matisse HD Audio Controller", "snd_hda_intel"),
        ],
        secure_boot: Some(true),
        free_boot: 640_000_000,
        free_root: 410_000_000_000,
        ..Facts::default()
    }
}

pub fn installed() -> Facts {
    let mut f = missing();
    let new = f.boot_time + 600;
    f.packages = [
        ("elrepo-release", "10.0-1.el10"),
        ("epel-release", "10-9.el10"),
        ("kmod-nvidia-open", "595.112.13-1.el10_3.elrepo"),
        ("nvidia-x11-drv", "595.112.13-1.el10_3.elrepo"),
        ("nvidia-x11-drv-libs", "595.112.13-1.el10_3.elrepo"),
    ]
    .iter()
    .map(|(n, v)| (n.to_string(), (v.to_string(), new)))
    .collect::<BTreeMap<_, _>>();
    f.route = Some(Route::Elrepo);
    f.kernels.iter_mut().for_each(|k| k.1 = true);
    f.key = Some((ELREPO_CERT.into(), Key::Waiting));
    f.setup = Some(Setup {
        time: new,
        boot: "demo".into(),
        packages: vec!["kmod-nvidia-open".into(), "nvidia-x11-drv".into()],
        sources: vec![],
        checked: false,
    });
    f.safe_entry = true;
    f
}

pub fn working() -> Facts {
    let mut f = installed();
    f.boot_time += 9000;
    f.boot_id = "demo2".into();
    f.key = Some((ELREPO_CERT.into(), Key::Trusted));
    f.cards.iter_mut().for_each(|c| c.driver = Some("nvidia".into()));
    f.running = Some("595.112.13".into());
    f.smi = Some(Smi { worked: true, said: "NVIDIA GeForce RTX 4070 Ti SUPER\nNVIDIA GeForce RTX 3050".into() });
    f.last_good = Some(LastGood { time: f.boot_time + 40, kernel: K.into(), driver: "595.112.13".into() });
    f
}

#[test]
fn the_cards_are_real() {
    assert!(missing().cards.iter().all(|c| c.needs == Some(crate::cards::Needs::Both)));
}
