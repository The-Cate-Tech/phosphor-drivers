// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The report for asking for help, with names, addresses and serial numbers taken out.

use crate::text::tame;
use crate::VERSION;
use drivers_engine::jobs::journal;
use drivers_engine::nvidia::{key_trust, secure_boot, source, system};
use drivers_engine::{Host, Scan};
use petra_checks::checks::kernel;
use petra_checks::redact::Redactor;

pub fn write(h: &dyn Host, s: &Scan) -> String {
    let mut t = format!("Phosphor Drivers {VERSION} report\n\n");
    t += &format!("System: {}\n", system(h).pretty);
    t += &format!(
        "Kernel: {} (newest installed: {})\n",
        kernel::running(h).unwrap_or_default(),
        kernel::installed(h).first().cloned().unwrap_or_default()
    );
    t += &format!("Secure Boot: {:?}, driver key: {:?}\n", secure_boot(h), key_trust(h));
    t += &format!("NVIDIA driver from: {}\n", source(h).map_or_else(|e| e, |s| s.words().into()));
    for d in &s.devices {
        t += &format!("\n[{}] {}\n  {}\n  id: {}\n", d.state.words(), d.model, d.answer, d.id);
        d.evidence.iter().for_each(|e| t += &format!("  - {e}\n"));
        d.steps.iter().filter(|x| !x.command.is_empty()).for_each(|x| t += &format!("  > {}\n", x.command));
    }
    if !s.blind.is_empty() {
        t += "\nCouldn't look at:\n";
        s.blind.iter().for_each(|b| t += &format!("  - {b}\n"));
    }
    let j = journal(h);
    if !j.is_empty() {
        t += "\nWhat Drivers did here:\n";
        for r in &j {
            t += &format!("  {} {} {}: {}\n", r.id, r.job, r.args.join(" "), if r.worked { "worked" } else { "didn't work" });
            r.commands.iter().for_each(|c| t += &format!("    {c}\n"));
        }
    }
    Redactor::new(h).clean(&t.lines().map(tame).collect::<Vec<_>>().join("\n")) + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use drivers_engine::{scan, Fake};

    #[test]
    fn nothing_private_is_left() {
        let h = Fake::new()
            .file("/etc/hostname", "bluebird")
            .file("/etc/passwd", "dan:x:1000:1000:Dan:/home/dan:/bin/bash")
            .file("/sys/bus/usb/devices/1-1/idVendor", "18d1")
            .file("/sys/bus/usb/devices/1-1/idProduct", "4ee1")
            .file("/sys/bus/usb/devices/1-1/product", "Dan's bluebird 192.168.1.7")
            .file("/sys/bus/usb/devices/1-1:1.0/bInterfaceClass", "ff")
            .file("/sys/bus/usb/devices/1-1:1.0/modalias", "usb:v18D1");
        let t = write(&h, &scan(&h));
        assert!(t.contains("18d1-4ee1"), "{t}");
        assert!(!t.to_lowercase().contains("bluebird") && !t.contains("192.168") && !t.contains("Dan"), "{t}");
    }
}
