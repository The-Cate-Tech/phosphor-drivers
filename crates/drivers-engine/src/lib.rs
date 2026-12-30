// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What Phosphor Drivers knows. Looking only reads. Which driver a card gets is decided
//! here, from tables, never by a guess or a model.

pub mod jobs;
pub mod nvidia;
pub mod scan;
pub mod tables;

use serde::{Deserialize, Serialize};

pub use jobs::Job;
pub use petra_checks::host::{run_for, Fake, Host, Out, Real};
pub use petra_checks::slug;
pub use scan::scan;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The five answers. What needs the person comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Needs,
    Better,
    Wont,
    Unsure,
    Working,
}

impl State {
    pub fn words(self) -> &'static str {
        match self {
            State::Needs => "Needs you",
            State::Better => "Can be better",
            State::Wont => "Won't work here",
            State::Unsure => "Not sure",
            State::Working => "Working",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    Graphics,
    Wifi,
    Bluetooth,
    Wired,
    Sound,
    Camera,
    Controller,
    Fingerprint,
    Printer,
    Storage,
    Firmware,
    Other,
}

impl Area {
    /// The problem, not the part.
    pub fn title(self) -> &'static str {
        match self {
            Area::Graphics => "Your graphics card",
            Area::Wifi => "Your Wi-Fi",
            Area::Bluetooth => "Your Bluetooth",
            Area::Wired => "Your wired network",
            Area::Sound => "Your sound",
            Area::Camera => "Your camera",
            Area::Controller => "Your game controller",
            Area::Fingerprint => "Your fingerprint reader",
            Area::Printer => "Your printer",
            Area::Storage => "Your drive controller",
            Area::Firmware => "Your PC's built-in software",
            Area::Other => "A part Linux doesn't recognize",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Area::Graphics => "graphics",
            Area::Wifi => "wifi",
            Area::Bluetooth => "bluetooth",
            Area::Wired => "wired",
            Area::Sound => "sound",
            Area::Camera => "camera",
            Area::Controller => "controller",
            Area::Fingerprint => "fingerprint",
            Area::Printer => "printer",
            Area::Storage => "storage",
            Area::Firmware => "firmware",
            Area::Other => "part",
        }
    }
}

/// Something to do by hand: why, and the command where there is one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub why: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
}

/// A button. `id` never changes between versions: Phosphor Help sends it, never a command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// Stable between scans: `graphics-10de-2705`.
    pub id: String,
    pub area: Area,
    pub title: String,
    pub model: String,
    pub state: State,
    /// What's going on, for someone who has never opened a terminal.
    pub answer: String,
    pub evidence: Vec<String>,
    #[serde(default)]
    pub fixes: Vec<Fix>,
    #[serde(default)]
    pub steps: Vec<Step>,
    /// Another app that takes over from here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
}

impl Device {
    pub fn new(area: Area, hw: &str, model: impl Into<String>, state: State, answer: impl Into<String>) -> Device {
        Device {
            id: slug(&format!("{}-{hw}", area.key())),
            area,
            title: area.title().into(),
            model: model.into(),
            state,
            answer: answer.into(),
            evidence: vec![],
            fixes: vec![],
            steps: vec![],
            app: None,
        }
    }
    pub fn saw(mut self, line: impl Into<String>) -> Device {
        let l: String = line.into();
        if !l.trim().is_empty() {
            self.evidence.push(l.trim_end().chars().take(400).collect());
        }
        self
    }
    pub fn fix(mut self, id: &str, title: &str) -> Device {
        self.fixes.push(Fix { id: id.into(), title: title.into() });
        self
    }
    pub fn step(mut self, why: impl Into<String>, command: impl Into<String>) -> Device {
        self.steps.push(Step { why: why.into(), command: command.into() });
        self
    }
    pub fn app(mut self, a: &str) -> Device {
        self.app = Some(a.into());
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scan {
    pub devices: Vec<Device>,
    /// What couldn't be looked at, and why. Never left out.
    pub blind: Vec<String>,
    /// There is a way to the internet right now.
    pub online: bool,
}

impl Scan {
    pub fn count(&self, s: State) -> usize {
        self.devices.iter().filter(|d| d.state == s).count()
    }
    pub fn needs(&self) -> usize {
        self.count(State::Needs)
    }
    pub fn headline(&self) -> String {
        let (n, b) = (self.needs(), self.count(State::Better));
        let odd = self.count(State::Wont) + self.count(State::Unsure);
        match (n, b, odd) {
            _ if self.devices.is_empty() => "Nothing could be looked at".into(),
            (0, 0, 0) if !self.blind.is_empty() => "What Drivers could see is working".into(),
            (0, 0, 0) => "Everything Drivers knows about is working".into(),
            (0, 0, 1) => "Nothing needs you. One part has a note".into(),
            (0, 0, _) => format!("Nothing needs you. {odd} parts have a note"),
            (0, 1, _) => "Nothing needs you. One part can be better".into(),
            (0, ..) => format!("Nothing needs you. {b} parts can be better"),
            (1, ..) => "One part needs you".into(),
            _ => format!("{n} parts need you"),
        }
    }
}
