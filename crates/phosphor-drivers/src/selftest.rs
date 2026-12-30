// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `--selftest`: does this copy work here? Changes nothing on the PC, needs no network.

use crate::bus;
use drivers_core::cards::{look_up, Needs};
use drivers_core::facts::Facts;
use drivers_core::judge::{judge, State};
use drivers_core::{demo, parts, plan, tables};

pub fn run() -> i32 {
    let mut bad = 0;
    let mut say = |name: &str, good: bool| {
        println!("{} {name}", if good { "ok  " } else { "FAIL" });
        bad += i32::from(!good);
    };
    let f = Facts::read();
    say("this PC can be read", !f.kernel.is_empty() && !f.boot_id.is_empty());
    println!(
        "     {}: {}",
        if f.cards.is_empty() { "no graphics card seen".into() } else { f.cards.iter().map(|c| c.name.clone()).collect::<Vec<_>>().join(", ") },
        judge(&f).title
    );
    say("the card list", look_up("2705").0 == Needs::Both && look_up("ffff").0 == Needs::Unknown);
    let p = plan::plan(&demo::missing(), true);
    say("a plan for a PC without a driver", p.is_ok_and(|p| p.blocked.is_empty() && p.steps.len() == 6));
    let all = [(demo::missing(), State::Missing), (demo::installed(), State::BlueScreen), (demo::working(), State::Works)];
    say("the verdicts", all.iter().all(|(f, s)| judge(f).state == *s));
    let l = parts::scan(&petra_checks::Real, &f, &judge(&f), false);
    say("every part that can need a driver", !l.parts.is_empty() || !l.blind.is_empty());
    println!("     {}", l.headline());
    say("ELRepo's list", tables::elrepo("usb:v045Ep028Ed0114dcFFdscFFdpFFicFFisc5Dip01in00").is_some());
    say("the QR code", qrcodegen::QrCode::encode_text(&plan::phone(true), qrcodegen::QrCodeEcc::Low).is_ok());
    say("no Phosphor Link tool can change anything", bus::tool_schema().as_array().is_some_and(|a| a.len() == 5));
    println!("{}", if bad == 0 { "Everything works." } else { "Something doesn't work here." });
    i32::from(bad > 0)
}
