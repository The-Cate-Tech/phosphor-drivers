// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The report for asking for help, with names, addresses and serial numbers taken out.

use crate::{Look, VERSION};
use drivers_core::state::Entry;
use drivers_core::text::{tame, when};
use petra_checks::redact::Redactor;
use petra_checks::Host;

pub fn write(h: &dyn Host, l: &Look, done: &[Entry]) -> String {
    let (f, v, s) = (&l.facts, &l.verdict, &l.scan);
    let yes = |b: bool| if b { "yes" } else { "no" };
    let mut t = format!("Phosphor Drivers {VERSION} report\n\n");
    t += &format!("System: {}\n", f.os_name);
    t += &format!("Kernel: {}\n", f.kernel);
    for (k, has) in &f.kernels {
        t += &format!("  installed: {k}, NVIDIA driver for it: {}\n", yes(*has));
    }
    t += &format!("Secure Boot: {}\n", f.secure_boot.map_or("not known", |b| if b { "on" } else { "off" }));
    t += &format!("Safe Graphics in the start list: {}, running in it now: {}\n", yes(f.safe_entry), yes(f.safe()));
    t += &format!("NVIDIA: {:?}. {}\n", v.state, v.title);
    for (n, p) in &f.packages {
        t += &format!("  package: {n} {}\n", p.0);
    }
    for d in &s.parts {
        t += &format!("\n[{}] {}\n  {}\n  id: {}\n", d.state.words(), d.model, d.answer, d.id);
        d.evidence.iter().for_each(|e| t += &format!("  - {e}\n"));
        d.steps.iter().filter(|x| !x.command.is_empty()).for_each(|x| t += &format!("  > {}\n", x.command));
    }
    if !s.blind.is_empty() {
        t += "\nCouldn't look at:\n";
        s.blind.iter().for_each(|b| t += &format!("  - {b}\n"));
    }
    if !done.is_empty() {
        t += "\nWhat Drivers did here:\n";
        for e in done.iter().rev().take(20) {
            t += &format!("  {}: {} {}{}\n", when(e.time), e.job, e.what, if e.worked { "" } else { " (didn't work)" });
        }
    }
    Redactor::new(h).clean(&t.lines().map(tame).collect::<Vec<_>>().join("\n")) + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use drivers_core::{demo, judge::judge, parts};
    use petra_checks::host::Fake;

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
        let facts = demo::working();
        let verdict = judge(&facts);
        let scan = parts::scan(&h, &facts, &verdict, false);
        let t = write(&h, &Look { facts, verdict, scan }, &[]);
        assert!(t.contains("18d1-4ee1") && t.contains("595.112.13"), "{t}");
        assert!(!t.to_lowercase().contains("bluebird") && !t.contains("192.168") && !t.contains("Dan"), "{t}");
    }
}
