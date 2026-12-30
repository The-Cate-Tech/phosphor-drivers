// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What a local AI, and later Phosphor Help, may ask of Drivers. Looking is answered
//! here. A fix always goes to the window, where a person decides. Everything handed over
//! is redacted, because the model may run on another computer.

use crate::bus::{self, err, ok};
use crate::text::tame;
use crate::{report, settings::Settings};
use drivers_engine::jobs::{journal, last_install};
use drivers_engine::nvidia::in_safe_graphics;
use drivers_engine::{scan, Host, Job, Real, Scan};
use petra_checks::redact::Redactor;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub const OFF: &str = "Phosphor Link is switched off. Only the user can switch it on: in Drivers under Settings, or with: phosphor-drivers link on";

pub fn list(s: &Scan, h: &dyn Host) -> Value {
    let mut r = Redactor::new(h);
    let mut c = |t: &str| r.clean(&tame(t));
    let d: Vec<Value> =
        s.devices.iter().map(|d| json!({ "id": d.id, "part": d.title, "model": c(&d.model), "answer": d.state, "say": c(&d.answer) })).collect();
    json!({ "summary": s.headline(), "parts": d, "could_not_look_at": s.blind.iter().map(|b| c(b)).collect::<Vec<_>>() })
}

pub fn explain(s: &Scan, id: &str, h: &dyn Host) -> Result<Value, String> {
    let d = s.devices.iter().find(|d| d.id == id).ok_or("No part has that id. Use scan, and copy an id from there")?;
    let mut r = Redactor::new(h);
    let mut c = |t: &str| r.clean(&tame(t));
    Ok(json!({
        "id": d.id, "part": d.title, "model": c(&d.model), "answer": d.state, "say": c(&d.answer),
        "rests_on": d.evidence.iter().map(|e| c(e)).collect::<Vec<_>>(),
        "fixes": d.fixes, "by_hand": d.steps.iter().map(|x| json!({ "why": c(&x.why), "command": x.command })).collect::<Vec<_>>(),
        "other_app": d.app,
    }))
}

/// Is this fix one that Drivers itself offers right now?
pub fn offered(s: &Scan, fix: &str) -> Result<Job, String> {
    let job = Job::from_fix(fix).ok_or("Drivers has no such fix. Use explain to see which ones there are")?;
    if s.devices.iter().any(|d| d.fixes.iter().any(|f| f.id == fix)) {
        Ok(job)
    } else {
        Err("Drivers doesn't offer that fix on this PC right now. Use scan to see how things are".into())
    }
}

pub fn safe_status(h: &dyn Host) -> Value {
    let j = journal(h);
    json!({ "in_use_now": in_safe_graphics(h), "driver_installed_by_drivers": last_install(&j).map(|r| r.args.join(" ")), "can_go_back": last_install(&j).is_some() })
}

pub fn call(tool: &str, args: Value) -> Value {
    if !Settings::load().bus {
        return err(OFF);
    }
    match tool {
        "scan" => ok(list(&scan(&Real), &Real)),
        "explain" => explain(&scan(&Real), args["id"].as_str().unwrap_or(""), &Real).map_or_else(err, ok),
        "safe_graphics_status" => ok(safe_status(&Real)),
        "report" => ok(json!(report::write(&Real, &scan(&Real)))),
        "propose_fix" => propose(args),
        _ => err(format!("There is no tool called {tool}")),
    }
}

/// Bring up the window and put the question there.
fn propose(args: Value) -> Value {
    let fix = args["fix"].as_str().unwrap_or("");
    if let Err(e) = offered(&scan(&Real), fix) {
        return err(e);
    }
    let wait = Duration::from_secs(3600);
    if let Some(a) = bus::ask("propose_fix", &args, wait) {
        return a;
    }
    let by_hand = || {
        err(format!("A person has to agree, and Drivers' window can't open here. Ask the user to run this in a terminal: phosphor-drivers fix {fix}"))
    };
    let Some(mut w) = crate::open_window() else { return by_hand() };
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(150));
        if let Some(a) = bus::ask("propose_fix", &args, wait) {
            return a;
        }
        if w.try_wait().is_ok_and(|s| s.is_some_and(|s| !s.success())) {
            break;
        }
    }
    by_hand()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_drivers_itself_offers() {
        let s = crate::demo::scan(crate::demo::Which::Fresh);
        assert_eq!(offered(&s, "nvidia-install-current").map(|j| j.name()), Ok("install-nvidia"));
        for bad in ["nvidia-install-580", "nvidia-go-back", "rm -rf /", ""] {
            assert!(offered(&s, bad).is_err(), "{bad}");
        }
    }
}
