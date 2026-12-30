// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The setup: the steps to agree to, the same steps to type yourself, the work, and what
//! to do on the way through the restart.

use crate::dialogs::{rows, tell};
use crate::window::{button, code, page, text, Window};
use crate::{with_window, work};
use adw::prelude::*;
use drivers_core::demo;
use drivers_core::plan::{self, Plan, Step};
use phosphor_drivers::runner::{self, Done};
use qrcodegen::{QrCode, QrCodeEcc};
use std::rc::Rc;

pub fn push(w: &Rc<Window>, title: &str, tag: &str, body: &gtk::ScrolledWindow, foot: Option<&gtk::Box>, back: bool) {
    let v = adw::ToolbarView::new();
    v.add_top_bar(&adw::HeaderBar::builder().show_back_button(back).build());
    v.set_content(Some(body));
    if let Some(f) = foot {
        for m in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_bottom, gtk::Box::set_margin_top] {
            m(f, 14);
        }
        v.add_bottom_bar(f);
        v.set_bottom_bar_style(adw::ToolbarStyle::RaisedBorder);
    }
    let p = adw::NavigationPage::builder().title(title).tag(tag).child(&v).can_pop(back).build();
    // Always one step away from the first page, however it was reached.
    let home = w.pages.find_page("home");
    match home {
        Some(h) => w.pages.replace(&[h, p]),
        None => w.pages.push(&p),
    }
}

fn planned(w: &Rc<Window>, video: bool) -> Option<Plan> {
    let l = w.look.borrow().clone()?;
    match plan::plan(&l.facts, video) {
        Ok(p) => Some(p),
        Err(e) => {
            tell(w, "This can't be set up here", &e);
            None
        }
    }
}

fn step(w: &Rc<Window>, n: usize, s: &Step, open: bool) -> gtk::Box {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["sheet"]).build();
    b.append(&text(&format!("{n}. {}", s.title), "title-4"));
    b.append(&text(&s.why, ""));
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
    s.commands.iter().for_each(|c| inside.append(&code(w, c)));
    s.by_you.iter().for_each(|t| inside.append(&text(t, "dim-label")));
    if open {
        b.append(&inside);
    } else {
        b.append(&gtk::Expander::builder().label("The command").child(&inside).build());
    }
    b
}

fn licence(b: &gtk::Box) {
    b.append(&text("The driver is NVIDIA's own software, under NVIDIA's own licence, and not open source apart from the part inside the kernel. This app doesn't contain it; it comes from ELRepo. By installing it you accept NVIDIA's licence.", "dim-label"));
    let l = gtk::LinkButton::with_label(plan::LICENCE, "Read NVIDIA's licence");
    l.set_halign(gtk::Align::Start);
    b.append(&l);
}

fn intro(b: &gtk::Box, w: &Rc<Window>, p: &Plan) {
    if let Some(l) = w.look.borrow().as_ref() {
        b.append(&text(&l.facts.nvidia().map(|c| c.name.clone()).collect::<Vec<_>>().join("\n"), "word"));
    }
    p.notes.iter().for_each(|n| b.append(&text(n, "dim-label")));
    p.blocked.iter().for_each(|n| b.append(&text(n, "warn")));
}

/// The steps to type yourself.
pub fn how(w: &Rc<Window>) {
    let Some(p) = planned(w, true) else { return };
    let (s, b) = page();
    b.append(&text("Do it yourself", "title-2"));
    b.append(&text(
        "Open a terminal and go through these in order. sudo asks for your own password, and dnf shows what it will do and asks before it does it.",
        "dim-label",
    ));
    intro(&b, w, &p);
    p.steps.iter().enumerate().for_each(|(i, x)| b.append(&step(w, i + 1, x, true)));
    b.append(&phone(w, p.key));
    licence(&b);
    push(w, "Show me how", "how", &s, None, true);
}

/// The password for the blue screen: a code from here, or one's own, typed twice.
pub struct Word {
    code: String,
    own: gtk::Expander,
    a: adw::PasswordEntryRow,
    b: adw::PasswordEntryRow,
    note: gtk::Label,
}

impl Word {
    pub fn new(b: &gtk::Box) -> Word {
        b.append(&text("A PASSWORD FOR THE BLUE SCREEN", "section"));
        b.append(&text("Secure Boot is on, so after the restart a blue screen asks whether to trust the driver's key, once. It wants this password. You'll see it again before you restart, so you can take a picture. It isn't saved anywhere.", ""));
        let code = runner::new_code();
        let show = text(&runner::grouped(&code), "title-1 numeric");
        show.set_selectable(true);
        show.set_focusable(false);
        b.append(&show);
        let l = rows();
        let own = gtk::Expander::builder().label("I'd rather make up my own").expanded(code.is_empty()).build();
        let w = Word {
            code,
            own,
            a: adw::PasswordEntryRow::builder().title("Password, 8 to 16 digits").build(),
            b: adw::PasswordEntryRow::builder().title("Once more").build(),
            note: text("", "dim-label"),
        };
        l.append(&w.a);
        l.append(&w.b);
        l.set_margin_top(8);
        w.own.set_child(Some(&l));
        b.append(&w.own);
        w.note.set_visible(false);
        b.append(&w.note);
        w
    }
    /// What was chosen; the fields are empty afterwards.
    pub fn take(&self) -> String {
        let own = self.a.text().to_string();
        self.a.set_text("");
        self.b.set_text("");
        if own.is_empty() {
            self.code.clone()
        } else {
            own
        }
    }
    /// Keep the button off while there's a half-typed one.
    pub fn watch(&self, go: &gtk::Button) {
        let have = !self.code.is_empty();
        go.set_sensitive(have);
        for e in [&self.a, &self.b] {
            let (a, b, n, go) = (self.a.clone(), self.b.clone(), self.note.clone(), go.clone());
            e.connect_changed(move |_| {
                let (x, y) = (a.text(), b.text());
                if x.is_empty() && y.is_empty() {
                    go.set_sensitive(have);
                    return n.set_visible(false);
                }
                let t = runner::word_trouble(&x, &y);
                go.set_sensitive(t.is_none());
                let said = match t {
                    // Still typing the second one.
                    Some(t) if x.len() < 8 || y.len() >= x.len() => t,
                    Some(_) => "",
                    None if runner::word_risky(&x) => {
                        "This works, but digits are safer: on the blue screen some keys may sit where an American keyboard has them."
                    }
                    None => "",
                };
                n.set_label(said);
                n.set_visible(!said.is_empty());
            });
        }
    }
}

pub fn plan_page(w: &Rc<Window>) {
    let Some(p) = planned(w, true) else { return };
    let (s, b) = page();
    b.append(&text("Set up the NVIDIA driver", "title-2"));
    intro(&b, w, &p);
    if !p.blocked.is_empty() {
        return push(w, "Set it up", "setup", &s, None, true);
    }
    b.append(&text("This is what happens. Nothing starts until you press the button, and it can all be taken back.", "dim-label"));
    // The last two are up to the person, after it.
    let mine = p.steps.len() - 2;
    p.steps.iter().take(mine).enumerate().for_each(|(i, x)| b.append(&step(w, i + 1, x, false)));
    b.append(&text("Then you restart when it suits you, and this app looks whether it worked.", "dim-label"));
    let l = rows();
    let video = adw::SwitchRow::builder()
        .title("Video on the card, too")
        .subtitle("Adds a small package that lets browsers and players use the card to play video.")
        .active(true)
        .build();
    l.append(&video);
    b.append(&l);
    let word = p.key.then(|| Word::new(&b));
    licence(&b);

    let bar = gtk::Box::builder().spacing(8).halign(gtk::Align::End).build();
    let w1 = Rc::downgrade(w);
    bar.append(&button("Show me how instead", "", move |_| {
        if let Some(w) = w1.upgrade() {
            how(&w);
        }
    }));
    let go = button("Set it up", "suggested-action", |_| {});
    if let Some(x) = &word {
        x.watch(&go);
    }
    let w1 = Rc::downgrade(w);
    go.connect_clicked(move |_| {
        let Some(w) = w1.upgrade() else { return };
        let Some(p) = planned(&w, video.is_active()) else { return };
        let (v, k, t) = (video.is_active(), p.key, word.as_ref().map(|x| x.take()).unwrap_or_default());
        let code = t.clone();
        run(
            &w,
            "Setting up the driver",
            "This takes a few minutes: about 300 MB are fetched and installed. You can keep using the PC. Long pauses are normal, above all near the end. Don't switch it off.",
            move |line| runner::setup(&p, v, &t, false, line),
            move |w, d| ready(w, &d.output, k.then_some(code.as_str()), true),
        );
    });
    bar.append(&go);
    push(w, "Set it up", "setup", &s, Some(&bar), true);
}

/// The page that shows a longer job while it runs.
pub fn run(
    w: &Rc<Window>,
    title: &'static str,
    about: &str,
    job: impl FnOnce(&dyn Fn(&str)) -> Result<Done, String> + Send + 'static,
    then: impl FnOnce(&Rc<Window>, Done) + 'static,
) {
    if demo::on() {
        return then(w, Done { worked: true, output: "This is the demo, so nothing was changed.".into() });
    }
    if w.busy.replace(true) {
        return w.say("One thing at a time: a change is still being made.");
    }
    let (s, b) = page();
    b.append(&text(title, "title-2"));
    b.append(&text(about, "dim-label"));
    let now = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    now.append(&gtk::Spinner::builder().spinning(true).build());
    let at = text("Waiting for your permission", "row-title");
    now.append(&at);
    b.append(&now);
    let out = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .css_classes(["code"])
        .build();
    let log = gtk::ScrolledWindow::builder().child(&out).min_content_height(300).vexpand(true).css_classes(["block"]).build();
    b.append(&gtk::Expander::builder().label("What dnf says").child(&log).build());
    push(w, title, "run", &s, None, false);
    thread_local! {
        static SHOW: std::cell::RefCell<Option<(gtk::Label, gtk::TextView)>> = const { std::cell::RefCell::new(None) };
    }
    SHOW.with(|x| *x.borrow_mut() = Some((at, out)));
    let line = |l: &str| {
        let l = l.to_string();
        with_window(move |_| {
            SHOW.with(|x| {
                let x = x.borrow();
                let Some((at, out)) = x.as_ref() else { return };
                if let Some(s) = l.strip_prefix("## ") {
                    at.set_label(s);
                } else {
                    let b = out.buffer();
                    b.insert(&mut b.end_iter(), &format!("{l}\n"));
                    let m = b.create_mark(None, &b.end_iter(), false);
                    out.scroll_mark_onscreen(&m);
                    b.delete_mark(&m);
                }
            });
        });
    };
    let w1 = w.clone();
    work(
        move || job(&line),
        move |r| {
            SHOW.with(|x| x.borrow_mut().take());
            w1.busy.set(false);
            w1.reload();
            match r {
                Ok(d) => then(&w1, d),
                Err(e) => {
                    w1.pages.pop_to_tag("home");
                    tell(&w1, "It didn't work out", &e);
                }
            }
        },
    );
}

/// Installed. What happens at the restart, for the phone and in words.
pub fn ready(w: &Rc<Window>, said: &str, word: Option<&str>, nvidia: bool) {
    let key = word.is_some();
    let (s, b) = page();
    b.append(&text(if key { "Almost there: one blue screen" } else { "Installed. Now restart" }, "title-2"));
    b.append(&text(said, "good"));
    if key {
        b.append(&text("After the restart, before Linux starts:", ""));
        let l = rows();
        for (i, t) in plan::BLUE_SCREEN.iter().enumerate() {
            l.append(&crate::dialogs::row(&format!("{}. {t}", i + 1), ""));
        }
        b.append(&l);
        if let Some(c) = word {
            let x = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["sheet"]).build();
            x.append(&text("The password for the blue screen. Take a picture of it:", ""));
            let n = text(&runner::grouped(c), "title-1 numeric");
            n.set_selectable(true);
            n.set_focusable(false);
            x.append(&n);
            b.append(&x);
        }
    }
    if key || nvidia {
        b.append(&phone(w, key));
    }
    if nvidia {
        b.append(&text(
        "The start list shows for ten seconds this once. Leave it alone; \"Safe Graphics\" at the bottom is your way back if the screen stays black.",
        "dim-label",
    ));
        b.append(&text("Do you use Flatpak apps, such as Steam from Flathub? After the restart, this gets them the matching driver:", "dim-label"));
        b.append(&code(w, "flatpak update"));
    }
    let bar = gtk::Box::builder().spacing(8).halign(gtk::Align::End).build();
    let w1 = Rc::downgrade(w);
    bar.append(&button("Later", "", move |_| {
        if let Some(w) = w1.upgrade() {
            w.pages.pop_to_tag("home");
        }
    }));
    let w1 = Rc::downgrade(w);
    bar.append(&button("Restart\u{2026}", "suggested-action", move |_| {
        if let Some(w) = w1.upgrade() {
            w.restart();
        }
    }));
    push(w, "Restart", "ready", &s, Some(&bar), true);
}

/// The same words as a QR code. It holds plain text: no address, no password.
fn phone(w: &Window, key: bool) -> gtk::Box {
    let b = gtk::Box::builder().orientation(w.way()).spacing(18).css_classes(["sheet"]).build();
    if let Ok(q) = QrCode::encode_text(&plan::phone(key), QrCodeEcc::Low) {
        let n = q.size() + 8;
        let px = (n * 3).max(190);
        let a = gtk::DrawingArea::builder().content_width(px).content_height(px).valign(gtk::Align::Center).build();
        a.update_property(&[gtk::accessible::Property::Label("QR code with the steps for the restart")]);
        a.set_draw_func(move |_, c, w, h| {
            let s = (w.min(h) / n).max(1) as f64;
            let off = ((w as f64 - s * n as f64) / 2.0).floor();
            c.set_source_rgb(1.0, 1.0, 1.0);
            let _ = c.paint();
            c.set_source_rgb(0.0, 0.0, 0.0);
            for y in 0..q.size() {
                for x in 0..q.size() {
                    if q.get_module(x, y) {
                        c.rectangle(off + (x + 4) as f64 * s, off + (y + 4) as f64 * s, s, s);
                    }
                }
            }
            let _ = c.fill();
        });
        b.append(&a);
    }
    let t = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).valign(gtk::Align::Center).hexpand(true).build();
    t.append(&text("Take the steps with you", "title-4"));
    t.append(&text("No app can help while the PC restarts, but your phone can. Scan this with its camera, or take a picture of this page. The code holds only these words. Your password isn't in it.", ""));
    b.append(&t);
    b
}

/// The blue screen was missed: hand the key over again.
pub fn trust(w: &Rc<Window>) {
    let (s, b) = page();
    b.append(&text("Hand the key over again", "title-2"));
    let word = Word::new(&b);
    let bar = gtk::Box::builder().halign(gtk::Align::End).build();
    let go = button("Hand it over", "suggested-action", |_| {});
    word.watch(&go);
    let w1 = Rc::downgrade(w);
    go.connect_clicked(move |_| {
        let Some(w) = w1.upgrade() else { return };
        let t = word.take();
        let code = t.clone();
        run(&w, "Handing over the key", "", move |_| runner::trust(&t, false), move |w, d| ready(w, &d.output, Some(&code), false));
    });
    bar.append(&go);
    push(w, "Secure Boot", "trust", &s, Some(&bar), true);
}

pub fn remove(w: &Rc<Window>) {
    let d = adw::AlertDialog::new(Some("Take NVIDIA's driver out?"), Some("The PC goes back to the basic driver after a restart. The desktop keeps working; games, video and AI programs can't use the card any more. You can set it up again at any time."));
    d.add_responses(&[("cancel", "Cancel"), ("go", "Take it out")]);
    d.set_response_appearance("go", adw::ResponseAppearance::Destructive);
    d.set_close_response("cancel");
    let w1 = w.clone();
    d.connect_response(Some("go"), move |_, _| {
        run(
            &w1,
            "Taking the driver out",
            "This takes a minute or two. Don't switch the PC off.",
            |line| runner::remove(false, line),
            |w, d| {
                w.pages.pop_to_tag("home");
                w.say(&d.output);
            },
        );
    });
    d.present(Some(&w.win));
}
