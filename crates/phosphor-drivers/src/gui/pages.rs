// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! One decision per page: the part, the plan, the wait, the code, and how it went.

use crate::window::{column, key, text, Window};
use crate::work;
use adw::prelude::*;
use drivers_engine::jobs::{go_back_lines, install_lines, journal, last_install, quoted, Line, KEY};
use drivers_engine::nvidia::{self, Branch, Trust, Verdict};
use drivers_engine::{Device, Job, Real, Step};
use gtk::glib;
use phosphor_drivers::text::tame;
use phosphor_drivers::{bus, demo, new_code, pending, phone_text, runner, BLUE_SCREEN};
use serde_json::json;
use std::rc::Rc;

fn button(label: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::builder().label(label).halign(gtk::Align::Start).build();
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| b.add_css_class(c));
    b
}

fn command(w: &Rc<Window>, c: &str) -> gtk::Box {
    let b = gtk::Box::builder().spacing(8).build();
    b.add_css_class("block");
    let l = text(c, "code command");
    l.set_selectable(true);
    l.set_hexpand(true);
    b.append(&l);
    let copy = gtk::Button::builder().icon_name("edit-copy-symbolic").tooltip_text("Copy").valign(gtk::Align::Start).build();
    copy.add_css_class("flat");
    let (w, c) = (w.clone(), c.to_string());
    copy.connect_clicked(move |_| w.copy(&c));
    b.append(&copy);
    b
}

fn steps(w: &Rc<Window>, b: &gtk::Box, all: &[Step]) {
    for (i, s) in all.iter().enumerate() {
        let n = if all.len() > 1 { format!("{}. ", i + 1) } else { String::new() };
        b.append(&text(&format!("{n}{}", tame(&s.why)), ""));
        if s.command == "systemctl reboot" {
            b.append(&restart(w, "suggested-action"));
        } else if !s.command.is_empty() {
            b.append(&command(w, &s.command));
        }
    }
}

fn restart(w: &Rc<Window>, class: &str) -> gtk::Button {
    let r = button("Restart\u{2026}", class);
    let w = w.clone();
    r.connect_clicked(move |_| {
        let d = adw::AlertDialog::new(Some("Restart now?"), Some("Save your work in other programs first. They will be closed."));
        d.add_response("no", "Not yet");
        d.add_response("go", "Restart");
        d.set_response_appearance("go", adw::ResponseAppearance::Suggested);
        d.set_close_response("no");
        let w1 = w.clone();
        d.connect_response(Some("go"), move |_, _| {
            if demo::on().is_none() && std::process::Command::new("systemctl").arg("reboot").spawn().is_err() {
                w1.say("Restarting didn't work from here. Use the menu at the top right of the screen.");
            }
        });
        d.present(Some(&w.win));
    });
    r
}

/// Another app that takes over. Offered only if it's installed.
fn other(w: &Rc<Window>, b: &gtk::Box, app: &str) {
    let (name, word) = match app {
        "phosphor-doctor" => ("Phosphor Doctor", "Open Phosphor Doctor"),
        "phosphor-scan" => ("Phosphor Scan", "Open Phosphor Scan"),
        _ => ("GNOME Software", "Open Software"),
    };
    if glib::find_program_in_path(app).is_none() {
        b.append(&text(&format!("{name} isn't installed. You can find it in GNOME Software."), "dim-label"));
        return;
    }
    let o = button(word, "");
    let (w, app) = (w.clone(), app.to_string());
    o.connect_clicked(move |_| {
        let mut c = std::process::Command::new(&app);
        if app == "gnome-software" {
            c.arg("--mode=updates");
        }
        if c.spawn().is_err() {
            w.say("It didn't start.");
        }
    });
    b.append(&o);
}

pub fn device(w: &Rc<Window>, d: &Device) {
    let (page, b) = column();
    b.append(&text(&d.state.words().to_uppercase(), &format!("state {}", key(d.state))));
    b.append(&text(&tame(&d.model), "big"));
    b.append(&text(&tame(&d.answer), ""));
    for (i, f) in d.fixes.iter().enumerate() {
        let g = button(&f.title, if i == 0 && f.id != "nvidia-go-back" { "suggested-action pill" } else { "" });
        let (w, id) = (w.clone(), f.id.clone());
        g.connect_clicked(move |_| {
            if let Some(j) = Job::from_fix(&id) {
                ask(&w, j, &id, false);
            }
        });
        b.append(&g);
    }
    steps(w, &b, &d.steps);
    if let Some(a) = &d.app {
        other(w, &b, a);
    }
    let e = gtk::Expander::builder().label("Details").margin_top(10).build();
    let t = text(&format!("{}\nid: {}", d.evidence.iter().map(|l| tame(l)).collect::<Vec<_>>().join("\n"), d.id), "code block");
    t.set_selectable(true);
    t.set_margin_top(8);
    e.set_child(Some(&t));
    b.append(&e);
    w.push(&d.title, &page, true);
}

fn plan(b: &gtk::Box, lines: &[Line]) {
    for (i, l) in lines.iter().enumerate() {
        b.append(&text(&format!("{}. {}", i + 1, l.words), ""));
    }
    let c: Vec<String> = lines.iter().filter(|l| !l.argv.is_empty()).map(quoted).collect();
    if !c.is_empty() {
        let e = gtk::Expander::builder().label("The exact commands").build();
        let t = text(&c.join("\n"), "code block command");
        t.set_selectable(true);
        t.set_margin_top(8);
        e.set_child(Some(&t));
        b.append(&e);
    }
}

/// What will happen, before it happens. The only way to any change.
pub fn ask(w: &Rc<Window>, job: Job, fix: &str, from_ai: bool) {
    if job == Job::EnrollKey {
        return code(w);
    }
    let (page, b) = column();
    if from_ai {
        b.append(&text("Phosphor Local AI asks for this. It's one of Drivers' own fixes, and nothing happens unless you agree.", "before"));
    }
    let (title, go) = match job {
        Job::InstallNvidia(branch) => {
            let real = demo::pc(demo::Which::Fresh);
            let s = if demo::on().is_some() { nvidia::setup(&real) } else { nvidia::setup(&Real) };
            b.append(&text("Here's what happens", "big"));
            plan(&b, &install_lines(branch, &s));
            b.append(&text("GOOD TO KNOW", "section"));
            for t in [
                "It can take 15 minutes. You can keep using your PC, but leave this window open and a laptop plugged in.",
                "About 400 MB is downloaded.",
                "If a step fails, Drivers takes the driver out again by itself.",
                "If your screen stays black after the restart: hold the power button until the PC is off, start it, and choose Safe Graphics at the bottom of the start menu. If no menu shows, tap Esc while it starts.",
                "NVIDIA's driver is free to use, but not all of it is open source. NVIDIA's own license applies to it.",
            ] {
                b.append(&text(&format!("\u{2022}  {t}"), ""));
            }
            if branch == Branch::Held580 {
                b.append(&text("\u{2022}  NVIDIA still sends fixes for version 580, but it won't get new features.", ""));
            }
            ("Install NVIDIA's driver", "Install")
        }
        Job::GoBack => {
            let all = journal(&Real);
            b.append(&text("Go back to how it was", "big"));
            b.append(&text("NVIDIA's driver comes out, and the basic one that came with Rocky takes over again after a restart. Your files and programs aren't touched.", ""));
            if let Some(r) = last_install(&all) {
                plan(&b, &go_back_lines(&r.added, r.repo_added));
            }
            ("Go back", "Go back")
        }
        _ => {
            b.append(&text("Take Safe Graphics out of the start menu", "big"));
            b.append(&text("Without it, a black screen has no easy way out. It takes no room to speak of, so it's best left in.", ""));
            ("Safe Graphics", "Take it out")
        }
    };
    let bar = gtk::Box::builder().spacing(10).margin_top(8).build();
    let g = button(go, "suggested-action pill");
    let n = button("Not now", "pill");
    bar.append(&g);
    bar.append(&n);
    b.append(&bar);
    let w1 = w.clone();
    n.connect_clicked(move |_| {
        w1.nav.pop();
    });
    let (w1, fix) = (w.clone(), fix.to_string());
    g.connect_clicked(move |_| start(&w1, job, &fix, None));
    w.push(title, &page, true);
}

fn start(w: &Rc<Window>, job: Job, fix: &str, code: Option<String>) {
    if w.changing.get() {
        return;
    }
    if demo::on().is_some() {
        w.say("This is a made-up PC, so nothing is changed.");
        return;
    }
    w.changing.set(true);
    let bar = gtk::ProgressBar::builder().width_request(300).halign(gtk::Align::Center).build();
    let b = gtk::Box::new(gtk::Orientation::Vertical, 14);
    b.append(&bar);
    let small = text("Waiting for your password\u{2026}", "dim-label");
    small.set_halign(gtk::Align::Center);
    small.set_justify(gtk::Justification::Center);
    b.append(&small);
    let s = adw::StatusPage::builder()
        .icon_name(phosphor_drivers::APP_ID)
        .title("Working\u{2026}")
        .description("Please leave this window open and the PC switched on.")
        .child(&b)
        .build();
    w.push("Working", &s, false);
    let pulse = glib::timeout_add_local(std::time::Duration::from_millis(220), {
        let bar = bar.downgrade();
        move || {
            if let Some(b) = bar.upgrade() {
                b.pulse();
            }
            glib::ControlFlow::Continue
        }
    });
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let words = glib::timeout_add_local(std::time::Duration::from_millis(250), move || {
        while let Ok(s) = rx.try_recv() {
            let (n, t) = s.split_once(' ').unwrap_or(("", &s));
            small.set_label(&format!("Step {}: {t}", n.replace('/', " of ")));
        }
        glib::ControlFlow::Continue
    });
    let tx = std::sync::Mutex::new(tx);
    let (w1, fix) = (w.clone(), fix.to_string());
    work(
        move || {
            let r = runner::run(&job, code.as_deref(), false, &|s| drop(tx.lock().map(|t| t.send(s.to_string()))));
            let boot = nvidia::secure_boot(&Real) == nvidia::Boot::On && nvidia::key_trust(&Real) == Trust::No;
            (r, boot)
        },
        move |(r, needs_key)| {
            pulse.remove();
            words.remove();
            w1.changing.set(false);
            match r {
                Err(e) => {
                    w1.reply(bus::err(&e));
                    w1.nav.pop();
                    w1.say(&e);
                }
                Ok(d) if !d.worked => {
                    w1.reply(bus::ok(json!({ "ran": true, "worked": false, "say": d.say })));
                    failed(&w1, &d);
                }
                Ok(_) => {
                    w1.reply(bus::ok(json!({ "ran": true, "worked": true, "say": "It's done. The user has to restart the PC." })));
                    match job {
                        Job::InstallNvidia(_) if needs_key => {
                            pending::set(&fix);
                            self::code(&w1);
                        }
                        Job::InstallNvidia(_) | Job::EnrollKey => {
                            pending::set(&fix);
                            ready(&w1, job == Job::EnrollKey);
                        }
                        Job::GoBack => {
                            pending::clear();
                            back(&w1);
                        }
                        Job::RemoveSafe => {
                            w1.look();
                            w1.say("Safe Graphics is out of the start menu.");
                        }
                    }
                }
            }
        },
    );
}

fn home_button(w: &Rc<Window>, label: &str) -> gtk::Button {
    let h = button(label, "");
    let w = w.clone();
    h.connect_clicked(move |_| w.look());
    h
}

fn failed(w: &Rc<Window>, d: &runner::Done) {
    let (page, b) = column();
    b.append(&text("That didn't work", "big"));
    b.append(&text(if d.say.is_empty() { "The installer reported an error." } else { &d.say }, ""));
    b.append(&text("The report under the menu has everything someone needs to help you, without your name in it.", ""));
    let e = gtk::Expander::builder().label("What the installer said").build();
    let last: Vec<String> = d.output.lines().rev().take(30).map(tame).collect();
    let t = text(&last.into_iter().rev().collect::<Vec<_>>().join("\n"), "code block");
    t.set_selectable(true);
    e.set_child(Some(&t));
    b.append(&e);
    b.append(&home_button(w, "Back to the list"));
    w.push("It didn't work", &page, false);
}

/// The steps as a picture for the phone's camera. Plain text, so it works without internet.
fn qr(t: &str) -> Option<gtk::Picture> {
    let q = qrcodegen::QrCode::encode_text(t, qrcodegen::QrCodeEcc::Low).ok()?;
    let (n, scale) = (q.size(), 3);
    let side = ((n + 8) * scale) as usize;
    let mut px = vec![255u8; side * side * 3];
    for y in 0..side {
        for x in 0..side {
            if q.get_module(x as i32 / scale - 4, y as i32 / scale - 4) {
                px[(y * side + x) * 3..][..3].fill(0);
            }
        }
    }
    let tex = gtk::gdk::MemoryTexture::new(side as i32, side as i32, gtk::gdk::MemoryFormat::R8g8b8, &glib::Bytes::from_owned(px), side * 3);
    let p = gtk::Picture::builder()
        .paintable(&tex)
        .can_shrink(true)
        .width_request(side as i32)
        .height_request(side as i32)
        .halign(gtk::Align::Center)
        .content_fit(gtk::ContentFit::Contain)
        .build();
    p.update_property(&[gtk::accessible::Property::Label("Code for your phone's camera with the steps written on this page")]);
    Some(p)
}

/// Secure Boot: the code to write down, and the steps for the blue screen.
pub fn code(w: &Rc<Window>) {
    let c = match new_code() {
        Ok(c) if demo::on().is_some() => {
            drop(c);
            "20461837".to_string()
        }
        Ok(c) => c,
        Err(e) => return w.say(&e),
    };
    let (page, b) = column();
    b.append(&text("One more thing: Secure Boot", "big"));
    b.append(&text("Your PC only starts software it has been told to trust. You tell it about the new driver once, on a blue screen that appears after the restart.", ""));
    b.append(&text("1. WRITE THIS CODE DOWN", "section"));
    let s = text(&format!("{} {}", &c[..4], &c[4..]), "secret");
    b.append(&s);
    b.append(&text("The blue screen asks for it. It's used once, so it doesn't matter if you lose the note afterwards.", "dim-label"));
    b.append(&text("2. TAKE THE STEPS WITH YOU", "section"));
    b.append(&text("This window is gone while the blue screen is there. Point your phone's camera at the picture to keep these steps on it. Your code isn't in the picture.", ""));
    let row = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(2)
        .min_children_per_line(1)
        .column_spacing(18)
        .row_spacing(12)
        .homogeneous(false)
        .build();
    if let Some(p) = qr(&phone_text()) {
        row.insert(&p, -1);
    }
    let l = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).width_request(250).build();
    BLUE_SCREEN.iter().enumerate().for_each(|(i, s)| l.append(&text(&format!("{}. {s}", i + 1), "")));
    row.insert(&l, -1);
    b.append(&row);
    let ok = gtk::CheckButton::with_label("I wrote the code down");
    b.append(&ok);
    let go = button("Hand the key over", "suggested-action pill");
    go.set_sensitive(false);
    ok.bind_property("active", &go, "sensitive").build();
    b.append(&go);
    let e = gtk::Expander::builder().label("The exact commands").build();
    e.set_child(Some(&text(&format!("mokutil --import {KEY}\nmokutil --timeout -1"), "code block command")));
    b.append(&e);
    let w1 = w.clone();
    go.connect_clicked(move |_| start(&w1, Job::EnrollKey, "nvidia-enroll-key", Some(c.clone())));
    w.push("Secure Boot", &page, true);
}

fn ready(w: &Rc<Window>, blue: bool) {
    let (page, b) = column();
    b.append(&text("Ready to restart", "big"));
    b.append(&text(
        if blue {
            "Save your work first. A blue screen comes up after the restart and waits for you: have your code and the steps at hand."
        } else {
            "The driver is in. Save your work first, then restart to start using it."
        },
        "",
    ));
    b.append(&text("After that Drivers opens once by itself and tells you whether it worked.", ""));
    b.append(&text("If the screen stays black: hold the power button until the PC is off, start it, and choose Safe Graphics at the bottom of the start menu. If no menu shows, tap Esc while it starts.", "before"));
    b.append(&restart(w, "suggested-action"));
    b.append(&home_button(w, "Later"));
    w.push("Restart", &page, false);
}

fn back(w: &Rc<Window>) {
    let (page, b) = column();
    b.append(&text("The driver is out", "big"));
    b.append(&text("Restart once, and your PC uses the basic driver again, as before.", ""));
    b.append(&restart(w, "suggested-action"));
    b.append(&home_button(w, "Later"));
    w.push("Done", &page, false);
}

/// The one time Drivers opens by itself.
pub fn verdict(w: &Rc<Window>, v: &Verdict) {
    let (page, b) = column();
    let title = match v {
        // Nothing to say yet, or nothing left to say.
        Verdict::NotYet => return,
        Verdict::Gone => return pending::clear(),
        Verdict::Worked(x) => {
            if demo::on().is_none() {
                pending::clear();
            }
            b.append(&text("It worked", "big"));
            b.append(&text(
                &format!(
                    "NVIDIA's driver{} is running. Games, video and AI programs can use your card now.",
                    if x.is_empty() { String::new() } else { format!(" {x}") }
                ),
                "",
            ));
            b.append(&text(
                "It's built again by itself with every kernel update. Safe Graphics stays in the start menu, in case you ever need it.",
                "",
            ));
            b.append(&home_button(w, "Done"));
            w.push("It worked", &page, true);
            return;
        }
        Verdict::Safe => {
            b.append(&text("You're in Safe Graphics", "big"));
            b.append(&text("Your files and programs are all here. Only the graphics driver is switched off, so things may look slow. You can stay as long as you like.", ""));
            b.append(&text(
                "Did the screen stay black before? Then go back to how it was. That takes a few minutes, and your PC is as it was before the driver.",
                "",
            ));
            "Safe Graphics"
        }
        Verdict::KeyMissing => {
            b.append(&text("The blue screen was missed", "big"));
            b.append(&text(
                "Nothing is broken. Secure Boot still doesn't know the driver, so it isn't running yet. Do that step once more, with a new code.",
                "",
            ));
            let k = button("Try the key step again\u{2026}", "suggested-action pill");
            let w1 = w.clone();
            k.connect_clicked(move |_| code(&w1));
            b.append(&k);
            "Almost there"
        }
        Verdict::Failed => {
            b.append(&text("The driver isn't running", "big"));
            b.append(&text(
                "It's installed, but it didn't start with your PC. You can go back to how it was, or let Phosphor Doctor look for the reason first.",
                "",
            ));
            "It didn't work"
        }
    };
    let g = button("Go back to how it was\u{2026}", if *v == Verdict::KeyMissing { "" } else { "suggested-action pill" });
    let w1 = w.clone();
    g.connect_clicked(move |_| ask(&w1, Job::GoBack, "nvidia-go-back", false));
    b.append(&g);
    if *v == Verdict::Failed {
        other(w, &b, "phosphor-doctor");
    }
    if *v == Verdict::Safe {
        b.append(&text("Only wanted to look? Restart normally.", "dim-label"));
        b.append(&restart(w, ""));
    }
    w.push(title, &page, true);
}
