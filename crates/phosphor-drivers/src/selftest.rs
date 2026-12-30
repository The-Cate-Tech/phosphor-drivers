// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `--selftest`: does this copy work here? Changes nothing on the PC, needs no network.

use drivers_engine::jobs::{Job, ROOT_JOBS};
use drivers_engine::{scan, Fake, Real, State};

pub fn run() -> i32 {
    let mut bad = 0;
    let mut say = |name: &str, ok: bool| {
        println!("{} {name}", if ok { "ok  " } else { "FAIL" });
        bad += i32::from(!ok);
    };
    let s = scan(&Real);
    say(&format!("looked at this PC: {} parts", s.devices.len()), true);
    let text = serde_json::to_string(&s).unwrap_or_default();
    say("the answers survive being saved", serde_json::from_str::<drivers_engine::Scan>(&text).ok() == Some(s.clone()));
    say(
        "every fix on offer is one the helper accepts",
        s.devices.iter().flat_map(|d| &d.fixes).all(|f| Job::from_fix(&f.id).is_some_and(|j| Job::parse(j.name(), &j.args()) == Ok(j))),
    );
    say("no two parts have the same name", {
        let mut v: Vec<_> = s.devices.iter().map(|d| &d.id).collect();
        v.sort();
        v.windows(2).all(|w| w[0] != w[1])
    });
    let nothing = scan(&Fake::new());
    say("a PC that can't be read is never called fine", nothing.devices.is_empty() && !nothing.blind.is_empty());
    say(
        "the helper refuses what it doesn't know",
        Job::parse("reboot", &[]).is_err() && Job::parse("install-nvidia", &["999".into()]).is_err() && ROOT_JOBS.len() == 4,
    );
    let d = crate::demo::scan(crate::demo::Which::Fresh);
    say(
        "a card that needs a driver is found",
        d.devices.iter().any(|d| d.state == State::Better && d.fixes.iter().any(|f| f.id == "nvidia-install-current")),
    );
    say("the code for Secure Boot is eight digits", crate::new_code().is_ok_and(|c| c.len() == 8 && c.bytes().all(|b| b.is_ascii_digit())));
    println!("{}", if bad == 0 { "Everything works." } else { "Something doesn't work here." });
    i32::from(bad > 0)
}
