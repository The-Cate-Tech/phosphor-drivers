// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Made-up PCs, each with the trouble a real one had or could have.

use drivers_engine::jobs::{HOLD, KEY};
use drivers_engine::nvidia::{blockers, card, verdict, Branch, Card, Verdict, REPO_FILE};
use drivers_engine::{scan, Device, Fake, State};

const K: &str = "6.12.0-264.29.1.el10_3.x86_64";
const K2: &str = "6.12.0-265.1.1.el10_3.x86_64";
const RPM: &str = "rpm -qa --qf %{NAME}\n *nvidia* cuda-drivers*";
const LOG: &str = "journalctl --no-pager -q -o json --output-fields=MESSAGE -k -b";

fn say(l: &[&str]) -> String {
    l.iter().map(|m| serde_json::json!({ "MESSAGE": m }).to_string() + "\n").collect()
}

fn pc() -> Fake {
    Fake::new()
        .cmd("id -Gn", 0, "dan wheel\n")
        .cmd("uname -m", 0, "x86_64\n")
        .cmd(LOG, 0, &say(&["Linux version 6.12.0"]))
        .cmd(RPM, 0, "nvidia-gpu-firmware\n")
        .cmd("mokutil --sb-state", 0, "SecureBoot enabled\n")
        .cmd("df -B1 --output=avail /", 0, "Avail\n200000000000\n")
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

const GPU: &str = "0000:0a:00.0";
fn rtx(drv: &str) -> Fake {
    pci(pc(), GPU, ("10de", "2705"), "0300", drv)
}
fn gtx(drv: &str) -> Fake {
    pci(pc(), GPU, ("10de", "1c03"), "0300", drv)
}
fn first(h: &Fake) -> Device {
    scan(h).devices.into_iter().next().expect("something was found")
}
fn installed(h: Fake) -> Fake {
    h.cmd(RPM, 0, "nvidia-open\nnvidia-driver\nkmod-nvidia-open-dkms\n")
        .cmd(&format!("modinfo -k {K} -n nvidia"), 0, "/lib/modules/x/extra/nvidia.ko.xz\n")
        .file("/var/lib/phosphor-drivers/journal.jsonl", "{\"id\":\"S1\",\"time\":1,\"uid\":1000,\"job\":\"install-nvidia\",\"args\":[\"current\"],\"commands\":[],\"worked\":true,\"added\":[\"nvidia-open\"],\"repo_added\":true,\"kernel\":\"\"}\n")
}

#[test]
fn each_card_gets_its_own_driver() {
    let d = first(&rtx("nouveau"));
    assert_eq!((d.id.as_str(), d.state, d.model.as_str()), ("graphics-10de-2705", State::Better, "NVIDIA GeForce RTX 4070 Ti SUPER"));
    assert_eq!(d.fixes[0].id, "nvidia-install-current");
    assert_eq!(first(&rtx("")).state, State::Needs);
    let d = first(&gtx("nouveau"));
    assert_eq!(d.fixes[0].id, "nvidia-install-580");
    assert!(d.answer.contains("580"));
    let d = first(&pci(pc(), GPU, ("10de", "0fc6"), "0300", "nouveau"));
    assert!(d.state == State::Working && d.fixes.is_empty() && d.answer.contains("best there is"));
}

#[test]
fn the_edges_of_the_table() {
    for (id, want) in [(0x12ff, Card::Old), (0x1340, Card::Last580), (0x1df6, Card::Last580), (0x1e02, Card::New), (0x2c02, Card::New)] {
        assert_eq!(card(id), want, "{id:x}");
    }
}

#[test]
fn two_cards_one_driver() {
    let both = |new: &str| pci(gtx("nouveau"), "0000:0b:00.0", ("10de", new), "0300", "nouveau");
    let s = scan(&both("2705"));
    assert!(s.devices.iter().all(|d| d.fixes[0].id == "nvidia-install-580"), "580 runs both");
    let s = scan(&both("2c02"));
    assert!(s.devices.iter().all(|d| d.fixes.is_empty() && d.answer.contains("two different versions")));
}

#[test]
fn nothing_goes_in_when_something_is_in_the_way() {
    let b = |h: &Fake| blockers(h, Branch::Current).into_iter().map(|s| s.why).collect::<Vec<_>>().join(" ");
    assert_eq!(b(&rtx("nouveau")), "");
    // A newer kernel waits: the driver would be built for the wrong one.
    assert!(b(&rtx("nouveau").file(&format!("/lib/modules/{K2}/vmlinuz"), "")).contains("Restart first"));
    assert!(b(&rtx("nouveau").cmd(RPM, 0, "akmod-nvidia\n")).contains("RPM Fusion"));
    assert!(b(&rtx("nouveau").cmd(RPM, 0, "nvidia-x11-drv\n")).contains("ELRepo"));
    assert!(b(&rtx("nouveau").file("/usr/bin/nvidia-uninstall", "")).contains("downloaded installer"));
    assert!(b(&rtx("nouveau").file("/etc/os-release", "ID=fedora\nVERSION_ID=45\n")).contains("only tested on Rocky"));
    assert!(b(&rtx("nouveau").cmd("df -B1 --output=avail /", 0, "Avail\n3000000000\n")).contains("3 GB free"));
    assert!(b(&rtx("nouveau").file("/proc/net/route", "Iface Destination\n")).contains("no internet"));
    assert!(b(&rtx("nouveau").cmd(RPM, 1, "")).contains("can't be read"));
    assert!(
        !blockers(&rtx("nouveau"), Branch::Held580).is_empty() && !blockers(&gtx("nouveau"), Branch::Current).is_empty(),
        "never the wrong version"
    );
    let d = first(&rtx("nouveau").file(&format!("/lib/modules/{K2}/vmlinuz"), ""));
    assert!(d.fixes.is_empty() && d.steps[0].command == "systemctl reboot");
}

#[test]
fn after_the_install() {
    let ask = format!("mokutil --test-key {KEY}");
    let h = || installed(rtx(""));
    let d = first(&h().cmd(&ask, 0, "/var/lib/dkms/mok.pub is not enrolled\n"));
    assert_eq!((d.state, d.fixes[0].id.as_str(), d.fixes[1].id.as_str()), (State::Needs, "nvidia-enroll-key", "nvidia-go-back"));
    assert!(first(&h().cmd(&ask, 1, "mok.pub is already in the enrollment request\n")).answer.contains("blue screen"));
    // An ordinary account isn't told about a waiting request, so the notes have to say it.
    let j = "{\"id\":\"S1\",\"time\":1,\"uid\":1,\"job\":\"install-nvidia\",\"commands\":[],\"worked\":true}\n{\"id\":\"S2\",\"time\":500,\"uid\":1,\"job\":\"enroll-key\",\"commands\":[],\"worked\":true}\n";
    let since = |start: &str| {
        first(&h().cmd(&ask, 0, "mok.pub is not enrolled\n").file("/var/lib/phosphor-drivers/journal.jsonl", j).file("/proc/stat", start))
    };
    assert!(since("cpu 1\nbtime 400\n").answer.contains("blue screen"));
    assert!(since("cpu 1\nbtime 600\n").answer.contains("doesn't know it yet"), "missed: ask again");
    let d = first(&h().file("/proc/cmdline", "ro module_blacklist=nvidia phosphor.safe=1"));
    assert!(d.answer.contains("Safe Graphics") && d.fixes[0].id == "nvidia-go-back");
    let d = first(
        &installed(rtx("nvidia"))
            .file("/proc/driver/nvidia/version", "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  620.70.10  Release Build\n"),
    );
    assert!(d.state == State::Working && d.answer.contains("620.70.10"), "{}", d.answer);
    // Fine today, black tomorrow.
    let d = first(
        &installed(rtx("nvidia")).file("/proc/driver/nvidia/version", "NVRM version: x 620.70.10").file(&format!("/lib/modules/{K2}/vmlinuz"), ""),
    );
    assert!(d.state == State::Needs && d.answer.contains("Don't restart"));
}

#[test]
fn an_older_card_that_nobody_holds() {
    let h = || {
        gtx("nvidia")
            .cmd(RPM, 0, "nvidia-driver\nkmod-nvidia-latest-dkms\n")
            .file("/proc/driver/nvidia/version", "NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11  x")
    };
    let d = first(&h().file(REPO_FILE, "[cuda-rhel10-x86_64]\nenabled=1\n"));
    assert!(d.state == State::Needs && d.steps[0].command.contains(HOLD));
    assert_eq!(first(&h().file(REPO_FILE, &format!("[cuda-rhel10-x86_64]\nincludepkgs = {HOLD}\n"))).state, State::Working);
}

#[test]
fn verdicts() {
    let boot = |h: Fake| h.file("/proc/sys/kernel/random/boot_id", "new\n");
    let ask = format!("mokutil --test-key {KEY}");
    assert_eq!(verdict(&boot(installed(rtx(""))), "new"), Verdict::NotYet);
    assert_eq!(
        verdict(&boot(installed(rtx("nvidia")).file("/proc/driver/nvidia/version", "x  620.70.10  y")), "old"),
        Verdict::Worked("620.70.10".into())
    );
    assert_eq!(verdict(&boot(installed(rtx("")).file("/proc/cmdline", "phosphor.safe=1")), "old"), Verdict::Safe);
    assert_eq!(verdict(&boot(installed(rtx("")).cmd(&ask, 0, "is not enrolled")), "old"), Verdict::KeyMissing);
    assert_eq!(verdict(&boot(installed(rtx(""))), "old"), Verdict::Failed);
    assert_eq!(verdict(&boot(rtx("nouveau")), "old"), Verdict::Gone);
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
    assert_eq!(s.devices[0].state, State::Unsure);
    let seen = drivers_engine::Scan { devices: vec![Device { state: State::Working, ..s.devices[0].clone() }], ..s.clone() };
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
    let h = usb(pc(), "1-3", ("045e", "028e"), "Controller", ("ff", "5d", "01"), "").cmd("mokutil --sb-state", 0, "SecureBoot disabled\n");
    assert!(!first(&h).steps.iter().any(|s| s.command.contains("mokutil")), "no key where Secure Boot is off");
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
    assert!(scan(&usb(pc(), "1-8", ("046d", "c52b"), "Mouse", ("03", "01", "02"), "usbhid")).devices.is_empty(), "a mouse that works isn't news");
}

#[test]
fn a_pc_that_cannot_be_read_is_never_called_fine() {
    let s = scan(&Fake::new());
    assert!(s.devices.is_empty() && s.blind.len() >= 4);
    assert_eq!(s.headline(), "Nothing could be looked at");
    assert!(!scan(&rtx("nouveau")).headline().contains("Everything"));
}

#[test]
fn ids_stay_apart_and_stay_the_same() {
    let h = pci(rtx("nouveau"), "0000:0b:00.0", ("10de", "2705"), "0300", "");
    let ids = |s: drivers_engine::Scan| s.devices.into_iter().map(|d| d.id).collect::<Vec<_>>();
    let a = ids(scan(&h));
    assert!(a.len() == 2 && a[0] != a[1]);
    assert_eq!(a, ids(scan(&h)));
}
