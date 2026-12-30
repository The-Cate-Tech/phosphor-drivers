// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What Drivers can change, and nothing else. The commands are built here and only
//! here: the window, the terminal and the helper that runs as root all use these same
//! lines, so what you read is what runs (D12).

use crate::nvidia::{Branch, Setup, REPO_FILE, REPO_ID};
use serde::{Deserialize, Serialize};

pub const NVIDIA_REPO: &str = "https://developer.download.nvidia.com/compute/cuda/repos/rhel10/x86_64/cuda-rhel10.repo";
pub const KEY: &str = "/var/lib/dkms/mok.pub";
/// Only 580 packages, whatever they're called. Later 580 updates still come through (D15).
pub const HOLD: &str = "*-3:580.*";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Job {
    /// Safe Graphics, the source, the driver, and a check that it was really built.
    InstallNvidia(Branch),
    /// Hand the driver's signing key to Secure Boot. The code comes on standard input.
    EnrollKey,
    /// Take the driver out again, and what came with it.
    GoBack,
    /// Take the Safe Graphics entry out of the start menu.
    RemoveSafe,
}

pub const ROOT_JOBS: [&str; 4] = ["install-nvidia", "enroll-key", "go-back", "remove-safe"];

/// A line of a plan: what it does, and the command if there is one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub words: String,
    pub argv: Vec<String>,
}

fn line(words: impl Into<String>, argv: &[&str]) -> Line {
    Line { words: words.into(), argv: argv.iter().map(|s| s.to_string()).collect() }
}

impl Job {
    pub fn name(&self) -> &'static str {
        match self {
            Job::InstallNvidia(_) => ROOT_JOBS[0],
            Job::EnrollKey => ROOT_JOBS[1],
            Job::GoBack => ROOT_JOBS[2],
            Job::RemoveSafe => ROOT_JOBS[3],
        }
    }
    pub fn args(&self) -> Vec<String> {
        match self {
            Job::InstallNvidia(b) => vec![b.key().into()],
            _ => vec![],
        }
    }
    pub fn parse(name: &str, args: &[String]) -> Result<Job, String> {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        match (name, a.as_slice()) {
            ("install-nvidia", ["current"]) => Ok(Job::InstallNvidia(Branch::Current)),
            ("install-nvidia", ["580"]) => Ok(Job::InstallNvidia(Branch::Held580)),
            ("enroll-key", []) => Ok(Job::EnrollKey),
            ("go-back", []) => Ok(Job::GoBack),
            ("remove-safe", []) => Ok(Job::RemoveSafe),
            _ => Err(format!("no such job: {name} {}", a.join(" ")).trim_end().into()),
        }
    }
    /// The id a button, the terminal and Phosphor Help use.
    pub fn from_fix(id: &str) -> Option<Job> {
        Some(match id {
            "nvidia-install-current" => Job::InstallNvidia(Branch::Current),
            "nvidia-install-580" => Job::InstallNvidia(Branch::Held580),
            "nvidia-enroll-key" => Job::EnrollKey,
            "nvidia-go-back" => Job::GoBack,
            "safe-graphics-remove" => Job::RemoveSafe,
            _ => return None,
        })
    }
}

pub const SAFE_WORDS: &str = "Add \u{201c}Safe Graphics\u{201d} to the start menu, so a black screen always has a way out";

/// What installing does on this PC, step by step. Leaves out what's already there.
pub fn install_lines(b: Branch, s: &Setup) -> Vec<Line> {
    let mut v = vec![line(SAFE_WORDS, &[])];
    if !s.epel {
        v.push(line(
            "Add EPEL, Fedora's extra software for Rocky. It has the tool that builds the driver",
            &["dnf", "-y", "install", "epel-release"],
        ));
    }
    if !s.repo {
        v.push(line("Add NVIDIA's own software source", &["dnf", "config-manager", "--add-repo", NVIDIA_REPO]));
    }
    if b == Branch::Held580 {
        let set = format!("--setopt={REPO_ID}.includepkgs={HOLD}");
        v.push(line("Keep it on version 580, the last one your card works with", &["dnf", "config-manager", "--save", &set]));
    }
    let devel = format!("kernel-devel-matched-{}", s.kernel);
    let what = if b == Branch::Held580 { "cuda-drivers-580" } else { "nvidia-open" };
    v.push(line(
        "Download the driver and build it for your kernel. This is the slow part",
        &["dnf", "-y", "install", &devel, "kernel-headers", what],
    ));
    v.push(line("Check that it was really built. If it wasn't, take it out again", &["dkms", "status", "-m", "nvidia", "-k", &s.kernel]));
    v
}

/// The packages Drivers may take out again: the driver's own, from its own notes.
pub fn is_driver_package(name: &str) -> bool {
    (name.contains("nvidia") || name.starts_with("cuda-driver") || name.starts_with("cuda-compat"))
        && !name.contains("firmware")
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
        && !name.starts_with('-')
}

pub fn go_back_lines(packages: &[String], repo_added: bool) -> Vec<Line> {
    let mut v = vec![];
    let names: Vec<&str> = packages.iter().map(String::as_str).filter(|p| is_driver_package(p)).collect();
    if !names.is_empty() {
        let mut argv = vec!["dnf", "-y", "remove"];
        argv.extend(names);
        v.push(line("Take the NVIDIA driver out. The basic driver takes over after a restart", &argv));
    }
    if repo_added {
        v.push(line("Take NVIDIA's software source out", &["rm", "-f", REPO_FILE]));
    }
    v
}

pub fn quoted(l: &Line) -> String {
    petra_checks::jobs::quoted(&l.argv)
}

/// One line of the helper's journal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub time: u64,
    pub uid: u32,
    pub job: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub commands: Vec<String>,
    pub worked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<String>,
    #[serde(default)]
    pub repo_added: bool,
    /// The kernel it was done under: the one that's known to start.
    #[serde(default)]
    pub kernel: String,
}

pub const STATE_DIR: &str = "/var/lib/phosphor-drivers";

pub fn journal(h: &dyn petra_checks::Host) -> Vec<Record> {
    h.read(&format!("{STATE_DIR}/journal.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// The install that "go back" would take out: the newest one that worked and wasn't taken back.
pub fn last_install(all: &[Record]) -> Option<&Record> {
    let r = all.iter().rev().find(|r| r.worked && matches!(r.job.as_str(), "install-nvidia" | "go-back"))?;
    (r.job == "install-nvidia").then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Setup {
        Setup { kernel: "6.12.0-9.el10.x86_64".into(), epel: false, repo: false }
    }

    #[test]
    fn jobs_survive_the_trip_to_the_helper() {
        for j in [Job::InstallNvidia(Branch::Current), Job::InstallNvidia(Branch::Held580), Job::EnrollKey, Job::GoBack, Job::RemoveSafe] {
            assert_eq!(Job::parse(j.name(), &j.args()), Ok(j));
            assert!(ROOT_JOBS.contains(&j.name()));
        }
        for (n, a) in [("install-nvidia", "470"), ("install-nvidia", ""), ("install-nvidia", "--x"), ("go-back", "x"), ("reboot", "")] {
            assert!(Job::parse(n, &[a.to_string()]).is_err(), "{n} {a}");
        }
        assert!(Job::parse("install-nvidia", &[]).is_err());
    }

    #[test]
    fn an_older_card_is_held_before_anything_is_installed() {
        let l = install_lines(Branch::Held580, &setup());
        let at = |w: &str| l.iter().position(|x| x.argv.iter().any(|a| a.contains(w))).unwrap();
        assert!(at("includepkgs=*-3:580.*") < at("cuda-drivers-580"));
        assert!(l[0].argv.is_empty() && l[0].words == SAFE_WORDS, "the way out comes first");
        assert!(!install_lines(Branch::Current, &setup()).iter().any(|x| quoted(x).contains("580")));
        let have = Setup { epel: true, repo: true, ..setup() };
        assert_eq!(install_lines(Branch::Current, &have).len(), 3);
    }

    #[test]
    fn going_back_touches_only_the_driver() {
        let p: Vec<String> =
            ["nvidia-open", "gcc-c++", "cuda-drivers", "kernel-core", "nvidia-gpu-firmware", "--nvidia", "cuda-toolkit"].map(String::from).into();
        let l = go_back_lines(&p, true);
        assert_eq!(l[0].argv, ["dnf", "-y", "remove", "nvidia-open", "cuda-drivers"]);
        assert_eq!(l[1].argv[2], REPO_FILE);
        assert!(go_back_lines(&[], false).is_empty());
    }

    #[test]
    fn what_can_be_taken_back() {
        let r = |job: &str, worked| Record {
            id: "S1".into(),
            time: 0,
            uid: 0,
            job: job.into(),
            args: vec![],
            commands: vec![],
            worked,
            added: vec![],
            repo_added: false,
            kernel: String::new(),
        };
        assert!(last_install(&[r("install-nvidia", true), r("enroll-key", true)]).is_some());
        assert!(last_install(&[r("install-nvidia", true), r("go-back", true)]).is_none());
        assert!(last_install(&[r("install-nvidia", true), r("go-back", false)]).is_some());
        assert!(last_install(&[r("install-nvidia", false)]).is_none());
    }
}
