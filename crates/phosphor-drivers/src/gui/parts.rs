// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The page about one part: what's going on, one button where the app can help, and the
//! same by hand. And the phone, for a PC without internet.

use crate::dialogs::{row, rows, sheet, tell};
use crate::setup;
use crate::window::{button, code, dot, page, text, Window};
use adw::prelude::*;
use drivers_core::parts::{Part, State, PHONE};
use drivers_core::text::tame;
use phosphor_drivers::runner;
use std::process::{Command, Stdio};
use std::rc::Rc;

pub fn color(s: State) -> &'static str {
    match s {
        State::Working => "good",
        State::Needs | State::Better => "waiting",
        State::Wont | State::Unsure => "none",
    }
}

/// `Game controller`
pub fn kind(p: &Part) -> String {
    let t = p.title.trim_start_matches("Your ");
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// One line in the list; the whole line opens its page.
pub fn line(w: &Rc<Window>, p: &Part) -> adw::ActionRow {
    let r =
        row(&tame(&p.model), &format!("{}. {}", kind(p), if p.install.is_some() { "What it needs is ready to install" } else { p.state.words() }));
    r.add_prefix(&dot(color(p.state)));
    r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    r.set_activatable(true);
    let (w1, id) = (Rc::downgrade(w), p.id.clone());
    r.connect_activated(move |_| {
        if let Some(w) = w1.upgrade() {
            open(&w, &id);
        }
    });
    r
}

pub fn open(w: &Rc<Window>, id: &str) {
    let Some(l) = w.look.borrow().clone() else { return };
    let Ok(p) = l.part(id) else { return w.say("That part isn't there any more. Look again with Ctrl+R.") };
    let (s, b) = page();
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    head.append(&dot(color(p.state)));
    let t = text(&format!("{}: {}", p.title, p.state.words().to_lowercase()), "title-2");
    t.set_hexpand(true);
    head.append(&t);
    b.append(&head);
    b.append(&text(&tame(&p.model), "word"));
    b.append(&text(&p.answer, ""));

    let word = p.install.as_ref().filter(|i| i.key).map(|_| setup::Word::new(&b));
    let bar = gtk::Box::builder().spacing(8).orientation(w.way()).build();
    if let Some(i) = &p.install {
        b.append(&text(
            &format!(
                "This installs {} from {}, and asks for your permission first.",
                i.packages.join(" and "),
                if i.elrepo { "ELRepo" } else { "Rocky itself" }
            ),
            "dim-label",
        ));
        let go = button("Install it for me", "suggested-action pill", |_| {});
        if let Some(x) = &word {
            x.watch(&go);
        }
        let (w1, id, key) = (Rc::downgrade(w), p.id.clone(), i.key);
        go.connect_clicked(move |_| {
            let Some(w) = w1.upgrade() else { return };
            let t = word.as_ref().map(|x| x.take()).unwrap_or_default();
            let (id, code) = (id.clone(), t.clone());
            setup::run(
                &w,
                "Installing it",
                "This usually takes a minute or two. Don't switch the PC off.",
                move |line| runner::part(&id, &t, false, line),
                move |w, d| setup::ready(w, &d.output, key.then_some(code.as_str()), false),
            );
        });
        bar.append(&go);
    }
    for x in &p.fixes {
        let act: fn(&Rc<Window>) = match x.id.as_str() {
            "key-trust" => setup::trust,
            "restart" => |w| w.restart(),
            "nvidia-setup" => |w| w.offer(),
            "nvidia-how" => setup::how,
            "nvidia-remove" => setup::remove,
            _ => continue,
        };
        let w1 = Rc::downgrade(w);
        let class = if x.id == "nvidia-remove" { "flat" } else { "pill" };
        bar.append(&button(&x.title, class, move |_| {
            if let Some(w) = w1.upgrade() {
                act(&w);
            }
        }));
    }
    if let Some((program, name, args)) = p.app.as_deref().and_then(app) {
        let w1 = Rc::downgrade(w);
        bar.append(&button(&format!("Open {name}"), "pill", move |_| {
            let Some(w) = w1.upgrade() else { return };
            let r = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            if r.is_err() {
                tell(
                    &w,
                    &format!("{name} isn't installed"),
                    &format!("You can get it with this command in a terminal:\n\nsudo dnf install {program}"),
                );
            }
        }));
    }
    if bar.first_child().is_some() {
        b.append(&bar);
    }
    if !p.steps.is_empty() {
        let inside = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(8).build();
        for x in &p.steps {
            inside.append(&text(&x.why, ""));
            if !x.command.is_empty() {
                inside.append(&code(w, &x.command));
            }
        }
        if p.install.is_some() {
            b.append(&gtk::Expander::builder().label("Do it yourself").child(&inside).build());
        } else {
            b.append(&inside);
        }
    }
    let saw = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).margin_top(8).build();
    p.evidence.iter().for_each(|e| saw.append(&text(&tame(e), "code dim-label")));
    saw.append(&text(&format!("id: {}", p.id), "code dim-label"));
    b.append(&gtk::Expander::builder().label("What Drivers saw").child(&saw).build());
    setup::push(w, &kind(p), "part", &s, None, true);
}

/// The program, its name, and how to start it.
fn app(id: &str) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    Some(match id {
        "phosphor-doctor" => ("phosphor-doctor", "Phosphor Doctor", &[]),
        "phosphor-scan" => ("phosphor-scan", "Phosphor Scan", &[]),
        "gnome-software" => ("gnome-software", "Software", &["--mode=updates"]),
        _ => return None,
    })
}

pub fn phone(w: &Rc<Window>) {
    let (d, b) = sheet("Use your phone's internet", 520);
    b.append(&text("A driver has to come from the internet. If the part that's missing is the way there, your phone can help out.", ""));
    let l = rows();
    PHONE.iter().enumerate().for_each(|(i, t)| l.append(&row(&format!("{}. {t}", i + 1), "")));
    b.append(&l);
    let (w1, d1) = (Rc::downgrade(w), d.clone());
    let again = button("Look again", "suggested-action pill", move |_| {
        d1.close();
        if let Some(w) = w1.upgrade() {
            w.reload();
        }
    });
    again.set_halign(gtk::Align::Center);
    b.append(&again);
    d.present(Some(&w.win));
}
