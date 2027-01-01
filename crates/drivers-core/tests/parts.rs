// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Made-up PCs, each with the trouble a real one had or could have.

use drivers_core::demo;
use drivers_core::facts::{Facts, Key};
use drivers_core::judge::judge;
use drivers_core::parts::{self, Part, Scan, State};
use petra_checks::host::Fake;

const K: &str = "6.12.0-264.29.1.el10_3.x86_64";
const LOG: &str = "journalctl --no-pager -q -o json --output-fields=MESSAGE -k -b";

fn say(l: &[&str]) -> String {
    l.iter().map(|m| serde_json::json!({ "MESSAGE": m }).to_string() + "\n").collect()
}

fn pc() -> Fake {
    Fake::new()
        .cmd(LOG, 0, &say(&["Linux version 6.12.0"]))
        .file("/etc/os-release", "ID=\"rocky\"\nVERSION_ID=\"10.3\"\nPRETTY_NAME=\"Rocky Linux 10.3\"\n")
        .file("/proc/sys/kernel/osrelease", K)
        .file("/proc/net/route", "Iface Destination\neno1 00000000 0102A8C0\n")
        .file(&format!("/lib/modules/{K}/vmlinuz"), "")
        .file(&format!("/lib/modules/{K}/modules.alias"), "alias pci:v00008086d00002725sv*sd*bc*sc*i* iwlwifi\nalias pci:v000010ECd00008168sv*sd*bc*sc*i* r8169\nalias usb:v0E8Dp7612d*dc*dsc*dp*icFFiscFFipFFin* mt76x2u\n")
        .file("/usr/share/hwdata/pci.ids", "10de  NVIDIA Corporation\n\t2705  AD103 [GeForce RTX 4070 Ti SUPER]\n\t1c03  GP106 [GeForce GTX 1060 6GB]\n\t0fc6  GK107 [GeForce GTX 650]\n8086  Intel Corporation\n\t2725  Wi-Fi 6E(802.11ax) AX210/AX1675* 2x2 [Typhoon Peak]\n")
        .file("/sys/bus/usb/devices/usb1/idVendor", "1d6b")
}

fn pci(h: Fake, at: &str, id: (&str, &str), class: &str, drv: &str) -> Fake {
    let p = format!("/sys/bus/pci/devices/{at}");
    let (v, d) = (id.0.to_uppercase(), id.1.to_uppercase());
    let h = h
        .file(&format!("{p}/vendor"), &format!("0x{}\n", id.0))
        .file(&format!("{p}/device"), &format!("0x{}\n", id.1))
        .file(&format!("{p}/class"), &format!("0x{class}00\n"))
        .file(&format!("{p}/modalias"), &format!("pci:v0000{v}d0000{d}sv00001462sd00005110bc{}sc{}i00\n", &class[..2], &class[2..]));
    if drv.is_empty() {
        h
    } else {
        h.symlink(&format!("{p}/driver"), &format!("../../../bus/pci/drivers/{drv}"))
    }
}

fn usb(h: Fake, at: &str, id: (&str, &str), name: &str, kind: (&str, &str, &str), drv: &str) -> Fake {
    let p = format!("/sys/bus/usb/devices/{at}");
    let q = format!("{p}:1.0");
    let up = |s: &str| s.to_uppercase();
    let h = h
        .file(&format!("{p}/idVendor"), id.0)
        .file(&format!("{p}/idProduct"), id.1)
        .file(&format!("{p}/product"), name)
        .file(&format!("{p}/bDeviceClass"), "00")
        .file(&format!("{q}/bInterfaceClass"), kind.0)
        .file(&format!("{q}/bInterfaceSubClass"), kind.1)
        .file(&format!("{q}/bInterfaceProtocol"), kind.2)
        .file(
            &format!("{q}/modalias"),
            &format!("usb:v{}p{}d0100dc00dsc00dp00ic{}isc{}ip{}in00", up(id.0), up(id.1), up(kind.0), up(kind.1), up(kind.2)),
        );
    if drv.is_empty() {
        h
    } else {
        h.symlink(&format!("{q}/driver"), &format!("../../bus/usb/drivers/{drv}"))
    }
}

/// A Rocky PC without graphics cards, unless one is put in.
fn bare() -> Facts {
    let mut f = demo::missing();
    f.cards.clear();
    f
}
fn scan_with(h: &Fake, f: &Facts) -> Scan {
    parts::scan(h, f, &judge(f), false)
}
fn scan(h: &Fake) -> Scan {
    scan_with(h, &bare())
}
fn first(h: &Fake) -> Part {
    scan(h).parts.into_iter().next().expect("something was found")
}

#[test]
fn wifi() {
    let at = "0000:04:00.0";
    let card = |h: Fake, d: &str| pci(h, at, ("8086", "2725"), "0280", d);
    let d = first(&card(pc(), "iwlwifi").file(&format!("/sys/bus/pci/devices/{at}/net/wlp4s0/address"), "x"));
    assert!(d.state == State::Working && d.title == "Your Wi-Fi", "{d:?}");
    // One failed try for a newer file is normal on a card that works.
    let noisy = say(&["iwlwifi 0000:04:00.0: Direct firmware load for iwlwifi-ty-a0-gf-a0-92.ucode failed with error -2"]);
    let d = first(&card(pc(), "iwlwifi").file(&format!("/sys/bus/pci/devices/{at}/net/wlp4s0/address"), "x").cmd(LOG, 0, &noisy));
    assert_eq!(d.state, State::Working);
    let d = first(&card(pc(), "").cmd(LOG, 0, &noisy));
    assert!(d.state == State::Needs && d.steps[0].command == "sudo dnf install iwlwifi-mvm-firmware", "{d:?}");
    let i = d.install.unwrap();
    assert!(!i.elrepo && !i.key && i.packages == ["iwlwifi-mvm-firmware"]);
    let d = first(&card(pc(), "").cmd(LOG, 0, &noisy).cmd("rpm -q iwlwifi-mvm-firmware", 0, "x"));
    assert!(d.state == State::Unsure && d.answer.contains("too new"));
    let off = |hard: &str| {
        card(pc(), "iwlwifi")
            .file(&format!("/sys/bus/pci/devices/{at}/net/wlp4s0/address"), "x")
            .file("/sys/class/rfkill/rfkill0/type", "wlan")
            .file("/sys/class/rfkill/rfkill0/hard", hard)
            .file("/sys/class/rfkill/rfkill0/soft", "1")
    };
    assert_eq!(first(&off("0")).steps[0].command, "nmcli radio wifi on");
    assert!(first(&off("1")).answer.contains("on the PC itself"));
    // No driver anywhere: say so, and say what does work.
    let d = first(&pci(pc(), at, ("10ec", "b999"), "0280", ""));
    assert!(d.state == State::Wont && d.answer.contains("AX210"));
}

#[test]
fn a_kernel_list_that_cannot_be_read_is_not_a_verdict() {
    let mut h = pci(pc(), "0000:04:00.0", ("10ec", "b999"), "0280", "");
    h.files.remove(&format!("/lib/modules/{K}/modules.alias"));
    let s = scan(&h);
    assert_eq!(s.parts[0].state, State::Unsure);
    let seen = Scan { parts: vec![Part { state: State::Working, ..s.parts[0].clone() }], ..s.clone() };
    assert_eq!(seen.headline(), "What Drivers could see is working");
    assert!(s.blind.iter().any(|b| b.contains("list of drivers")));
}

#[test]
fn elrepo_gets_the_whole_way_explained() {
    let d = first(&usb(pc(), "1-3", ("045e", "028e"), "Controller", ("ff", "5d", "01"), ""));
    assert_eq!((d.title.as_str(), d.state), ("Your game controller", State::Needs));
    let all: Vec<&str> = d.steps.iter().map(|s| s.command.as_str()).collect();
    assert_eq!(all[0], "sudo dnf install elrepo-release");
    assert_eq!(all[1], "sudo dnf install kmod-game-controllers");
    assert!(all[2].starts_with("sudo mokutil --import"));
    assert_eq!(d.fixes[0].id, "part-install");
    let i = d.install.unwrap();
    assert!(i.elrepo && i.key && i.packages == ["kmod-game-controllers"]);
    let h = usb(pc(), "1-3", ("045e", "028e"), "Controller", ("ff", "5d", "01"), "");
    let mut f = bare();
    f.secure_boot = Some(false);
    let off = scan_with(&h, &f).parts.remove(0);
    assert!(!off.install.unwrap().key);
    assert!(!off.steps.iter().any(|s| s.command.contains("mokutil")), "no key where Secure Boot is off");
    let d = first(&usb(pc(), "1-4", ("0bda", "8812"), "802.11n NIC", ("ff", "ff", "ff"), ""));
    assert_eq!((d.title.as_str(), d.steps[1].command.as_str()), ("Your Wi-Fi", "sudo dnf install kmod-rtw88_usb"));
}

#[test]
fn drive_controllers_are_only_explained() {
    let d = first(&pci(pc(), "0000:03:00.0", ("1000", "0072"), "0107", ""));
    assert!(d.answer.contains("never changes drive controllers"), "{d:?}");
    assert!(d.steps.is_empty() && d.fixes.is_empty());
}

#[test]
fn odds_and_ends() {
    let list = "# Supported by libfprint driver goodixmoc\nusb:v27C6p5840*\n ID_AUTOSUSPEND=1\n# Known unsupported devices\nusb:v27C6p5110*\n";
    let f = |p: &str| {
        first(&usb(pc().file("/usr/lib/udev/hwdb.d/60-autosuspend-libfprint-2.hwdb", list), "1-5", ("27c6", p), "Goodix", ("ff", "00", "00"), ""))
    };
    assert_eq!((f("5840").state, f("5110").state), (State::Working, State::Wont));
    assert_eq!(first(&usb(pc(), "1-6", ("04a9", "1234"), "TS3300", ("07", "01", "02"), "usblp")).app.as_deref(), Some("phosphor-scan"));
    let d = first(&usb(pc(), "1-7", ("18d1", "4ee1"), "Pixel", ("ff", "ff", "00"), ""));
    assert!(d.state == State::Unsure && d.answer.contains("may not need one"));
    assert!(scan(&usb(pc(), "1-8", ("046d", "c52b"), "Mouse", ("03", "01", "02"), "usbhid")).parts.is_empty(), "a mouse that works isn't news");
}

#[test]
fn a_pc_that_cannot_be_read_is_never_called_fine() {
    let s = scan(&Fake::new());
    assert!(s.parts.is_empty() && s.blind.len() >= 4);
    assert_eq!(s.headline(), "Nothing could be looked at");
}

#[test]
fn an_elrepo_driver_after_the_install() {
    let h = usb(pc(), "1-3", ("045e", "028e"), "Controller", ("ff", "5d", "01"), "");
    let mut f = bare();
    f.packages.insert("elrepo-release".into(), ("10".into(), 1));
    f.elrepo_key = Some(Key::Trusted);
    let d = scan_with(&h, &f).parts.remove(0);
    assert_eq!(d.steps[0].command, "sudo dnf install kmod-game-controllers", "the source is there already");
    assert!(!d.install.unwrap().key && !d.steps.iter().any(|s| s.command.contains("mokutil")));
    f.kmods.insert("kmod-game-controllers".into(), f.boot_time + 9);
    // From then on the kernel's own list has it, too.
    let h = h.file(&format!("/lib/modules/{K}/modules.alias"), "alias usb:v045Ep*d*dc*dsc*dp*icFFisc5Dip01in* xpad\n");
    let ids = |f: &Facts| scan_with(&h, f).parts.remove(0).fixes.into_iter().map(|x| x.id).collect::<Vec<_>>();
    assert_eq!(ids(&f), ["restart"]);
    f.elrepo_key = Some(Key::Waiting);
    assert_eq!(ids(&f), ["restart", "key-trust"]);
    f.elrepo_key = Some(Key::NotYet);
    assert_eq!(ids(&f), ["key-trust"]);
    // Restarted, trusted, and still not running.
    f.elrepo_key = Some(Key::Trusted);
    f.boot_time += 900;
    assert_eq!(scan_with(&h, &f).parts[0].state, State::Unsure);
}

#[test]
fn other_systems_are_shown_the_way_but_not_changed() {
    let mut f = bare();
    (f.os_id, f.os_like, f.os_name) = ("fedora".into(), String::new(), "Fedora 45".into());
    let s = scan_with(&usb(pc(), "1-3", ("045e", "028e"), "Controller", ("ff", "5d", "01"), ""), &f);
    assert!(s.parts[0].install.is_none() && s.parts[0].fixes.is_empty());
    assert!(s.blind.iter().any(|b| b.contains("Fedora 45")));
}

#[test]
fn a_system_built_from_rocky_is_helped_like_rocky() {
    let h = usb(pc(), "1-3", ("045e", "028e"), "Controller", ("ff", "5d", "01"), "");
    let rocky = scan_with(&h, &bare());
    let mut f = bare();
    (f.os_id, f.os_like, f.os_name) = ("phosphor-os".into(), "rocky rhel centos fedora".into(), "Phosphor OS 10.3".into());
    let ours = scan_with(&h, &f);
    assert!(rocky.parts[0].install.is_some());
    assert_eq!(ours.parts[0].install.is_some(), rocky.parts[0].install.is_some());
    assert_eq!(ours.parts[0].fixes.len(), rocky.parts[0].fixes.len());
    assert!(!ours.blind.iter().any(|b| b.contains("tables are made for")));
}

#[test]
fn nvidia_cards_say_what_the_verdict_says() {
    let ids = |f: &Facts| {
        scan_with(&demo::pc(false), f).parts.into_iter().filter(|p| p.id.starts_with("graphics")).map(|p| (p.id, p.state)).collect::<Vec<_>>()
    };
    let f = demo::missing();
    assert_eq!(ids(&f), [("graphics-10de-2705".to_string(), State::Needs), ("graphics-10de-2582".into(), State::Needs)]);
    let p = scan_with(&demo::pc(false), &f).parts.remove(0);
    assert_eq!(p.fixes.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["nvidia-setup", "nvidia-how"]);
    assert!(ids(&demo::working()).iter().all(|x| x.1 == State::Working));
    // Two of a kind keep apart, and keep their names.
    let mut g = f.clone();
    g.cards[1].id = g.cards[0].id.clone();
    let two = ids(&g);
    assert!(two[0].0 != two[1].0 && two == ids(&g));
}

#[test]
fn a_closed_log_is_replaced_by_the_note_of_the_check() {
    let h = pci(pc(), "0000:04:00.0", ("8086", "2725"), "0280", "")
        .cmd(LOG, 0, "")
        .file("/var/lib/phosphor-drivers/boot.json", "{\"boot\":\"demo\",\"firmware\":[[\"0000:04:00.0\",\"iwlwifi-ty-a0-gf-a0-89.ucode\"]]}");
    let s = scan(&h);
    assert_eq!(s.parts[0].install.as_ref().unwrap().packages, ["iwlwifi-mvm-firmware"]);
    assert!(s.blind.is_empty(), "{:?}", s.blind);
    let mut f = bare();
    f.boot_id = "a later start".into();
    assert!(!scan_with(&h, &f).blind.is_empty(), "an old note says nothing about now");
}

#[test]
fn the_phone_helps_only_when_it_is_needed() {
    let mut f = bare();
    f.boot_time = 1;
    assert!(!parts::cut_off(&scan_with(&demo::pc(false), &f)));
    assert!(parts::cut_off(&scan_with(&demo::pc(true), &f)));
}
