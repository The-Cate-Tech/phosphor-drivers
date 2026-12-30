// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! One verdict for this PC's NVIDIA card: what is going on, in plain words, and what can be
//! done about it. The most certain reason comes first.

use crate::cards::Needs;
use crate::facts::{Facts, Key, Route};
use crate::plan;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    NoCard,
    Lent,
    /// The card is there, NVIDIA's driver isn't, and it can be set up.
    Missing,
    /// The same, but this app can't do it here; the text says why.
    CantSetUp,
    TooOld,
    TooNew,
    UnknownCard,
    SafeGraphics,
    Works,
    /// Works now, but the next kernel has no driver.
    NextKernel,
    Mismatch,
    NoAnswer,
    Restart,
    BlueScreen,
    KeyMissing,
    NoModule,
    SwitchedOff,
    NotRunning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Good,
    Note,
    Act,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Setup,
    How,
    /// Hand the signing key over again.
    Trust,
    Restart,
    /// Start this kernel from now on.
    UseKernel(String),
    Remove,
}

#[derive(Clone, Debug, Serialize)]
pub struct Verdict {
    pub state: State,
    pub level: Level,
    pub title: String,
    pub text: String,
    pub actions: Vec<Action>,
    /// Commands to type, each with what it's for, where the app doesn't do it itself.
    pub hand: Vec<(String, String)>,
}

impl State {
    /// Worth a window by itself when you log in?
    pub fn worth_asking(self) -> bool {
        use State::*;
        matches!(self, Missing | KeyMissing | NoModule | NextKernel | SwitchedOff | NotRunning | NoAnswer | SafeGraphics)
    }
}

/// The kernel that starts next, as far as an ordinary program can tell: the newest.
fn next(f: &Facts) -> &str {
    f.kernels.first().map_or(f.kernel.as_str(), |k| k.0.as_str())
}

/// Another kernel that has the driver: the last one seen working, or any.
fn rescue(f: &Facts) -> Option<String> {
    let good = f.last_good.as_ref().map(|g| g.kernel.as_str()).filter(|k| *k != f.kernel && f.module_for(k));
    good.map(String::from).or_else(|| f.kernels.iter().find(|k| k.1 && k.0 != f.kernel).map(|k| k.0.clone()))
}

pub fn judge(f: &Facts) -> Verdict {
    use Action::*;
    let v =
        |state, level, title: &str, text: String, actions: Vec<Action>| Verdict { state, level, title: title.into(), text, actions, hand: vec![] };
    let mine = f.route == Some(Route::Elrepo);
    let remove = |mut a: Vec<Action>| {
        if mine {
            a.push(Remove);
        }
        a
    };
    let all: Vec<_> = f.cards.iter().filter(|c| c.nvidia()).collect();
    if all.is_empty() {
        return v(
            State::NoCard,
            Level::Good,
            "Nothing to set up",
            "There's no NVIDIA card in this PC. AMD and Intel graphics have their driver in Linux itself, so they work without installing anything."
                .into(),
            vec![],
        );
    }
    let cards: Vec<_> = f.nvidia().collect();
    if cards.is_empty() {
        return v(
            State::Lent,
            Level::Good,
            "Your NVIDIA card is set aside",
            "It's reserved for virtual machines, so this system leaves it alone.".into(),
            vec![],
        );
    }
    let name = cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(" and ");
    let one = cards.len() == 1;
    let is = if one { "is" } else { "are" };

    if f.safe() {
        return v(
            State::SafeGraphics,
            Level::Act,
            "You're in Safe Graphics",
            format!(
                "The PC started without NVIDIA's driver, so there's a picture but no speed. {}",
                if f.route.is_some() {
                    "If the screen stayed black before, take the driver out here, then restart. If you only wanted a look, just restart."
                } else {
                    "Restart to go back to normal."
                }
            ),
            remove(vec![Restart]),
        );
    }

    if let Some(ver) = &f.running {
        let said = f.smi.as_ref().map(|s| s.said.as_str()).unwrap_or("");
        if said.contains("version mismatch") {
            return v(State::Mismatch, Level::Act, "Restart to finish a driver update", "The NVIDIA driver was updated while it was running, so half of it is new and half is old. Until you restart, games, video and AI programs can't use the card.".into(), vec![Restart]);
        }
        if f.smi.as_ref().is_some_and(|s| !s.worked) {
            let mut x = v(State::NoAnswer, Level::Act, "The NVIDIA card doesn't answer", "The driver is running, but the card doesn't respond to it. Restart first. If it stays this way, the card may sit loose, get too hot, or be short of power.".into(), vec![Restart]);
            x.hand.push(("See what the driver says:".into(), "nvidia-smi".into()));
            return x;
        }
        if f.route.is_some() && next(f) != f.kernel && !f.module_for(next(f)) {
            let mut x = v(
                State::NextKernel,
                Level::Act,
                "The next restart may come up without the driver",
                format!(
                    "A newer kernel ({}) is installed, and the NVIDIA driver isn't there for it yet. {}",
                    next(f),
                    if mine {
                        "ELRepo usually has a matching driver within days. Until then, keep starting the kernel you're on now."
                    } else {
                        "It has to be built first."
                    }
                ),
                vec![UseKernel(f.kernel.clone())],
            );
            if !mine {
                x.hand.push(("Build the driver for the new kernel:".into(), format!("sudo dkms autoinstall -k {}", next(f))));
            }
            return x;
        }
        let from = match &f.route {
            Some(Route::Other(w)) => format!(" It comes from {w}, and this app leaves it that way."),
            _ => String::new(),
        };
        return v(
            State::Works,
            Level::Good,
            "Your NVIDIA driver works",
            format!("{name} {is} running on NVIDIA's driver {ver}.{from}"),
            remove(vec![]),
        );
    }

    if let Some(r) = &f.route {
        let fresh = f.packages.iter().any(|(n, p)| {
            (n.contains("kmod") || n.contains("driver") || n.contains("x11-drv") || n.contains("open")) && p.1 > f.boot_time && f.boot_time > 0
        });
        // What counts is the kernel that starts next, or the one that runs if nothing is new.
        let ahead = if fresh { next(f) } else { f.kernel.as_str() };
        if let (Some(true), Some((file, k))) = (f.secure_boot, &f.key) {
            if *k == Key::Waiting {
                return v(State::BlueScreen, Level::Act, "Restart, then say yes on the blue screen", "The driver is installed. At the next start a blue screen asks whether to trust its key. With the arrow keys, go to Enroll MOK, Continue, Yes, type the password for the blue screen, then Reboot. Lost the password? Hand the key over again and you get a new one.".into(), remove(vec![Restart, Trust]));
            }
            if *k == Key::NotYet && f.module_for(ahead) {
                let mut x = v(
                    State::KeyMissing,
                    Level::Act,
                    "Secure Boot is blocking the NVIDIA driver",
                    "The driver is installed, but this PC only runs drivers signed with a key it trusts, and it doesn't trust this one yet. Usually the blue screen after the restart was missed or answered with no. You can do it again, and Secure Boot stays on.".into(),
                    remove(vec![Trust]),
                );
                x.hand.push(("Hand the key over. It asks you to make up a password:".into(), format!("sudo mokutil --import {file}")));
                return x;
            }
        }
        if !f.module_for(ahead) {
            let mut a = vec![];
            if let Some(k) = rescue(f) {
                a.push(UseKernel(k));
            }
            let mut x = v(
                State::NoModule,
                Level::Act,
                "The NVIDIA driver doesn't fit this kernel",
                format!("The driver is installed, but not for kernel {ahead}. {}", match (mine, a.is_empty()) {
                    (true, false) => "Start the kernel it last worked with; ELRepo usually has a matching driver within days, and it arrives with your normal updates.",
                    (true, true) => "Install the latest updates: they bring a kernel and driver that fit together.",
                    _ => "It has to be built for it.",
                }),
                remove(a),
            );
            x.hand.push(if mine {
                ("Get the latest updates:".into(), "sudo dnf upgrade".into())
            } else {
                ("Build the driver:".into(), format!("sudo dkms autoinstall -k {ahead}"))
            });
            return x;
        }
        if fresh {
            return v(
                State::Restart,
                Level::Act,
                "Restart to start your NVIDIA driver",
                "The driver is installed and fits your kernel. It takes over at the next start.".into(),
                remove(vec![Restart]),
            );
        }
        if let Some(w) = f.cmdline.split_whitespace().find(|w| w.contains("blacklist=") && w.split(['=', ',']).skip(1).any(|m| m == "nvidia")) {
            let mut x = v(
                State::SwitchedOff,
                Level::Act,
                "The NVIDIA driver is switched off at startup",
                "A startup setting tells the kernel not to load it. Someone may have added it to get past a black screen.".into(),
                remove(vec![]),
            );
            x.hand.push(("Take that setting out, then restart:".into(), format!("sudo grubby --update-kernel=ALL --remove-args={w}")));
            return x;
        }
        let mut x = v(
            State::NotRunning,
            Level::Act,
            "The NVIDIA driver is installed but not running",
            format!(
                "It's there for this kernel, but it didn't start.{}",
                match r {
                    Route::Elrepo => " Restart once. If that changes nothing, take it out and set it up again.",
                    Route::Other(_) => " Restart once.",
                }
            ),
            remove(vec![Restart]),
        );
        x.hand.push(("See what stops it. If it says nothing, it worked:".into(), "sudo modprobe nvidia".into()));
        return x;
    }

    // No driver. Which one would it be?
    let use_ = if one { "can't use the card" } else { "can't use the cards" };
    let basic = if cards.iter().any(|c| c.driver.as_deref() == Some("nouveau")) {
        format!(
            "{} on the basic driver: the desktop works, but games are slow, and video and AI programs {use_}.",
            if one { "It runs" } else { "They run" }
        )
    } else {
        format!(
            "Nothing is driving {}, so the screen may be slow or stuck at a low resolution, and games, video and AI programs {use_}.",
            if one { "it" } else { "them" }
        )
    };
    if cards.iter().all(|c| matches!(c.needs, Some(Needs::TooOld(_)))) {
        return v(State::TooOld, Level::Note, if one { "This card stays on the basic driver" } else { "These cards stay on the basic driver" }, format!("NVIDIA stopped making drivers for {name} before Rocky 10 came out, so there's none to install. The basic driver that comes with Linux keeps the desktop working."), vec![]);
    }
    if cards.iter().any(|c| c.needs == Some(Needs::TooNew)) {
        let mut x = v(State::TooNew, Level::Note, "This card is newer than the driver", format!("{name} {is} so new that the package source this app uses doesn't have a driver for it yet. NVIDIA's own source does. Rocky's guide explains that way; it builds the driver on your PC and again after every kernel update."), vec![]);
        x.hand.push(("Rocky's guide:".into(), "https://docs.rockylinux.org/10/desktop/display/installing_nvidia_gpu_drivers/".into()));
        return x;
    }
    if cards.iter().any(|c| c.needs == Some(Needs::Unknown)) {
        let ids: Vec<String> = cards.iter().filter(|c| c.needs == Some(Needs::Unknown)).map(|c| format!("{}:{}", c.vendor, c.id)).collect();
        return v(
            State::UnknownCard,
            Level::Note,
            "I don't know this card",
            format!("{} isn't in this app's list, so it doesn't guess which driver fits. An update of Phosphor Drivers may know it.", ids.join(", ")),
            vec![],
        );
    }
    match plan::plan(f, true) {
        Ok(p) if p.blocked.is_empty() => v(
            State::Missing,
            Level::Act,
            if one { "Your NVIDIA card has no driver yet" } else { "Your NVIDIA cards have no driver yet" },
            format!("{name} {is} in this PC, but NVIDIA's driver isn't installed. {basic}"),
            vec![Setup, How],
        ),
        Ok(p) => v(
            State::CantSetUp,
            Level::Act,
            if one { "Your NVIDIA card has no driver yet" } else { "Your NVIDIA cards have no driver yet" },
            format!("{basic} One thing is in the way of setting it up: {}", p.blocked.join(" ")),
            vec![How],
        ),
        Err(e) => v(
            State::CantSetUp,
            Level::Note,
            if one { "Your NVIDIA card has no driver yet" } else { "Your NVIDIA cards have no driver yet" },
            format!("{basic} {e}"),
            vec![],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    fn state(f: &Facts) -> State {
        judge(f).state
    }

    #[test]
    fn nothing_installed() {
        let f = demo::missing();
        let v = judge(&f);
        assert_eq!((v.state, v.actions), (State::Missing, vec![Action::Setup, Action::How]));
        let mut g = f.clone();
        g.cards.retain(|c| !c.nvidia());
        assert_eq!(state(&g), State::NoCard);
        let mut g = f.clone();
        g.cards.iter_mut().for_each(|c| c.driver = Some("vfio-pci".into()));
        assert_eq!(state(&g), State::Lent);
        for (n, s) in [(Needs::TooOld("470".into()), State::TooOld), (Needs::TooNew, State::TooNew), (Needs::Unknown, State::UnknownCard)] {
            let mut g = f.clone();
            g.cards.iter_mut().for_each(|c| c.needs = Some(n.clone()));
            assert_eq!(state(&g), s);
        }
        let mut g = f.clone();
        g.os_id = "fedora".into();
        assert_eq!(state(&g), State::CantSetUp);
    }

    #[test]
    fn after_the_setup() {
        let f = demo::installed();
        assert_eq!(state(&f), State::BlueScreen);
        let mut g = f.clone();
        g.secure_boot = Some(false);
        assert_eq!(state(&g), State::Restart);
        // The blue screen was missed: after the restart the key still isn't trusted.
        let mut g = f.clone();
        g.boot_time += 9000;
        g.key = Some((crate::facts::ELREPO_CERT.into(), Key::NotYet));
        assert_eq!(state(&g), State::KeyMissing);
        g.key = Some((crate::facts::ELREPO_CERT.into(), Key::Trusted));
        assert_eq!(state(&g), State::NotRunning);
        g.cmdline = "ro modprobe.blacklist=nvidia,x".into();
        assert_eq!(state(&g), State::SwitchedOff);
        // The line that keeps the basic driver away isn't that.
        g.cmdline = "ro rd.driver.blacklist=nouveau".into();
        assert_eq!(state(&g), State::NotRunning);
        g.cmdline = format!("ro nomodeset {}", crate::facts::SAFE_MARK);
        assert_eq!(state(&g), State::SafeGraphics);
    }

    #[test]
    fn working_and_the_traps() {
        let f = demo::working();
        assert_eq!(state(&f), State::Works);
        let mut g = f.clone();
        g.smi = Some(crate::facts::Smi { worked: false, said: "Failed to initialize NVML: Driver/library version mismatch".into() });
        assert_eq!(state(&g), State::Mismatch);
        g.smi = Some(crate::facts::Smi { worked: false, said: "No devices were found".into() });
        assert_eq!(state(&g), State::NoAnswer);
        // A newer kernel without the driver: fine today, not after the next restart.
        let mut g = f.clone();
        g.kernels.insert(0, ("6.12.0-300.el10_4.x86_64".into(), false));
        let v = judge(&g);
        assert_eq!((v.state, v.actions), (State::NextKernel, vec![Action::UseKernel(f.kernel.clone())]));
        // And after that restart.
        g.kernel = "6.12.0-300.el10_4.x86_64".into();
        g.running = None;
        let v = judge(&g);
        assert_eq!(v.state, State::NoModule);
        assert_eq!(v.actions[0], Action::UseKernel(f.kernel.clone()));
        // Someone else's driver is left alone.
        let mut g = f.clone();
        g.route = Some(Route::Other("NVIDIA's own packages".into()));
        assert!(judge(&g).actions.is_empty());
    }
}
