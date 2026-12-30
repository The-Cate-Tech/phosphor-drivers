// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The terminal side. Works without a desktop, over SSH, and on the text console of a PC
//! whose screen stays black.

use drivers_engine::jobs::{go_back_lines, install_lines, journal, last_install, quoted, Line};
use drivers_engine::nvidia::{secure_boot, setup, verdict, Boot, Verdict};
use drivers_engine::scan::{cut_off, PHONE};
use drivers_engine::{scan, Device, Host, Job, Real, Scan, State};
use phosphor_drivers::text::tame;
use phosphor_drivers::{
    bus, connector, demo, new_code, open_window, pending, phone_text, report, runner, selftest, settings::Settings, window, BYLINE, VERSION,
};
use std::io::{IsTerminal, Write};

const HELP: &str = "Phosphor Drivers finds the parts of this PC that need a driver, and guides you to it.

  phosphor-drivers                 open the window; without a desktop, the same as scan
  phosphor-drivers scan            what needs you, what could be better, what won't work
  phosphor-drivers scan --all      the parts that work, too
  phosphor-drivers scan --json     the same for other programs
  phosphor-drivers explain ID      one part: what it rests on and what to do
  phosphor-drivers fix ID          do one of Drivers' own fixes. Shows every step and asks first
  phosphor-drivers go-back         take the NVIDIA driver out again, also from a black screen
  phosphor-drivers phone           get online with a phone and a USB cable
  phosphor-drivers history         what Drivers changed
  phosphor-drivers report          for asking for help; your names and addresses are taken out
  phosphor-drivers link on|off     let Phosphor Local AI look, and ask for a fix
  phosphor-drivers --selftest | --tool-schema | --version | --help";

fn main() {
    // `phosphor-drivers scan | head` is no mistake.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let a: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    std::process::exit(match a.as_slice() {
        [] => match open_window() {
            Some(mut c) => c.wait().ok().and_then(|s| s.code()).unwrap_or(1),
            None => show(false),
        },
        ["--after-restart"] => after_restart(),
        ["scan"] => show(false),
        ["scan", "--all"] => show(true),
        ["scan", "--json"] => {
            println!("{}", serde_json::to_string_pretty(&look()).unwrap_or_default());
            0
        }
        ["explain", id] => explain(id),
        ["fix", id] => fix(id),
        ["go-back"] => fix("nvidia-go-back"),
        ["phone"] => {
            PHONE.iter().enumerate().for_each(|(i, s)| println!("{}. {s}", i + 1));
            0
        }
        ["blue-screen"] => {
            println!("{}", phone_text());
            0
        }
        ["history"] => history(),
        ["report"] => {
            print!("{}", report::write(&Real, &look()));
            0
        }
        ["link", w @ ("on" | "off")] => link(*w == "on"),
        ["call", tool] => call(tool, "{}"),
        ["call", tool, args] => call(tool, args),
        ["--selftest"] => selftest::run(),
        ["--tool-schema"] => {
            println!("{}", serde_json::to_string_pretty(&bus::tool_schema()).unwrap_or_default());
            0
        }
        ["--version" | "-V"] => {
            println!("Phosphor Drivers {VERSION}\n{BYLINE}");
            0
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            0
        }
        _ => {
            eprintln!("Drivers doesn't know that. Try: phosphor-drivers --help");
            2
        }
    });
}

fn look() -> Scan {
    demo::on().map_or_else(|| scan(&Real), demo::scan)
}

fn paint(s: State) -> String {
    let w = s.words().to_uppercase();
    if !std::io::stdout().is_terminal() || std::env::var_os("NO_COLOR").is_some() {
        return w;
    }
    let c = match s {
        State::Needs => "33;1",
        State::Better => "36",
        State::Working => "32",
        _ => "2",
    };
    format!("\x1b[{c}m{w}\x1b[0m")
}

fn wrap(t: &str, by: &str) {
    print!("{}", phosphor_drivers::text::wrap(t, 78, by));
}

fn part(d: &Device) {
    println!("{}  {}", paint(d.state), d.title);
    println!("  {}", tame(&d.model));
    wrap(&tame(&d.answer), "  ");
    for s in &d.steps {
        println!();
        wrap(&tame(&s.why), "  ");
        if !s.command.is_empty() {
            println!("      {}", tame(&s.command));
        }
    }
    for f in &d.fixes {
        println!("\n  {}:\n      phosphor-drivers fix {}", f.title.trim_end_matches('\u{2026}'), f.id);
    }
    if let Some(a) = &d.app {
        println!("\n  Goes on in: {a}");
    }
}

fn show(all: bool) -> i32 {
    let s = look();
    println!("{}\n", s.headline());
    for d in s.devices.iter().filter(|d| all || d.state != State::Working) {
        part(d);
        println!("  ({})\n", d.id);
    }
    let fine = s.count(State::Working);
    if !all && fine > 0 {
        println!("{fine} other part{} working. To see them: phosphor-drivers scan --all", if fine == 1 { " is" } else { "s are" });
    }
    if cut_off(&s) {
        println!("\nNo internet? A phone and a USB cable are enough: phosphor-drivers phone");
    }
    s.blind.iter().for_each(|b| println!("Couldn't look: {b}"));
    i32::from(s.needs() > 0)
}

fn explain(id: &str) -> i32 {
    let s = look();
    let Some(d) = s.devices.iter().find(|d| d.id == id) else {
        eprintln!("No part is called {id}. To see them all: phosphor-drivers scan --all");
        return 2;
    };
    part(d);
    println!("\n  What this rests on:");
    d.evidence.iter().for_each(|e| println!("  - {}", tame(e)));
    0
}

fn plan(lines: &[Line]) {
    for (i, l) in lines.iter().enumerate() {
        println!("  {}. {}", i + 1, l.words);
        if !l.argv.is_empty() {
            println!("       {}", quoted(l));
        }
    }
}

fn yes(q: &str) -> bool {
    print!("\n{q} Type yes to go on: ");
    let _ = std::io::stdout().flush();
    let mut t = String::new();
    std::io::stdin().read_line(&mut t).is_ok() && t.trim().eq_ignore_ascii_case("yes")
}

fn fix(id: &str) -> i32 {
    let h: &dyn Host = &Real;
    let Some(job) = Job::from_fix(id) else {
        eprintln!("Drivers has no fix called {id}. To see what it offers: phosphor-drivers scan");
        return 2;
    };
    // Going back must work even when the rest can't be read any more.
    let back = job == Job::GoBack && last_install(&journal(h)).is_some();
    if !back && job != Job::RemoveSafe {
        if let Err(e) = connector::offered(&scan(h), id) {
            eprintln!(
                "{}",
                e.replace("Use scan to see how things are", "To see how things are: phosphor-drivers scan")
                    .replace("Use explain to see which ones there are", "")
            );
            return 1;
        }
    }
    let mut code = None;
    match job {
        Job::InstallNvidia(b) => {
            println!("Drivers will do this, in this order:\n");
            plan(&install_lines(b, &setup(h)));
            println!();
            wrap("NVIDIA's driver is free to use but isn't open source in all its parts; NVIDIA's license applies to it. The download is about 400 MB, and the whole thing can take 15 minutes. If a step fails, Drivers takes the driver out again.", "");
        }
        Job::EnrollKey => {
            let c = match new_code() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            println!("Your code is:  {} {}\n", &c[..4], &c[4..]);
            println!("Write it down. After the restart a blue screen asks for it. It's used once.\n");
            println!("{}", phone_text());
            println!("\nDrivers will run:\n  mokutil --import {}\n  mokutil --timeout -1", drivers_engine::jobs::KEY);
            code = Some(c);
        }
        Job::GoBack => {
            let all = journal(h);
            let Some(r) = last_install(&all) else {
                eprintln!("Drivers hasn't installed anything that could be taken out.");
                return 1;
            };
            println!("Drivers will do this:\n");
            plan(&go_back_lines(&r.added, r.repo_added));
            println!("  And take Safe Graphics out of the start menu again.");
        }
        Job::RemoveSafe => println!("Drivers will take the Safe Graphics entry out of the start menu. A black screen then has no easy way out."),
    }
    if !yes("Do it?") {
        println!("Nothing was changed.");
        return 1;
    }
    match runner::run(&job, code.as_deref(), true, &|s| println!("  {s}")) {
        Err(e) => {
            eprintln!("{e}");
            1
        }
        Ok(d) if !d.worked => {
            eprintln!("\n{}\n\nThe last lines:\n{}", if d.say.is_empty() { "That didn't work." } else { &d.say }, tame_all(&d.output));
            1
        }
        Ok(_) => {
            match job {
                Job::InstallNvidia(_) => {
                    pending::set(id);
                    if secure_boot(h) == Boot::On && scan(h).devices.iter().any(|d| d.fixes.iter().any(|f| f.id == "nvidia-enroll-key")) {
                        println!("\nThe driver is in. One thing is left before the restart, because Secure Boot is on:\n  phosphor-drivers fix nvidia-enroll-key");
                    } else {
                        println!("\nThe driver is in. Save your work, then restart:\n  systemctl reboot");
                    }
                    println!("\nIf the screen stays black after that: start the PC again and choose Safe Graphics in the start menu.");
                }
                Job::EnrollKey => {
                    pending::set(id);
                    println!("\nDone. Save your work, then restart:\n  systemctl reboot");
                }
                Job::GoBack => {
                    pending::clear();
                    println!("\nThe driver is out. Restart to use the basic one again:\n  systemctl reboot");
                }
                Job::RemoveSafe => println!("\nDone."),
            }
            0
        }
    }
}

fn tame_all(t: &str) -> String {
    t.lines().rev().take(12).map(tame).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
}

fn after_restart() -> i32 {
    let Some(p) = pending::get() else {
        pending::clear();
        return 0;
    };
    if window().is_some() {
        return open_window().and_then(|mut c| c.wait().ok()).and_then(|s| s.code()).unwrap_or(1);
    }
    match verdict(&Real, &p.boot) {
        Verdict::NotYet => println!("The PC hasn't been restarted yet."),
        Verdict::Worked(v) => {
            pending::clear();
            println!("It worked. NVIDIA's driver {v} is running.");
        }
        Verdict::Gone => pending::clear(),
        _ => return show(false),
    }
    0
}

fn history() -> i32 {
    let all = journal(&Real);
    if all.is_empty() {
        println!("Drivers hasn't changed anything on this PC.");
    }
    for r in &all {
        println!(
            "{}  {}  {} {}{}",
            r.id,
            phosphor_drivers::text::when(r.time),
            r.job,
            r.args.join(" "),
            if r.worked { "" } else { "  (didn't work)" }
        );
        r.commands.iter().for_each(|c| println!("      {}", tame(c)));
    }
    if last_install(&all).is_some() {
        println!("\nTo take the driver out again: phosphor-drivers go-back");
    }
    0
}

fn link(on: bool) -> i32 {
    // A program must not be able to let itself in.
    if on && !std::io::stdin().is_terminal() {
        eprintln!("Only a person can switch this on: in a terminal, or in Drivers' window under Settings.");
        return 1;
    }
    let mut s = Settings::load();
    s.bus = on;
    s.save();
    println!(
        "{}",
        if on {
            "Phosphor Link is on. Local AI can look, and ask for a fix. Nothing runs until you agree in Drivers' window."
        } else {
            "Phosphor Link is off."
        }
    );
    0
}

fn call(tool: &str, args: &str) -> i32 {
    let a = match serde_json::from_str(args) {
        Ok(v) => connector::call(tool, v),
        Err(e) => bus::err(format!("The arguments aren't JSON: {e}")),
    };
    println!("{a}");
    i32::from(a["ok"] != true)
}
