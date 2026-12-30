// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The part of Phosphor Drivers that runs as root. It takes the name of one job, checks
//! that it's called for, does it, and writes down what it did. It never takes a command:
//! those are built in drivers-engine (D12).
//!
//! Progress goes to standard error as `@2/5 words`, the result to standard output as JSON.

mod safe;

use drivers_engine::jobs::{self, Job, Line, Record, KEY, STATE_DIR};
use drivers_engine::nvidia::{self, Trust};
use drivers_engine::{Host, Real};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::process::{Command, ExitCode, Stdio};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if args.first().map(String::as_str) == Some("version") {
        println!("{}", drivers_engine::VERSION);
        return ExitCode::SUCCESS;
    }
    match go(&args) {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("phosphor-drivers-helper: {e}");
            ExitCode::FAILURE
        }
    }
}

fn go(args: &[String]) -> Result<serde_json::Value, String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("this part needs administrator rights. Phosphor Drivers starts it when you agree to something".into());
    }
    // Who asked, for the notes. Then nothing of the caller's surroundings is kept.
    let uid = ["PKEXEC_UID", "SUDO_UID"].iter().find_map(|v| std::env::var(v).ok()?.parse().ok()).unwrap_or(0);
    let names: Vec<_> = std::env::vars_os().map(|v| v.0).collect();
    names.into_iter().for_each(|n| std::env::remove_var(n));
    std::env::set_var("PATH", petra_checks::host::PATH);
    std::env::set_var("LC_ALL", "C.UTF-8");
    std::env::set_var("HOME", "/root");
    std::env::set_current_dir("/").map_err(|e| e.to_string())?;
    unsafe {
        libc::umask(0o022);
        // Closing the window or pressing Ctrl+C must not cut a package change in half.
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    let name = args.first().ok_or("which job?")?;
    // Called by the system itself whenever a kernel comes or goes.
    if name == "kernel-changed" {
        return safe::follow(&Real).map(|t| serde_json::json!({ "worked": true, "output": t }));
    }
    let job = Job::parse(name, &args[1..])?;
    let j = Journal::open()?;
    let r = match job {
        Job::InstallNvidia(b) => install(b),
        Job::EnrollKey => enroll(),
        Job::GoBack => go_back(),
        Job::RemoveSafe => safe::remove().map(|t| Did { worked: true, output: t, ..Default::default() }),
    }?;
    let id = j.write(uid, &job, &r)?;
    Ok(serde_json::json!({ "id": id, "worked": r.worked, "output": r.output, "say": r.say }))
}

#[derive(Default)]
struct Did {
    worked: bool,
    output: String,
    say: String,
    commands: Vec<String>,
    added: Vec<String>,
    repo_added: bool,
}

fn tell(n: usize, of: usize, words: &str) {
    let _ = writeln!(std::io::stderr(), "@{n}/{of} {words}");
}

/// One command, its output kept. No time limit: a half-done package change is worse than a slow one.
fn run(argv: &[String], input: Option<&str>) -> Result<(bool, String), String> {
    let mut c = Command::new(&argv[0]);
    c.args(&argv[1..]).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut c = c.spawn().map_err(|e| format!("{}: {e}", argv[0]))?;
    if let (Some(t), Some(mut i)) = (input, c.stdin.take()) {
        let _ = i.write_all(t.as_bytes());
    }
    let mut e = c.stderr.take().unwrap();
    let t = std::thread::spawn(move || {
        let mut v = vec![];
        let _ = e.read_to_end(&mut v);
        v
    });
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    let mut all = o.stdout;
    all.extend(t.join().unwrap_or_default());
    Ok((o.status.success(), String::from_utf8_lossy(&all).into_owned()))
}

fn packages() -> Result<Vec<String>, String> {
    let (ok, t) = run(&["rpm", "-qa", "--qf", "%{NAME}\n"].map(String::from), None)?;
    let v: Vec<String> = t.lines().map(String::from).collect();
    if !ok || v.is_empty() {
        return Err("the list of installed software can't be read".into());
    }
    Ok(v)
}

/// The end of what a command said, where the reason is.
fn tail(t: &str) -> String {
    let l: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    l[l.len().saturating_sub(25)..].join("\n")
}

fn install(b: nvidia::Branch) -> Result<Did, String> {
    let h = &Real;
    if let Some(x) = nvidia::blockers(h, b).first() {
        return Err(x.why.clone());
    }
    let s = nvidia::setup(h);
    let before = packages()?;
    let lines = jobs::install_lines(b, &s);
    let n = lines.len();
    let mut d = Did::default();
    let undo = |d: &mut Did, why: &str| {
        tell(n, n, "That didn't work, so everything is being put back");
        let added: Vec<String> = packages().unwrap_or_default().into_iter().filter(|p| !before.contains(p)).collect();
        let mut clean = true;
        for l in jobs::go_back_lines(&added, !s.repo) {
            match run(&l.argv, None) {
                Ok((ok, t)) => {
                    clean &= ok;
                    d.output.push_str(&tail(&t));
                }
                Err(e) => {
                    clean = false;
                    d.output.push_str(&e);
                }
            }
        }
        let _ = safe::remove();
        d.worked = false;
        d.say = if clean {
            format!("{why} Drivers took it out again, so it's safe to restart.")
        } else {
            format!("{why} Drivers couldn't take all of it out again. Don't restart yet: ask Phosphor Doctor to look first.")
        };
    };
    for (i, l) in lines.iter().enumerate() {
        tell(i + 1, n, &l.words);
        if l.argv.is_empty() {
            // No way back, no driver.
            d.output
                .push_str(&safe::add(h, &s.kernel).map_err(|e| format!("The Safe Graphics entry couldn't be made, so nothing was installed: {e}"))?);
            continue;
        }
        let last = i + 1 == n;
        if last {
            // The package builds the driver itself and stays quiet when that fails.
            let _ = run(&["dkms", "autoinstall", "-k", &s.kernel].map(String::from), None);
        }
        d.commands.push(jobs::quoted(l));
        let (ok, t) = run(&l.argv, None)?;
        d.output.push_str(&tail(&t));
        d.output.push('\n');
        if last && !(ok && t.contains("installed") && h.run(&["modinfo", "-k", &s.kernel, "-n", "nvidia"]).is_ok_and(|o| o.ok())) {
            undo(&mut d, "The driver was downloaded, but it couldn't be built for your kernel.");
            return Ok(d);
        }
        if !ok {
            undo(&mut d, reason(&t));
            return Ok(d);
        }
    }
    d.added = packages()?.into_iter().filter(|p| !before.contains(p)).collect();
    d.repo_added = !s.repo;
    // Added again: NVIDIA's own setup edits every entry in the start menu.
    d.output.push_str(&safe::add(h, &s.kernel)?);
    d.worked = true;
    Ok(d)
}

fn reason(t: &str) -> &'static str {
    let has = |w: &[&str]| w.iter().any(|w| t.contains(w));
    if has(&["Could not resolve host", "Curl error", "Cannot download", "Failed to download"]) {
        "The download didn't work. The internet connection may have dropped, or the server is busy."
    } else if has(&["No space left", "needs at least", "more space needed"]) {
        "There wasn't enough room on the system drive."
    } else if has(&["No match for argument: kernel-devel-matched", "Unable to find a match: kernel-devel-matched"]) {
        "The parts to build for your kernel aren't offered any more, because a newer kernel is out. Install the waiting updates, restart, and try again."
    } else if has(&["GPG", "signature"]) {
        "The download's signature couldn't be checked, so it wasn't installed."
    } else {
        "The software installer reported an error."
    }
}

fn enroll() -> Result<Did, String> {
    if nvidia::secure_boot(&Real) != nvidia::Boot::On {
        return Err("Secure Boot is off, so there's nothing to tell it".into());
    }
    match nvidia::key_trust(&Real) {
        Trust::Known => return Err("Secure Boot already trusts the driver's key".into()),
        Trust::Unknown => return Err("there is no driver key to hand over".into()),
        // Missed or forgotten codes: hand it over again with the new one.
        Trust::No | Trust::Waiting => {}
    }
    let mut code = String::new();
    std::io::stdin().take(64).read_to_string(&mut code).map_err(|e| e.to_string())?;
    let code = code.trim();
    if !(8..=16).contains(&code.len()) || !code.bytes().all(|c| c.is_ascii_digit()) {
        return Err("the code must be 8 to 16 digits".into());
    }
    let import = Line { words: String::new(), argv: ["mokutil", "--import", KEY].map(String::from).into() };
    let (ok, t) = run(&import.argv, Some(&format!("{code}\n{code}\n")))?;
    let worked = ok && nvidia::key_trust(&Real) == Trust::Waiting;
    // Without this the blue screen gives up after ten seconds and the PC starts without the driver.
    let wait: Vec<String> = ["mokutil", "--timeout", "-1"].map(String::from).into();
    let waits = worked && run(&wait, None).is_ok_and(|r| r.0);
    Ok(Did {
        worked,
        say: if worked { String::new() } else { "Secure Boot didn't take the key.".into() },
        output: t.replace(code, "[code]"),
        commands: if waits { vec![jobs::quoted(&import), wait.join(" ")] } else { vec![jobs::quoted(&import)] },
        ..Default::default()
    })
}

fn go_back() -> Result<Did, String> {
    let all = jobs::journal(&Real);
    let r = jobs::last_install(&all).ok_or("Drivers hasn't installed anything that could be taken out")?;
    let have = packages()?;
    // Updates since then may have brought new pieces of the same driver.
    let mut names: Vec<String> = have.iter().filter(|p| jobs::is_driver_package(p) && (r.added.contains(p) || r.repo_added)).cloned().collect();
    names.sort();
    let lines = jobs::go_back_lines(&names, r.repo_added);
    let mut d = Did { worked: true, ..Default::default() };
    for (i, l) in lines.iter().enumerate() {
        tell(i + 1, lines.len(), &l.words);
        d.commands.push(jobs::quoted(l));
        let (ok, t) = run(&l.argv, None)?;
        d.output.push_str(&tail(&t));
        d.output.push('\n');
        if !ok {
            d.worked = false;
            d.say = "The software installer reported an error, so the driver may still be there.".into();
            return Ok(d);
        }
    }
    d.output.push_str(&safe::remove()?);
    Ok(d)
}

/// Root's own notes. Everyone may read them, only root writes them.
struct Journal {
    _lock: File,
}

impl Journal {
    fn open() -> Result<Journal, String> {
        let _ = DirBuilder::new().mode(0o755).create(STATE_DIR);
        let lock =
            OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(format!("{STATE_DIR}/lock"));
        let lock = lock.map_err(|e| format!("{STATE_DIR} can't be written to: {e}"))?;
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("Drivers is still busy with something else. Wait for it to finish".into());
        }
        Ok(Journal { _lock: lock })
    }

    fn write(&self, uid: u32, job: &Job, d: &Did) -> Result<String, String> {
        let next = jobs::journal(&Real).iter().filter_map(|r| r.id.strip_prefix('S')?.parse::<u64>().ok()).max().unwrap_or(0) + 1;
        let r = Record {
            id: format!("S{next}"),
            time: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            uid,
            job: job.name().into(),
            args: job.args(),
            commands: d.commands.clone(),
            worked: d.worked,
            added: d.added.clone(),
            repo_added: d.repo_added,
            kernel: nvidia::setup(&Real).kernel,
        };
        let line = serde_json::to_string(&r).map_err(|e| e.to_string())? + "\n";
        let f = OpenOptions::new().create(true).append(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(format!("{STATE_DIR}/journal.jsonl"));
        if let Err(e) = f.and_then(|mut f| f.write_all(line.as_bytes()).and_then(|_| f.sync_all())) {
            eprintln!("phosphor-drivers-helper: it was done, but couldn't be written down for going back: {e}");
            return Ok(String::new());
        }
        Ok(r.id)
    }
}

#[cfg(test)]
mod tests {
    use drivers_engine::jobs::ROOT_JOBS;

    #[test]
    fn every_job_has_its_own_permission() {
        let p = include_str!("../../../data/io.github.the_cate_tech.PhosphorDrivers.policy");
        for j in ROOT_JOBS {
            assert!(p.contains(&format!("<action id=\"io.github.the_cate_tech.PhosphorDrivers.{j}\">")), "{j}");
            assert!(p.contains(&format!("exec.argv1\">{j}<")), "{j}");
        }
        assert_eq!(p.matches("<action id=").count(), ROOT_JOBS.len());
        assert!(!p.contains(">yes<") && !p.contains("_keep"), "nothing runs as root without a password, every time");
    }

    #[test]
    fn reasons() {
        assert!(super::reason("Error: Curl error (6)").contains("internet"));
        assert!(super::reason("Unable to find a match: kernel-devel-matched-6.12").contains("restart"));
    }
}
