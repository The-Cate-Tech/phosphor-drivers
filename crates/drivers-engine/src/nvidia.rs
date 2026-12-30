// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! NVIDIA: which driver a card needs, what stands in the way, and how it went.

use crate::jobs::{journal, last_install, KEY};
use crate::{Area, Device, State, Step};
use petra_checks::checks::kernel;
use petra_checks::Host;
use serde::{Deserialize, Serialize};

pub const REPO_ID: &str = "cuda-rhel10-x86_64";
pub const REPO_FILE: &str = "/etc/yum.repos.d/cuda-rhel10.repo";
/// On the start line only when Safe Graphics was chosen.
pub const SAFE_MARK: &str = "phosphor.safe=1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Branch {
    #[serde(rename = "current")]
    Current,
    #[serde(rename = "580")]
    Held580,
}

impl Branch {
    pub fn key(self) -> &'static str {
        match self {
            Branch::Current => "current",
            Branch::Held580 => "580",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// Turing and newer: RTX, GTX 16.
    New,
    /// Maxwell, Pascal, Volta: GTX 750 Ti, 900, 10, Titan V. 580 is the last driver for them.
    Last580,
    /// Kepler and older. NVIDIA has stopped.
    Old,
}

/// By chip number. Checked against NVIDIA's own supported-gpus.json of 620.70.10: all
/// 2,332 entries fall on the right side (D14).
pub fn card(device: u32) -> Card {
    match device {
        0x1e00.. => Card::New,
        0x1340.. => Card::Last580,
        _ => Card::Old,
    }
}

/// One driver runs every NVIDIA card in the PC, so they have to agree on a version.
/// 580 also runs newer cards, up to the RTX 40 series.
pub fn branch_for(cards: &[Found]) -> Result<Option<Branch>, &'static str> {
    let usable: Vec<&Found> = cards.iter().filter(|c| card(c.device) != Card::Old && c.driver.as_deref() != Some("vfio-pci")).collect();
    let old = usable.iter().any(|c| card(c.device) == Card::Last580);
    if old && usable.iter().any(|c| c.device >= 0x2900) {
        return Err("Your NVIDIA cards need two different versions of the driver, and only one can be installed. Drivers can't choose which card you'd rather use.");
    }
    Ok(match usable.is_empty() {
        true => None,
        false if old => Some(Branch::Held580),
        false => Some(Branch::Current),
    })
}

/// What's already on this PC, for the plan.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    pub kernel: String,
    pub epel: bool,
    pub repo: bool,
}

pub fn setup(h: &dyn Host) -> Setup {
    Setup { kernel: kernel::running(h).unwrap_or_default(), epel: h.exists("/etc/yum.repos.d/epel.repo"), repo: h.exists(REPO_FILE) }
}

/// Where a driver that's already here came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    None,
    Nvidia,
    RpmFusion,
    ElRepo,
    Installer,
    /// Something with NVIDIA in its name that Drivers doesn't know.
    Other,
}

impl Source {
    pub fn words(self) -> &'static str {
        match self {
            Source::None => "nowhere",
            Source::Nvidia => "NVIDIA's own software source",
            Source::RpmFusion => "RPM Fusion",
            Source::ElRepo => "ELRepo",
            Source::Installer => "NVIDIA's downloaded installer",
            Source::Other => "a source Drivers doesn't know",
        }
    }
}

pub fn source(h: &dyn Host) -> Result<Source, String> {
    let o = h
        .run(&["rpm", "-qa", "--qf", "%{NAME}\n", "*nvidia*", "cuda-drivers*"])
        .map_err(|e| format!("The list of installed software can't be read: rpm {e}"))?;
    if !o.ok() {
        return Err("The list of installed software can't be read".into());
    }
    let p: Vec<&str> = o.out.lines().filter(|l| !l.contains("firmware")).collect();
    let any = |s: &[&str]| p.iter().any(|x| s.iter().any(|s| x.starts_with(s)));
    Ok(if any(&["akmod-nvidia", "xorg-x11-drv-nvidia"]) {
        Source::RpmFusion
    } else if any(&["nvidia-x11-drv"]) {
        Source::ElRepo
    } else if any(&["nvidia-driver", "nvidia-open", "kmod-nvidia-open-dkms", "kmod-nvidia-latest-dkms", "cuda-drivers"]) {
        Source::Nvidia
    } else if h.exists("/usr/bin/nvidia-uninstall") {
        Source::Installer
    } else if any(&["kmod-nvidia"]) {
        Source::Other
    } else {
        Source::None
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boot {
    Off,
    On,
    Unknown,
}

pub fn secure_boot(h: &dyn Host) -> Boot {
    match h.run(&["mokutil", "--sb-state"]).map(|o| o.both()) {
        Ok(t) if t.contains("SecureBoot enabled") => Boot::On,
        // A PC that starts the old way has no Secure Boot at all.
        Ok(t) if t.contains("SecureBoot disabled") || t.contains("not supported") => Boot::Off,
        _ if h.exists("/sys/firmware") && !h.exists("/sys/firmware/efi") => Boot::Off,
        _ => Boot::Unknown,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Known,
    /// Handed over; the blue screen comes at the next start.
    Waiting,
    No,
    Unknown,
}

pub fn key_trust(h: &dyn Host) -> Trust {
    match h.run(&["mokutil", "--test-key", KEY]).map(|o| o.both()) {
        Ok(t) if t.contains("already in the enrollment request") => Trust::Waiting,
        // Only root can see a request that waits. The helper's notes say when it made one;
        // the blue screen uses it up at the next start, taken or not.
        Ok(t) if t.contains("is not enrolled") && handed_over(h) => Trust::Waiting,
        Ok(t) if t.contains("is not enrolled") => Trust::No,
        Ok(t) if t.contains("already enrolled") => Trust::Known,
        _ => Trust::Unknown,
    }
}

fn handed_over(h: &dyn Host) -> bool {
    let started = h.read("/proc/stat").unwrap_or_default().lines().find_map(|l| l.strip_prefix("btime ")?.trim().parse::<u64>().ok());
    let last = journal(h).into_iter().rfind(|r| r.job == "enroll-key" && r.worked);
    h.uid() != 0 && matches!((started, last), (Some(s), Some(r)) if r.time >= s)
}

pub struct System {
    pub id: String,
    pub major: String,
    pub pretty: String,
}

pub fn system(h: &dyn Host) -> System {
    let t = h.read("/etc/os-release").unwrap_or_default();
    let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").trim_matches('"').to_string();
    System { id: get("ID"), major: get("VERSION_ID").split('.').next().unwrap_or("").into(), pretty: get("PRETTY_NAME") }
}

/// Everything that has to be right before the driver goes in. The helper asks again
/// itself, so having the password isn't enough to skip one.
pub fn blockers(h: &dyn Host, b: Branch) -> Vec<Step> {
    let mut v = vec![];
    let mut no = |why: &str, command: &str| v.push(Step { why: why.into(), command: command.into() });
    let s = system(h);
    if s.id != "rocky" || s.major != "10" {
        no("Installing is only tested on Rocky Linux 10. On other systems Drivers shows the way but changes nothing.", "");
        return v;
    }
    if h.text(&["uname", "-m"]).unwrap_or_default().trim() != "x86_64" {
        no("Installing is only tested on ordinary Intel and AMD PCs.", "");
        return v;
    }
    match source(h) {
        Err(e) => no(&format!("{e}, so it's not safe to add a driver now."), ""),
        Ok(Source::None) => {}
        Ok(x) => no(&format!("There's already an NVIDIA driver here, from {}. Two drivers from two places break each other.", x.words()), ""),
    }
    match branch_for(&cards(h)) {
        Ok(Some(x)) if x == b => {}
        Ok(_) => no("This PC has no NVIDIA card that needs this version of the driver.", ""),
        Err(e) => no(e, ""),
    }
    match (kernel::running(h), kernel::installed(h).first()) {
        (Some(now), Some(newest)) if now == *newest => {}
        (Some(_), Some(_)) => no(
            "An update is waiting for a restart. Restart first: the driver is built for the kernel that's running, and it must be the newest one.",
            "systemctl reboot",
        ),
        _ => no("Drivers can't tell which kernel this PC starts with, so it can't build a driver for it.", ""),
    }
    if let Some(gb) = free_gb(h, "/") {
        if gb < 6 {
            no(
                &format!(
                    "The system drive has only {gb} GB free, and building the driver needs about 6. Phosphor Disk can show what takes up the room."
                ),
                "",
            );
        }
    }
    if h.exists(REPO_FILE)
        && b == Branch::Held580
        && last_install(&journal(h)).is_none()
        && h.text(&["rpm", "-qa", "cuda-*"]).is_some_and(|t| !t.trim().is_empty())
    {
        no("Software from NVIDIA's source is already installed here. Holding it at version 580 could stop its updates.", "");
    }
    if !online(h) {
        no("There's no internet connection right now, and the driver has to be downloaded.", "");
    }
    v
}

fn free_gb(h: &dyn Host, path: &str) -> Option<u64> {
    let t = h.text(&["df", "-B1", "--output=avail", path])?;
    t.lines().nth(1)?.trim().parse::<u64>().ok().map(|b| b / 1_000_000_000)
}

/// Is there a way out? Looks only at this PC's own routes and sends nothing.
pub fn online(h: &dyn Host) -> bool {
    let v4 = h.read("/proc/net/route").unwrap_or_default().lines().skip(1).any(|l| l.split_whitespace().nth(1) == Some("00000000"));
    let v6 = h.read("/proc/net/ipv6_route").unwrap_or_default().lines().any(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        f.len() == 10 && f[0].bytes().all(|c| c == b'0') && f[1] == "00" && f[9] != "lo"
    });
    v4 || v6
}

#[derive(Clone, Debug)]
pub struct Found {
    pub place: String,
    pub device: u32,
    pub driver: Option<String>,
    /// It drives the screen the PC started on.
    pub screen: bool,
}

const PCI: &str = "/sys/bus/pci/devices";

pub fn cards(h: &dyn Host) -> Vec<Found> {
    let read = |d: &str, f: &str| h.read(&format!("{PCI}/{d}/{f}")).unwrap_or_default().trim().to_string();
    h.list(PCI)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| read(d, "vendor") == "0x10de" && read(d, "class").starts_with("0x03"))
        .map(|d| Found {
            device: u32::from_str_radix(read(&d, "device").trim_start_matches("0x"), 16).unwrap_or(0),
            driver: h.link(&format!("{PCI}/{d}/driver")).and_then(|l| l.rsplit('/').next().map(String::from)),
            screen: read(&d, "boot_vga") == "1",
            place: d,
        })
        .collect()
}

pub fn in_safe_graphics(h: &dyn Host) -> bool {
    h.read("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == SAFE_MARK)
}

fn built(h: &dyn Host, k: &str) -> bool {
    h.run(&["modinfo", "-k", k, "-n", "nvidia"]).is_ok_and(|o| o.ok())
}

/// The first number that looks like a driver version.
pub fn version(t: &str) -> Option<String> {
    t.split_whitespace()
        .find(|w| {
            w.split('.').count() >= 2
                && w.split('.').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
                && w.starts_with(|c: char| c != '0')
        })
        .map(String::from)
}

pub fn device(h: &dyn Host, c: &Found, model: &str, many: bool, others: bool) -> Device {
    let hw = format!("10de-{:04x}{}", c.device, if many { format!("-{}", c.place) } else { String::new() });
    let make = |s: State, a: String| {
        let d = Device::new(Area::Graphics, &hw, model, s, a).saw(format!(
            "card {} (10de:{:04x}), driver: {}",
            c.place,
            c.device,
            c.driver.as_deref().unwrap_or("none")
        ));
        if c.screen {
            d.saw("your screen starts on this card")
        } else if others {
            d.saw("your screen starts on another graphics card; this one helps with games, video and AI")
        } else {
            d
        }
    };
    if c.driver.as_deref() == Some("vfio-pci") {
        return make(State::Working, "This card is set aside for virtual machines, so Rocky leaves it alone. That's on purpose.".into());
    }
    let ours = last_install(&journal(h)).is_some();
    let from = source(h);

    if let Some(v) = h.read("/proc/driver/nvidia/version").filter(|_| c.driver.as_deref() == Some("nvidia")) {
        let v = version(&v).unwrap_or_default();
        let mut d =
            make(State::Working, format!("NVIDIA's own driver is running{}.", if v.is_empty() { String::new() } else { format!(", version {v}") }));
        let now = kernel::running(h).unwrap_or_default();
        let newest = kernel::installed(h).into_iter().next().unwrap_or_else(|| now.clone());
        if newest != now && !built(h, &newest) {
            d = make(State::Needs, "NVIDIA's driver is running now, but a new kernel is waiting and it has no driver yet. Don't restart: your screen could stay black. Phosphor Doctor can build it.".into())
                .saw(format!("running: {now}"))
                .saw(format!("next: {newest}, no NVIDIA driver built for it"))
                .app("phosphor-doctor");
        } else if card(c.device) == Card::Last580 && from == Ok(Source::Nvidia) && !held(h) {
            d = make(State::Needs, "Your card works, but the next update would replace its driver with a version it can't use, and the screen would go black. Tell the PC to stay on version 580:".into())
                .step("Keep NVIDIA's source on version 580:", format!("sudo dnf config-manager --save --setopt='{REPO_ID}.includepkgs={}'", crate::jobs::HOLD));
        }
        if let Ok(s) = from {
            d = d.saw(format!("the driver came from {}", s.words()));
        }
        return if ours { d.fix("nvidia-go-back", "Go back to the basic driver\u{2026}") } else { d };
    }

    let have = !matches!(from, Ok(Source::None));
    if let (true, Ok(s)) = (have, from.as_ref()) {
        // Installed but not running. Say why, most certain reason first.
        let undo = |d: Device| if ours { d.fix("nvidia-go-back", "Go back to how it was\u{2026}") } else { d };
        if in_safe_graphics(h) {
            return undo(make(State::Needs, "You started with Safe Graphics, so NVIDIA's driver is switched off for now. If your screen stayed black without it, go back to how it was. If you only wanted to look, restart normally.".into()));
        }
        let now = kernel::running(h).unwrap_or_default();
        if !built(h, &now) {
            return undo(
                make(State::Needs, "NVIDIA's driver is installed, but not built for the kernel that's running. Phosphor Doctor can build it.".into())
                    .saw(format!("kernel {now}"))
                    .app("phosphor-doctor"),
            );
        }
        if secure_boot(h) == Boot::On && *s == Source::Nvidia {
            match key_trust(h) {
                Trust::No => {
                    return undo(make(State::Needs, "The driver is ready, but Secure Boot doesn't know it yet. Secure Boot only lets in software it has been told to trust. You do that once, and it stays on.".into())
                        .fix("nvidia-enroll-key", "Tell Secure Boot about the driver\u{2026}"))
                }
                Trust::Waiting => {
                    return undo(make(State::Needs, "Almost there. Restart, and a blue screen asks about the driver's key. Choose Enroll MOK, Continue, Yes, type your code, then Reboot.".into())
                        .step("When your work is saved:", "systemctl reboot"))
                }
                _ => {}
            }
        }
        return undo(make(State::Needs, "NVIDIA's driver is installed but isn't running. If it was just installed, restart once. If you already did, go back to how it was, or let Phosphor Doctor look for the reason.".into())
            .step("When your work is saved:", "systemctl reboot")
            .app("phosphor-doctor"));
    }
    if let Err(e) = from {
        return make(State::Unsure, format!("{e}, so Drivers can't say what this card needs."));
    }

    let basic = c.driver.as_deref() == Some("nouveau");
    let (state, now) = if basic {
        (State::Better, "It runs on the basic driver. The desktop works, but games are slow, and video and AI programs can't use the card.")
    } else {
        (State::Needs, "Nothing is driving this card, so the screen may be slow or stuck at a low resolution.")
    };
    match card(c.device) {
        Card::Old => make(
            if basic { State::Working } else { State::Wont },
            if basic {
                "This card runs on the basic driver, and that's the best there is for it. NVIDIA has stopped making drivers for cards this old. It's fine for the desktop and video, but not for new games or AI.".into()
            } else {
                "NVIDIA has stopped making drivers for cards this old, and the basic driver isn't running on it either. A newer card would work."
                    .into()
            },
        ),
        k => {
            let b = match branch_for(&cards(h)) {
                Ok(b) => b.unwrap_or(Branch::Current),
                Err(e) => return make(state, format!("{now} {e}")),
            };
            let what = match (b, k) {
                (Branch::Current, _) => "NVIDIA's own driver fixes that.",
                (_, Card::Last580) => "NVIDIA's own driver fixes that. Your card needs version 580, the last one made for it. Newer ones install without a complaint and then leave the screen black, so Drivers keeps it on 580.",
                _ => "NVIDIA's own driver fixes that. Your other NVIDIA card needs version 580, and this one works with it too, so Drivers keeps both on 580.",
            };
            let mut d = make(state, format!("{now} {what}"));
            let s = system(h);
            if s.id == "rhel" && s.major == "10" && b == Branch::Current {
                d = d
                    .step("Red Hat has this driver ready-made and signed, so there's nothing to build and no key to enroll. Drivers hasn't been tested with it, so these are steps for you to run. First switch Red Hat's source on:", "sudo subscription-manager repos --enable rhel-10-for-x86_64-extensions-rpms")
                    .step("Then install the driver:", "sudo dnf install kmod-nvidia-open nvidia-driver nvidia-driver-cuda")
                    .step("Then restart:", "systemctl reboot");
                return d;
            }
            for x in blockers(h, b) {
                d = d.step(x.why, x.command);
            }
            let id = if b == Branch::Current { "nvidia-install-current" } else { "nvidia-install-580" };
            if d.steps.is_empty() {
                d.fix(id, "Install NVIDIA's driver\u{2026}")
            } else {
                d
            }
        }
    }
}

/// Is NVIDIA's source told to stay on 580?
pub fn held(h: &dyn Host) -> bool {
    h.read(REPO_FILE).unwrap_or_default().lines().any(|l| l.replace(' ', "").starts_with("includepkgs=") && l.contains("580."))
}

/// After the restart: did it work?
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// The PC hasn't been restarted since.
    NotYet,
    Worked(String),
    /// Started from the Safe Graphics entry.
    Safe,
    /// The blue screen was missed or cancelled.
    KeyMissing,
    Failed,
    /// There's no driver any more, so there is nothing to judge.
    Gone,
}

pub fn verdict(h: &dyn Host, boot_id_then: &str) -> Verdict {
    if h.read("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim() == boot_id_then.trim() {
        return Verdict::NotYet;
    }
    if let Some(v) = h.read("/proc/driver/nvidia/version") {
        if cards(h).iter().any(|c| c.driver.as_deref() == Some("nvidia")) {
            return Verdict::Worked(version(&v).unwrap_or_default());
        }
    }
    if source(h) == Ok(Source::None) {
        return Verdict::Gone;
    }
    if in_safe_graphics(h) {
        return Verdict::Safe;
    }
    if secure_boot(h) == Boot::On && key_trust(h) == Trust::No {
        return Verdict::KeyMissing;
    }
    Verdict::Failed
}
