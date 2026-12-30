// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Asks for permission and starts the root helper.

use crate::VERSION;
use drivers_core::plan::Plan;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

pub const HELPER: &str = "/usr/libexec/phosphor-drivers-helper";

#[derive(Clone, Debug, Default)]
pub struct Done {
    pub worked: bool,
    pub output: String,
}

fn root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

struct Said {
    code: Option<i32>,
    out: Vec<u8>,
    err: String,
}

fn start(first: &[&str], args: &[String], word: &str, line: &dyn Fn(&str)) -> std::io::Result<Said> {
    let mut words: Vec<&str> = first.to_vec();
    words.push(HELPER);
    words.extend(args.iter().map(String::as_str));
    let mut p = Command::new(words[0]).args(&words[1..]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // The password for the blue screen, never on a command line where others could read it.
    if let Some(mut i) = p.stdin.take() {
        let _ = i.write_all(format!("{word}\n").as_bytes());
    }
    let mut o = p.stdout.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = o.read_to_end(&mut b);
        b
    });
    let mut err = String::new();
    for l in BufReader::new(p.stderr.take().unwrap()).lines().map_while(Result::ok) {
        line(&l);
        err.push_str(&l);
        err.push('\n');
    }
    Ok(Said { code: p.wait()?.code(), out: out.join().unwrap_or_default(), err })
}

/// pkexec says 127 both when permission is refused and when it couldn't ask.
fn refused(err: &str) -> bool {
    err.contains("Not authorized")
}

fn helper(args: &[&str], word: &str, terminal: bool, line: &dyn Fn(&str)) -> Result<Done, String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let args = args.as_slice();
    let again = "Reinstall it: sudo dnf reinstall phosphor-drivers";
    match Command::new(HELPER).arg("version").stdin(Stdio::null()).output() {
        Ok(o) if String::from_utf8_lossy(&o.stdout).trim() == VERSION => {}
        Ok(_) => return Err(format!("The part of Phosphor Drivers that makes changes is from another version. {again}")),
        Err(_) => return Err(format!("The part of Phosphor Drivers that makes changes isn't installed ({HELPER}). {again}")),
    }
    let mut r = if root() { start(&[], args, word, line) } else { start(&["pkexec"], args, word, line) };
    // sudo only steps in when polkit itself is broken. A wrong password is an answer.
    let broken = match &r {
        Err(_) => true,
        Ok(s) => s.code == Some(127) && !refused(&s.err),
    };
    if !root() && terminal && broken {
        eprintln!("The usual way to ask for permission doesn't work here, so sudo asks instead.");
        // sudo writes its question straight to the terminal.
        r = start(&["sudo", "--"], args, word, line);
    }
    let s = r.map_err(|e| format!("Asking for permission didn't work: {e}"))?;
    match s.code {
        Some(0) => {
            let v: serde_json::Value = serde_json::from_slice(&s.out).map_err(|_| "Drivers' helper gave an answer that can't be read.")?;
            Ok(Done { worked: v["worked"].as_bool().unwrap_or(false), output: v["output"].as_str().unwrap_or("").into() })
        }
        Some(126) => Err("You didn't give permission, so nothing was changed.".into()),
        Some(127) if refused(&s.err) => Err("The password wasn't accepted, or this account isn't allowed to do that. Nothing was changed.".into()),
        Some(127) => Err("Permission couldn't be asked for, so nothing was changed.".into()),
        _ => {
            let e = s
                .err
                .lines()
                .rfind(|l| l.starts_with("phosphor-drivers-helper: "))
                .or(s.err.lines().last())
                .unwrap_or("It stopped without saying why");
            let e = e.trim_start_matches("phosphor-drivers-helper: ");
            let mut c = e.trim_end_matches('.').chars();
            Err(c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) + ".")
        }
    }
}

pub fn setup(p: &Plan, video: bool, word: &str, terminal: bool, line: &dyn Fn(&str)) -> Result<Done, String> {
    helper(&["setup", &p.digest(), if video { "video" } else { "no-video" }], word, terminal, line)
}
pub fn trust(word: &str, terminal: bool) -> Result<Done, String> {
    helper(&["trust"], word, terminal, &|_| {})
}
/// What one other part needs. The helper looks up the packages itself.
pub fn part(id: &str, word: &str, terminal: bool, line: &dyn Fn(&str)) -> Result<Done, String> {
    helper(&["part", id], word, terminal, line)
}
pub fn safe_graphics(on: bool, terminal: bool) -> Result<Done, String> {
    helper(&["safe-graphics", if on { "on" } else { "off" }], "", terminal, &|_| {})
}
pub fn remove(terminal: bool, line: &dyn Fn(&str)) -> Result<Done, String> {
    helper(&["remove"], "", terminal, line)
}
pub fn use_kernel(kernel: &str, terminal: bool) -> Result<Done, String> {
    helper(&["use-kernel", kernel], "", terminal, &|_| {})
}

/// Eight digits for the blue screen, so nobody has to make something up.
pub fn new_code() -> String {
    let mut b = [0u8; 64];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        return String::new();
    }
    // 250 and up would make some digits come more often.
    let c: String = b.iter().filter(|x| **x < 250).take(8).map(|x| (b'0' + x % 10) as char).collect();
    if c.len() == 8 {
        c
    } else {
        String::new()
    }
}

/// `4821 9073`: easier to read off a phone.
pub fn grouped(code: &str) -> String {
    if code.len() == 8 && !word_risky(code) {
        format!("{} {}", &code[..4], &code[4..])
    } else {
        code.into()
    }
}

/// Why this can't be the password for the blue screen, if it can't.
pub fn word_trouble(a: &str, b: &str) -> Option<&'static str> {
    if !(8..=16).contains(&a.len()) {
        Some("8 to 16 characters.")
    } else if !a.chars().all(|c| c.is_ascii_graphic()) {
        Some("Only plain letters and digits, no spaces or accents.")
    } else if a != b {
        Some("The two aren't the same.")
    } else {
        None
    }
}

/// Digits are the same on every keyboard. The blue screen may not know yours.
pub fn word_risky(a: &str) -> bool {
    !a.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_is_not_a_breakdown() {
        assert!(refused("Error executing command as another user: Not authorized\n\nThis incident has been reported."));
        assert!(!refused("Error executing command as another user: No authentication agent found."));
    }

    #[test]
    fn a_code_for_the_blue_screen() {
        let (a, b) = (new_code(), new_code());
        assert!(word_trouble(&a, &a).is_none() && !word_risky(&a) && a != b);
        assert_eq!((grouped("48219073"), grouped("abc12345")), ("4821 9073".into(), "abc12345".into()));
    }

    #[test]
    fn words_for_the_blue_screen() {
        assert_eq!(word_trouble("12345678", "12345678"), None);
        assert!(word_trouble("1234567", "1234567").is_some() && word_trouble("12345678", "12345679").is_some());
        assert!(word_trouble("pässword1", "pässword1").is_some());
        assert!(word_risky("abc12345") && !word_risky("20261229"));
    }
}
