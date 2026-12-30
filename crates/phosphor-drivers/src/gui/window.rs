// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use crate::theme::Themer;
use crate::{dialogs, setup, with_window, work};
use adw::prelude::*;
use drivers_core::judge::{Action, Level, State};
use drivers_core::parts::{self, Area, Part, State as Answer};
use drivers_core::text::{now, tame, when};
use drivers_core::{demo, state};
use gtk::{gio, glib};
use phosphor_drivers::bus::{self, Bus, Request};
use phosphor_drivers::settings::Settings;
use phosphor_drivers::{connector, label, notice, report, runner, Look, APP_ID, BYLINE, VERSION};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Window {
    pub app: adw::Application,
    pub win: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    pub settings: RefCell<Settings>,
    pub themer: Themer,
    pub bus: RefCell<Option<Bus>>,
    pub look: RefCell<Option<Rc<Look>>>,
    /// Something is being changed right now. The window stays until it's done.
    pub busy: Cell<bool>,
    pub pages: adw::NavigationView,
    home: gtk::ScrolledWindow,
    /// The buttons under the verdict: side by side, or below each other on a narrow window.
    bar: RefCell<Option<gtk::Box>>,
    narrow: Cell<bool>,
    /// Opened by the desktop after logging in; ask once the PC is read.
    by_itself: Cell<bool>,
    /// Asked for by Phosphor: a part's name, or nothing for the NVIDIA driver.
    suggest: RefCell<Option<String>>,
}

pub fn text(s: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(s).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build();
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| l.add_css_class(c));
    l
}

pub fn dot(class: &str) -> gtk::Box {
    let d = gtk::Box::builder().valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    d.add_css_class("dot");
    d.add_css_class(class);
    d
}

pub fn button(label: &str, class: &str, f: impl Fn(&gtk::Button) + 'static) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| b.add_css_class(c));
    b.connect_clicked(f);
    b
}

/// What a page is made of: a column that doesn't get too wide.
pub fn column() -> (adw::Clamp, gtk::Box) {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_start(22)
        .margin_end(22)
        .margin_top(18)
        .margin_bottom(26)
        .build();
    (adw::Clamp::builder().maximum_size(720).child(&b).build(), b)
}

pub fn page() -> (gtk::ScrolledWindow, gtk::Box) {
    let (c, b) = column();
    (gtk::ScrolledWindow::builder().child(&c).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build(), b)
}

/// A command with a button that copies it.
pub fn code(w: &Rc<Window>, c: &str) -> gtk::Box {
    let b = gtk::Box::builder().spacing(10).css_classes(["block"]).build();
    let t = text(c, "code command");
    t.set_hexpand(true);
    t.set_selectable(true);
    t.set_focusable(false);
    b.append(&t);
    let (w1, c1) = (Rc::downgrade(w), c.to_string());
    let copy = gtk::Button::builder().icon_name("edit-copy-symbolic").tooltip_text("Copy").valign(gtk::Align::Center).css_classes(["flat"]).build();
    copy.update_property(&[gtk::accessible::Property::Label("Copy this command")]);
    copy.connect_clicked(move |_| {
        if let Some(w) = w1.upgrade() {
            w.win.clipboard().set_text(&c1);
            w.say("Copied");
        }
    });
    b.append(&copy);
    b
}

impl Window {
    pub fn new(app: &adw::Application, by_itself: bool, suggest: Option<String>) -> Rc<Window> {
        let (settings, trouble) = match if demo::on() { Ok(Settings::default()) } else { Settings::read() } {
            Ok(s) => (s, None),
            Err(e) => (Settings::default(), Some(e)),
        };
        let themer = Themer::install();
        themer.apply(&settings.look);
        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title("Phosphor Drivers")
            .default_width(880)
            .default_height(740)
            .width_request(360)
            .height_request(420)
            .build();
        let home = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        home.set_child(Some(&adw::StatusPage::builder().title("Looking at your PC\u{2026}").icon_name(APP_ID).build()));

        let header = adw::HeaderBar::new();
        let menu = gio::Menu::new();
        let part = |rows: &[(&str, &str)]| {
            let m = gio::Menu::new();
            rows.iter().for_each(|(l, a)| m.append(Some(l), Some(a)));
            m
        };
        menu.append_section(
            None,
            &part(&[
                ("Look again", "win.reload"),
                ("What this app changed", "win.history"),
                ("Report for asking for help\u{2026}", "win.report"),
                ("Use your phone's internet\u{2026}", "win.phone"),
            ]),
        );
        menu.append_section(
            None,
            &part(&[("Settings", "win.settings"), ("Keyboard shortcuts", "win.keys"), ("About Phosphor Drivers", "win.about")]),
        );
        header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).primary(true).tooltip_text("Menu").build());
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&home));
        let pages = adw::NavigationView::new();
        pages.add(&adw::NavigationPage::builder().title("Phosphor Drivers").tag("home").child(&view).build());

        let foot = gtk::Box::builder().spacing(8).margin_start(8).margin_end(12).margin_top(2).margin_bottom(3).build();
        let version = gtk::Button::builder()
            .label(format!("Phosphor Drivers {VERSION}"))
            .tooltip_text("Check for updates")
            .css_classes(["flat", "by-line"])
            .build();
        dialogs::update_button(&version);
        foot.append(&version);
        let by = text(BYLINE, "by-line");
        by.set_hexpand(true);
        by.set_halign(gtk::Align::End);
        by.set_wrap(false);
        by.set_ellipsize(gtk::pango::EllipsizeMode::End);
        foot.append(&by);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&pages));
        let all = adw::ToolbarView::new();
        all.set_content(Some(&toasts));
        all.add_bottom_bar(&foot);
        win.set_content(Some(&all));

        let w = Rc::new(Window {
            app: app.clone(),
            win,
            toasts,
            settings: RefCell::new(settings),
            themer,
            bus: RefCell::default(),
            look: RefCell::default(),
            busy: Cell::new(false),
            pages,
            home,
            bar: RefCell::default(),
            narrow: Cell::new(false),
            by_itself: Cell::new(by_itself),
            suggest: RefCell::new(suggest),
        });
        w.wire();
        w.reload();
        if let Some(e) = trouble {
            dialogs::tell(&w, "The settings can't be read", &format!("{e}\n\nThe file was left as it is."));
        } else if w.settings.borrow().bus {
            if let Err(e) = w.link(true) {
                w.say(&format!("Phosphor Link is off: {e}"));
            }
        }
        w
    }

    fn wire(self: &Rc<Self>) {
        let act = |name: &str, keys: &[&str], f: fn(&Rc<Window>)| {
            let a = gio::SimpleAction::new(name, None);
            let w = Rc::downgrade(self);
            a.connect_activate(move |_, _| {
                if let Some(w) = w.upgrade() {
                    f(&w);
                }
            });
            self.win.add_action(&a);
            self.app.set_accels_for_action(&format!("win.{name}"), keys);
        };
        act("reload", &["<Ctrl>r", "F5"], |w| w.reload());
        act("history", &["<Ctrl>h"], dialogs::history);
        act("report", &[], |w| w.report());
        act("phone", &[], crate::parts::phone);
        act("settings", &["<Ctrl>comma"], dialogs::settings);
        act("keys", &["<Ctrl>question"], dialogs::keys);
        act("about", &["F1"], dialogs::about);
        act("close", &["<Ctrl>w", "<Ctrl>q"], |w| w.win.close());
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 560sp").unwrap());
        let turn = |w: std::rc::Weak<Window>, on: bool| {
            move |_: &adw::Breakpoint| {
                if let Some(w) = w.upgrade() {
                    w.narrow.set(on);
                    if let Some(b) = w.bar.borrow().as_ref() {
                        b.set_orientation(w.way());
                    }
                }
            }
        };
        narrow.connect_apply(turn(Rc::downgrade(self), true));
        narrow.connect_unapply(turn(Rc::downgrade(self), false));
        self.win.add_breakpoint(narrow);
        let w = Rc::downgrade(self);
        self.win.connect_close_request(move |_| {
            let Some(w) = w.upgrade() else { return glib::Propagation::Proceed };
            if w.busy.get() {
                w.say("A change is still being made. Close the window when it's done.");
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }

    pub fn way(&self) -> gtk::Orientation {
        if self.narrow.get() {
            gtk::Orientation::Vertical
        } else {
            gtk::Orientation::Horizontal
        }
    }
    pub fn say(&self, t: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(t)).timeout(6).build());
    }
    pub fn keep(&self) {
        if demo::on() {
            return;
        }
        if let Err(e) = self.settings.borrow().save() {
            self.say(&e);
        }
    }

    /// Look at the PC again.
    pub fn reload(self: &Rc<Self>) {
        let w = self.clone();
        work(
            || Look::now(false),
            move |l| {
                let l = Rc::new(l);
                w.show(&l);
                let suggest = w.suggest.borrow_mut().take();
                if let Some(id) = suggest {
                    w.propose(&id);
                } else if w.by_itself.take() {
                    w.ask(&l);
                }
                // News about the built-in software can take a few seconds. It comes in behind.
                let (w1, n) = (w.clone(), l.scan.parts.len());
                work(
                    || Look::now(true),
                    move |l| {
                        if l.scan.parts.len() != n && !w1.busy.get() {
                            w1.show(&Rc::new(l));
                        }
                    },
                );
            },
        );
    }

    fn show(self: &Rc<Self>, l: &Rc<Look>) {
        *self.look.borrow_mut() = Some(l.clone());
        self.fill(l);
    }

    pub fn propose(self: &Rc<Self>, id: &str) {
        if id.is_empty() {
            self.offer();
        } else {
            crate::parts::open(self, id);
        }
    }

    fn fill(self: &Rc<Self>, look: &Look) {
        let (f, v, scan) = (&look.facts, &look.verdict, &look.scan);
        let (c, b) = column();
        // The verdict, and what can be done.
        let s = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).css_classes(["sheet"]).build();
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        // The card first, if it needs something. Otherwise the PC as a whole.
        let card = v.level != Level::Good;
        head.append(&dot(match v.level {
            Level::Note => "none",
            Level::Good if scan.needs() == 0 => "good",
            _ => "waiting",
        }));
        let t = text(&if card { v.title.clone() } else { scan.headline() }, "title-2");
        t.set_hexpand(true);
        head.append(&t);
        s.append(&head);
        s.append(&text(&if card || v.state != State::NoCard { v.text.clone() } else { whole(scan.parts.len()) }, ""));
        let more = scan.parts.iter().filter(|p| p.state == Answer::Needs && !p.id.starts_with("graphics-10de-")).count();
        if card && more > 0 {
            s.append(&text(
                if more == 1 { "One more part needs you. It's right below." } else { "More parts need you. They're right below." },
                "dim-label",
            ));
        }
        let bar = gtk::Box::builder().spacing(8).orientation(self.way()).build();
        *self.bar.borrow_mut() = Some(bar.clone());
        // While all is well, taking it out again is a matter for the card's own page.
        for (i, a) in v.actions.iter().filter(|_| card).enumerate() {
            let (w1, a1) = (Rc::downgrade(self), a.clone());
            let class = if *a == Action::Remove {
                "flat"
            } else if i == 0 {
                "suggested-action pill"
            } else {
                "pill"
            };
            let go = button(&label(a), class, move |_| {
                if let Some(w) = w1.upgrade() {
                    w.act(&a1);
                }
            });
            bar.append(&go);
        }
        if bar.first_child().is_some() {
            s.append(&bar);
        }
        for (why, c) in &v.hand {
            s.append(&text(why, "dim-label"));
            s.append(&code(self, c));
        }
        b.append(&s);

        if parts::cut_off(scan) {
            let l = dialogs::rows();
            let r = dialogs::row("No internet on this PC?", "Your phone can lend it some, over its cable, until the right driver is in.");
            let w1 = Rc::downgrade(self);
            let go = button("Show me", "", move |_| {
                if let Some(w) = w1.upgrade() {
                    crate::parts::phone(&w);
                }
            });
            go.set_valign(gtk::Align::Center);
            r.add_suffix(&go);
            l.append(&r);
            b.append(&l);
        }

        let list = |title: &str, want: &dyn Fn(&Part) -> bool| {
            let v: Vec<&Part> = scan.parts.iter().filter(|p| want(p)).collect();
            if !v.is_empty() {
                b.append(&text(title, "section"));
                let l = dialogs::rows();
                v.iter().for_each(|p| l.append(&crate::parts::line(self, p)));
                b.append(&l);
            }
        };
        let mine = |p: &Part| p.id.starts_with("graphics-10de-");
        list("NEEDS YOU", &|p| !mine(p) && p.state == Answer::Needs);

        if !f.cards.is_empty() {
            b.append(&text("GRAPHICS", "section"));
            let l = dialogs::rows();
            let mut nvidia = scan.parts.iter().filter(|p| mine(p)).collect::<Vec<_>>();
            for c in &f.cards {
                let role = c.role(f.cards.len() > 1);
                let mut sub = match c.driver.as_deref() {
                    None => "No driver".to_string(),
                    Some("nouveau") => "Basic driver (nouveau)".into(),
                    Some("nvidia") => format!("NVIDIA's driver {}", f.running.as_deref().unwrap_or("")).trim().to_string(),
                    Some(d) => format!("Driver: {d}"),
                };
                if !role.is_empty() {
                    sub.push_str(&format!("; {role}"));
                }
                let r = dialogs::row(&tame(&c.name), &sub);
                let good =
                    c.lent() || c.driver.as_deref().is_some_and(|d| d != "nouveau") || (c.driver.is_some() && matches!(v.state, State::TooOld));
                r.add_prefix(&dot(if good { "good" } else { "waiting" }));
                // The same card in the list of parts. Its page has the rest.
                let name = format!("graphics-{}-{}", c.vendor, c.id);
                let at = nvidia.iter().position(|p| p.id.starts_with(&name));
                let id =
                    at.map(|i| nvidia.remove(i).id.clone()).or_else(|| scan.parts.iter().find(|p| p.id.starts_with(&name)).map(|p| p.id.clone()));
                if let Some(id) = id {
                    r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                    r.set_activatable(true);
                    let w1 = Rc::downgrade(self);
                    r.connect_activated(move |_| {
                        if let Some(w) = w1.upgrade() {
                            crate::parts::open(&w, &id);
                        }
                    });
                }
                l.append(&r);
            }
            b.append(&l);
        }
        list("CAN BE BETTER", &|p| !mine(p) && p.state == Answer::Better);
        list("GOOD TO KNOW", &|p| !mine(p) && matches!(p.state, Answer::Wont | Answer::Unsure));

        let fine: Vec<&Part> = scan.parts.iter().filter(|p| p.state == Answer::Working && p.area != Area::Graphics).collect();
        if !fine.is_empty() {
            b.append(&text("EVERYTHING ELSE", "section"));
            let l = dialogs::rows();
            let all = adw::ExpanderRow::builder()
                .title(if fine.len() == 1 { "1 part works".to_string() } else { format!("{} parts work", fine.len()) })
                .subtitle(glib::markup_escape_text(&kinds(&fine)))
                .build();
            all.add_prefix(&dot("good"));
            fine.iter().for_each(|p| all.add_row(&crate::parts::line(self, p)));
            l.append(&all);
            b.append(&l);
        }
        if !scan.blind.is_empty() {
            b.append(&text("COULDN'T LOOK AT", "section"));
            scan.blind.iter().for_each(|x| b.append(&text(x, "dim-label")));
        }

        if f.nvidia().next().is_some() {
            b.append(&text("YOUR WAY BACK", "section"));
            let l = dialogs::rows();
            let r = dialogs::row(
                "Safe Graphics",
                if f.safe_entry {
                    "It's in the list that shows when the PC starts (tap Esc if you don't see one). It starts without NVIDIA's driver, so there's always a picture."
                } else {
                    "A line in the start list that starts without NVIDIA's driver. The setup adds it by itself."
                },
            );
            let on = f.safe_entry;
            let w1 = Rc::downgrade(self);
            let go = button(if on { "Remove" } else { "Add it" }, "", move |_| {
                if let Some(w) = w1.upgrade() {
                    w.change("Safe Graphics", move || runner::safe_graphics(!on, false));
                }
            });
            go.set_valign(gtk::Align::Center);
            r.add_suffix(&go);
            l.append(&r);
            if let Some(g) = &f.last_good {
                l.append(&dialogs::row(
                    "Last seen working",
                    &format!("Driver {} with kernel {}, {}", tame(&g.driver), tame(&g.kernel), when(g.time)),
                ));
            }
            b.append(&l);
        }
        self.home.set_child(Some(&c));
    }

    fn act(self: &Rc<Self>, a: &Action) {
        match a {
            Action::Setup => self.offer(),
            Action::How => setup::how(self),
            Action::Trust => setup::trust(self),
            Action::Restart => self.restart(),
            Action::Remove => setup::remove(self),
            Action::UseKernel(k) => {
                let k = k.clone();
                let d = adw::AlertDialog::new(Some("Start this kernel from now on?"), Some(&format!("The PC starts with kernel {k}, which has a driver that fits. When an update brings a newer kernel, that one takes over again.")));
                d.add_responses(&[("cancel", "Cancel"), ("go", "Start it from now on")]);
                d.set_response_appearance("go", adw::ResponseAppearance::Suggested);
                d.set_close_response("cancel");
                let w = self.clone();
                d.connect_response(Some("go"), move |_, _| {
                    let k = k.clone();
                    w.change("The start list", move || runner::use_kernel(&k, false));
                });
                d.present(Some(&self.win));
            }
        }
    }

    /// The setup, if there is one.
    pub fn offer(self: &Rc<Self>) {
        setup::plan_page(self);
    }

    /// One small change that needs a password, and what came of it.
    pub fn change(self: &Rc<Self>, what: &'static str, job: impl FnOnce() -> Result<runner::Done, String> + Send + 'static) {
        if demo::on() {
            return self.say("This is the demo, so nothing was changed.");
        }
        if self.busy.replace(true) {
            return self.say("One thing at a time: a change is still being made.");
        }
        let w = self.clone();
        work(job, move |r| {
            w.busy.set(false);
            match r {
                Ok(d) => w.say(&d.output),
                Err(e) => dialogs::tell(&w, &format!("{what} wasn't changed"), &e),
            }
            w.reload();
        });
    }

    pub fn restart(self: &Rc<Self>) {
        let d = adw::AlertDialog::new(Some("Restart now?"), Some("Save your work first. Everything that's open is closed."));
        d.add_responses(&[("cancel", "Later"), ("go", "Restart")]);
        d.set_response_appearance("go", adw::ResponseAppearance::Suggested);
        d.set_close_response("cancel");
        let w = self.clone();
        d.connect_response(Some("go"), move |_, _| {
            if demo::on() {
                return w.say("This is the demo, so nothing restarts.");
            }
            let w1 = w.clone();
            work(
                || std::process::Command::new("systemctl").arg("reboot").output(),
                move |o| {
                    if !o.is_ok_and(|o| o.status.success()) {
                        w1.say("The PC didn't agree to restart. Use the power menu instead.");
                    }
                },
            );
        });
        d.present(Some(&self.win));
    }

    /// What the desktop's start opened this window for.
    fn ask(self: &Rc<Self>, l: &Look) {
        let (f, v) = (&l.facts, &l.verdict);
        let quiet = |w: &Window, name: &str, again: bool| {
            notice::seen(&mut w.settings.borrow_mut(), name, again, now());
            w.keep();
        };
        if !notice::due(f, v, &self.settings.borrow(), now()) {
            // Then it's another part.
            let id = notice::part(&l.scan, &self.settings.borrow()).map(|p| p.id.clone());
            if let Some(id) = id {
                quiet(self, &notice::part_name(&id), false);
                crate::parts::open(self, &id);
            }
            return;
        }
        let name = notice::name(f, v);
        if v.state != State::Missing {
            // The verdict is on the page already; once is enough.
            return quiet(self, &name, false);
        }
        let d = adw::AlertDialog::new(
            Some(&v.title),
            Some(&format!("{}\n\nPhosphor Drivers can set it up for you, or show you how to do it yourself.", v.text)),
        );
        d.add_responses(&[("later", "Not now"), ("how", "Show me how"), ("go", "Set it up for me")]);
        d.set_response_appearance("go", adw::ResponseAppearance::Suggested);
        d.set_close_response("later");
        let never = gtk::CheckButton::with_label("Don't ask about this card again");
        never.set_halign(gtk::Align::Center);
        d.set_extra_child(Some(&never));
        let w = self.clone();
        d.connect_response(None, move |_, r| {
            quiet(&w, &name, !never.is_active());
            match r {
                "go" => w.offer(),
                "how" => setup::how(&w),
                _ => {
                    // Nobody asked for the window behind it.
                    w.win.close();
                }
            }
        });
        d.present(Some(&self.win));
    }

    /// The report, to read before it goes anywhere. Copying is up to you.
    fn report(self: &Rc<Self>) {
        let w = self.clone();
        work(
            || report::write(&petra_checks::Real, &Look::now(true), &journal()),
            move |t| {
                let (d, b) = dialogs::sheet("A report for asking for help", 640);
                b.append(&text("Names, addresses and serial numbers are taken out, as far as this app can tell. Read it before you share it. Nothing is sent from here.", "dim-label"));
                b.append(&code(&w, t.trim_end()));
                d.present(Some(&w.win));
            },
        );
    }

    // ---- Phosphor Link ---------------------------------------------------------------

    pub fn link(&self, on: bool) -> Result<(), String> {
        *self.bus.borrow_mut() = None;
        if on {
            *self.bus.borrow_mut() = Some(Bus::start(|r| with_window(move |w| w.answer(r)))?);
        }
        Ok(())
    }

    fn answer(self: &Rc<Self>, r: Request) {
        let w = self.clone();
        if r.tool != "propose_install" {
            return work(
                move || connector::read(&r.tool, &r.args).unwrap_or_else(|| bus::err(format!("no such tool: {}", r.tool))),
                move |v| {
                    let _ = r.reply.send(v);
                },
            );
        }
        let id = r.args["id"].as_str().unwrap_or("").to_string();
        work(
            move || connector::proposable(&id),
            move |x| {
                let _ = r.reply.send(match x {
                    Err(e) => bus::err(e),
                    Ok(_) if w.busy.get() => bus::err("A change is being made right now"),
                    Ok(id) => {
                        w.win.present();
                        w.propose(&id);
                        w.say("Phosphor suggests this. Read it, then decide.");
                        bus::ok(json!({ "shown": true, "installed": false }))
                    }
                });
            },
        );
    }
}

/// `Wi-Fi, Bluetooth, sound`
fn kinds(v: &[&Part]) -> String {
    let mut k: Vec<&str> = vec![];
    for p in v {
        let n = p.title.trim_start_matches("Your ");
        if !k.contains(&n) {
            k.push(n);
        }
    }
    let t = k.join(", ");
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn whole(n: usize) -> String {
    format!("Drivers looked at {n} parts of this PC. There's no NVIDIA card in it; AMD and Intel graphics have their driver in Linux itself.")
}

/// What this app did, for the menu.
pub fn journal() -> Vec<state::Entry> {
    if demo::on() {
        vec![]
    } else {
        state::journal()
    }
}
