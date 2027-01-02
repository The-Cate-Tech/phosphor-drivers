// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The window. Everything it shows comes from the same engine as the terminal; it never
//! runs as root, and asks before every single change.
//!
//! `--notice` is what the desktop starts after logging in: it looks, and is gone again
//! before any window exists unless there's something worth saying.

mod dialogs;
mod parts;
mod setup;
mod theme;
mod update_check;
mod window;

use adw::prelude::*;
use drivers_core::{demo, judge::judge, text};
use gtk::{gio, glib};
use phosphor_drivers::settings::Settings;
use phosphor_drivers::{notice, APP_ID};
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    /// The one window, for work that comes back from another thread.
    pub static WINDOW: RefCell<Option<Rc<window::Window>>> = const { RefCell::new(None) };
}

/// Do something with the window, from any thread.
pub fn with_window(f: impl FnOnce(&Rc<window::Window>) + Send + 'static) {
    glib::idle_add_once(move || {
        let w = WINDOW.with(|w| w.borrow().clone());
        if let Some(w) = w {
            f(&w);
        }
    });
}

/// Slow work off the window's thread, the result back on it.
pub fn work<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    glib::spawn_future_local(async move {
        if let Ok(v) = gio::spawn_blocking(job).await {
            done(v);
        }
    });
}

fn main() -> glib::ExitCode {
    if unsafe { libc::geteuid() } == 0 {
        eprintln!("This window doesn't run as root, and doesn't need to. Start it as yourself; it asks for permission when a change needs it.\nIn a terminal: phosphor-drivers --help");
        return glib::ExitCode::from(2);
    }
    let arg = |n: &str| std::env::args().any(|a| a == n);
    let by_itself = arg("--notice");
    // `--suggest=`: the NVIDIA setup; with a name behind it, that part.
    let suggest = std::env::args().find_map(|a| a.strip_prefix("--suggest").map(|r| r.trim_start_matches('=').to_string()));
    if by_itself {
        if !demo::on() {
            // Let the desktop finish starting first.
            std::thread::sleep(std::time::Duration::from_secs(12));
        }
        let Ok(s) = Settings::read() else { return glib::ExitCode::SUCCESS };
        let f = demo::facts();
        let v = judge(&f);
        if !notice::due(&f, &v, &s, text::now()) && notice::part(&demo::scan(&f, &v, false), &s).is_none() {
            return glib::ExitCode::SUCCESS;
        }
    }
    // Window class = app ID, so the window, launcher and icon match.
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name("Phosphor Drivers");
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| gtk::Window::set_default_icon_name(APP_ID));
    app.connect_activate(move |a| {
        let have = WINDOW.with(|w| w.borrow().clone());
        let w = have.unwrap_or_else(|| {
            let w = window::Window::new(a, by_itself, suggest.clone());
            WINDOW.with(|x| *x.borrow_mut() = Some(w.clone()));
            w
        });
        w.win.present();
    });
    // Closing the bus removes its socket.
    app.connect_shutdown(|_| {
        let w = WINDOW.with(|w| w.borrow_mut().take());
        if let Some(w) = w {
            w.bus.borrow_mut().take();
        }
    });
    app.run_with_args::<&str>(&[])
}
