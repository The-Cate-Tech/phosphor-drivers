// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Made-up PCs, for the tests, for the pictures and for `PHOSPHOR_DRIVERS_DEMO`. With that
//! set, nothing is ever changed.

use crate::cards::look_up;
use crate::facts::*;
use crate::judge::Verdict;
use crate::parts::{self, Scan};
use crate::state::{LastGood, Setup};
use petra_checks::host::Fake;
use petra_checks::Real;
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
        // No NVIDIA card, and a Wi-Fi card that misses its firmware: no way to the internet.
        Ok("offline") => {
            let mut f = missing();
            f.cards.clear();
            f
        }
        _ => missing(),
    }
}

/// Every part of this PC, or of the made-up one. The real rules run on both.
pub fn scan(f: &Facts, v: &Verdict, updates: bool) -> Scan {
    if on() {
        parts::scan(&pc(std::env::var("PHOSPHOR_DRIVERS_DEMO").is_ok_and(|d| d == "offline")), f, v, false)
    } else {
        parts::scan(&Real, f, v, updates)
    }
}

/// What's in the made-up PC besides its NVIDIA cards.
pub fn pc(offline: bool) -> Fake {
    let mut h = Fake::new()
        .cmd(
            "journalctl --no-pager -q -o json --output-fields=MESSAGE -k -b",
            0,
            if offline {
                "{\"MESSAGE\":\"iwlwifi 0000:06:00.0: Direct firmware load for iwlwifi-ty-a0-gf-a0-89.ucode failed with error -2\"}\n"
            } else {
                "{\"MESSAGE\":\"Linux version 6.12.0\"}\n"
            },
        )
        .file("/proc/sys/kernel/osrelease", K)
        .file("/proc/net/route", if offline { "Iface Destination\n" } else { "Iface Destination\nenp5s0 00000000\n" })
        .file("/proc/asound/cards", " 0 [Generic ]: HDA-Intel\n")
        .file(&format!("/lib/modules/{K}/modules.alias"), "alias pci:v00008086d00002725sv*sd*bc*sc*i* iwlwifi\n")
        .file("/usr/share/hwdata/pci.ids", "1022  Advanced Micro Devices, Inc. [AMD]\n\t1487  Starship/Matisse HD Audio Controller\n\t1638  Cezanne [Radeon Vega Series]\n10ec  Realtek Semiconductor Co., Ltd.\n\t8125  RTL8125 2.5GbE Controller\n8086  Intel Corporation\n\t2725  Wi-Fi 6E(802.11ax) AX210/AX1675* 2x2 [Typhoon Peak]\n");
    let mut inside = vec![
        ("0000:06:00.0", "8086", "2725", "0280", if offline { "" } else { "iwlwifi" }),
        ("0000:0d:00.4", "1022", "1487", "0403", "snd_hda_intel"),
    ];
    if offline {
        inside.push(("0000:0c:00.0", "1022", "1638", "0300", "amdgpu"));
    } else {
        inside.push(("0000:05:00.0", "10ec", "8125", "0200", "r8169"));
    }
    for (at, v, d, class, driver) in inside {
        let p = format!("/sys/bus/pci/devices/{at}");
        let up = |s: &str| s.to_uppercase();
        h = h
            .file(&format!("{p}/vendor"), &format!("0x{v}"))
            .file(&format!("{p}/device"), &format!("0x{d}"))
            .file(&format!("{p}/class"), &format!("0x{class}00"))
            .file(&format!("{p}/modalias"), &format!("pci:v0000{}d0000{}sv00001462sd00005110bc{}sc{}i00", up(v), up(d), &class[..2], &class[2..]));
        if !driver.is_empty() {
            h = h.symlink(&format!("{p}/driver"), &format!("../../../bus/pci/drivers/{driver}"));
            if class.starts_with("02") {
                h = h.file(&format!("{p}/net/x0/address"), "");
            }
        }
    }
    for (at, v, d, name, k, driver) in [
        ("1-2", "045e", "0b12", "Xbox Wireless Controller", ("ff", "47", "d0"), ""),
        ("1-6", "8087", "0032", "AX210 Bluetooth", ("e0", "01", "01"), "btusb"),
        ("1-8", "04a9", "1865", "Canon TS3300 series", ("07", "01", "02"), "usblp"),
    ] {
        let p = format!("/sys/bus/usb/devices/{at}");
        let q = format!("{p}:1.0");
        let u = |s: &str| s.to_uppercase();
        h = h
            .file(&format!("{p}/idVendor"), v)
            .file(&format!("{p}/idProduct"), d)
            .file(&format!("{p}/product"), name)
            .file(&format!("{q}/bInterfaceClass"), k.0)
            .file(&format!("{q}/bInterfaceSubClass"), k.1)
            .file(&format!("{q}/bInterfaceProtocol"), k.2)
            .file(&format!("{q}/modalias"), &format!("usb:v{}p{}d0100dc00dsc00dp00ic{}isc{}ip{}in00", u(v), u(d), u(k.0), u(k.1), u(k.2)));
        if !driver.is_empty() {
            h = h.symlink(&format!("{q}/driver"), &format!("../../bus/usb/drivers/{driver}"));
        }
    }
    h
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
    Facts {
        os_id: "rocky".into(),
        os_like: "rhel centos fedora".into(),
        os_version: "10.3".into(),
        os_name: "Rocky Linux 10.3 (Red Quartz)".into(),
        arch: "x86_64".into(),
        kernel: K.into(),
        kernels: vec![(K.into(), false), ("6.12.0-264.14.1.el10_3.x86_64".into(), false)],
        cmdline: "ro quiet rhgb".into(),
        boot_time: 1_798_500_000,
        boot_id: "demo".into(),
        cards: vec![card("0000:0a:00.0", "2705", "nouveau", true), card("0000:0b:00.0", "2582", "nouveau", false)],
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
