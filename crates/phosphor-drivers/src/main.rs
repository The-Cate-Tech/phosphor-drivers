// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The terminal program. Links no GTK, so it still works when the screen has no picture
//! worth the name.

use drivers_core::facts::{Facts, Works};
use drivers_core::judge::{judge, Action};
use drivers_core::text::{tame, when, wrap};
use drivers_core::{demo, plan, state};
use phosphor_drivers::settings::Settings;
use phosphor_drivers::{bus, command, connector, runner, selftest, BYLINE, VERSION};
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\
Sets up the NVIDIA driver, or shows you how, with a way back if the screen stays black.

  phosphor-drivers                      open the window
  phosphor-drivers status               how the graphics driver is doing
  phosphor-drivers list                 the cards and devices in this PC

  phosphor-drivers setup [--no-video]   set up the driver (shows every step, then asks)
  phosphor-drivers how [--no-video]     the same steps, to type yourself
  phosphor-drivers trust                hand the Secure Boot key over again
  phosphor-drivers remove               take the driver out again

  phosphor-drivers safe on|off          the Safe Graphics line in the start list
  phosphor-drivers use-kernel KERNEL    start this kernel from now on
  phosphor-drivers history              what this app changed

  phosphor-drivers link on|off          let Phosphor Local AI read and suggest

  status and list take --json.
  --selftest  --tool-schema  --version  --help";

fn main() -> ExitCode {
    // `phosphor-drivers list | head` should just end.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let mut args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let mut take = |w: &str| args.iter().position(|a| a == w).map(|i| args.remove(i)).is_some();
    let (json, video) = (take("--json"), !take("--no-video"));
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a[..] {
        [] => return window(),
        ["--help" | "-h" | "help"] => {
            println!("{HELP}\n\nPhosphor Drivers {VERSION}. {BYLINE}");
            Ok(0)
        }
        ["--version" | "-V"] => {
            println!("phosphor-drivers {VERSION}");
            Ok(0)
        }
        ["--selftest"] => Ok(selftest::run()),
        ["--tool-schema"] => {
            println!("{:#}", bus::tool_schema());
            Ok(0)
        }
        ["status"] => status(json),
        ["list"] => list(json),
        ["how"] => how(video),
        ["setup"] => setup(video),
        ["trust"] => trust(),
        ["remove"] => remove(),
        ["safe", "on"] => done(runner::safe_graphics(true, tty())),
        ["safe", "off"] => done(runner::safe_graphics(false, tty())),
        ["use-kernel", k] => use_kernel(k),
        ["history"] => history(),
        ["link", w] => link(w),
        ["link"] => {
            println!("Phosphor Link is {}.", if Settings::read().is_ok_and(|s| s.bus) { "on" } else { "off" });
            Ok(0)
        }
        ["call", tool] | ["call", tool, _] => {
            let v = connector::call(tool, a.get(2).copied().unwrap_or(""));
            println!("{v}");
            Ok(i32::from(v["ok"] != true))
        }
        _ => Err("I don't know that. Try: phosphor-drivers --help".into()),
    };
    match r {
        Ok(n) => ExitCode::from(n as u8),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

type Done = Result<i32, String>;

fn window() -> ExitCode {
    use std::os::unix::process::CommandExt;
    if !["/usr/lib64", "/usr/lib"].iter().any(|d| Path::new(d).join("libadwaita-1.so.0").exists()) {
        eprintln!("The window needs GTK, which isn't installed here: sudo dnf install gtk4 libadwaita\nThe terminal has everything too: phosphor-drivers --help");
        return ExitCode::FAILURE;
    }
    let near = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("phosphor-drivers-window"))).filter(|p| p.exists());
    let e = std::process::Command::new(near.unwrap_or_else(|| "/usr/libexec/phosphor-drivers-window".into())).exec();
    eprintln!("The window can't open here ({e}). The terminal has everything too: phosphor-drivers --help");
    ExitCode::FAILURE
}

fn tty() -> bool {
    std::io::stdin().is_terminal()
}
fn columns() -> usize {
    std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()).unwrap_or(80).clamp(40, 100)
}
fn say(t: &str) {
    print!("{}", wrap(t, columns(), ""));
}
fn line(q: &str) -> Result<String, String> {
    print!("{q}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    if std::io::stdin().lock().read_line(&mut s).map_err(|e| e.to_string())? == 0 {
        println!();
        return Err("Stopped.".into());
    }
    Ok(s.trim_end_matches(['\r', '\n']).to_string())
}
/// There is no switch that answers this for you.
fn ask(q: &str) -> Result<(), String> {
    if !tty() {
        return Err("This needs a person at the keyboard to say yes.".into());
    }
    if matches!(line(&format!("{q} [y/N] "))?.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err("Nothing was changed.".into())
    }
}
/// Typed without showing it.
fn hidden(q: &str) -> Result<String, String> {
    unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        let know = libc::tcgetattr(0, &mut t) == 0;
        let old = t;
        t.c_lflag &= !libc::ECHO;
        if know {
            libc::tcsetattr(0, libc::TCSANOW, &t);
        }
        let r = line(q);
        if know {
            libc::tcsetattr(0, libc::TCSANOW, &old);
        }
        println!();
        r
    }
}
fn done(r: Result<runner::Done, String>) -> Done {
    let d = r?;
    say(&d.output);
    Ok(i32::from(!d.worked))
}
fn real() -> Result<(), String> {
    if demo::on() {
        Err("This is the demo, so nothing is changed.".into())
    } else {
        Ok(())
    }
}

fn status(json: bool) -> Done {
    let f = demo::facts();
    let v = judge(&f);
    if json {
        println!(
            "{:#}",
            serde_json::json!({ "verdict": v, "cards": f.cards, "driver": f.running, "kernel": f.kernel, "secure_boot": f.secure_boot, "safe_graphics": f.safe_entry, "last_good": f.last_good })
        );
        return Ok(0);
    }
    println!("{}\n", v.title);
    say(&v.text);
    if !v.hand.is_empty() || !v.actions.is_empty() {
        println!();
    }
    for a in &v.actions {
        let w = match a {
            Action::Setup => "Set it up now",
            Action::How => "Or see how to do it yourself",
            Action::Trust => "Hand the key over again",
            Action::Restart => "Restart",
            Action::UseKernel(_) => "Start the kernel that works",
            Action::Remove => "Take the driver out",
        };
        println!("  {w}:\n      {}", command(a));
    }
    for (w, c) in &v.hand {
        println!("  {w}\n      {c}");
    }
    if let Some(g) = &f.last_good {
        println!("\nLast seen working: driver {} with kernel {}, {}.", tame(&g.driver), tame(&g.kernel), when(g.time));
    }
    Ok(0)
}

fn list(json: bool) -> Done {
    let f = demo::facts();
    if json {
        println!("{:#}", serde_json::json!({ "cards": f.cards, "devices": f.devices }));
        return Ok(0);
    }
    println!("Graphics");
    if f.cards.is_empty() {
        println!("  none found");
    }
    for c in &f.cards {
        let role = c.role(f.cards.len() > 1);
        println!(
            "  {}\n      driver: {}{}",
            tame(&c.name),
            c.driver.as_deref().unwrap_or("none"),
            if role.is_empty() { String::new() } else { format!("; {role}") }
        );
    }
    println!("\nOther devices");
    if f.devices.is_empty() {
        println!("  none found");
    }
    for d in &f.devices {
        println!("  {:<10} {}\n             {}", d.kind, tame(&d.name), words(d.works, d.driver.as_deref()));
        for x in &d.firmware {
            if d.works != Works::Yes {
                println!("             missing file: {}", tame(x));
            }
        }
    }
    Ok(0)
}

fn words(w: Works, driver: Option<&str>) -> String {
    match w {
        Works::Yes => format!("works, with {}", driver.unwrap_or("its driver")),
        Works::NoDriver => "Linux has no driver for it".into(),
        Works::Stuck => format!("{} is there, but the device didn't start", driver.unwrap_or("the driver")),
    }
}

/// The plan if there is something to do, or the reason why not.
fn planned(video: bool) -> Result<(Facts, plan::Plan), String> {
    let f = demo::facts();
    let v = judge(&f);
    if f.route.is_some() || v.actions.is_empty() {
        return Err(format!("{}\n\n{}", v.title, wrap(&v.text, columns(), "").trim_end()));
    }
    let p = plan::plan(&f, video)?;
    Ok((f, p))
}

fn steps(p: &plan::Plan) {
    for (i, s) in p.steps.iter().enumerate() {
        println!("{}. {}", i + 1, s.title);
        print!("{}", wrap(&s.why, columns(), "   "));
        for c in &s.commands {
            println!("\n     {c}");
        }
        if !s.by_you.is_empty() {
            println!();
        }
        for b in &s.by_you {
            print!("{}", wrap(b, columns(), "   "));
        }
        println!();
    }
}

fn intro(f: &Facts, p: &plan::Plan) {
    for c in f.nvidia() {
        println!("{}", tame(&c.name));
    }
    println!();
    p.notes.iter().for_each(|n| say(&format!("{n}\n")));
}

fn licence() {
    say(&format!("The driver is NVIDIA's own software, with NVIDIA's own licence, and not open source apart from the part inside the kernel. Phosphor Drivers doesn't contain it; it comes from ELRepo. By installing it you accept NVIDIA's licence:\n{}\n", plan::LICENCE));
}

fn how(video: bool) -> Done {
    let (f, p) = planned(video)?;
    intro(&f, &p);
    p.blocked.iter().for_each(|b| say(&format!("First: {b}\n")));
    steps(&p);
    licence();
    say("Or let the app do steps 1 to the restart: phosphor-drivers setup");
    Ok(0)
}

fn word() -> Result<String, String> {
    say("Secure Boot is on, so a blue screen asks for a password after the restart. Make one up now, 8 to 16 digits: the blue screen may not know your keyboard layout. You need it once, then never again.");
    loop {
        let a = hidden("Password for the blue screen: ")?;
        let b = hidden("Once more: ")?;
        match runner::word_trouble(&a, &b) {
            Some(t) => println!("{t} Try again."),
            None => {
                if runner::word_risky(&a) {
                    say("Good. It has more than digits in it: on the blue screen, some keys may sit where an American keyboard has them.");
                }
                return Ok(a);
            }
        }
    }
}

fn blue_screen() {
    println!("\nWrite this down or take a picture. After the restart:\n");
    for (i, s) in plan::BLUE_SCREEN.iter().enumerate() {
        print!("{}", wrap(&format!("{}. {s}", i + 1), columns(), "  "));
    }
}

fn setup(video: bool) -> Done {
    let (f, p) = planned(video)?;
    if let Some(b) = p.blocked.first() {
        return Err(b.clone());
    }
    intro(&f, &p);
    steps(&p);
    licence();
    say("The app does everything up to the restart. You restart when it suits you. Long pauses are normal, above all near the end.");
    ask("Do it?")?;
    real()?;
    let w = if p.key { word()? } else { String::new() };
    let d = runner::setup(&p, video, &w, tty(), &|l| println!("{}", l.trim_start_matches("## ")))?;
    println!();
    say(&d.output);
    if d.worked && p.key {
        blue_screen();
    }
    if d.worked {
        println!("\nWhen you're ready: systemctl reboot");
    }
    Ok(i32::from(!d.worked))
}

fn trust() -> Done {
    let f = demo::facts();
    if !judge(&f).actions.contains(&Action::Trust) {
        return Err("There's no key to hand over: either Secure Boot is off, the PC trusts it already, or the driver isn't installed.".into());
    }
    if !tty() {
        return Err("This needs a person at the keyboard.".into());
    }
    real()?;
    let w = word()?;
    done(runner::trust(&w, true))?;
    blue_screen();
    println!("\nWhen you're ready: systemctl reboot");
    Ok(0)
}

fn remove() -> Done {
    let f = demo::facts();
    if !judge(&f).actions.contains(&Action::Remove) {
        return Err("There's no driver here that this app could take out.".into());
    }
    say("This takes NVIDIA's driver out and goes back to the basic one. The desktop keeps working; games, video and AI programs can't use the card any more.");
    ask("Take it out?")?;
    real()?;
    done(runner::remove(tty(), &|l| println!("{}", l.trim_start_matches("## "))))
}

fn use_kernel(k: &str) -> Done {
    let f = demo::facts();
    if !f.kernels.iter().any(|x| x.0 == k) {
        let l: Vec<&str> = f.kernels.iter().map(|k| k.0.as_str()).collect();
        return Err(format!("That kernel isn't installed. These are:\n  {}", l.join("\n  ")));
    }
    real()?;
    done(runner::use_kernel(k, tty()))
}

fn history() -> Done {
    let all = state::journal();
    if all.is_empty() {
        println!("Nothing yet.");
    }
    for e in all.iter().rev().take(50) {
        println!("{}  {} {}{}", when(e.time), e.job, tame(&e.what), if e.worked { "" } else { "  (didn't work)" });
    }
    Ok(0)
}

fn link(w: &str) -> Done {
    let on = match w {
        "on" => true,
        "off" => false,
        _ => return Err("phosphor-drivers link on, or off".into()),
    };
    if on && !tty() {
        return Err("Only a person at the keyboard can switch this on.".into());
    }
    let mut s = Settings::read()?;
    s.bus = on;
    s.save()?;
    say(if on {
        "Phosphor Link is on. Phosphor Local AI can read what's in this PC and put the driver setup on your screen. It can't change anything."
    } else {
        "Phosphor Link is off."
    });
    Ok(0)
}
