// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! A made-up PC, for pictures and for trying the window without changing anything:
//! `PHOSPHOR_DRIVERS_DEMO=fresh phosphor-drivers`. The real rules run on it.

use drivers_engine::nvidia::REPO_FILE;
use drivers_engine::{Fake, Scan};

#[derive(Clone, Copy, PartialEq)]
pub enum Which {
    Fresh,
    Key,
    Safe,
    Done,
}

pub fn on() -> Option<Which> {
    Some(match std::env::var("PHOSPHOR_DRIVERS_DEMO").ok()?.as_str() {
        "key" => Which::Key,
        "safe" => Which::Safe,
        "done" => Which::Done,
        _ => Which::Fresh,
    })
}

pub fn scan(w: Which) -> Scan {
    drivers_engine::scan(&pc(w))
}

pub fn pc(w: Which) -> Fake {
    const K: &str = "6.12.0-264.29.1.el10_3.x86_64";
    let mut h = Fake::new()
        .cmd("id -Gn", 0, "sam wheel\n")
        .cmd("uname -m", 0, "x86_64\n")
        .cmd("journalctl --no-pager -q -o json --output-fields=MESSAGE -k -b", 0, "{\"MESSAGE\":\"Linux version 6.12.0\"}\n")
        .cmd("mokutil --sb-state", 0, "SecureBoot enabled\n")
        .cmd("df -B1 --output=avail /", 0, "Avail\n200000000000\n")
        .cmd("rpm -qa --qf %{NAME}\n *nvidia* cuda-drivers*", 0, if w == Which::Fresh { "nvidia-gpu-firmware\n" } else { "nvidia-open\nnvidia-driver\n" })
        .cmd(&format!("modinfo -k {K} -n nvidia"), 0, "/lib/modules/x/extra/nvidia.ko.xz\n")
        .cmd("mokutil --test-key /var/lib/dkms/mok.pub", 0, if w == Which::Done { "is already enrolled\n" } else { "is not enrolled\n" })
        .file("/etc/os-release", "ID=\"rocky\"\nVERSION_ID=\"10.3\"\nPRETTY_NAME=\"Rocky Linux 10.3 (Red Quartz)\"\n")
        .file("/proc/sys/kernel/osrelease", K)
        .file("/proc/net/route", "Iface Destination\nwlp4s0 00000000\n")
        .file("/proc/asound/cards", " 0 [Generic ]: HDA-Intel\n")
        .file("/proc/cmdline", if w == Which::Safe { "ro phosphor.safe=1" } else { "ro quiet" })
        .file(&format!("/lib/modules/{K}/vmlinuz"), "")
        .file(&format!("/lib/modules/{K}/modules.alias"), "alias pci:v00008086d00002725sv*sd*bc*sc*i* iwlwifi\n")
        .file("/usr/share/hwdata/pci.ids", "1022  Advanced Micro Devices, Inc. [AMD]\n\t1487  Starship/Matisse HD Audio Controller\n10de  NVIDIA Corporation\n\t2882  AD107 [GeForce RTX 4060]\n10ec  Realtek Semiconductor Co., Ltd.\n\t8125  RTL8125 2.5GbE Controller\n8086  Intel Corporation\n\t2725  Wi-Fi 6E(802.11ax) AX210/AX1675* 2x2 [Typhoon Peak]\n");
    if w != Which::Fresh {
        h = h.file(REPO_FILE, "[cuda-rhel10-x86_64]\n").file(
            "/var/lib/phosphor-drivers/journal.jsonl",
            "{\"id\":\"S1\",\"time\":1798500000,\"uid\":1000,\"job\":\"install-nvidia\",\"args\":[\"current\"],\"commands\":[\"dnf -y install nvidia-open\"],\"worked\":true,\"added\":[\"nvidia-open\"],\"repo_added\":true,\"kernel\":\"\"}\n",
        );
    }
    if w == Which::Done {
        h = h.file("/proc/driver/nvidia/version", "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  620.70.10  Release Build\n");
    }
    let gpu = match w {
        Which::Fresh => "nouveau",
        Which::Done => "nvidia",
        _ => "",
    };
    for (at, v, d, class, drv) in [
        ("0000:01:00.0", "10de", "2882", "0300", gpu),
        ("0000:04:00.0", "8086", "2725", "0280", "iwlwifi"),
        ("0000:05:00.0", "10ec", "8125", "0200", "r8169"),
        ("0000:0c:00.4", "1022", "1487", "0403", "snd_hda_intel"),
    ] {
        let p = format!("/sys/bus/pci/devices/{at}");
        h = h
            .file(&format!("{p}/vendor"), &format!("0x{v}"))
            .file(&format!("{p}/device"), &format!("0x{d}"))
            .file(&format!("{p}/class"), &format!("0x{class}00"))
            .file(&format!("{p}/boot_vga"), "1");
        if !drv.is_empty() {
            h = h.symlink(&format!("{p}/driver"), &format!("../../../bus/pci/drivers/{drv}"));
        }
        if class.starts_with("02") {
            h = h.file(&format!("{p}/net/x0/address"), "");
        }
    }
    for (at, v, d, name, k, drv) in [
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
        if !drv.is_empty() {
            h = h.symlink(&format!("{q}/driver"), &format!("../../bus/usb/drivers/{drv}"));
        }
    }
    h
}
