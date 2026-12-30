// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Every part of the PC that can need a driver. Only reads: the kernel's own lists,
//! its log, and what's plugged in. Nothing is sent anywhere.

use crate::nvidia::{self, Boot};
use crate::tables::{elrepo, firmware, Kernel, Names};
use crate::{Area, Device, Scan, State};
use petra_checks::checks::{kernel, log};
use petra_checks::Host;

const PCI: &str = "/sys/bus/pci/devices";
const USB: &str = "/sys/bus/usb/devices";
const HID: &str = "/sys/bus/hid/devices";

struct Look<'a> {
    h: &'a dyn Host,
    kernel: Option<Kernel>,
    log: Result<Vec<String>, String>,
    names: Names,
    boot: Boot,
    rocky: bool,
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
    parts: Vec<Part>,
}
struct Part {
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
        let parts = all.iter().filter(|i| i.strip_prefix(d.as_str()).is_some_and(|r| r.starts_with(':'))).map(|i| {
            let q = format!("{USB}/{i}");
            let g = |f: &str| hex(&read(h, &format!("{q}/{f}")));
            Part {
                kind: (g("bInterfaceClass"), g("bInterfaceSubClass"), g("bInterfaceProtocol")),
                alias: read(h, &format!("{q}/modalias")),
                driver: driver(h, &q),
                place: i.clone(),
            }
        });
        out.push(Usb {
            id: format!("{}:{}", read(h, &format!("{p}/idVendor")), read(h, &format!("{p}/idProduct"))),
            said: read(h, &format!("{p}/product")),
            parts: parts.collect(),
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

    fn want_firmware(&self, mut d: Device, files: &[String]) -> Device {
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
        d.step("Install it:", format!("sudo dnf install {}", missing.join(" "))).step("Then restart:", "systemctl reboot")
    }

    /// Nothing drives it. Find out what would.
    fn undriven(&self, area: Area, hw: &str, model: &str, alias: &str, place: &str) -> Device {
        let d = Device::new(area, hw, model, State::Unsure, "").saw(format!("{place}: no driver")).saw(alias);
        let Some(k) = &self.kernel else {
            return Device {
                answer: "Nothing drives this part, and the kernel's list of drivers can't be read, so Drivers can't say why.".into(),
                ..d
            };
        };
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
                return Device { state: State::Unsure, answer: format!("Red Hat took the driver for this drive controller out of its kernel. A volunteer project called ELRepo still has it ({pack}). Drivers never changes drive controllers, because a mistake there can cost you your files. Ask someone who knows this PC."), ..d };
            }
            return self.elrepo_steps(Device { state: State::Needs, answer: "Rocky's own kernel has no driver for this part, but it can still work. ELRepo, a well-known volunteer project that makes drivers for Rocky and RHEL, has one.".into(), ..d }, pack);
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
        Device { state: if area == Area::Other { State::Unsure } else { State::Wont }, answer: say.into(), ..d }
    }

    fn elrepo_steps(&self, d: Device, pack: &str) -> Device {
        if !self.rocky {
            return d.step("ELRepo explains how to add it on your system:", "").saw("https://elrepo.org");
        }
        let d = d
            .step("Add ELRepo as a software source:", "sudo dnf install elrepo-release")
            .step("Install the driver:", format!("sudo dnf install {pack}"));
        let d = if self.boot == Boot::Off {
            d
        } else {
            d.step(
                "Secure Boot has to be told to trust ELRepo, once. This asks you to make up a password that you type again after the restart. Use only digits: the blue screen has an American keyboard.",
                "sudo mokutil --import /etc/pki/elrepo/SECURE-BOOT-KEY-elrepo.org.der",
            )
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

    fn radio(&self, d: Device, kind: &str) -> Device {
        let what = if kind == "wlan" { "Wi-Fi" } else { "Bluetooth" };
        match self.blocked(kind) {
            Some(true) => Device { state: State::Needs, answer: format!("{what} works, but it's switched off by a switch or key on the PC itself. Look for a small slider on the side, or a function key with an antenna or an airplane. No program can switch it on."), ..d },
            Some(false) => {
                let c = if kind == "wlan" { "nmcli radio wifi on" } else { "rfkill unblock bluetooth" };
                Device { state: State::Needs, answer: format!("{what} works, but it's switched off."), ..d }.step("Switch it on, here or in the menu at the top right of the screen:", c)
            }
            None => d,
        }
    }

    /// A network part that has its driver.
    fn driven_net(&self, area: Area, hw: &str, model: &str, dev: &str, place: &str, drv: &str) -> Device {
        let d = Device::new(area, hw, model, State::Working, "").saw(format!("{place}: driver {drv}"));
        let n = nets(self.h, dev);
        if !n.is_empty() {
            let d = Device {
                answer: if area == Area::Wifi { "The driver is running and your PC can use it.".into() } else { "The driver is running.".into() },
                ..d
            };
            return if area == Area::Wifi { self.radio(d, "wlan") } else { d };
        }
        let files = self.missing_firmware(place, Some(drv));
        if !files.is_empty() {
            return self.want_firmware(d, &files);
        }
        Device { state: State::Unsure, answer: "The driver is running, but it didn't make a network connection out of this part. Restart once. If that doesn't help, Phosphor Doctor can look for the reason.".into(), ..d }.app("phosphor-doctor")
    }

    fn pci_part(&self, p: &Pci) -> Option<Device> {
        let hw = p.id.replace(':', "-");
        let dev = format!("{PCI}/{}", p.place);
        let model = self.names.pci(&p.id);
        let fine = |a: Area, say: &str| {
            Device::new(a, &hw, &model, State::Working, say).saw(format!("{}: driver {}", p.place, p.driver.as_deref().unwrap_or("none")))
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
                return Some(fine(area, "").saw("Intel RST or RAID mode")).map(|d| Device { state: State::Unsure, answer: "This PC is set to Intel RST or RAID mode. If a drive is missing here, that's the likely reason. It's changed in the PC's BIOS setup, not in Linux, and changing it can stop an installed Windows from starting. Drivers only explains this one.".into(), ..d });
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
                    Device {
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
                    Device {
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

    fn usb_part(&self, u: &Usb, fingers: &Fingers) -> Option<Device> {
        let hw = u.id.replace(':', "-");
        let model = self.names.usb(&u.id).filter(|n| u.said.is_empty() || n.len() > u.said.len()).unwrap_or_else(|| {
            if u.said.is_empty() {
                format!("USB part ({})", u.id)
            } else {
                u.said.clone()
            }
        });
        let fine = |a: Area, say: &str| {
            let drivers: Vec<&str> = u.parts.iter().filter_map(|p| p.driver.as_deref()).collect();
            Device::new(a, &hw, &model, State::Working, say).saw(format!(
                "usb {}: driver {}",
                u.place,
                if drivers.is_empty() { "none".into() } else { drivers.join(", ") }
            ))
        };
        if let Some(can) = fingers.knows(&u.id) {
            return Some(if can {
                fine(Area::Fingerprint, "Linux knows this reader. Set up your finger in GNOME's Settings, under System and then Users.")
            } else {
                Device { state: State::Wont, ..fine(Area::Fingerprint, "The makers of Linux's fingerprint software know this reader, but there's no driver for it. Your password works as always. A USB reader that Linux supports is the way around it.") }
            });
        }
        let has = |c: u8| u.parts.iter().find(|p| p.kind.0 == c);
        if has(0x07).is_some() {
            return Some(
                fine(Area::Printer, "Printers don't need a driver from here. Phosphor Scan sets up printers and scanners.").app("phosphor-scan"),
            );
        }
        // Wi-Fi sticks and controllers call themselves "vendor specific", so ask the lists.
        let bare: Vec<&Part> = u.parts.iter().filter(|p| p.driver.is_none()).collect();
        let driven: Vec<&Part> = u.parts.iter().filter(|p| p.driver.is_some()).collect();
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
        if u.parts.iter().any(|p| p.kind == (0xe0, 1, 1)) {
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
        if let Some(p) = u.parts.iter().find(|p| pad(p.kind)) {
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
        let d = Device::new(Area::Other, &hw, &model, State::Unsure, "Linux has no driver for this, but it may not need one: phones, light strips and some gadgets are used directly by their own program. If it does what you bought it for, there's nothing to do.");
        Some(d.saw(format!("usb {}: no driver", u.place)).saw(bare[0].alias.clone()))
    }

    /// PlayStation and Nintendo controllers work in a basic way without their own driver.
    fn hid(&self) -> Vec<Device> {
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
                let v = Device::new(Area::Controller, &id, name, State::Better, "It works as a simple controller. With its own driver, things like motion, the touchpad and the lights work too. Rocky's kernel leaves that driver out; ELRepo, a well-known volunteer project, has it.")
                    .saw(format!("{d}: driver hid-generic"))
                    .saw(format!("ELRepo has a driver for it: {m} in {pack}"));
                out.push(self.elrepo_steps(v, pack));
            }
        }
        out
    }

    fn built_in_software(&self) -> Option<Device> {
        let o = self.h.run(&["fwupdmgr", "get-updates", "--json", "--no-metadata-check", "--no-unreported-check"]).ok()?;
        let v: serde_json::Value = serde_json::from_str(&o.out).ok()?;
        let n = v["Devices"].as_array().filter(|a| !a.is_empty())?;
        let names: Vec<String> = n.iter().filter_map(|d| d["Name"].as_str().map(String::from)).collect();
        Some(Device::new(Area::Firmware, "updates", names.join(", "), State::Better, "The maker of your PC has published an update for its built-in software. GNOME Software installs it, under Updates. Keep a laptop plugged in while it runs. Drivers never does this itself.").app("gnome-software"))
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

pub fn scan(h: &dyn Host) -> Scan {
    let mut out = Scan { online: nvidia::online(h), ..Default::default() };
    let (pcis, usbs) = (pci(h), usb(h));
    if pcis.is_none() {
        out.blind.push("The list of parts inside the PC can't be read.".into());
    }
    if usbs.is_none() {
        out.blind.push("The list of USB parts can't be read.".into());
    }
    let (pcis, usbs) = (pcis.unwrap_or_default(), usbs.unwrap_or_default());
    let release = kernel::running(h).unwrap_or_default();
    let sys = nvidia::system(h);
    let ids = |v: Vec<&String>| v.into_iter().cloned().collect::<Vec<_>>();
    let l = Look {
        h,
        kernel: Kernel::read(h, &release),
        log: log(h, &["-k", "-b"]),
        names: Names::read(h, &ids(pcis.iter().map(|p| &p.id).collect()), &ids(usbs.iter().map(|u| &u.id).collect())),
        boot: nvidia::secure_boot(h),
        rocky: sys.id == "rocky" && sys.major == "10",
    };
    if let Err(e) = &l.log {
        out.blind.push(format!("Missing firmware can't be seen: {e}"));
    } else if l.log.as_ref().is_ok_and(Vec::is_empty) {
        out.blind.push("Missing firmware can't be seen: the kernel's messages aren't in the log.".into());
    }
    if l.kernel.is_none() {
        out.blind.push("The kernel's own list of drivers can't be read.".into());
    }
    if sys.major != "10" || !["rocky", "rhel", "almalinux"].contains(&sys.id.as_str()) {
        out.blind.push(format!(
            "Drivers' tables are made for Rocky and RHEL 10. This is {}, so some answers may not fit.",
            if sys.pretty.is_empty() { "something else" } else { &sys.pretty }
        ));
    }
    let cards = nvidia::cards(h);
    let screens = pcis.iter().filter(|p| p.class >> 8 == 3).count();
    for c in &cards {
        let twins = cards.iter().filter(|x| x.device == c.device).count() > 1;
        let m = l.names.pci(&format!("10de:{:04x}", c.device));
        out.devices.push(nvidia::device(h, c, &m, twins, screens > 1));
    }
    out.devices.extend(pcis.iter().filter(|p| !(p.vendor == "10de" && p.class >> 8 == 3)).filter_map(|p| l.pci_part(p)));
    let fingers = Fingers::read(h);
    out.devices.extend(usbs.iter().filter_map(|u| l.usb_part(u, &fingers)));
    out.devices.extend(l.hid());
    out.devices.extend(l.built_in_software());
    // The same model twice must not answer to the same name.
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for d in &mut out.devices {
        let n = seen.entry(d.id.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            d.id = format!("{}-{n}", d.id);
        }
    }
    out.devices.sort_by_key(|d| (d.state, d.area != Area::Graphics));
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
    !s.online && s.devices.iter().any(|d| matches!(d.area, Area::Wifi | Area::Wired) && d.state != State::Working)
        || !s.online && !s.devices.iter().any(|d| matches!(d.area, Area::Wifi | Area::Wired))
}
