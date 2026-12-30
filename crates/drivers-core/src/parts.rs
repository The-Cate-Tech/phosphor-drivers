// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Every part of the PC that can need a driver, with one of five plain answers. Only reads:
//! the kernel's own lists, its log, and what's plugged in. Nothing is sent anywhere.
//!
//! NVIDIA cards aren't judged here. `judge.rs` does that, and `nvidia_parts` below puts its
//! verdict in the same list.

use crate::facts::{Facts, Key, ELREPO_CERT};
use crate::judge::{Action, Level, State as Case, Verdict};
use crate::state;
use crate::tables::{elrepo, firmware, Kernel, Names};
use petra_checks::checks::{kernel, log};
use petra_checks::{slug, Host};
use serde::{Deserialize, Serialize};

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

/// Something this app can do about it. `id` never changes between versions: Phosphor Help
/// sends it, never a command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    pub id: String,
    pub title: String,
}

/// Packages that make the part work. The root helper looks the part up again itself and
/// takes them from its own answer, never from whoever asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Install {
    pub packages: Vec<String>,
    /// From ELRepo; otherwise from Rocky itself.
    pub elrepo: bool,
    /// Secure Boot doesn't trust ELRepo yet, so a password for the blue screen is needed.
    pub key: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<Install>,
}

impl Part {
    pub fn new(area: Area, hw: &str, model: impl Into<String>, state: State, answer: impl Into<String>) -> Part {
        Part {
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
            install: None,
        }
    }
    pub fn saw(mut self, line: impl Into<String>) -> Part {
        let l: String = line.into();
        if !l.trim().is_empty() {
            self.evidence.push(l.trim_end().chars().take(400).collect());
        }
        self
    }
    pub fn fix(mut self, id: &str, title: &str) -> Part {
        self.fixes.push(Fix { id: id.into(), title: title.into() });
        self
    }
    pub fn step(mut self, why: impl Into<String>, command: impl Into<String>) -> Part {
        self.steps.push(Step { why: why.into(), command: command.into() });
        self
    }
    pub fn app(mut self, a: &str) -> Part {
        self.app = Some(a.into());
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scan {
    pub parts: Vec<Part>,
    /// What couldn't be looked at, and why. Never left out.
    pub blind: Vec<String>,
    /// There is a way to the internet right now.
    pub online: bool,
}

impl Scan {
    pub fn count(&self, s: State) -> usize {
        self.parts.iter().filter(|d| d.state == s).count()
    }
    pub fn needs(&self) -> usize {
        self.count(State::Needs)
    }
    pub fn headline(&self) -> String {
        let (n, b) = (self.needs(), self.count(State::Better));
        let odd = self.count(State::Wont) + self.count(State::Unsure);
        match (n, b, odd) {
            _ if self.parts.is_empty() => "Nothing could be looked at".into(),
            (0, 0, 0) if !self.blind.is_empty() => "What Drivers could see is working".into(),
            (0, 0, 0) => "Everything Drivers knows about is working".into(),
            (0, 0, 1) => "Nothing needs you. One part has a note".into(),
            (0, 0, _) => format!("Nothing needs you. {odd} parts have a note"),
            (0, 1, _) => "Nothing needs you. One part can be better".into(),
            (0, ..) => format!("Nothing needs you. {b} parts can be better"),
            (1, ..) => "One part needs you".into(),
            (2, ..) => "Two parts need you".into(),
            _ => format!("{n} parts need you"),
        }
    }
}

const PCI: &str = "/sys/bus/pci/devices";
const USB: &str = "/sys/bus/usb/devices";
const HID: &str = "/sys/bus/hid/devices";

struct Look<'a> {
    h: &'a dyn Host,
    kernel: Option<Kernel>,
    log: Result<Vec<String>, String>,
    names: Names,
    rocky: bool,
    f: &'a Facts,
}

/// A part on the PCI bus.
struct Pci {
    place: String,
    id: String,
    vendor: String,
    class: u32,
    alias: String,
    driver: Option<String>,
}

struct Usb {
    place: String,
    id: String,
    said: String,
    faces: Vec<Face>,
}
struct Face {
    kind: (u8, u8, u8),
    alias: String,
    driver: Option<String>,
    place: String,
}

fn read(h: &dyn Host, p: &str) -> String {
    h.read(p).unwrap_or_default().trim().to_string()
}
fn driver(h: &dyn Host, p: &str) -> Option<String> {
    h.link(&format!("{p}/driver")).and_then(|l| l.rsplit('/').next().map(String::from))
}
fn hex(s: &str) -> u8 {
    u8::from_str_radix(s, 16).unwrap_or(0)
}

fn pci(h: &dyn Host) -> Option<Vec<Pci>> {
    let v = h.list(PCI)?.into_iter().map(|d| {
        let p = format!("{PCI}/{d}");
        let g = |f: &str| read(h, &format!("{p}/{f}")).trim_start_matches("0x").to_string();
        Pci {
            id: format!("{}:{}", g("vendor"), g("device")),
            vendor: g("vendor"),
            class: u32::from_str_radix(&g("class"), 16).unwrap_or(0) >> 8,
            alias: read(h, &format!("{p}/modalias")),
            driver: driver(h, &p),
            place: d,
        }
    });
    Some(v.collect())
}

fn usb(h: &dyn Host) -> Option<Vec<Usb>> {
    let all = h.list(USB)?;
    let mut out = vec![];
    for d in all.iter().filter(|d| !d.contains(':') && !d.starts_with("usb")) {
        let p = format!("{USB}/{d}");
        if read(h, &format!("{p}/bDeviceClass")) == "09" {
            continue;
        }
        let faces = all.iter().filter(|i| i.strip_prefix(d.as_str()).is_some_and(|r| r.starts_with(':'))).map(|i| {
            let q = format!("{USB}/{i}");
            let g = |f: &str| hex(&read(h, &format!("{q}/{f}")));
            Face {
                kind: (g("bInterfaceClass"), g("bInterfaceSubClass"), g("bInterfaceProtocol")),
                alias: read(h, &format!("{q}/modalias")),
                driver: driver(h, &q),
                place: i.clone(),
            }
        });
        out.push(Usb {
            id: format!("{}:{}", read(h, &format!("{p}/idVendor")), read(h, &format!("{p}/idProduct"))),
            said: read(h, &format!("{p}/product")),
            faces: faces.collect(),
            place: d.clone(),
        });
    }
    Some(out)
}

/// The network cards the kernel made out of a part. In a virtual machine they sit one step deeper.
fn nets(h: &dyn Host, dev: &str) -> Vec<String> {
    let at = |d: &str| h.list(&format!("{d}/net")).unwrap_or_default();
    let mut v = at(dev);
    if v.is_empty() {
        v = h.list(dev).unwrap_or_default().iter().filter(|c| c.starts_with("virtio")).flat_map(|c| at(&format!("{dev}/{c}"))).collect();
    }
    v
}

impl Look<'_> {
    /// Firmware the kernel asked for on behalf of this part and didn't get.
    fn missing_firmware(&self, place: &str, drv: Option<&str>) -> Vec<String> {
        let Ok(log) = &self.log else { return vec![] };
        let mut v: Vec<String> = log
            .iter()
            .filter(|l| l.contains(place) || drv.is_some_and(|d| l.starts_with(&format!("{d} "))))
            .filter_map(|l| firmware_name(l))
            .collect();
        v.dedup();
        v
    }

    fn want_firmware(&self, mut d: Part, files: &[String]) -> Part {
        let mut packs: Vec<&str> = files.iter().map(|f| firmware(f)).collect();
        packs.sort();
        packs.dedup();
        d.evidence.extend(files.iter().take(4).map(|f| format!("firmware not found: {f}")));
        let have = |p: &str| self.h.run(&["rpm", "-q", p]).is_ok_and(|o| o.ok());
        let missing: Vec<&str> = packs.iter().copied().filter(|p| !have(p)).collect();
        if missing.is_empty() {
            d.state = State::Unsure;
            d.answer = "Linux has a driver for this part, but not the small program (firmware) that belongs in it. The package it should be in is installed, so the part may be too new for this version of Rocky. An update may bring it.".into();
            return d.step("Get the newest updates, then restart:", "sudo dnf upgrade");
        }
        d.state = State::Needs;
        d.answer =
            "Linux has the driver, but a small program that belongs in this part (its firmware) isn't installed. It's one ordinary Rocky package."
                .into();
        let command = format!("sudo dnf install {}", missing.join(" "));
        self.offer(d, &missing, false).step("Install it:", command).step("Then restart:", "systemctl reboot")
    }

    /// Nothing drives it. Find out what would.
    fn undriven(&self, area: Area, hw: &str, model: &str, alias: &str, place: &str) -> Part {
        let d = Part::new(area, hw, model, State::Unsure, "").saw(format!("{place}: no driver")).saw(alias);
        let Some(k) = &self.kernel else {
            return Part {
                answer: "Nothing drives this part, and the kernel's list of drivers can't be read, so Drivers can't say why.".into(),
                ..d
            };
        };
        // An installed ELRepo driver is in the kernel's list, too. What's missing then is the
        // restart or the PC's trust, not a reason to look for.
        if let Some((pack, _)) = elrepo(alias).filter(|e| area != Area::Storage && self.f.kmods.contains_key(e.0)) {
            return self.elrepo_steps(d, pack);
        }
        if let Some(m) = k.driver(alias) {
            let files = self.missing_firmware(place, None);
            if !files.is_empty() {
                return self.want_firmware(d, &files);
            }
            let mut d = d.saw(format!("the kernel has a driver for it: {m}"));
            let said = self.log.iter().flatten().filter(|l| l.contains(place)).rev().take(4).cloned().collect::<Vec<_>>();
            d.evidence.extend(said.into_iter().rev());
            d.answer = match &self.log {
                Ok(_) => "Linux has a driver for this part, but it didn't start. Restart once. If that doesn't help, Phosphor Doctor can look for the reason.".into(),
                Err(e) => format!("Linux has a driver for this part, but it didn't start. {e} That's where the reason would be."),
            };
            return d.app("phosphor-doctor");
        }
        if let Some((pack, m)) = elrepo(alias) {
            let d = d.saw(format!("ELRepo has a driver for it: {m} in {pack}"));
            if area == Area::Storage {
                return Part { state: State::Unsure, answer: format!("Red Hat took the driver for this drive controller out of its kernel. A volunteer project called ELRepo still has it ({pack}). Drivers never changes drive controllers, because a mistake there can cost you your files. Ask someone who knows this PC."), ..d };
            }
            return self.elrepo_steps(Part { state: State::Needs, answer: "Rocky's own kernel has no driver for this part, but it can still work. ELRepo, a well-known volunteer project that makes drivers for Rocky and RHEL, has one.".into(), ..d }, pack);
        }
        let say = match area {
            Area::Wifi => "There's no driver for this Wi-Fi in Rocky's kernel or at ELRepo, so it won't work on this system. Cards that work without any extra steps: Intel AX200 and AX210, and MediaTek MT7921 and MT7922. For a USB stick, look for one with the MediaTek MT7612U chip.",
            Area::Wired => "There's no driver for this network card in Rocky's kernel or at ELRepo. Most USB network adapters work without any extra steps.",
            Area::Bluetooth => "There's no driver for this Bluetooth part. A small USB Bluetooth adapter is the easy way out.",
            Area::Graphics => "This graphics card is newer than Rocky's kernel, or too unusual for it. The screen works in a basic way. A Rocky update may bring a driver later.",
            Area::Sound => "Rocky's kernel has no driver for this sound card. A USB headset or USB sound card works without any extra steps.",
            Area::Storage => "Rocky's kernel has no driver for this drive controller, so drives connected to it can't be seen.",
            Area::Controller => "There's no driver for this controller in Rocky's kernel or at ELRepo.",
            _ => "Rocky's kernel has no driver for this part, and neither does ELRepo.",
        };
        Part { state: if area == Area::Other { State::Unsure } else { State::Wont }, answer: say.into(), ..d }
    }

    /// Let the app do it, where it knows the way.
    fn offer(&self, mut d: Part, packages: &[&str], elrepo: bool) -> Part {
        if self.rocky && !self.f.image && self.f.arch == "x86_64" {
            let key = elrepo && self.f.secure_boot == Some(true) && self.f.elrepo_key != Some(Key::Trusted);
            d.install = Some(Install { packages: packages.iter().map(|p| p.to_string()).collect(), elrepo, key });
            d = d.fix("part-install", "Install it for me");
        }
        d
    }

    fn elrepo_steps(&self, d: Part, pack: &str) -> Part {
        if !self.rocky {
            return d.step("ELRepo explains how to add it on your system:", "").saw("https://elrepo.org");
        }
        let secure = self.f.secure_boot == Some(true);
        // It's there already. What's still missing is the restart, or the PC's trust.
        if let Some(when) = self.f.kmods.get(pack) {
            let d = d.saw(format!("{pack} is installed"));
            return match self.f.elrepo_key {
                Some(Key::Waiting) if secure => Part { state: State::Needs, answer: "Its driver is installed. Restart, and say yes on the blue screen: Enroll MOK, Continue, Yes, then the password.".into(), ..d }
                    .fix("restart", "Restart")
                    .fix("key-trust", "Lost the password? Get a new one"),
                Some(Key::NotYet) if secure => Part { state: State::Needs, answer: "Its driver is installed, but Secure Boot blocks it: this PC doesn't trust ELRepo's key yet. The blue screen after a restart may have been missed.".into(), ..d }
                    .fix("key-trust", "Hand the key over again")
                    .step("Hand the key over. It asks you to make up a password:", format!("sudo mokutil --import {ELREPO_CERT}")),
                _ if *when > self.f.boot_time => Part { state: State::Needs, answer: "Its driver is installed. It takes over at the next start.".into(), ..d }.fix("restart", "Restart"),
                _ => Part { state: State::Unsure, answer: format!("Its driver ({pack}) is installed, but it isn't running. It may not fit the kernel that's running now. Install the latest updates, then restart."), ..d }.step("Get the latest updates:", "sudo dnf upgrade"),
            };
        }
        let d = self.offer(d, &[pack], true);
        let d = if self.f.packages.contains_key("elrepo-release") {
            d
        } else {
            d.step("Add ELRepo as a software source:", "sudo dnf install elrepo-release")
        };
        let d = d.step("Install the driver:", format!("sudo dnf install {pack}"));
        let d = if secure && self.f.elrepo_key != Some(Key::Trusted) {
            d.step(
                "Secure Boot has to be told to trust ELRepo, once. This asks you to make up a password that you type again after the restart. Use only digits: the blue screen may not know your keyboard.",
                format!("sudo mokutil --import {ELREPO_CERT}"),
            )
        } else {
            d
        };
        d.step("Then restart. If a blue screen appears, choose Enroll MOK, Continue, Yes, and type that password:", "systemctl reboot")
    }

    fn blocked(&self, kind: &str) -> Option<bool> {
        let r = "/sys/class/rfkill";
        let all = self.h.list(r)?;
        let v: Vec<(bool, bool)> = all
            .iter()
            .filter(|x| read(self.h, &format!("{r}/{x}/type")) == kind)
            .map(|x| (read(self.h, &format!("{r}/{x}/hard")) == "1", read(self.h, &format!("{r}/{x}/soft")) == "1"))
            .collect();
        if v.iter().any(|x| x.0) {
            Some(true)
        } else if v.iter().any(|x| x.1) {
            Some(false)
        } else {
            None
        }
    }

    fn radio(&self, d: Part, kind: &str) -> Part {
        let what = if kind == "wlan" { "Wi-Fi" } else { "Bluetooth" };
        match self.blocked(kind) {
            Some(true) => Part { state: State::Needs, answer: format!("{what} works, but it's switched off by a switch or key on the PC itself. Look for a small slider on the side, or a function key with an antenna or an airplane. No program can switch it on."), ..d },
            Some(false) => {
                let c = if kind == "wlan" { "nmcli radio wifi on" } else { "rfkill unblock bluetooth" };
                Part { state: State::Needs, answer: format!("{what} works, but it's switched off."), ..d }.step("Switch it on, here or in the menu at the top right of the screen:", c)
            }
            None => d,
        }
    }

    /// A network part that has its driver.
    fn driven_net(&self, area: Area, hw: &str, model: &str, dev: &str, place: &str, drv: &str) -> Part {
        let d = Part::new(area, hw, model, State::Working, "").saw(format!("{place}: driver {drv}"));
        let n = nets(self.h, dev);
        if !n.is_empty() {
            let d = Part {
                answer: if area == Area::Wifi { "The driver is running and your PC can use it.".into() } else { "The driver is running.".into() },
                ..d
            };
            return if area == Area::Wifi { self.radio(d, "wlan") } else { d };
        }
        let files = self.missing_firmware(place, Some(drv));
        if !files.is_empty() {
            return self.want_firmware(d, &files);
        }
        Part { state: State::Unsure, answer: "The driver is running, but it didn't make a network connection out of this part. Restart once. If that doesn't help, Phosphor Doctor can look for the reason.".into(), ..d }.app("phosphor-doctor")
    }

    fn pci_part(&self, p: &Pci) -> Option<Part> {
        let hw = p.id.replace(':', "-");
        let dev = format!("{PCI}/{}", p.place);
        let model = self.names.pci(&p.id);
        let fine = |a: Area, say: &str| {
            Part::new(a, &hw, &model, State::Working, say).saw(format!("{}: driver {}", p.place, p.driver.as_deref().unwrap_or("none")))
        };
        // Class: 0x0280 is Wi-Fi, 0x0200 wired, 0x03xx graphics, and so on.
        let area = match p.class {
            0x0280 | 0x0d11 | 0x0d20 | 0x0d21 => Area::Wifi,
            0x0200..=0x02ff => Area::Wired,
            0x0300..=0x03ff => Area::Graphics,
            0x0401 | 0x0403 => Area::Sound,
            0x0100..=0x01ff => Area::Storage,
            0x0480 if p.vendor == "8086" => Area::Camera,
            _ => return None,
        };
        let Some(drv) = p.driver.as_deref() else {
            // The processor's own part for finding drives; the drives show up without it.
            if area == Area::Storage && p.class == 0x0104 && p.vendor == "8086" {
                return Some(fine(area, "").saw("Intel RST or RAID mode")).map(|d| Part { state: State::Unsure, answer: "This PC is set to Intel RST or RAID mode. If a drive is missing here, that's the likely reason. It's changed in the PC's BIOS setup, not in Linux, and changing it can stop an installed Windows from starting. Drivers only explains this one.".into(), ..d });
            }
            if area == Area::Camera {
                return None;
            }
            return Some(self.undriven(area, &hw, &model, &p.alias, &p.place));
        };
        Some(match area {
            Area::Wifi | Area::Wired => self.driven_net(area, &hw, &model, &dev, &p.place, drv),
            Area::Graphics => {
                let files = self.missing_firmware(&p.place, None);
                let d = fine(area, "The driver is running. It's part of Linux, so there's nothing to install.");
                if files.is_empty() || matches!(drv, "simple-framebuffer") {
                    d
                } else {
                    // The card can run fine without an optional file, so this isn't an alarm.
                    let d = self.want_firmware(d, &files);
                    Part {
                        state: if d.state == State::Needs { State::Better } else { State::Working },
                        answer: if d.state == State::Needs {
                            "The driver is running, but some of the card's firmware isn't installed, so part of it may be slow or switched off."
                                .into()
                        } else {
                            "The driver is running. It's part of Linux, so there's nothing to install.".into()
                        },
                        steps: if d.state == State::Needs { d.steps.clone() } else { vec![] },
                        ..d
                    }
                }
            }
            Area::Sound => {
                let files = self.missing_firmware(&p.place, None);
                let cards = self.h.read("/proc/asound/cards").unwrap_or_default();
                if !files.is_empty() && !cards.contains('[') {
                    self.want_firmware(fine(area, ""), &files)
                } else if cards.contains('[') {
                    fine(area, "The driver is running. If you hear nothing, the wrong speaker may be chosen; Phosphor Doctor checks that.")
                } else {
                    Part {
                        state: State::Unsure,
                        ..fine(area, "The driver is running, but no sound card came out of it. Phosphor Doctor can look for the reason.")
                    }
                    .app("phosphor-doctor")
                }
            }
            Area::Storage => fine(area, "The driver is running."),
            Area::Camera => return None,
            _ => return None,
        })
    }

    fn usb_part(&self, u: &Usb, fingers: &Fingers) -> Option<Part> {
        let hw = u.id.replace(':', "-");
        let model = self.names.usb(&u.id).filter(|n| u.said.is_empty() || n.len() > u.said.len()).unwrap_or_else(|| {
            if u.said.is_empty() {
                format!("USB part ({})", u.id)
            } else {
                u.said.clone()
            }
        });
        let fine = |a: Area, say: &str| {
            let drivers: Vec<&str> = u.faces.iter().filter_map(|p| p.driver.as_deref()).collect();
            Part::new(a, &hw, &model, State::Working, say).saw(format!(
                "usb {}: driver {}",
                u.place,
                if drivers.is_empty() { "none".into() } else { drivers.join(", ") }
            ))
        };
        if let Some(can) = fingers.knows(&u.id) {
            return Some(if can {
                fine(Area::Fingerprint, "Linux knows this reader. Set up your finger in GNOME's Settings, under System and then Users.")
            } else {
                Part { state: State::Wont, ..fine(Area::Fingerprint, "The makers of Linux's fingerprint software know this reader, but there's no driver for it. Your password works as always. A USB reader that Linux supports is the way around it.") }
            });
        }
        let has = |c: u8| u.faces.iter().find(|p| p.kind.0 == c);
        if has(0x07).is_some() {
            return Some(
                fine(Area::Printer, "Printers don't need a driver from here. Phosphor Scan sets up printers and scanners.").app("phosphor-scan"),
            );
        }
        // Wi-Fi sticks and controllers call themselves "vendor specific", so ask the lists.
        let bare: Vec<&Face> = u.faces.iter().filter(|p| p.driver.is_none()).collect();
        let driven: Vec<&Face> = u.faces.iter().filter(|p| p.driver.is_some()).collect();
        if let Some(p) = driven.iter().find(|p| !nets(self.h, &format!("{USB}/{}", p.place)).is_empty()) {
            let n = nets(self.h, &format!("{USB}/{}", p.place));
            let wifi =
                n.iter().any(|n| self.h.exists(&format!("/sys/class/net/{n}/wireless")) || self.h.exists(&format!("/sys/class/net/{n}/phy80211")));
            return Some(self.driven_net(
                if wifi { Area::Wifi } else { Area::Wired },
                &hw,
                &model,
                &format!("{USB}/{}", p.place),
                &p.place,
                p.driver.as_deref().unwrap_or(""),
            ));
        }
        if u.faces.iter().any(|p| p.kind == (0xe0, 1, 1)) {
            if driven.is_empty() {
                return Some(self.undriven(Area::Bluetooth, &hw, &model, &bare.first()?.alias, &u.place));
            }
            let d = fine(Area::Bluetooth, "The driver is running.");
            let files: Vec<String> = self.log.iter().flatten().filter(|l| l.starts_with("Bluetooth: hci")).filter_map(|l| firmware_name(l)).collect();
            let up = self.h.list("/sys/class/bluetooth").is_some_and(|v| v.iter().any(|x| x.starts_with("hci")));
            return Some(if !up && !files.is_empty() { self.want_firmware(d, &files) } else { self.radio(d, "bluetooth") });
        }
        if let Some(p) = has(0x0e) {
            return Some(if p.driver.is_some() {
                fine(Area::Camera, "The driver is running.")
            } else {
                self.undriven(Area::Camera, &hw, &model, &p.alias, &p.place)
            });
        }
        let pad = |k: (u8, u8, u8)| matches!(k, (0xff, 0x5d, _) | (0xff, 0x47, 0xd0));
        if let Some(p) = u.faces.iter().find(|p| pad(p.kind)) {
            return Some(match &p.driver {
                Some(_) => fine(Area::Controller, "The driver is running."),
                None => self.undriven(Area::Controller, &hw, &model, &p.alias, &p.place),
            });
        }
        if has(0x01).is_some_and(|p| p.driver.is_some()) {
            return Some(fine(Area::Sound, "The driver is running."));
        }
        if !driven.is_empty() || bare.is_empty() {
            return None;
        }
        // Nothing at all drives it. Say so only if someone knows a driver, or it could matter.
        let known = bare.iter().find(|p| elrepo(&p.alias).is_some() || self.kernel.as_ref().is_some_and(|k| k.driver(&p.alias).is_some()));
        if let Some(p) = known {
            let m = elrepo(&p.alias).map(|e| e.1).or_else(|| self.kernel.as_ref()?.driver(&p.alias)).unwrap_or("");
            return Some(self.undriven(guess(m), &hw, &model, &p.alias, &p.place));
        }
        if bare.iter().all(|p| p.kind.0 != 0xff) {
            return None;
        }
        let d = Part::new(Area::Other, &hw, &model, State::Unsure, "Linux has no driver for this, but it may not need one: phones, light strips and some gadgets are used directly by their own program. If it does what you bought it for, there's nothing to do.");
        Some(d.saw(format!("usb {}: no driver", u.place)).saw(bare[0].alias.clone()))
    }

    /// PlayStation and Nintendo controllers work in a basic way without their own driver.
    fn hid(&self) -> Vec<Part> {
        let mut out = vec![];
        for d in self.h.list(HID).unwrap_or_default() {
            let p = format!("{HID}/{d}");
            let alias = read(self.h, &format!("{p}/modalias"));
            if driver(self.h, &p).as_deref() != Some("hid-generic") {
                continue;
            }
            // `hid:b0003g0001v0000054Cp00000CE6`
            let id = alias.split_once('v').and_then(|(_, r)| Some(format!("{}-{}", r.get(4..8)?, r.get(13..17)?))).unwrap_or_default().to_lowercase();
            if let Some((pack, m)) = elrepo(&alias) {
                let name = read(self.h, &format!("{p}/uevent"))
                    .lines()
                    .find_map(|l| l.strip_prefix("HID_NAME=").map(String::from))
                    .unwrap_or_else(|| "Game controller".into());
                let v = Part::new(Area::Controller, &id, name, State::Better, "It works as a simple controller. With its own driver, things like motion, the touchpad and the lights work too. Rocky's kernel leaves that driver out; ELRepo, a well-known volunteer project, has it.")
                    .saw(format!("{d}: driver hid-generic"))
                    .saw(format!("ELRepo has a driver for it: {m} in {pack}"));
                out.push(self.elrepo_steps(v, pack));
            }
        }
        out
    }

    fn built_in_software(&self) -> Option<Part> {
        let o = self.h.run(&["fwupdmgr", "get-updates", "--json", "--no-metadata-check", "--no-unreported-check"]).ok()?;
        let v: serde_json::Value = serde_json::from_str(&o.out).ok()?;
        let n = v["Devices"].as_array().filter(|a| !a.is_empty())?;
        let names: Vec<String> = n.iter().filter_map(|d| d["Name"].as_str().map(String::from)).collect();
        Some(Part::new(Area::Firmware, "updates", names.join(", "), State::Better, "The maker of your PC has published an update for its built-in software. GNOME Software installs it, under Updates. Keep a laptop plugged in while it runs. Drivers never does this itself.").app("gnome-software"))
    }
}

fn guess(module: &str) -> Area {
    match module {
        m if ["rtw", "rtl8", "mt76", "mt79", "ath", "rt2", "brcm", "wl", "carl", "r8712", "zd12"].iter().any(|p| m.starts_with(p)) => Area::Wifi,
        "xpad" => Area::Controller,
        "btusb" => Area::Bluetooth,
        "uvcvideo" => Area::Camera,
        m if m.starts_with("snd") => Area::Sound,
        _ => Area::Other,
    }
}

/// The file a kernel message complains about.
fn firmware_name(l: &str) -> Option<String> {
    let bad = l.contains("Direct firmware load for")
        || l.contains("ailed to load")
        || l.contains("file not found")
        || l.contains("no suitable firmware found")
        || l.contains("equest_firmware");
    if !bad {
        return None;
    }
    let trim = |w: &str| w.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_string();
    if let Some((_, r)) = l.split_once("firmware load for ") {
        return r.split_whitespace().next().map(trim);
    }
    l.split_whitespace().map(trim).find(|w| [".bin", ".ucode", ".fw", ".sfi", ".hcd", ".ri", ".tplg", ".pnvm"].iter().any(|e| w.ends_with(e)))
}

/// What Linux's fingerprint software says about readers, from its own list.
struct Fingers {
    can: Vec<String>,
    cannot: Vec<String>,
}

impl Fingers {
    fn read(h: &dyn Host) -> Fingers {
        let (mut can, mut cannot, mut known_bad) = (vec![], vec![], false);
        for l in h.read("/usr/lib/udev/hwdb.d/60-autosuspend-libfprint-2.hwdb").unwrap_or_default().lines() {
            if l.starts_with('#') {
                if l.contains("nsupported") {
                    known_bad = true;
                } else if l.contains("upported by") {
                    known_bad = false;
                }
            } else if let Some(r) = l.strip_prefix("usb:v") {
                if let (Some(v), Some(p)) = (r.get(..4), r.get(5..9)) {
                    let id = format!("{v}:{p}").to_lowercase();
                    if known_bad { &mut cannot } else { &mut can }.push(id);
                }
            }
        }
        Fingers { can, cannot }
    }
    fn knows(&self, id: &str) -> Option<bool> {
        if self.can.iter().any(|x| x == id) {
            Some(true)
        } else {
            self.cannot.iter().any(|x| x == id).then_some(false)
        }
    }
}

/// Is there a way out to the internet?
pub fn online(h: &dyn Host) -> bool {
    let v4 = h.read("/proc/net/route").unwrap_or_default().lines().skip(1).any(|l| l.split_whitespace().nth(1) == Some("00000000"));
    let v6 = h.read("/proc/net/ipv6_route").unwrap_or_default().lines().any(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        f.len() == 10 && f[0].bytes().all(|c| c == b'0') && f[1] == "00" && f[9] != "lo"
    });
    v4 || v6
}

/// The NVIDIA cards, with the verdict on them as their answer.
fn nvidia_parts(f: &Facts, v: &Verdict) -> Vec<Part> {
    let several = f.cards.len() > 1;
    let one = |c: &crate::facts::Card| {
        let hw = format!("10de-{}", c.id);
        let p = |state, answer: String| {
            let driver = c.driver.as_deref().unwrap_or("none");
            Part::new(Area::Graphics, &hw, &c.name, state, answer).saw(format!("{}: driver {driver}", c.at)).saw(c.role(several))
        };
        if c.lent() {
            return p(State::Working, "It's reserved for virtual machines, so this system leaves it alone.".into());
        }
        if matches!(c.needs, Some(crate::cards::Needs::TooOld(_))) && v.state != Case::TooOld {
            return p(
                State::Wont,
                "NVIDIA stopped making drivers for this card before Rocky 10 came out. It does nothing while another card uses NVIDIA's driver."
                    .into(),
            );
        }
        let state = match (v.state, v.level) {
            (_, Level::Good) | (Case::TooOld, _) => State::Working,
            (_, Level::Act) => State::Needs,
            _ => State::Unsure,
        };
        let mut x = p(state, format!("{}. {}", v.title, v.text));
        for a in &v.actions {
            x = match a {
                Action::Setup => x.fix("nvidia-setup", "Set it up for me"),
                Action::How => x.fix("nvidia-how", "Show me how"),
                Action::Trust => x.fix("key-trust", "Hand the key over again"),
                Action::Restart => x.fix("restart", "Restart"),
                Action::UseKernel(_) => x.fix("use-kernel", "Start the kernel that works"),
                Action::Remove => x.fix("nvidia-remove", "Take the driver out"),
            };
        }
        x.steps = v.hand.iter().map(|(why, c)| Step { why: why.clone(), command: c.clone() }).collect();
        x
    };
    f.cards.iter().filter(|c| c.nvidia()).map(one).collect()
}

/// `updates`: also ask whether the PC's maker has new built-in software. That takes longest.
pub fn scan(h: &dyn Host, f: &Facts, v: &Verdict, updates: bool) -> Scan {
    let mut out = Scan { online: online(h), ..Default::default() };
    let (pcis, usbs) = (pci(h), usb(h));
    if pcis.is_none() {
        out.blind.push("The list of parts inside the PC can't be read.".into());
    }
    if usbs.is_none() {
        out.blind.push("The list of USB parts can't be read.".into());
    }
    let (pcis, usbs) = (pcis.unwrap_or_default(), usbs.unwrap_or_default());
    let release = kernel::running(h).unwrap_or_default();
    let ids = |v: Vec<&String>| v.into_iter().cloned().collect::<Vec<_>>();
    let mut seen = log(h, &["-k", "-b"]);
    if !seen.as_ref().is_ok_and(|l| !l.is_empty()) {
        // Not every account may read the kernel's log. The check after each start can, and
        // writes down which firmware was missing.
        let note = h.read(&format!("{}/boot.json", state::DIR)).and_then(|t| serde_json::from_str::<state::Boot>(&t).ok());
        if let Some(b) = note.filter(|b| !b.boot.is_empty() && b.boot == f.boot_id) {
            let l = b.firmware.iter().map(|(at, file)| format!("driver {at}: Direct firmware load for {file} failed"));
            seen = Ok(std::iter::once("from the check after the start".to_string()).chain(l).collect());
        }
    }
    let l = Look {
        h,
        kernel: Kernel::read(h, &release),
        log: seen,
        names: Names::read(h, &ids(pcis.iter().map(|p| &p.id).collect()), &ids(usbs.iter().map(|u| &u.id).collect())),
        rocky: f.os_id == "rocky" && f.os_version.split('.').next() == Some("10"),
        f,
    };
    if let Err(e) = &l.log {
        out.blind.push(format!("Missing firmware can't be seen: {e}"));
    } else if l.log.as_ref().is_ok_and(Vec::is_empty) {
        out.blind.push("Missing firmware can't be seen: the kernel's messages aren't in the log.".into());
    }
    if l.kernel.is_none() {
        out.blind.push("The kernel's own list of drivers can't be read.".into());
    }
    if f.os_version.split('.').next() != Some("10") || !["rocky", "rhel", "almalinux"].contains(&f.os_id.as_str()) {
        out.blind.push(format!(
            "Drivers' tables are made for Rocky and RHEL 10. This is {}, so some answers may not fit.",
            if f.os_name.is_empty() { "something else" } else { &f.os_name }
        ));
    }
    out.parts = nvidia_parts(f, v);
    out.parts.extend(pcis.iter().filter(|p| !(p.vendor == "10de" && p.class >> 8 == 3)).filter_map(|p| l.pci_part(p)));
    let fingers = Fingers::read(h);
    out.parts.extend(usbs.iter().filter_map(|u| l.usb_part(u, &fingers)));
    out.parts.extend(l.hid());
    if updates {
        out.parts.extend(l.built_in_software());
    }
    // The same model twice must not answer to the same name.
    let mut names: std::collections::HashMap<String, usize> = Default::default();
    for d in &mut out.parts {
        let n = names.entry(d.id.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            d.id = format!("{}-{n}", d.id);
        }
    }
    out.parts.sort_by_key(|d| (d.state, d.area != Area::Graphics));
    out
}

/// Shown when the missing driver is the way to the internet itself.
pub const PHONE: [&str; 5] = [
    "Plug your phone into the PC with its USB cable, one that can also carry files.",
    "On Android: open Settings, search for \u{201c}USB tethering\u{201d}, and switch it on. If it's greyed out, unlock the phone and plug the cable in again.",
    "On an iPhone: open Settings, Personal Hotspot, and switch on Allow Others to Join. Tap Trust if it asks.",
    "The PC connects by itself within a few seconds. The phone's internet is used, so it's best to have the phone on Wi-Fi.",
    "A network cable from the router works too, if one reaches.",
];

pub fn cut_off(s: &Scan) -> bool {
    !s.online && s.parts.iter().any(|d| matches!(d.area, Area::Wifi | Area::Wired) && d.state != State::Working)
        || !s.online && !s.parts.iter().any(|d| matches!(d.area, Area::Wifi | Area::Wired))
}
