// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use crate::theme::Themer;
use crate::{dialogs, pages, with_window, work};
use adw::prelude::*;
use drivers_engine::nvidia::{verdict, Verdict};
use drivers_engine::scan::cut_off;
use drivers_engine::{scan, Device, Real, Scan, State};
use gtk::{gio, glib};
use phosphor_drivers::bus::{self, Bus, Request};
use phosphor_drivers::settings::Settings;
use phosphor_drivers::text::tame;
use phosphor_drivers::{connector, demo, pending, report, APP_ID, BYLINE, VERSION};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Sender;

pub struct Window {
    pub app: adw::Application,
    pub win: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    pub nav: adw::NavigationView,
    pub settings: RefCell<Settings>,
    pub themer: Themer,
    pub bus: RefCell<Option<Bus>>,
    pub scan: RefCell<Scan>,
    /// Something is being changed right now, so the window has to stay.
    pub changing: Cell<bool>,
    /// An AI asked for a fix, and waits to hear how it went.
    pub asked: RefCell<Option<Sender<Value>>>,
    pub home: gtk::Stack,
    list: gtk::Box,
    first: Cell<bool>,
}

pub fn text(s: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(s).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build();
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| l.add_css_class(c));
    l
}

pub fn key(s: State) -> &'static str {
    match s {
        State::Needs => "needs",
        State::Better => "better",
        State::Wont => "wont",
        State::Unsure => "unsure",
        State::Working => "working",
    }
}

pub fn dot(class: &str) -> gtk::Box {
    let d = gtk::Box::builder().valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    d.add_css_class("dot");
    d.add_css_class(class);
    d
}

/// A page's content: one readable column that scrolls.
pub fn column() -> (gtk::ScrolledWindow, gtk::Box) {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(14)
        .margin_top(18)
        .margin_bottom(28)
        .margin_start(18)
        .margin_end(18)
        .build();
    let c = adw::Clamp::builder().child(&b).maximum_size(680).build();
    (gtk::ScrolledWindow::builder().child(&c).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build(), b)
}

impl Window {
    pub fn new(app: &adw::Application) -> Rc<Window> {
        let settings = Settings::load();
        let themer = Themer::install();
        themer.apply(&settings.look);
        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title("Phosphor Drivers")
            .default_width(860)
            .default_height(760)
            .width_request(360)
            .height_request(420)
            .build();

        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new("Phosphor Drivers", "")));
        header.pack_start(
            &gtk::Button::builder().label("Look again").tooltip_text("Look at every part again (Ctrl+R)").action_name("win.look").build(),
        );
        let menu = gio::Menu::new();
        let part = |rows: &[(&str, &str)]| {
            let m = gio::Menu::new();
            rows.iter().for_each(|(l, a)| m.append(Some(l), Some(a)));
            m
        };
        menu.append_section(
            None,
            &part(&[("What Drivers changed", "win.history"), ("Report for asking for help", "win.report"), ("Get online with a phone", "win.phone")]),
        );
        menu.append_section(
            None,
            &part(&[("Settings", "win.settings"), ("Keyboard shortcuts", "win.keys"), ("About Phosphor Drivers", "win.about")]),
        );
        header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).primary(true).tooltip_text("Menu").build());

        let spin = adw::StatusPage::builder()
            .icon_name(APP_ID)
            .title("Looking at your PC\u{2026}")
            .description("Reading only. Nothing is changed, and nothing leaves this PC.")
            .build();
        let (page, list) = column();
        let home = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).vexpand(true).build();
        home.add_named(&spin, Some("looking"));
        home.add_named(&page, Some("list"));

        let foot = gtk::Box::builder().spacing(8).margin_start(8).margin_end(12).margin_top(2).margin_bottom(3).build();
        let version = gtk::Button::builder().label(format!("Phosphor Drivers {VERSION}")).tooltip_text("Check for updates").build();
        version.add_css_class("flat");
        version.add_css_class("by-line");
        dialogs::update_button(&version);
        foot.append(&version);
        let by = text(BYLINE, "by-line");
        by.set_hexpand(true);
        by.set_halign(gtk::Align::End);
        by.set_wrap(false);
        by.set_ellipsize(gtk::pango::EllipsizeMode::End);
        foot.append(&by);

        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&home));
        view.add_bottom_bar(&foot);
        let nav = adw::NavigationView::new();
        nav.add(&adw::NavigationPage::builder().title("Phosphor Drivers").tag("home").child(&view).build());
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&nav));
        win.set_content(Some(&toasts));

        let w = Rc::new(Window {
            app: app.clone(),
            win,
            toasts,
            nav,
            settings: RefCell::new(settings),
            themer,
            bus: RefCell::default(),
            scan: RefCell::default(),
            changing: Cell::new(false),
            asked: RefCell::default(),
            home,
            list,
            first: Cell::new(true),
        });
        w.wire();
        if w.settings.borrow().bus {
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
        act("look", &["<Ctrl>r", "F5"], |w| w.look());
        act("history", &["<Ctrl>h"], dialogs::history);
        act("report", &["<Ctrl>e"], dialogs::report);
        act("phone", &[], dialogs::phone);
        act("settings", &["<Ctrl>comma"], dialogs::settings);
        act("keys", &["<Ctrl>question"], dialogs::keys);
        act("about", &["F1"], dialogs::about);
        act("close", &["<Ctrl>w", "<Ctrl>q"], |w| w.win.close());
        let w = Rc::downgrade(self);
        self.win.connect_close_request(move |_| {
            let Some(w) = w.upgrade().filter(|w| w.changing.get()) else { return glib::Propagation::Proceed };
            w.say("Drivers is still working. Please leave it open until it's done.");
            glib::Propagation::Stop
        });
        // Leaving a question an AI asked is a "no".
        let w = Rc::downgrade(self);
        self.nav.connect_popped(move |_, _| {
            if let Some(w) = w.upgrade().filter(|w| !w.changing.get() && w.nav.visible_page().and_then(|p| p.tag()).as_deref() == Some("home")) {
                w.reply(bus::err("The user didn't agree. Don't ask again"));
            }
        });
    }

    pub fn say(&self, t: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(t)).timeout(6).build());
    }

    pub fn copy(&self, t: &str) {
        self.win.clipboard().set_text(t);
        self.say("Copied");
    }

    pub fn push(&self, title: &str, child: &impl IsA<gtk::Widget>, leave: bool) -> adw::NavigationPage {
        let v = adw::ToolbarView::new();
        v.add_top_bar(&adw::HeaderBar::new());
        v.set_content(Some(child));
        let p = adw::NavigationPage::builder().title(title).child(&v).can_pop(leave).build();
        self.nav.push(&p);
        p
    }

    pub fn go_home(&self) {
        self.nav.pop_to_tag("home");
    }

    pub fn look(self: &Rc<Self>) {
        if self.changing.get() {
            return;
        }
        self.go_home();
        self.home.set_visible_child_name("looking");
        let w = self.clone();
        work(
            || match demo::on() {
                Some(d) => (demo::scan(d), None),
                None => (scan(&Real), pending::get().map(|p| (verdict(&Real, &p.boot), p.fix))),
            },
            move |(s, after)| {
                *w.scan.borrow_mut() = s;
                w.fill();
                w.home.set_visible_child_name("list");
                if w.first.replace(false) {
                    match demo::on() {
                        Some(demo::Which::Done) => pages::verdict(&w, &Verdict::Worked("620.70.10".into())),
                        Some(demo::Which::Safe) => pages::verdict(&w, &Verdict::Safe),
                        Some(demo::Which::Key) => pages::code(&w),
                        _ => {}
                    }
                    if let Some((v, _)) = after {
                        pages::verdict(&w, &v);
                    }
                }
            },
        );
    }

    fn fill(self: &Rc<Self>) {
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let s = self.scan.borrow().clone();
        self.list.append(&text(&s.headline(), "big"));
        if cut_off(&s) {
            let b = gtk::Box::new(gtk::Orientation::Vertical, 10);
            b.add_css_class("sheet");
            b.append(&text("This PC isn't online", "row-title"));
            b.append(&text(
                "A driver has to be downloaded, and that needs internet. Your phone and its USB cable can lend it to the PC for a few minutes.",
                "",
            ));
            let g = gtk::Button::builder().label("Show me how").halign(gtk::Align::Start).action_name("win.phone").build();
            g.add_css_class("suggested-action");
            b.append(&g);
            self.list.append(&b);
        }
        let (fine, open): (Vec<Device>, Vec<Device>) = s.devices.into_iter().partition(|d| d.state == State::Working);
        if !open.is_empty() {
            let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
            l.add_css_class("boxed-list");
            open.iter().for_each(|d| l.append(&self.row(d)));
            self.list.append(&l);
        }
        if !fine.is_empty() {
            let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
            l.add_css_class("boxed-list");
            let e = adw::ExpanderRow::builder()
                .title("Everything else is fine")
                .subtitle(format!("{} part{} working", fine.len(), if fine.len() == 1 { "" } else { "s" }))
                .expanded(open.is_empty())
                .build();
            e.add_prefix(&dot("working"));
            fine.iter().for_each(|d| e.add_row(&self.row(d)));
            l.append(&e);
            self.list.append(&l);
        }
        if !s.blind.is_empty() {
            self.list.append(&text("COULDN'T LOOK", "section"));
            s.blind.iter().for_each(|b| self.list.append(&text(&tame(b), "dim-label")));
        }
    }

    fn row(self: &Rc<Self>, d: &Device) -> adw::ActionRow {
        let r = adw::ActionRow::builder()
            .title(glib::markup_escape_text(&d.title))
            .subtitle(glib::markup_escape_text(&tame(&d.model)))
            .activatable(true)
            .build();
        r.add_prefix(&dot(key(d.state)));
        if d.state != State::Working {
            let l = text(&d.state.words().to_uppercase(), &format!("state {}", key(d.state)));
            l.set_wrap(false);
            l.set_valign(gtk::Align::Center);
            r.add_suffix(&l);
        }
        r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
        r.upcast_ref::<gtk::Widget>().update_property(&[gtk::accessible::Property::Label(&format!("{}. {}. {}", d.title, d.model, d.state.words()))]);
        let (w, d) = (self.clone(), d.clone());
        r.connect_activated(move |_| pages::device(&w, &d));
        r
    }

    // ---- Phosphor Link ---------------------------------------------------------------

    pub fn link(&self, on: bool) -> Result<(), String> {
        *self.bus.borrow_mut() = None;
        if on {
            *self.bus.borrow_mut() = Some(Bus::start(|r| with_window(move |w| w.answer(r)))?);
        }
        Ok(())
    }

    /// `phosphor-drivers link on` in a terminal counts for a window that's already open too.
    pub fn relink(&self) {
        let on = Settings::load().bus;
        if on != self.bus.borrow().is_some() {
            self.settings.borrow_mut().bus = on;
            if let Err(e) = self.link(on) {
                self.say(&format!("Phosphor Link is off: {e}"));
            }
        }
    }

    pub fn reply(&self, v: Value) {
        if let Some(r) = self.asked.borrow_mut().take() {
            let _ = r.send(v);
        }
    }

    fn answer(self: &Rc<Self>, r: Request) {
        let Request { tool, args, reply } = r;
        if !Settings::load().bus {
            let _ = reply.send(bus::err(connector::OFF));
            self.relink();
            return;
        }
        if tool != "propose_fix" {
            work(
                move || match tool.as_str() {
                    "scan" => bus::ok(connector::list(&scan(&Real), &Real)),
                    "explain" => connector::explain(&scan(&Real), args["id"].as_str().unwrap_or(""), &Real).map_or_else(bus::err, bus::ok),
                    "safe_graphics_status" => bus::ok(connector::safe_status(&Real)),
                    "report" => bus::ok(report::write(&Real, &scan(&Real)).into()),
                    _ => bus::err(format!("There is no tool called {tool}")),
                },
                move |a| drop(reply.send(a)),
            );
            return;
        }
        if self.changing.get() || self.asked.borrow().is_some() || self.nav.visible_page().and_then(|p| p.tag()).as_deref() != Some("home") {
            let _ = reply.send(bus::err("Drivers is busy, or waiting for the user's answer. Try again later"));
            return;
        }
        let w = self.clone();
        let fix = args["fix"].as_str().unwrap_or("").to_string();
        work(
            || scan(&Real),
            move |s| match connector::offered(&s, &fix) {
                Err(e) => drop(reply.send(bus::err(e))),
                Ok(job) => {
                    *w.scan.borrow_mut() = s;
                    w.fill();
                    w.home.set_visible_child_name("list");
                    *w.asked.borrow_mut() = Some(reply);
                    w.win.present();
                    pages::ask(&w, job, &fix, true);
                }
            },
        );
    }
}
