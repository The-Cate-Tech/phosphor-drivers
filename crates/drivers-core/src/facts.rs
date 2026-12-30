// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What is in this PC and how it's doing. Only reads, and needs no special rights.

use crate::cards::{self, Needs};
use crate::run::{run, Out};
use crate::state::{self, Boot, LastGood, Setup};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

/// ELRepo's Secure Boot key, as its release package brings it.
pub const ELREPO_CERT: &str = "/etc/pki/elrepo/SECURE-BOOT-KEY-elrepo.org.der";
const LOCAL_CERTS: [&str; 2] = ["/var/lib/dkms/mok.pub", "/etc/pki/akmods/certs/public_key.der"];
/// This word on the kernel's command line means: started with Safe Graphics.
pub const SAFE_MARK: &str = "phosphor.safe_graphics=1";
/// No dashes in it: GRUB takes the last two dashes apart as version and release, and only
/// `<machine>-0-<one word>` sorts below the kernels.
pub const SAFE_ENTRY: &str = "phosphor_safe_graphics";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub at: String,
    pub vendor: String,
    pub id: String,
    pub name: String,
    pub driver: Option<String>,
    /// A screen is plugged into it. `None`: can't be seen without a driver.
    pub screen: Option<bool>,
    /// The PC's firmware started on this one.
    pub first: bool,
    /// Only for NVIDIA.
    pub needs: Option<Needs>,
}

impl Card {
    pub fn nvidia(&self) -> bool {
        self.vendor == "10de"
    }
    pub fn lent(&self) -> bool {
        self.driver.as_deref() == Some("vfio-pci")
    }
    /// What it does here, in a few words.
    pub fn role(&self, several: bool) -> &'static str {
        match (self.lent(), self.screen, self.first) {
            (true, ..) => "set aside for virtual machines",
            (_, Some(true), _) | (_, None, true) => "drives your screen",
            (_, Some(false), _) if several => "no screen attached, free for AI, video and rendering",
            _ => "",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Works {
    Yes,
    NoDriver,
    /// A driver took it, but it never came up.
    Stuck,
}

/// Wi-Fi, network, Bluetooth, sound.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub at: String,
    pub kind: String,
    pub name: String,
    pub driver: Option<String>,
    pub works: Works,
    pub firmware: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Route {
    /// The one this app uses.
    Elrepo,
    /// Somebody else's packages; the words say whose.
    Other(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Key {
    Trusted,
    /// Handed over; the blue screen comes at the next restart.
    Waiting,
    NotYet,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Smi {
    pub worked: bool,
    pub said: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Facts {
    pub os_id: String,
    pub os_version: String,
    pub os_name: String,
    pub arch: String,
    /// /run/ostree-booted: packages aren't installed the ordinary way.
    pub image: bool,
    pub kernel: String,
    /// Kernels that can be started, newest first, and the NVIDIA module in each.
    pub kernels: Vec<(String, bool)>,
    pub cmdline: String,
    pub boot_time: u64,
    pub boot_id: String,
    pub cards: Vec<Card>,
    pub devices: Vec<Device>,
    /// Name to (version, when it was installed).
    pub packages: BTreeMap<String, (String, u64)>,
    pub route: Option<Route>,
    /// The version of the NVIDIA module that is running.
    pub running: Option<String>,
    pub smi: Option<Smi>,
    /// `None`: this PC starts without UEFI, or can't say.
    pub secure_boot: Option<bool>,
    /// The key the installed driver is signed with, and whether the PC trusts it.
    pub key: Option<(String, Key)>,
    pub free_boot: u64,
    pub free_root: u64,
    pub setup: Option<Setup>,
    pub last_good: Option<LastGood>,
    pub safe_entry: bool,
}

const SOON: Duration = Duration::from_secs(15);

fn say(argv: &[&str]) -> Option<Out> {
    run(argv, SOON).ok()
}
fn file(p: impl AsRef<Path>) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}
fn list(p: impl AsRef<Path>) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(p).map(|d| d.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect()).unwrap_or_default();
    v.sort();
    v
}
fn last_part(p: impl AsRef<Path>) -> Option<String> {
    Some(std::fs::read_link(p).ok()?.file_name()?.to_string_lossy().into_owned())
}

/// `6.12.0-9` comes before `6.12.0-10`.
pub fn newer(a: &str, b: &str) -> Ordering {
    let parts = |s: &str| -> Vec<(u64, String)> {
        s.split(['.', '-', '_'])
            .map(|p| (p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0), p.to_string()))
            .collect()
    };
    parts(a).cmp(&parts(b))
}

/// Free room for an ordinary program, in bytes.
fn free(p: &str) -> u64 {
    let Ok(c) = std::ffi::CString::new(p) else { return 0 };
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut s) == 0 {
            s.f_bavail * s.f_frsize
        } else {
            0
        }
    }
}

/// A name out of the hwdata package's lists: the maker's line, then the device's, indented once.
fn name_in(ids: &str, vendor: &str, device: &str) -> Option<String> {
    let mut mine = false;
    let mut maker = "";
    for l in ids.lines() {
        if l.starts_with('#') || l.is_empty() || l.starts_with("\t\t") {
            continue;
        }
        if let Some(d) = l.strip_prefix('\t') {
            if mine && d.get(..4) == Some(device) {
                return Some(format!("{} {}", short(maker), d[4..].trim()));
            }
        } else if mine {
            break;
        } else if l.get(..4) == Some(vendor) {
            mine = true;
            maker = l[4..].trim();
        }
    }
    mine.then(|| short(maker).to_string())
}

/// `Realtek Semiconductor Co., Ltd.` is a lot of words for Realtek.
fn short(maker: &str) -> &str {
    if let Some(i) = maker.find('[') {
        return maker[i + 1..].trim_end_matches(']').split(" / ").next().unwrap_or(maker);
    }
    let cut =
        [" Semiconductor", " Corporation", " Corp", " Inc", " Co.", " Technology", " Technologies", " Electronics", ",", " (", " Ltd", " Limited"];
    cut.iter().filter_map(|c| maker.find(c)).min().map_or(maker, |i| &maker[..i])
}

/// Every graphics card.
pub fn cards(sys: &Path, ids: &str) -> Vec<Card> {
    let pci = sys.join("bus/pci/devices");
    let mut screens: BTreeMap<String, bool> = BTreeMap::new();
    for c in list(sys.join("class/drm")) {
        let Some((card, _)) = c.split_once('-') else { continue };
        if let Some(at) = last_part(sys.join("class/drm").join(card).join("device")) {
            let on = file(sys.join("class/drm").join(&c).join("status")) == "connected";
            *screens.entry(at).or_default() |= on;
        }
    }
    let mut out = vec![];
    for at in list(&pci) {
        let d = pci.join(&at);
        let class = file(d.join("class"));
        // 0300 is a screen card, 0302 one without connectors, 0380 "other display".
        if !["0x0300", "0x0302", "0x0380"].iter().any(|c| class.starts_with(c)) {
            continue;
        }
        let hex = |f: &str| file(d.join(f)).trim_start_matches("0x").to_ascii_lowercase();
        let (vendor, id) = (hex("vendor"), hex("device"));
        let driver = last_part(d.join("driver"));
        let (needs, own) = if vendor == "10de" { Some(cards::look_up(&id)).map_or((None, None), |(n, x)| (Some(n), x)) } else { (None, None) };
        let name = own.map(|n| format!("NVIDIA {n}")).or_else(|| name_in(ids, &vendor, &id)).unwrap_or_else(|| format!("Card {vendor}:{id}"));
        let name = match name.split_once('[') {
            // `NVIDIA AD103 [GeForce ...]`: the marketing name is the one on the box.
            Some((a, b)) => format!("{} {}", a.split(' ').next().unwrap_or(""), b.trim_end_matches(']')),
            None => name,
        };
        // Without a driver, the firmware's picture hangs on no card in particular.
        let screen = driver.as_ref().map(|_| screens.get(&at).copied().unwrap_or(false));
        out.push(Card { first: file(d.join("boot_vga")) == "1", at, vendor, id, name, driver, screen, needs });
    }
    out
}

/// Wi-Fi, network, Bluetooth and sound.
pub fn devices(sys: &Path, pci_ids: &str, usb_ids: &str, firmware: &[(String, String)]) -> Vec<Device> {
    let mut out = vec![];
    let wanting = |at: &str| firmware.iter().filter(|f| f.0 == at).map(|f| f.1.clone()).collect::<Vec<_>>();
    let pci = sys.join("bus/pci/devices");
    for at in list(&pci) {
        let d = pci.join(&at);
        let class = file(d.join("class"));
        let (kind, child) = match class.get(..6) {
            Some("0x0280") => ("Wi-Fi", "net"),
            Some("0x0200") => ("Network", "net"),
            Some("0x0403") | Some("0x0401") => ("Sound", "sound"),
            _ => continue,
        };
        let driver = last_part(d.join("driver"));
        let up = d.join(child).is_dir() || nested(&d, child);
        let works = match &driver {
            None => Works::NoDriver,
            Some(x) if x == "vfio-pci" || up => Works::Yes,
            Some(_) => Works::Stuck,
        };
        let hex = |f: &str| file(d.join(f)).trim_start_matches("0x").to_ascii_lowercase();
        let name = name_in(pci_ids, &hex("vendor"), &hex("device")).unwrap_or_else(|| format!("{}:{}", hex("vendor"), hex("device")));
        out.push(Device { firmware: wanting(&at), at, kind: kind.into(), name, driver, works });
    }
    let usb = sys.join("bus/usb/devices");
    let all = list(&usb);
    for at in all.iter().filter(|a| !a.contains(':')) {
        let d = usb.join(at);
        let parts: Vec<_> = all.iter().filter(|a| a.starts_with(&format!("{at}:"))).map(|a| usb.join(a)).collect();
        let is = |c: &str| parts.iter().find(|p| file(p.join("bInterfaceClass")) == c);
        let (kind, part) = match (is("e0"), parts.iter().find(|p| p.join("net").is_dir())) {
            // e0/01/01 is Bluetooth; e0 alone can be a phone's tethering.
            (Some(p), _) if file(p.join("bInterfaceProtocol")) == "01" && file(p.join("bInterfaceSubClass")) == "01" => ("Bluetooth", p),
            (_, Some(p)) => (if p.join("ieee80211").is_dir() { "Wi-Fi" } else { "Network" }, p),
            _ => continue,
        };
        let driver = last_part(part.join("driver"));
        let works = match &driver {
            None => Works::NoDriver,
            Some(_) if kind != "Bluetooth" || part.join("bluetooth").is_dir() => Works::Yes,
            Some(_) => Works::Stuck,
        };
        let (v, p) = (file(d.join("idVendor")), file(d.join("idProduct")));
        let name = Some(file(d.join("product"))).filter(|n| !n.is_empty()).or_else(|| name_in(usb_ids, &v, &p)).unwrap_or_else(|| format!("{v}:{p}"));
        out.push(Device { at: at.clone(), kind: kind.into(), name: crate::text::tame(&name), driver, works, firmware: wanting(at) });
    }
    out
}

/// Some sound chips put their part one floor lower.
fn nested(d: &Path, child: &str) -> bool {
    list(d).iter().any(|x| d.join(x).is_dir() && !d.join(x).is_symlink() && d.join(x).join(child).is_dir())
}

pub fn route(packages: &BTreeMap<String, (String, u64)>, by_file: bool) -> Option<Route> {
    let has = |n: &str| packages.keys().any(|p| p.starts_with(n));
    if packages.iter().any(|(n, v)| (n.starts_with("kmod-nvidia") || n.starts_with("nvidia-x11-drv")) && v.0.contains("elrepo")) {
        Some(Route::Elrepo)
    } else if has("akmod-nvidia") || has("xorg-x11-drv-nvidia") {
        Some(Route::Other("RPM Fusion's packages".into()))
    } else if has("nvidia-open") || has("nvidia-driver") || has("kmod-nvidia") || has("cuda-drivers") || has("dkms-nvidia") {
        Some(Route::Other("NVIDIA's own packages".into()))
    } else if by_file {
        Some(Route::Other("a file from NVIDIA's website".into()))
    } else {
        None
    }
}

/// Every kernel that can be started, newest first, and whether the NVIDIA module is there for it.
pub fn kernels(modules: &Path, boot: &Path) -> Vec<(String, bool)> {
    let mut k: Vec<(String, bool)> = list(modules)
        .into_iter()
        .filter(|k| boot.join(format!("vmlinuz-{k}")).exists())
        .map(|k| {
            let dep = std::fs::read_to_string(modules.join(&k).join("modules.dep")).unwrap_or_default();
            let has = dep.lines().any(|l| l.split(':').next().is_some_and(|f| f.contains("/nvidia.ko")));
            (k, has)
        })
        .collect();
    k.sort_by(|a, b| newer(&b.0, &a.0));
    k
}

/// What `mokutil --test-key` said.
fn trust(said: &str) -> Option<Key> {
    if said.contains("already in the enrollment request") {
        Some(Key::Waiting)
    } else if said.contains("is not enrolled") {
        Some(Key::NotYet)
    } else if said.contains("is already enrolled") {
        Some(Key::Trusted)
    } else {
        None
    }
}

impl Facts {
    pub fn read() -> Facts {
        let os = file("/etc/os-release");
        let get = |k: &str| os.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim_matches('"').to_string();
        let sys = Path::new("/sys");
        let read = |p: &str| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let (pci_ids, usb_ids) = (read("/usr/share/hwdata/pci.ids"), read("/usr/share/hwdata/usb.ids"));
        let boot_id = file("/proc/sys/kernel/random/boot_id");
        let seen: Boot = state::read("boot").filter(|b: &Boot| b.boot == boot_id).unwrap_or_default();
        let cards = cards(sys, &pci_ids);
        let mut packages = BTreeMap::new();
        if let Some(o) = say(&[
            "rpm",
            "-qa",
            "--qf",
            "%{NAME}\\t%{VERSION}-%{RELEASE}\\t%{INSTALLTIME}\\n",
            "*nvidia*",
            "elrepo-release",
            "epel-release",
            "cuda-drivers*",
        ]) {
            for l in o.out.lines() {
                let p: Vec<&str> = l.split('\t').collect();
                if p.len() == 3 && p[0] != "nvidia-gpu-firmware" {
                    packages.insert(p[0].to_string(), (p[1].to_string(), p[2].parse().unwrap_or(0)));
                }
            }
        }
        let by_file = ["/usr/bin/nvidia-uninstall", "/usr/bin/nvidia-installer"].iter().any(|p| Path::new(p).exists());
        let route = route(&packages, by_file);
        let sb = say(&["mokutil", "--sb-state"]).map(|o| o.out + &o.err).unwrap_or_default();
        let secure_boot = if sb.contains("SecureBoot enabled") {
            Some(!sb.contains("validation is disabled"))
        } else {
            sb.contains("SecureBoot disabled").then_some(false)
        };
        let certs: Vec<&str> = match &route {
            Some(Route::Elrepo) | None => vec![ELREPO_CERT],
            Some(Route::Other(_)) => LOCAL_CERTS.to_vec(),
        };
        let key = certs.into_iter().filter(|c| Path::new(c).exists()).find_map(|c| {
            let o = say(&["mokutil", "--test-key", c])?;
            trust(&(o.out + &o.err)).map(|k| (c.to_string(), k))
        });
        let running = Some(file("/sys/module/nvidia/version")).filter(|v| !v.is_empty());
        let smi = running.as_ref().and_then(|_| run(&["nvidia-smi", "--query-gpu=name", "--format=csv,noheader"], Duration::from_secs(30)).ok());
        Facts {
            os_id: get("ID="),
            os_version: get("VERSION_ID="),
            os_name: get("PRETTY_NAME="),
            arch: std::env::consts::ARCH.into(),
            image: Path::new("/run/ostree-booted").exists(),
            kernel: file("/proc/sys/kernel/osrelease"),
            kernels: kernels(Path::new("/lib/modules"), Path::new("/boot")),
            cmdline: file("/proc/cmdline"),
            boot_time: file("/proc/stat").lines().find_map(|l| l.strip_prefix("btime ")?.trim().parse().ok()).unwrap_or(0),
            boot_id,
            devices: devices(sys, &pci_ids, &usb_ids, &seen.firmware),
            cards,
            packages,
            route,
            running,
            smi: smi.map(|o| Smi { worked: o.ok(), said: if o.ok() { o.out.trim().into() } else { o.reason() } }),
            secure_boot,
            key,
            free_boot: free("/boot"),
            free_root: free("/usr"),
            setup: state::read("setup"),
            last_good: state::read("last-good"),
            // Only root can look into /boot/loader, so the helper leaves a note.
            safe_entry: Path::new(state::DIR).join("safe-graphics.json").exists(),
        }
    }

    pub fn nvidia(&self) -> impl Iterator<Item = &Card> {
        self.cards.iter().filter(|c| c.nvidia() && !c.lent())
    }
    pub fn safe(&self) -> bool {
        self.cmdline.split_whitespace().any(|w| w == SAFE_MARK)
    }
    pub fn module_for(&self, kernel: &str) -> bool {
        self.kernels.iter().any(|k| k.0 == kernel && k.1)
    }
    /// The version of the installed driver, whoever made the package.
    pub fn installed(&self) -> Option<&str> {
        let v = ["nvidia-x11-drv", "nvidia-driver", "xorg-x11-drv-nvidia", "kmod-nvidia", "nvidia-open"]
            .iter()
            .find_map(|n| self.packages.iter().find(|p| p.0.starts_with(n)))?;
        v.1 .0.split('-').next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, write};
    use std::os::unix::fs::symlink;

    const IDS: &str = "# x\n10de  NVIDIA Corporation\n\t2705  AD103 [GeForce RTX 4070 Ti SUPER]\n\tffff  Q1 [GeForce RTX 9090]\n1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t164e  Raphael\n10ec  Realtek Semiconductor Co., Ltd.\n\t8125  RTL8125 2.5GbE Controller\n";

    struct Pc(std::path::PathBuf);
    impl Pc {
        fn new(n: &str) -> Pc {
            let d = std::env::temp_dir().join(format!("phosphor-drivers-test-{n}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            create_dir_all(d.join("bus/pci/devices")).unwrap();
            Pc(d)
        }
        fn pci(&self, at: &str, class: &str, vendor: &str, device: &str, driver: &str) -> &Pc {
            let d = self.0.join("bus/pci/devices").join(at);
            create_dir_all(&d).unwrap();
            for (f, v) in [("class", class), ("vendor", vendor), ("device", device)] {
                write(d.join(f), format!("0x{v}\n")).unwrap();
            }
            if !driver.is_empty() {
                symlink(format!("../../../../bus/pci/drivers/{driver}"), d.join("driver")).unwrap();
            }
            self
        }
        fn screen(&self, card: &str, at: &str, status: &str) -> &Pc {
            let d = self.0.join("class/drm");
            create_dir_all(d.join(card)).unwrap();
            let _ = symlink(format!("../../../{at}"), d.join(card).join("device"));
            create_dir_all(d.join(format!("{card}-DP-1"))).unwrap();
            write(d.join(format!("{card}-DP-1/status")), status).unwrap();
            self
        }
    }
    impl Drop for Pc {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn two_cards_and_a_chip() {
        let p = Pc::new("cards");
        p.pci("0000:0a:00.0", "030000", "10de", "2705", "nouveau").pci("0000:0b:00.0", "030000", "10de", "2582", "nouveau");
        p.pci("0000:0c:00.0", "030000", "1002", "164e", "").pci("0000:0d:00.0", "040300", "10de", "22bb", "snd_hda_intel");
        p.pci("0000:0e:00.0", "030200", "10de", "ffff", "");
        p.screen("card0", "0000:0a:00.0", "connected\n").screen("card1", "0000:0b:00.0", "disconnected\n");
        let c = cards(&p.0, IDS);
        assert_eq!(c.len(), 4, "the card's sound part isn't a card");
        assert_eq!((c[0].name.as_str(), c[0].screen, c[0].role(true)), ("NVIDIA GeForce RTX 4070 Ti SUPER", Some(true), "drives your screen"));
        assert!(c[1].role(true).starts_with("no screen attached"));
        assert_eq!((c[2].name.as_str(), c[2].needs.clone(), c[2].screen), ("AMD/ATI Raphael", None, None));
        assert_eq!((c[3].name.as_str(), c[3].needs.clone()), ("NVIDIA GeForce RTX 9090", Some(Needs::Unknown)));
    }

    #[test]
    fn other_devices() {
        let p = Pc::new("devices");
        p.pci("0000:05:00.0", "020000", "10ec", "8125", "r8169").pci("0000:06:00.0", "028000", "14c3", "7925", "mt7925e");
        p.pci("0000:07:00.0", "028000", "14e4", "4360", "");
        create_dir_all(p.0.join("bus/pci/devices/0000:05:00.0/net/enp5s0")).unwrap();
        let d = devices(&p.0, IDS, "", &[("0000:06:00.0".into(), "mediatek/mt7925/x.bin".into())]);
        assert_eq!((d[0].name.as_str(), d[0].works), ("Realtek RTL8125 2.5GbE Controller", Works::Yes));
        assert_eq!((d[1].works, d[1].firmware.len()), (Works::Stuck, 1));
        assert_eq!(d[2].works, Works::NoDriver);
    }

    #[test]
    fn whose_packages() {
        let m = |n: &str, v: &str| BTreeMap::from([(n.to_string(), (v.to_string(), 0))]);
        assert_eq!(route(&m("kmod-nvidia-open", "595.112.13-1.el10_3.elrepo"), false), Some(Route::Elrepo));
        assert_eq!(route(&m("kmod-nvidia-open-dkms", "620.70.10-1.el10"), false), Some(Route::Other("NVIDIA's own packages".into())));
        assert_eq!(route(&m("akmod-nvidia", "1-1"), false), Some(Route::Other("RPM Fusion's packages".into())));
        assert_eq!(route(&m("elrepo-release", "10-1"), false), None);
        assert!(route(&BTreeMap::new(), true).is_some());
    }

    #[test]
    fn small_things() {
        assert_eq!(newer("6.12.0-264.29.1.el10_3.x86_64", "6.12.0-264.9.1.el10_3.x86_64"), Ordering::Greater);
        assert_eq!(trust("x.der is already enrolled"), Some(Key::Trusted));
        assert_eq!(trust("x.der is not enrolled"), Some(Key::NotYet));
        assert_eq!(trust("x.der is already in the enrollment request"), Some(Key::Waiting));
        assert_eq!(trust("EFI variables are not supported on this system"), None);
    }
}
