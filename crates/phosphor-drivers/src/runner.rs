// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Starts the helper for something a person agreed to, and passes on how far it is.

use drivers_engine::Job;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

pub const HELPER: &str = "/usr/libexec/phosphor-drivers-helper";

#[derive(Clone, Debug, Default)]
pub struct Done {
    pub worked: bool,
    /// For the person, when it didn't work.
    pub say: String,
    pub output: String,
    pub id: String,
}

/// pkexec says 127 both when permission is refused and when it couldn't ask.
fn refused(err: &str) -> bool {
    err.contains("Not authorized")
}

pub fn run(job: &Job, code: Option<&str>, terminal: bool, step: &(dyn Fn(&str) + Sync)) -> Result<Done, String> {
    match Command::new(HELPER).arg("version").stdin(Stdio::null()).output() {
        Ok(o) if String::from_utf8_lossy(&o.stdout).trim() == drivers_engine::VERSION => {}
        Ok(_) => {
            return Err("The part of Drivers that makes changes is from another version. Reinstall it: sudo dnf reinstall phosphor-drivers".into())
        }
        Err(_) => {
            return Err(format!(
                "The part of Drivers that makes changes isn't installed ({HELPER}). Reinstall it: sudo dnf reinstall phosphor-drivers"
            ))
        }
    }
    let start = |first: &[&str]| -> Result<(Option<i32>, Vec<u8>, String), String> {
        let mut c = Command::new(first.first().copied().unwrap_or(HELPER));
        if !first.is_empty() {
            c.args(&first[1..]).arg(HELPER);
        }
        c.arg(job.name()).args(job.args()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // On a terminal polkit and sudo ask right there, through /dev/tty.
        c.stdin(Stdio::piped());
        let mut c = c.spawn().map_err(|e| e.to_string())?;
        let mut i = c.stdin.take().unwrap();
        let _ = i.write_all(code.unwrap_or("").as_bytes());
        drop(i);
        let mut out = c.stdout.take().unwrap();
        let r = std::thread::spawn(move || {
            let mut v = vec![];
            let _ = out.read_to_end(&mut v);
            v
        });
        let mut err = String::new();
        for l in BufReader::new(c.stderr.take().unwrap()).lines().map_while(Result::ok) {
            match l.strip_prefix('@') {
                Some(s) => step(s),
                None => {
                    err.push_str(&l);
                    err.push('\n');
                }
            }
        }
        let code = c.wait().map_err(|e| e.to_string())?.code();
        Ok((code, r.join().unwrap_or_default(), err))
    };
    let root = unsafe { libc::geteuid() == 0 };
    let mut o = start(if root { &[] } else { &["pkexec"] });
    // On a text console polkit often has nobody to ask with. A "no" is an answer, though,
    // and sudo must not get a second chance at it.
    let broken = match &o {
        Err(_) => true,
        Ok((c, _, e)) => *c == Some(127) && !refused(e),
    };
    if !root && terminal && broken {
        eprintln!("The usual way to ask for permission doesn't work here, so sudo asks instead.");
        o = start(&["sudo", "--"]);
    }
    let (status, out, err) = o.map_err(|e| format!("Asking for permission didn't work: {e}"))?;
    match status {
        Some(0) => {
            let v: serde_json::Value = serde_json::from_slice(&out).map_err(|_| "Drivers' helper gave an answer that can't be read".to_string())?;
            let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
            Ok(Done { worked: v["worked"].as_bool().unwrap_or(false), say: s("say"), output: s("output"), id: s("id") })
        }
        Some(126) => Err("You didn't give permission, so nothing was changed.".into()),
        Some(127) if refused(&err) => Err("The password wasn't accepted, or this account isn't allowed to do that. Nothing was changed.".into()),
        Some(127) => Err("Permission couldn't be asked for, so nothing was changed. In a terminal it works too: phosphor-drivers".into()),
        _ => {
            let l = err.trim().lines().last().unwrap_or("It stopped without saying why").trim_start_matches("phosphor-drivers-helper: ").to_string();
            let mut c = l.chars();
            Err(c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(l))
        }
    }
}
