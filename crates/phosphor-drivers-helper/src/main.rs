// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The part of Phosphor Drivers that runs as root. It takes the name of one job, works out
//! the rest itself from what is in the PC, does that one thing and writes it down. It never
//! takes a command, a package name or an address.
//!
//! `boot-check` is called by systemd after every start. The password for the blue screen
//! comes in on standard input, goes straight to mokutil the same way, and is kept nowhere.

use drivers_core::facts::{Facts, Key, Route, ELREPO_CERT};
use drivers_core::plan::{self, CERT_SHA256, SIGNERS, VIDEO};
use drivers_core::run::{self, run};
use drivers_core::state::{self, Boot, Entry, LastGood, Setup, DIR};
use drivers_core::{judge, safe, sha, text};
use serde_json::{json, Value};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

const ROCKY_KEY: &str = "/etc/pki/rpm-gpg/RPM-GPG-KEY-Rocky-10";
const LONG: Duration = Duration::from_secs(900);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if args.first().map(String::as_str) == Some("version") {
        println!("{}", drivers_core::VERSION);
        return ExitCode::SUCCESS;
    }
    match go(&args) {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            say(&format!("phosphor-drivers-helper: {e}"));
            ExitCode::FAILURE
        }
    }
}

/// The window may be gone; that must not stop a job halfway.
fn say(t: &str) {
    let _ = writeln!(std::io::stderr(), "{t}");
}
/// A line the window shows as the step it's at.
fn step(t: &str) {
    say(&format!("## {t}"));
}

fn go(args: &[String]) -> Result<Value, String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("this part needs administrator rights. Phosphor Drivers starts it when you agree to a change".into());
    }
    let uid = ["PKEXEC_UID", "SUDO_UID"].iter().find_map(|v| std::env::var(v).ok()?.parse().ok()).unwrap_or(0);
    let names: Vec<_> = std::env::vars_os().map(|v| v.0).collect();
    names.into_iter().for_each(|n| std::env::remove_var(n));
    std::env::set_var("PATH", run::PATH);
    std::env::set_var("LC_ALL", "C.UTF-8");
    std::env::set_var("HOME", "/root");
    std::env::set_current_dir("/").map_err(|e| e.to_string())?;
    unsafe {
        libc::umask(0o022);
        // Closing the window or pressing Ctrl+C must not cut a driver in half.
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
    }
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let known = matches!(
        words[..],
        ["setup", _, "video" | "no-video"]
            | ["trust"]
            | ["part", _]
            | ["safe-graphics", "on" | "off"]
            | ["remove"]
            | ["use-kernel", _]
            | ["boot-check"]
    );
    if !known {
        return Err("that isn't a job this helper knows".into());
    }
    let _one = one_at_a_time()?;
    if words == ["boot-check"] {
        return boot_check();
    }
    let what = if matches!(words[0], "use-kernel" | "part") {
        text::tame(words[1])
    } else {
        words.get(2).or(words.get(1).filter(|_| words[0] != "setup")).unwrap_or(&"").to_string()
    };
    let r = match words[..] {
        ["setup", digest, video] => setup(digest, video == "video"),
        ["trust"] => trust(&password()?).map(|_| "The key is handed over. Restart, and say yes on the blue screen.".to_string()),
        ["safe-graphics", "on"] => safe_on(&Facts::read().kernel).map(|_| "Safe Graphics is in the start list.".to_string()),
        ["safe-graphics", _] => safe_off().map(|_| "Safe Graphics is out of the start list.".to_string()),
        ["remove"] => remove(),
        ["part", id] => part(id),
        ["use-kernel", k] => use_kernel(k),
        _ => unreachable!(),
    };
    let e = Entry { time: text::now(), uid, job: words[0].into(), what, worked: r.is_ok() };
    if let Err(x) = state::add(&e) {
        say(&format!("It was done, but couldn't be written down: {x}"));
    }
    r.map(|o| json!({ "worked": true, "output": o }))
}

fn one_at_a_time() -> Result<File, String> {
    let _ = DirBuilder::new().mode(0o755).create(DIR);
    let f = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(format!("{DIR}/job.lock"));
    let f = f.map_err(|e| format!("{DIR} can't be written to: {e}"))?;
    // The check after a start takes a moment; a second change doesn't get in line.
    for _ in 0..100 {
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(f);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("Phosphor Drivers is still busy with another change. Wait for it to finish".into())
}

/// One line from standard input. The blue screen can't type everything, so only plain characters.
fn password() -> Result<String, String> {
    let mut s = String::new();
    BufReader::new(std::io::stdin().take(200)).read_line(&mut s).map_err(|e| e.to_string())?;
    let p = s.trim_end_matches(['\r', '\n']).to_string();
    if !(8..=16).contains(&p.len()) || !p.chars().all(|c| c.is_ascii_graphic()) {
        return Err("the password for the blue screen needs 8 to 16 plain letters or digits".into());
    }
    Ok(p)
}

fn setup(digest: &str, video: bool) -> Result<String, String> {
    let f = Facts::read();
    let p = plan::plan(&f, video)?;
    if let Some(b) = p.blocked.first() {
        return Err(b.trim_end_matches('.').into());
    }
    if p.digest() != digest {
        return Err("something on this PC changed since the plan was shown. Look at it again".into());
    }
    let word = if p.key { Some(password()?) } else { None };

    step("Making a way back");
    let had_entry = f.safe_entry;
    safe_on(&p.kernel)?;
    if let Err(e) = install(&f, &p) {
        step("Putting everything back");
        // Whatever got in goes out again, so a failed setup leaves the PC as it was.
        let back = if Facts::read().route == Some(Route::Elrepo) { remove().map(|_| ()) } else { drop_sources(&p.sources) };
        for n in ["setup", "last-good"] {
            let _ = std::fs::remove_file(format!("{DIR}/{n}.json"));
        }
        if !had_entry {
            let _ = safe_off();
        }
        return Err(match back {
            Ok(()) => format!("{e}. Everything was put back as it was"),
            Err(b) => {
                format!("{e}. Putting everything back didn't work either ({b}). The PC still starts; open Phosphor Drivers again after a restart")
            }
        });
    }
    let after = Facts::read();
    let k = after.kernels.first().map(|k| k.0.clone()).unwrap_or_default();
    // ELRepo does this for every kernel it finds. Belt and braces for the one that starts next.
    let image = format!("/boot/vmlinuz-{k}");
    let has = run(&["grubby", &format!("--info={image}")], LONG)?.out.contains("rd.driver.blacklist=nouveau");
    if !has {
        ok(
            run(&["grubby", &format!("--update-kernel={image}"), "--args=nouveau.modeset=0 rd.driver.blacklist=nouveau"], LONG)?,
            "the start settings",
        )?;
    }
    // Installing it may have touched every entry, ours too.
    safe_on(&p.kernel)?;

    if let Some(w) = word {
        step("Handing over the key");
        trust(&w)?;
    }
    // Show the start list for ten seconds, this once, so the way back is seen.
    let _ = run(&["grub2-editenv", "-", "set", "menu_show_once_timeout=10"], LONG);
    Ok(format!(
        "NVIDIA's driver {} is installed. {}",
        after.installed().unwrap_or(""),
        if p.key { "Restart, and say yes on the blue screen." } else { "Restart to start it." }
    ))
}

/// The part of the setup that is taken back if any of it fails.
fn install(f: &Facts, p: &plan::Plan) -> Result<(), String> {
    let note = |packages: &[String]| {
        state::write(
            "setup",
            &Setup { time: text::now(), boot: f.boot_id.clone(), packages: packages.to_vec(), sources: p.sources.clone(), checked: false },
        )
    };
    note(&[])?;
    add_sources(&p.sources)?;
    signers(&SIGNERS)?;

    step("Installing the driver");
    note(&p.packages)?;
    dnf(&["--enablerepo=elrepo", "--enablerepo=epel", "install"], &p.packages)?;
    keep_kernels();

    step("Checking it");
    let (k, fits) = Facts::read().kernels.first().cloned().ok_or("no kernel can be found")?;
    if fits {
        Ok(())
    } else {
        Err(format!("the driver doesn't fit the newest kernel ({k}) yet. ELRepo usually has a matching one within days"))
    }
}

fn add_sources(sources: &[String]) -> Result<(), String> {
    if sources.is_empty() {
        return Ok(());
    }
    step("Adding the package sources");
    // Rocky's own key, which rpm doesn't know yet on a PC where nothing was ever
    // installed. The file is part of the system, and it's the one its repositories name.
    ok(run(&["rpmkeys", "--import", ROCKY_KEY], LONG)?, "the list of trusted signing keys")?;
    dnf(&["install"], sources)
}

/// Take out the sources that were added, unless something else came from them since.
fn drop_sources(sources: &[String]) -> Result<(), String> {
    let f = Facts::read();
    for s in sources.iter().filter(|s| f.packages.contains_key(*s)) {
        let repo = s.trim_end_matches("-release");
        let from = run(&["dnf", "-q", "-C", "repoquery", "--installed", "--qf", "%{name} %{from_repo}\n"], LONG).map(|o| o.out).unwrap_or_default();
        let used = from.is_empty() || from.lines().any(|l| l.split_whitespace().nth(1) == Some(repo));
        if !used {
            dnf(&["remove"], std::slice::from_ref(s))?;
        }
    }
    Ok(())
}

/// The packages for one other part: a missing firmware file from Rocky, or a driver from
/// ELRepo. Only the part's name comes in; what it needs is looked up here.
fn part(id: &str) -> Result<String, String> {
    let f = Facts::read();
    let s = drivers_core::parts::scan(&petra_checks::Real, &f, &judge::judge(&f), false);
    let d = s.parts.into_iter().find(|d| d.id == id).ok_or("that part isn't in this PC any more. Look again")?;
    let i = d.install.ok_or("there's nothing to install for that part")?;
    let word = if i.key { Some(password()?) } else { None };
    let mut sources = vec![];
    if i.elrepo {
        if !f.packages.contains_key("elrepo-release") {
            sources.push("elrepo-release".to_string());
        }
        let go = || -> Result<(), String> {
            add_sources(&sources)?;
            signers(&SIGNERS[..1])?;
            step("Installing the driver");
            dnf(&["--enablerepo=elrepo", "install"], &i.packages)?;
            keep_kernels();
            step("Checking it");
            let (k, _) = Facts::read().kernels.first().cloned().ok_or("no kernel can be found")?;
            if fits(&i.packages[0], &k) {
                Ok(())
            } else {
                Err(format!("the driver doesn't fit the newest kernel ({k}) yet. ELRepo usually has a matching one within days"))
            }
        };
        if let Err(e) = go() {
            step("Putting everything back");
            if run(&["rpm", "-q", &i.packages[0]], LONG).is_ok_and(|o| o.ok()) {
                let _ = dnf(&["remove"], &i.packages);
            }
            let _ = drop_sources(&sources);
            return Err(format!("{e}. Everything was put back as it was"));
        }
        if let Some(w) = word {
            step("Handing over the key");
            trust(&w)?;
            return Ok("The driver is installed. Restart, and say yes on the blue screen.".into());
        }
        return Ok("The driver is installed. Restart to start it.".into());
    }
    step("Installing the firmware");
    ok(run(&["rpmkeys", "--import", ROCKY_KEY], LONG)?, "the list of trusted signing keys")?;
    dnf(&["install"], &i.packages)?;
    Ok(format!("{} is installed. Restart to use it.", i.packages.join(" and ")))
}

/// Every module of this package can be loaded by this kernel.
fn fits(package: &str, kernel: &str) -> bool {
    let Ok(l) = run(&["rpm", "-ql", package], LONG) else { return false };
    let dep = std::fs::read_to_string(format!("/lib/modules/{kernel}/modules.dep")).unwrap_or_default();
    has_modules(&l.out, &dep)
}

fn has_modules(files: &str, dep: &str) -> bool {
    let name = |p: &str| p.rsplit('/').next().unwrap_or("").split(".ko").next().unwrap_or("").to_string();
    let have: Vec<&str> = dep.lines().filter_map(|l| l.split(':').next()).filter(|p| p.contains("extra/") || p.contains("weak-updates/")).collect();
    let mut want = files.lines().filter(|l| l.contains(".ko")).map(name).peekable();
    want.peek().is_some() && want.all(|w| have.iter().any(|h| name(h) == w))
}

/// The driver can bring a newer kernel along. dnf would call its parts leftovers when the
/// driver goes, and take the kernel's own drivers with it.
fn keep_kernels() {
    let all = run(&["rpm", "-qa", "--qf", "%{NAME}-%{VERSION}-%{RELEASE}.%{ARCH}\n", "kernel", "kernel-core", "kernel-modules*"], LONG)
        .map(|o| o.out)
        .unwrap_or_default();
    let mut c = vec!["dnf", "-q", "-C", "mark", "install"];
    c.extend(all.lines().filter(|l| !l.is_empty()));
    if c.len() > 5 {
        let _ = run(&c, LONG);
    }
}

fn ok(o: run::Out, what: &str) -> Result<(), String> {
    if o.ok() {
        Ok(())
    } else {
        Err(format!("{what} couldn't be changed: {}", text::tame(&o.reason())))
    }
}

/// The two keys come in packages that Rocky signed. They still have to be the ones this
/// program knows, and only then are they handed to rpm, so dnf has no question left to ask.
fn signers(which: &[(&str, &str, &str)]) -> Result<(), String> {
    // gpg wants a home, and leaves things in it.
    let home = format!("{DIR}/gpg");
    let _ = std::fs::remove_dir_all(&home);
    DirBuilder::new().mode(0o700).create(&home).map_err(|e| format!("{home}: {e}"))?;
    let r = compare(&home, which);
    let _ = std::fs::remove_dir_all(&home);
    r
}

fn compare(home: &str, which: &[(&str, &str, &str)]) -> Result<(), String> {
    for &(package, file, print) in which {
        let o = run(
            &[
                "gpg",
                "--batch",
                "--no-tty",
                "--homedir",
                home,
                "--no-default-keyring",
                "--keyring",
                "/dev/null",
                "--show-keys",
                "--with-colons",
                file,
            ],
            LONG,
        )?;
        let mut keys = 0;
        let mut good = false;
        let mut main = false;
        for l in o.out.lines() {
            main |= l.starts_with("pub:");
            keys += usize::from(l.starts_with("pub:"));
            if main && l.starts_with("fpr:") {
                good |= l.split(':').nth(9) == Some(print);
                main = false;
            }
        }
        if keys != 1 || !good {
            return Err(format!("the signing key in {package} isn't the one this app knows, so nothing from there was installed. An update of Phosphor Drivers may know the new one"));
        }
        ok(run(&["rpmkeys", "--import", file], LONG)?, "the list of trusted signing keys")?;
    }
    Ok(())
}

fn dnf(how: &[&str], packages: &[String]) -> Result<(), String> {
    // One "y" answers dnf's one question. A question about an unknown signing key gets no
    // answer, which means no.
    let mut c = Command::new("dnf");
    c.args(how).args(packages);
    let (worked, out) = follow(c, b"y\n")?;
    if worked {
        return Ok(());
    }
    let l: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if l.iter().any(|l| l.contains("Curl error") || l.contains("Failed to download") || l.contains("No URLs in mirrorlist")) {
        return Err("a package source can't be reached. Check the internet connection and try again".into());
    }
    if l.iter().any(|l| l.contains("Refusing to automatically import keys")) {
        return Err("a package is signed with a key this PC doesn't know, and this app doesn't say yes to that for you. In a terminal, sudo dnf upgrade shows the key and asks".into());
    }
    if let Some(x) = l.iter().find(|l| l.contains("nothing provides") || l.contains("needs an additional")) {
        return Err(format!(
            "dnf couldn't put the packages together: {}. Install the latest updates, restart and try again",
            x.trim_start_matches("- ")
        ));
    }
    Err(format!("dnf stopped. What it said last: {}", l[l.len().saturating_sub(3)..].join(" ")))
}

/// Run dnf, pass its lines on as they come, and keep the last of them.
fn follow(mut c: Command, answer: &[u8]) -> Result<(bool, String), String> {
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("dnf didn't start: {e}"))?;
    if let Some(mut i) = p.stdin.take() {
        let _ = i.write_all(answer);
    }
    fn pass(r: impl Read) -> Vec<String> {
        let mut all = vec![];
        for l in BufReader::new(r).split(b'\n').map_while(Result::ok) {
            let l = text::tame(String::from_utf8_lossy(&l).trim_end());
            say(&l);
            all.push(l);
        }
        all
    }
    let err = p.stderr.take().unwrap();
    let e = std::thread::spawn(move || pass(err));
    let mut all = pass(p.stdout.take().unwrap());
    let worked = p.wait().map_err(|e| e.to_string())?.success();
    all.extend(e.join().unwrap_or_default());
    let from = all.len().saturating_sub(400);
    Ok((worked, all[from..].join("\n")))
}

fn safe_on(kernel: &str) -> Result<(), String> {
    let dir = Path::new(safe::ENTRIES);
    let (from, t) = safe::entry_of(dir, kernel)?;
    let to = dir.join(safe::name(&from, kernel));
    let new = dir.join(".phosphor-safe-graphics.new");
    let _ = std::fs::remove_file(&new);
    let go = || -> std::io::Result<()> {
        let mut f = OpenOptions::new().create_new(true).write(true).mode(0o644).open(&new)?;
        f.write_all(safe::text(&t, kernel).as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&new, &to)
    };
    go().map_err(|e| format!("Safe Graphics couldn't be added to the start list: {e}"))?;
    // Ask, don't assume: the PC must never start in it by itself.
    if run(&["grubby", "--default-title"], LONG).is_ok_and(|o| o.out.contains(plan::SAFE_TITLE)) {
        let _ = std::fs::remove_file(&to);
        return Err("Safe Graphics would have become the usual start on this PC, so it was taken out again and nothing else was changed".into());
    }
    state::write("safe-graphics", &json!({ "kernel": kernel, "file": to }))
}

fn safe_off() -> Result<(), String> {
    for e in std::fs::read_dir(safe::ENTRIES).map_err(|e| e.to_string())?.flatten() {
        if e.file_name().to_string_lossy().ends_with(&format!("-0-{}.conf", drivers_core::facts::SAFE_ENTRY)) {
            std::fs::remove_file(e.path()).map_err(|e| e.to_string())?;
        }
    }
    let _ = std::fs::remove_file(format!("{DIR}/safe-graphics.json"));
    Ok(())
}

/// Exactly one key waits for the blue screen. The callers know that ours does.
fn only_ours_waits() -> bool {
    run(&["mokutil", "--list-new"], LONG).is_ok_and(|o| o.out.matches("SHA1 Fingerprint").count() == 1)
}

/// Hand a signing key to the firmware's list. It only counts after a yes on the blue screen.
fn trust(password: &str) -> Result<(), String> {
    // The NVIDIA driver's key, or ELRepo's for the driver of another part.
    let keys = |f: Facts| {
        let other = f.elrepo_key.map(|k| (ELREPO_CERT.to_string(), k));
        let mut v: Vec<(String, Key)> = f.key.into_iter().chain(other).collect();
        v.sort_by_key(|k| match k.1 {
            Key::NotYet => 0,
            Key::Waiting => 1,
            Key::Trusted => 2,
        });
        v
    };
    let Some((file, k)) = keys(Facts::read()).into_iter().next() else {
        return Err("there's no signing key to hand over, or this PC starts without UEFI".into());
    };
    match k {
        Key::Trusted => return Ok(()),
        // A second driver before the restart, or a lost password. The newest password counts,
        // so whoever looks at the last page has the right one. Requests of others stay.
        Key::Waiting if only_ours_waits() => {
            let _ = run(&["mokutil", "--revoke-import"], LONG);
        }
        Key::Waiting => {
            return Err("the key is already handed over, together with one from another program. Restart, and say yes on the blue screen with the password from the first time".into())
        }
        Key::NotYet => {}
    }
    let cert = std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?;
    if file == ELREPO_CERT && sha(&cert) != CERT_SHA256 {
        return Err(
            "ELRepo's Secure Boot key isn't the one this app knows, so it wasn't handed over. An update of Phosphor Drivers may know the new one"
                .into(),
        );
    }
    let mut p = Command::new("mokutil")
        .args(["--import", &file])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("mokutil: {e}"))?;
    if let Some(mut i) = p.stdin.take() {
        let _ = i.write_all(format!("{password}\n{password}\n").as_bytes());
    }
    let o = p.wait_with_output().map_err(|e| e.to_string())?;
    // Believe the list, not the answer.
    match keys(Facts::read()).into_iter().find(|x| x.0 == file) {
        Some((_, Key::Waiting | Key::Trusted)) => {
            // The blue screen gives up after ten seconds. This one waits.
            let _ = run(&["mokutil", "--timeout", "-1"], LONG);
            // Only root can see that a key waits; the window needs to know, too.
            let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
            let _ = state::write("key-handed-over", &boot.trim());
            Ok(())
        }
        _ => Err(format!(
            "the key couldn't be handed over: {}",
            text::tame(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("mokutil didn't say why"))
        )),
    }
}

fn remove() -> Result<String, String> {
    let f = Facts::read();
    if f.route != Some(Route::Elrepo) {
        return Err(match f.route {
            Some(Route::Other(w)) => format!("this driver comes from {w}, and this app didn't put it there"),
            _ => "there's no driver to take out".into(),
        });
    }
    let done: Setup = state::read("setup").unwrap_or_default();
    let mut names: Vec<String> = f
        .packages
        .iter()
        .filter(|(n, v)| (n.starts_with("kmod-nvidia") || n.starts_with("nvidia-x11-drv")) && v.0.contains("elrepo"))
        .map(|p| p.0.clone())
        .collect();
    if done.packages.iter().any(|p| p == VIDEO) && f.packages.contains_key(VIDEO) {
        names.push(VIDEO.into());
    }
    step("Taking the driver out");
    keep_kernels();
    dnf(&["remove"], &names)?;
    let _ = drop_sources(&done.sources);
    step("Making the start files without it");
    for (k, _) in &f.kernels {
        let image = format!("/boot/initramfs-{k}.img");
        if Path::new(&image).exists() {
            ok(run(&["dracut", "-f", &image, k], LONG)?, "a start file")?;
        }
    }
    // ELRepo takes its own settings out again. This is for the line the setup may have added.
    let _ = run(&["grubby", "--update-kernel=ALL", "--remove-args=nouveau.modeset=0 rd.driver.blacklist=nouveau"], LONG);
    if matches!(f.key, Some((_, Key::Waiting))) && f.kmods.is_empty() && only_ours_waits() {
        let _ = run(&["mokutil", "--revoke-import"], LONG);
        let _ = std::fs::remove_file(format!("{DIR}/key-handed-over.json"));
    }
    safe_off()?;
    for n in ["setup", "last-good"] {
        let _ = std::fs::remove_file(format!("{DIR}/{n}.json"));
    }
    Ok("The driver is out. Restart to go back to the basic one.".into())
}

fn use_kernel(k: &str) -> Result<String, String> {
    if !Facts::read().kernels.iter().any(|x| x.0 == k) {
        return Err("that kernel isn't installed".into());
    }
    ok(run(&["grubby", &format!("--set-default=/boot/vmlinuz-{k}")], LONG)?, "the start settings")?;
    Ok(format!("The PC starts with kernel {k} from now on, until an update brings a newer one."))
}

/// After every start: write down what works, what firmware was missing, and keep the way back usable.
fn boot_check() -> Result<Value, String> {
    let mut f = Facts::read();
    let log = run(&["journalctl", "-k", "-b", "-o", "cat", "--no-pager"], LONG).map(|o| o.out).unwrap_or_default();
    state::write("boot", &Boot { boot: f.boot_id.clone(), firmware: missing_firmware(&log) })?;
    let mut works = false;
    if f.route.is_some() && !f.safe() && f.nvidia().next().is_some() {
        // The driver can take a moment. Without the module or its key, waiting is no use.
        let hope = f.module_for(&f.kernel) && !(f.secure_boot == Some(true) && matches!(f.key, Some((_, Key::NotYet | Key::Waiting))));
        for _ in 0..30 {
            if !hope || Path::new("/sys/module/nvidia/version").exists() {
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        if f.running.is_none() {
            f = Facts::read();
        }
        let v = judge::judge(&f);
        if let (true, Some(d)) = (f.smi.as_ref().is_some_and(|s| s.worked), &f.running) {
            state::write("last-good", &LastGood { time: text::now(), kernel: f.kernel.clone(), driver: d.clone() })?;
        }
        works = v.state == judge::State::Works;
        say(&v.title);
    }
    if let Some(mut s) = f.setup.take().filter(|s| s.boot != f.boot_id && !s.checked) {
        s.checked = true;
        state::write("setup", &s)?;
    }
    // Updates remove old kernels, but never the one that runs. So after a good start, Safe
    // Graphics moves to it, and can't point at one that's gone when a new one has trouble.
    if let Some(v) = state::read::<Value>("safe-graphics") {
        let k = v["kernel"].as_str().unwrap_or("");
        let there = Path::new(v["file"].as_str().unwrap_or("")).exists();
        let gone = !there || !f.kernels.iter().any(|x| x.0 == k);
        if !f.safe() && (gone || (works && k != f.kernel)) {
            safe_on(&f.kernel)?;
            say("Safe Graphics now starts the kernel that's running");
        }
    }
    Ok(json!({ "worked": true, "output": "" }))
}

/// `iwlwifi 0000:03:00.0: Direct firmware load for iwlwifi-x.ucode failed with error -2`
fn missing_firmware(log: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![];
    for l in log.lines() {
        let Some((head, rest)) = l.split_once(": Direct firmware load for ") else { continue };
        let Some(name) = rest.split(" failed").next() else { continue };
        let at = head.split_whitespace().last().unwrap_or("").split(':').collect::<Vec<_>>();
        // A USB interface is `1-7:1.0`; the device is what's before the colon.
        let at = if at.len() == 2 { at[0].to_string() } else { at.join(":") };
        let e = (text::tame(&at), text::tame(name));
        if !v.contains(&e) && v.len() < 60 {
            v.push(e);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_job_has_its_own_permission() {
        let p = include_str!("../../../data/io.github.the_cate_tech.PhosphorDrivers.policy");
        for j in ["setup", "trust", "part", "safe-graphics", "remove", "use-kernel"] {
            assert!(p.contains(&format!("<action id=\"io.github.the_cate_tech.PhosphorDrivers.{j}\">")), "{j}");
            assert!(p.contains(&format!("exec.argv1\">{j}<")), "{j}");
        }
        assert_eq!(p.matches("<action id=").count(), 6);
        assert!(!p.contains(">yes<"), "nothing runs as root without a password");
    }

    #[test]
    fn a_driver_that_fits() {
        let files = "/lib/modules/6.12.0-1/extra/xpad/xpad.ko\n/usr/share/doc/kmod-xpad\n";
        assert!(has_modules(files, "weak-updates/xpad/xpad.ko.xz: kernel/a.ko\nkernel/b.ko:"));
        assert!(!has_modules(files, "kernel/xpad.ko: kernel/a.ko"), "the kernel's own one isn't it");
        assert!(!has_modules("/usr/share/doc/x\n", "extra/xpad.ko:"));
    }

    #[test]
    fn firmware_lines() {
        let l = "iwlwifi 0000:03:00.0: Direct firmware load for iwlwifi-ty-a0-gf-a0-99.ucode failed with error -2\nbluetooth 1-7:1.0: Direct firmware load for mediatek/x.bin failed with error -2\nsomething else";
        assert_eq!(
            missing_firmware(l),
            [("0000:03:00.0".to_string(), "iwlwifi-ty-a0-gf-a0-99.ucode".to_string()), ("1-7".into(), "mediatek/x.bin".into())]
        );
    }
}
