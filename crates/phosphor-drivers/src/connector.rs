// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What Phosphor Local AI, or any program that runs local models, may ask. The contract is
//! docs/CONNECTOR.md in phosphor-doctor: `phosphor-drivers call TOOL JSON`, one line of
//! JSON back. The model may run on another PC, so answers leave out names, addresses and
//! serial numbers.

use crate::bus::{err, ok};
use crate::settings::Settings;
use crate::Look;
use drivers_core::judge::State;
use drivers_core::{demo, judge::judge, plan};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};

/// Every tool that only reads. `None`: it's another one.
pub fn read(tool: &str, args: &Value) -> Option<Value> {
    let f = demo::facts();
    let several = f.cards.len() > 1;
    Some(match tool {
        "inventory" => {
            let l = Look::now(false);
            ok(json!({
                "summary": l.scan.headline(),
                "cards": f.cards.iter().map(|c| json!({ "name": c.name, "driver": c.driver, "role": c.role(several) })).collect::<Vec<_>>(),
                "parts": l.scan.parts.iter().map(|p| json!({ "id": p.id, "kind": p.area, "name": p.model, "state": p.state })).collect::<Vec<_>>(),
                "not_seen": l.scan.blind,
            }))
        }
        "explain" => {
            let l = Look::now(false);
            match l.part(args["id"].as_str().unwrap_or("")) {
                // Evidence can hold a line from the log, and a log can hold anything.
                Ok(p) => ok(json!({
                    "id": p.id, "name": p.model, "state": p.state, "answer": p.answer, "app": p.app,
                    "the_user_can": p.fixes.iter().map(|x| json!({ "id": x.id, "title": x.title })).collect::<Vec<_>>(),
                    "by_hand": p.steps,
                })),
                Err(e) => err(e),
            }
        }
        "status" => {
            let v = judge(&f);
            ok(json!({
                "state": v.state, "title": v.title, "text": v.text, "driver": f.running, "kernel": f.kernel, "secure_boot": f.secure_boot,
                "the_user_can": v.actions.iter().map(crate::command).collect::<Vec<_>>(),
            }))
        }
        "safe_graphics_status" => ok(json!({ "in_the_start_list": f.safe_entry, "running_in_it_now": f.safe(), "last_worked": f.last_good })),
        _ => return None,
    })
}

/// `phosphor-drivers call`.
pub fn call(tool: &str, args: &str) -> Value {
    match Settings::read() {
        Err(e) => return err(e),
        Ok(s) if !s.bus => return err("Phosphor Link is off. The user can allow it: phosphor-drivers link on"),
        Ok(_) => {}
    }
    if !args.trim().is_empty() && !serde_json::from_str::<Value>(args).is_ok_and(|v| v.is_object()) {
        return err("The arguments have to be one JSON object");
    }
    let args = serde_json::from_str(args).unwrap_or(Value::Null);
    match read(tool, &args) {
        Some(v) => v,
        None if tool == "propose_install" => propose(args["id"].as_str().unwrap_or("")),
        None => err(format!("no such tool: {tool}")),
    }
}

/// Is there something to propose? The error says why not. Gives back the part's full name,
/// or nothing for the NVIDIA driver.
pub fn proposable(id: &str) -> Result<String, String> {
    if !id.is_empty() {
        let l = Look::now(false);
        let p = l.part(id)?;
        if p.install.is_some() {
            return Ok(p.id.clone());
        }
        if !p.fixes.iter().any(|x| x.id == "nvidia-setup") {
            return Err(format!("There's nothing to install for that part. {}", p.answer));
        }
    }
    let f = demo::facts();
    let v = judge(&f);
    if v.state == State::Missing && plan::plan(&f, true).is_ok() {
        Ok(String::new())
    } else {
        Err(format!("There's nothing to install: {}. {}", v.title, v.text))
    }
}

/// Put the setup on the user's screen: in the window that's open, or in a new one.
fn propose(id: &str) -> Value {
    let id = match proposable(id) {
        Ok(i) => i,
        Err(e) => return err(e),
    };
    if let Some(mut s) = crate::bus::path().and_then(|p| UnixStream::connect(p).ok()) {
        let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(10)));
        let mut l = String::new();
        let q = json!({ "id": 1, "tool": "propose_install", "args": { "id": id } });
        if s.write_all(format!("{q}\n").as_bytes()).is_ok() && BufReader::new(s).read_line(&mut l).is_ok() {
            if let Ok(mut v) = serde_json::from_str::<Value>(&l) {
                if let Some(o) = v.as_object_mut() {
                    o.remove("id");
                }
                return v;
            }
        }
    }
    let screen = ["WAYLAND_DISPLAY", "DISPLAY"].iter().any(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()));
    let opened = screen
        && Command::new("/usr/libexec/phosphor-drivers-window")
            .arg(format!("--suggest={id}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok_and(|mut c| {
                // A window that can't open is gone at once.
                std::thread::sleep(std::time::Duration::from_millis(1200));
                matches!(c.try_wait(), Ok(None)) || matches!(c.try_wait(), Ok(Some(s)) if s.success())
            });
    if opened {
        ok(json!({ "shown": true, "installed": false }))
    } else {
        err("There's no desktop to show it on. The user can type: phosphor-drivers setup")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_and_the_tools_agree() {
        let v: Value = serde_json::from_str(include_str!("../../../data/phosphor-drivers.tools.json")).unwrap();
        assert_eq!((v["format"].as_i64(), v["id"].as_str()), (Some(1), Some(crate::APP_ID)));
        assert_eq!(v["asks_user"], json!([]));
        assert!(read("setup", &Value::Null).is_none() && read("part", &Value::Null).is_none() && read("propose_install", &Value::Null).is_none());
        // Every kind of trouble has a name that Phosphor Help can count on.
        assert_eq!(serde_json::to_value(drivers_core::parts::Area::Wifi).unwrap(), "wifi");
    }
}
