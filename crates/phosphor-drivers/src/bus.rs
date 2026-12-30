// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Phosphor Link: JSON lines over `$XDG_RUNTIME_DIR/phosphor-drivers.sock`, mode 0600,
//! off by default. Phosphor or a local model can read what's in the PC and how it's doing,
//! and put the setup on your screen. It can't install, remove or change anything. Programs
//! normally use `phosphor-drivers call` (connector.rs); the socket is how that reaches a
//! window that is already open.
//!
//! Requests: `{"id": 1, "tool": "status", "args": {}}`
//! Replies:  `{"id": 1, "ok": true, "result": ...}` or `{"id": 1, "ok": false, "error": "..."}`

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

pub struct Request {
    pub tool: String,
    pub args: Value,
    pub reply: mpsc::Sender<Value>,
}

const MAX_LINE: u64 = 1 << 20;
const MAX_CLIENTS: usize = 8;

pub fn path() -> Option<PathBuf> {
    // Never in /tmp, where another account could get there first.
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("phosphor-drivers.sock"))
}

pub struct Bus {
    stop: Arc<AtomicBool>,
    path: PathBuf,
}

impl Bus {
    pub fn start(hand: impl Fn(Request) + Send + Sync + 'static) -> Result<Bus, String> {
        let path = path().ok_or("Phosphor Link needs a normal desktop session")?;
        if path.exists() {
            if UnixStream::connect(&path).is_ok() {
                return Err("Another Phosphor Drivers already has it open".into());
            }
            let _ = std::fs::remove_file(&path);
        }
        // The folder is already yours alone (0700). The umask belongs to the whole
        // process, so it isn't touched while other threads may be writing files.
        let l = UnixListener::bind(&path).map_err(|e| e.to_string())?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let (s, hand, n) = (stop.clone(), Arc::new(hand), Arc::new(AtomicUsize::new(0)));
        std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                match l.accept() {
                    Ok((c, _)) if n.load(Ordering::Relaxed) < MAX_CLIENTS => {
                        let (hand, n) = (hand.clone(), n.clone());
                        n.fetch_add(1, Ordering::Relaxed);
                        std::thread::spawn(move || {
                            let _ = c.set_nonblocking(false);
                            let _ = c.set_write_timeout(Some(Duration::from_secs(2)));
                            serve(c, &*hand);
                            n.fetch_sub(1, Ordering::Relaxed);
                        });
                    }
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(120)),
                }
            }
        });
        Ok(Bus { stop, path })
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_file(&self.path);
    }
}

fn serve(s: UnixStream, hand: &dyn Fn(Request)) {
    let Ok(mut out) = s.try_clone() else { return };
    let mut r = BufReader::new(s);
    loop {
        let mut line = String::new();
        match r.by_ref().take(MAX_LINE).read_line(&mut line) {
            Ok(n) if n > 0 && (n as u64) < MAX_LINE => {}
            _ => return,
        }
        if line.trim().is_empty() {
            continue;
        }
        let mut a = match serde_json::from_str::<Value>(&line) {
            Err(e) => err(format!("bad JSON: {e}")),
            Ok(v) => {
                let (tx, rx) = mpsc::channel();
                hand(Request { tool: v["tool"].as_str().unwrap_or("").into(), args: v["args"].clone(), reply: tx });
                let mut a = rx.recv().unwrap_or_else(|_| err("Drivers was closed"));
                a["id"] = v["id"].clone();
                a
            }
        };
        if a["id"].is_null() {
            a["id"] = Value::Null;
        }
        if out.write_all(format!("{a}\n").as_bytes()).is_err() {
            return;
        }
    }
}

pub fn ok(v: Value) -> Value {
    json!({ "ok": true, "result": v })
}
pub fn err(e: impl Into<String>) -> Value {
    json!({ "ok": false, "error": e.into() })
}

/// OpenAI-style function definitions, for `--tool-schema`.
pub fn tool_schema() -> Value {
    let f = |name: &str, about: &str, props: Value, need: Value| json!({ "type": "function", "function": { "name": name, "description": about, "parameters": { "type": "object", "properties": props, "required": need } } });
    json!([
        f("inventory", "The graphics cards in this PC, which one drives the screen and which is free for AI or video, and every other part that can need a driver (Wi-Fi, network, Bluetooth, sound, camera, controllers, fingerprint readers, firmware), each with an id and one of five states: needs, better, wont, unsure, working.", json!({}), json!([])),
        f("explain", "What's going on with one part, in plain words, and what the user can do about it.", json!({ "id": { "type": "string", "description": "The part's id from inventory" } }), json!(["id"])),
        f("status", "How the NVIDIA driver is doing: working, missing, waiting for a restart, blocked by Secure Boot and so on, in plain words, with what can be done about it.", json!({}), json!([])),
        f("propose_install", "Open the NVIDIA driver setup on the user's screen, or with an id the page of one other part, if there's something to install for it. The user reads every step and decides. This never installs anything. The right driver comes from a table, not from you.", json!({ "id": { "type": "string", "description": "The part's id from inventory; leave it out for the NVIDIA driver" } }), json!([])),
        f("safe_graphics_status", "Whether the start list has the Safe Graphics line, the way back from a black screen, and which kernel and driver last worked together.", json!({}), json!([])),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_tool_changes_anything() {
        let s = tool_schema();
        let names: Vec<&str> = s.as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["inventory", "explain", "status", "propose_install", "safe_graphics_status"]);
    }

    #[test]
    fn talks_over_a_socket() {
        let (a, b) = UnixStream::pair().unwrap();
        std::thread::spawn(move || serve(b, &|r| r.reply.send(ok(json!(r.tool))).unwrap()));
        let mut w = a.try_clone().unwrap();
        w.write_all(b"{\"id\":7,\"tool\":\"status\"}\nnonsense\n").unwrap();
        let mut l = BufReader::new(a).lines();
        let v: Value = serde_json::from_str(&l.next().unwrap().unwrap()).unwrap();
        assert_eq!((v["id"].as_i64(), v["result"].as_str()), (Some(7), Some("status")));
        assert!(l.next().unwrap().unwrap().contains("bad JSON"));
    }
}
