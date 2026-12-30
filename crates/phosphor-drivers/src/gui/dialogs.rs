// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What Drivers changed, the report, the phone page, Settings, and the small print.

use crate::theme::LOOKS;
use crate::window::{text, Window};
use crate::work;
use adw::prelude::*;
use drivers_engine::jobs::{journal, last_install};
use drivers_engine::scan::PHONE;
use drivers_engine::{Job, Real};
use gtk::{gio, glib};
use phosphor_drivers::settings::write;
use phosphor_drivers::text::{tame, when};
use phosphor_drivers::{demo, report as rep, APP_ID, BYLINE, HOME_PAGE, VERSION};
use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;

/// A dialog with a header bar; returns the box to fill.
fn sheet(title: &str, width: i32) -> (adw::Dialog, gtk::Box) {
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 14);
    for f in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_bottom] {
        f(&inside, 20);
    }
    let v = adw::ToolbarView::new();
    v.add_top_bar(&adw::HeaderBar::new());
    v.set_content(Some(
        &gtk::ScrolledWindow::builder().child(&inside).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).build(),
    ));
    (adw::Dialog::builder().title(title).child(&v).content_width(width).build(), inside)
}

fn rows() -> gtk::ListBox {
    let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    l.add_css_class("boxed-list");
    l
}

fn row(title: &str, sub: &str) -> adw::ActionRow {
    adw::ActionRow::builder().title(glib::markup_escape_text(title)).subtitle(glib::markup_escape_text(sub)).build()
}

pub fn history(w: &Rc<Window>) {
    let (d, b) = sheet("What Drivers changed", 620);
    let all = journal(&Real);
    if all.is_empty() {
        b.append(&text("Nothing yet. Everything you agree to is written down here.", "dim-label"));
    } else {
        let l = rows();
        for r in all.iter().rev() {
            let what = match r.job.as_str() {
                "install-nvidia" => "Installed NVIDIA's driver",
                "enroll-key" => "Handed the driver's key to Secure Boot",
                "go-back" => "Went back to the basic driver",
                "remove-safe" => "Took Safe Graphics out of the start menu",
                x => x,
            };
            let x = adw::ExpanderRow::builder()
                .title(glib::markup_escape_text(what))
                .subtitle(format!("{}{}", when(r.time), if r.worked { "" } else { ", didn't work" }))
                .build();
            let t = text(&r.commands.iter().map(|c| tame(c)).collect::<Vec<_>>().join("\n"), "code command");
            for f in [gtk::Widget::set_margin_start, gtk::Widget::set_margin_end, gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom] {
                f(t.upcast_ref(), 12);
            }
            x.add_row(&t);
            l.append(&x);
        }
        b.append(&l);
        if last_install(&all).is_some() {
            let g = gtk::Button::builder().label("Go back to the basic driver\u{2026}").halign(gtk::Align::Start).build();
            let (w1, d1) = (w.clone(), d.clone());
            g.connect_clicked(move |_| {
                d1.close();
                if !w1.changing.get() {
                    crate::pages::ask(&w1, Job::GoBack, "nvidia-go-back", false);
                }
            });
            b.append(&g);
        }
    }
    b.append(&text("Kept only on this PC.", "caption dim-label"));
    d.present(Some(&w.win));
}

pub fn phone(w: &Rc<Window>) {
    let (d, b) = sheet("Get online with a phone", 520);
    b.append(&text("Your phone can lend its internet to the PC through the USB cable. No driver is needed for that.", ""));
    PHONE.iter().enumerate().for_each(|(i, s)| b.append(&text(&format!("{}. {s}", i + 1), "")));
    let g = gtk::Button::builder().label("Look again").halign(gtk::Align::Start).build();
    g.add_css_class("suggested-action");
    let (w1, d1) = (w.clone(), d.clone());
    g.connect_clicked(move |_| {
        d1.close();
        w1.look();
    });
    b.append(&g);
    d.present(Some(&w.win));
}

pub fn report(w: &Rc<Window>) {
    if w.scan.borrow().devices.is_empty() {
        w.say("There's nothing to report yet. Look again first.");
        return;
    }
    let (d, b) = sheet("Report for asking for help", 720);
    b.append(&text(
        "Drivers took out the names, addresses and serial numbers it knows of. Read it once before you share it. Drivers never sends it anywhere.",
        "",
    ));
    let view = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(10)
        .bottom_margin(10)
        .left_margin(12)
        .right_margin(12)
        .build();
    view.add_css_class("code");
    let s = gtk::ScrolledWindow::builder().child(&view).height_request(360).vexpand(true).build();
    s.add_css_class("block");
    b.append(&s);
    let (scan, v) = (w.scan.borrow().clone(), view.clone());
    work(move || demo::on().map_or_else(|| rep::write(&Real, &scan), |d| rep::write(&demo::pc(d), &scan)), move |t| v.buffer().set_text(&t));
    let shown = move || {
        let b = view.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).to_string()
    };
    let bar = gtk::Box::builder().spacing(8).halign(gtk::Align::End).build();
    let save = gtk::Button::with_label("Save\u{2026}");
    let copy = gtk::Button::with_label("Copy");
    copy.add_css_class("suggested-action");
    bar.append(&save);
    bar.append(&copy);
    b.append(&bar);
    let (w1, get) = (w.clone(), shown.clone());
    copy.connect_clicked(move |_| w1.copy(&get()));
    let w1 = w.clone();
    save.connect_clicked(move |_| {
        let f = gtk::FileDialog::builder().title("Save the report").initial_name("phosphor-drivers-report.txt").build();
        if let Some(docs) = glib::user_special_dir(glib::UserDirectory::Documents) {
            f.set_initial_folder(Some(&gio::File::for_path(docs)));
        }
        let (w2, t) = (w1.clone(), shown());
        f.save(Some(&w1.win), gio::Cancellable::NONE, move |r| {
            let Some(p) = r.ok().and_then(|f| f.path()) else { return };
            match write(&p, &t) {
                Ok(()) => w2.say(&format!("Saved as {}", p.display())),
                Err(e) => w2.say(&format!("It couldn't be saved: {e}")),
            }
        });
    });
    d.present(Some(&w.win));
}

pub fn settings(w: &Rc<Window>) {
    let (d, b) = sheet("Settings", 540);
    let l = rows();
    let names: Vec<&str> = LOOKS.iter().map(|l| l.1).collect();
    let look = adw::ComboRow::builder().title("Look").model(&gtk::StringList::new(&names)).build();
    look.set_selected(LOOKS.iter().position(|l| l.0 == w.settings.borrow().look).unwrap_or(0) as u32);
    let w1 = w.clone();
    look.connect_selected_notify(move |r| {
        let id = LOOKS[(r.selected() as usize).min(3)].0;
        w1.settings.borrow_mut().look = id.into();
        w1.settings.borrow().save();
        w1.themer.apply(id);
    });
    l.append(&look);
    let link = adw::SwitchRow::builder()
        .title("Phosphor Link")
        .subtitle("Lets Phosphor Local AI see what Drivers found, without your names and addresses, and ask for one of Drivers' own fixes. Nothing runs until you agree here, every time.")
        .active(w.settings.borrow().bus)
        .build();
    let w1 = w.clone();
    link.connect_active_notify(move |r| {
        if r.is_active() == w1.settings.borrow().bus {
            return;
        }
        let on = r.is_active();
        match w1.link(on) {
            Ok(()) => {
                w1.settings.borrow_mut().bus = on;
                w1.settings.borrow().save();
            }
            Err(e) => {
                w1.say(&e);
                r.set_active(false);
            }
        }
    });
    l.append(&link);
    b.append(&l);
    b.append(&text("No telemetry, no account, no crash reports. Settings stay in your home folder.", "caption dim-label"));
    d.present(Some(&w.win));
}

pub fn keys(w: &Rc<Window>) {
    let (d, b) = sheet("Keyboard shortcuts", 420);
    let l = rows();
    for (k, t) in [
        ("Ctrl+R", "Look again"),
        ("Ctrl+H", "What Drivers changed"),
        ("Ctrl+E", "Report for asking for help"),
        ("Ctrl+,", "Settings"),
        ("Alt+Left", "Back"),
        ("Ctrl+Q", "Close"),
    ] {
        let r = row(t, "");
        r.add_suffix(&text(k, "dim-label code"));
        l.append(&r);
    }
    b.append(&l);
    d.present(Some(&w.win));
}

pub fn about(w: &Rc<Window>) {
    adw::AboutDialog::builder()
        .application_name("Phosphor Drivers")
        .application_icon(APP_ID)
        .developer_name(BYLINE)
        .version(VERSION)
        .comments("Finds the parts of your PC that need a driver, guides you to it, and always leaves a way back. No telemetry, no account.")
        .website(HOME_PAGE)
        .issue_url(format!("{HOME_PAGE}/issues"))
        .copyright("\u{a9} 2026 Dennis Walter Godowsky")
        .license_type(gtk::License::Gpl30)
        .build()
        .present(Some(&w.win));
}

/// The suite's rule: the button agrees with GNOME Software, because both ask the Phosphor
/// repository. It installs nothing and needs no password.
pub fn update_button(b: &gtk::Button) {
    let ready = Rc::new(Cell::new(false));
    b.connect_clicked(move |b| {
        if ready.get() {
            if Command::new("gnome-software").arg("--mode=updates").spawn().is_err() {
                b.set_label("In a terminal: sudo dnf upgrade phosphor-drivers");
            }
            return;
        }
        b.set_sensitive(false);
        b.set_label("Asking the Phosphor repository\u{2026}");
        let (b, ready) = (b.clone(), ready.clone());
        work(check_updates, move |r| {
            b.set_sensitive(true);
            match r {
                Ok(None) => b.set_label(&format!("Phosphor Drivers {VERSION}: the newest")),
                Ok(Some(v)) => {
                    b.set_label(&format!("{v} is ready. Open Software"));
                    ready.set(true);
                }
                Err(e) => b.set_label(&format!("Phosphor Drivers {VERSION}: {e}")),
            }
        });
    });
}

fn check_updates() -> Result<Option<String>, String> {
    if !Command::new("rpm").args(["-q", "phosphor-drivers"]).output().is_ok_and(|o| o.status.success()) {
        return Err("not installed from the Phosphor repository".into());
    }
    let run = |more: &[&str]| Command::new("dnf").args(["-q", "--assumeno", "check-update", "--refresh"]).args(more).arg("phosphor-drivers").output();
    let mut o = run(&["--disablerepo=*", "--enablerepo=phosphor"]).map_err(|e| format!("dnf didn't start: {e}"))?;
    if !matches!(o.status.code(), Some(0 | 100)) {
        o = run(&[]).map_err(|e| format!("dnf didn't start: {e}"))?;
    }
    match o.status.code() {
        Some(0) => Ok(None),
        Some(100) => {
            let t = String::from_utf8_lossy(&o.stdout);
            let v = t.lines().find(|l| l.starts_with("phosphor-drivers")).and_then(|l| l.split_whitespace().nth(1)).unwrap_or("A newer version");
            Ok(Some(v.split('-').next().unwrap_or(v).into()))
        }
        _ => Err("dnf couldn't look".into()),
    }
}
