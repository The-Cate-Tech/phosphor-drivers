// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The tables. Hand-written or made from the packages themselves, for Enterprise Linux 10.

use petra_checks::Host;
use std::collections::HashMap;

/// `*`, `?` and `[..]`, as the kernel writes them in module aliases.
pub fn glob(pat: &str, s: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        let (mut i, mut j, mut star) = (0, 0, None);
        while j < s.len() {
            let step = match p.get(i) {
                Some(b'*') => {
                    star = Some((i, j));
                    i += 1;
                    continue;
                }
                Some(b'?') => Some(1),
                Some(b'[') => p[i..].iter().position(|c| *c == b']').filter(|e| set(&p[i + 1..i + e], s[j])).map(|e| e + 1),
                Some(c) if *c == s[j] => Some(1),
                _ => None,
            };
            match (step, star) {
                (Some(n), _) => {
                    i += n;
                    j += 1;
                }
                (None, Some((a, b))) => {
                    i = a + 1;
                    j = b + 1;
                    star = Some((a, b + 1));
                }
                _ => return false,
            }
        }
        p[i..].iter().all(|c| *c == b'*')
    }
    fn set(set: &[u8], c: u8) -> bool {
        let mut k = 0;
        while k < set.len() {
            if k + 2 < set.len() && set[k + 1] == b'-' {
                if (set[k]..=set[k + 2]).contains(&c) {
                    return true;
                }
                k += 3;
            } else if set[k] == c {
                return true;
            } else {
                k += 1;
            }
        }
        false
    }
    go(pat.as_bytes(), s.as_bytes())
}

/// The running kernel's own list of hardware and drivers.
pub struct Kernel {
    lines: Vec<(String, String)>,
}

impl Kernel {
    /// `None`: it can't be read, so nothing may be said about what the kernel lacks.
    pub fn read(h: &dyn Host, release: &str) -> Option<Kernel> {
        let t = h.read(&format!("/lib/modules/{release}/modules.alias"))?;
        let lines: Vec<_> = t
            .lines()
            .filter_map(|l| l.strip_prefix("alias "))
            .filter(|l| ["pci:", "usb:", "hid:"].iter().any(|b| l.starts_with(b)))
            .filter_map(|l| l.rsplit_once(' '))
            .map(|(a, m)| (a.to_string(), m.to_string()))
            .collect();
        (!lines.is_empty()).then_some(Kernel { lines })
    }
    pub fn driver(&self, alias: &str) -> Option<&str> {
        self.lines.iter().find(|(p, _)| glob(p, alias)).map(|l| l.1.as_str())
    }
}

const ELREPO: &str = include_str!("elrepo-el10.tsv");

/// ELRepo's driver for something the Rocky kernel has none for: package and driver.
pub fn elrepo(alias: &str) -> Option<(&'static str, &'static str)> {
    let mut l = ELREPO.lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
        let mut f = l.split('\t');
        Some((f.next()?, f.next()?, f.next()?))
    });
    l.find(|(_, _, p)| glob(p, alias)).map(|(k, m, _)| (k, m))
}

/// Which Rocky package holds a firmware file. From the packages' own file lists.
pub fn firmware(file: &str) -> &'static str {
    const T: [(&str, &str); 22] = [
        ("iwlwifi", "iwlwifi-mvm-firmware"),
        ("intel/iwlwifi", "iwlwifi-mvm-firmware"),
        ("rtl_bt/", "realtek-firmware"),
        ("rtw8", "realtek-firmware"),
        ("rtlwifi/", "realtek-firmware"),
        ("mediatek/", "mt7xxx-firmware"),
        ("mt7", "mt7xxx-firmware"),
        ("ath1", "atheros-firmware"),
        ("ath6k/", "atheros-firmware"),
        ("ath9k", "atheros-firmware"),
        ("ar3k/", "atheros-firmware"),
        ("qca/", "atheros-firmware"),
        ("brcm/", "brcmfmac-firmware"),
        ("cypress/", "brcmfmac-firmware"),
        ("amdgpu/", "amd-gpu-firmware"),
        ("radeon/", "amd-gpu-firmware"),
        ("i915/", "intel-gpu-firmware"),
        ("xe/", "intel-gpu-firmware"),
        ("intel/sof", "alsa-sof-firmware"),
        ("intel/avs", "alsa-sof-firmware"),
        ("cirrus/", "cirrus-audio-firmware"),
        ("nvidia/", "nvidia-gpu-firmware"),
    ];
    T.iter().find(|(p, _)| file.starts_with(p)).map_or("linux-firmware", |t| t.1)
}

/// Names from the PC's own pci.ids and usb.ids. Read where they are, not shipped.
pub struct Names {
    pci: HashMap<String, String>,
    usb: HashMap<String, String>,
}

impl Names {
    pub fn read(h: &dyn Host, pci: &[String], usb: &[String]) -> Names {
        let get = |f: &str, want: &[String]| pick(&h.read(&format!("/usr/share/hwdata/{f}")).unwrap_or_default(), want);
        Names { pci: get("pci.ids", pci), usb: get("usb.ids", usb) }
    }
    pub fn pci(&self, id: &str) -> String {
        self.pci.get(id).cloned().unwrap_or_else(|| format!("Unnamed part ({id})"))
    }
    pub fn usb(&self, id: &str) -> Option<String> {
        self.usb.get(id).cloned()
    }
}

/// Only the wanted `vendor:device` names, in one pass over a big file.
fn pick(t: &str, want: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let (mut vid, mut vendor) = ("", String::new());
    for l in t.lines() {
        // Device classes start here in both files; no more vendors after them.
        if l.starts_with("C ") {
            break;
        }
        if l.starts_with('#') || l.is_empty() || l.starts_with("\t\t") {
            continue;
        }
        if let Some(d) = l.strip_prefix('\t') {
            let Some((id, name)) = d.split_once("  ") else { continue };
            let full = format!("{vid}:{id}");
            if want.contains(&full) {
                out.insert(full, tidy(&vendor, name, matches!(vid, "10de" | "1002")));
            }
        } else if let Some((id, name)) = l.split_once("  ") {
            vid = id;
            vendor = name.to_string();
        }
    }
    out
}

/// `NVIDIA Corporation` + `AD103 [GeForce RTX 4070 Ti SUPER]` is `NVIDIA GeForce RTX 4070 Ti SUPER`.
/// Only graphics cards have the name from the box in brackets; elsewhere it's a code name.
fn tidy(vendor: &str, name: &str, boxed: bool) -> String {
    let short = match vendor.rfind('[').zip(vendor.rfind(']')) {
        Some((a, b)) if a < b => vendor[a + 1..b].split('/').next().unwrap_or(vendor),
        _ => vendor,
    };
    let mut v = short.trim().trim_end_matches('.').to_string();
    for end in [" Corporation", " Corp", ", Inc", " Inc", " Co., Ltd", " Technology", " Ltd", " Semiconductor"] {
        v = v.trim_end_matches(end).trim_end_matches(',').to_string();
    }
    let n = match name.rfind('[').zip(name.rfind(']')) {
        Some((a, b)) if a < b && b - a > 4 && boxed => &name[a + 1..b],
        Some((a, _)) if a > 4 && !boxed => &name[..a],
        _ => name,
    };
    if n.to_lowercase().starts_with(&v.to_lowercase()) {
        n.trim().into()
    } else {
        format!("{v} {}", n.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(glob("pci:v000010DEd*sv*sd*bc03sc*i*", "pci:v000010DEd00002705sv00001462sd00005110bc03sc00i00"));
        assert!(!glob("pci:v000010DEd*sv*sd*bc03sc*i*", "pci:v00001002d00002705sv00001462sd00005110bc03sc00i00"));
        assert!(glob("usb:v1D50p60C[1-3]d*", "usb:v1D50p60C2d0100"));
        assert!(!glob("usb:v1D50p60C[1-3]d*", "usb:v1D50p60C4d0100"));
        assert!(glob("a*b*c", "axxbyybzzc") && !glob("a*b*c", "axxbyybzz") && glob("*", "") && !glob("", "x"));
    }

    #[test]
    fn elrepo_knows_what_red_hat_left_out() {
        let pad = "usb:v045Ep028Ed0114dcFFdscFFdpFFicFFisc5Dip01in00";
        assert_eq!(elrepo(pad), Some(("kmod-game-controllers", "xpad")));
        assert_eq!(elrepo("pci:v000014E4d00004331sv0000106Bsd000000D6bc02sc80i00").map(|e| e.0), Some("kmod-wl"));
        // ELRepo's own list claims Broadcom's driver fits every Wi-Fi card.
        assert_eq!(elrepo("pci:v000010ECd00008852sv0000106Bsd000000D6bc02sc80i00"), None);
        assert_eq!(elrepo("usb:v0BDAp8812d0000dc00dsc00dp00icFFiscFFipFFin00").map(|e| e.0), Some("kmod-rtw88_usb"));
    }

    #[test]
    fn names() {
        let ids = "# x\n10de  NVIDIA Corporation\n\t2705  AD103 [GeForce RTX 4070 Ti SUPER]\n\t\t1462 5110  x\n1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t15bf  Phoenix1\nC 03  Display\n\t2705  no\n";
        let got = pick(ids, &["10de:2705".into(), "1002:15bf".into()]);
        assert_eq!(got["10de:2705"], "NVIDIA GeForce RTX 4070 Ti SUPER");
        assert_eq!(got["1002:15bf"], "AMD Phoenix1");
        assert_eq!(
            tidy("Intel Corporation", "Wi-Fi 6E(802.11ax) AX210/AX1675* 2x2 [Typhoon Peak]", false),
            "Intel Wi-Fi 6E(802.11ax) AX210/AX1675* 2x2"
        );
    }

    #[test]
    fn firmware_packages() {
        assert_eq!(firmware("iwlwifi-ty-a0-gf-a0-89.ucode"), "iwlwifi-mvm-firmware");
        assert_eq!(firmware("rtw89/rtw8852c_fw.bin"), "realtek-firmware");
        assert_eq!(firmware("intel/ibt-0041-0041.sfi"), "linux-firmware");
    }
}
