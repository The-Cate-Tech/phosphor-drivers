# Phosphor Drivers: Decisions

Numbered, never renumbered. A changed decision gets a new entry that says which one it replaces and why. D1–D9 are suite-wide and identical in every Phosphor repo.

### D1. Licence: GPL-3.0-or-later

Copyright held by Dennis Walter Godowsky personally, not the LLC. Names and icons are trademarks (see TRADEMARKS.md); forks rename. Matches every Phosphor app.

### D2. Docs before code

This repo starts as plans only, so the goals, paths and decisions are written down before development and don't get lost.

### D3. Zero telemetry, offline by default

No crash reporters, no analytics, no network code unless a feature needs it. Network features are off by default and announced first. CI proves it with `--selftest` under `unshare -rn`.

### D4. Main target: RHEL/Rocky 10+

It must work first and best there. Fedora, Debian and Arch are tested too.

### D5. Packages

AppImage, RPM (el10, `rpmbuild -ta` on clean Rocky, the reference build), .deb (Debian stable), Arch PKGBUILD, Flatpak (Flathub-shaped, not submitted yet), source tarball with vendored deps, SHA256SUMS.

### D6. Propose, preview, apply, journal, undo

Phosphor and local models only ever propose. A person approves every change in a preview. Applied changes are journaled and undoable where the job allows. There is no auto-apply switch.

### D7. Facts from code, words from the model

A deterministic engine computes, reads and checks. A model only explains, names, summarises and drafts, and its output is always labelled as AI. The app works fully with no model loaded.

### D8. Never run the GUI as root

Privileged steps go through a small helper with narrow polkit actions, one action per job.

### D9. Phosphor Modern look

Dark theme, thin white structure lines, phosphor green for meaning. Tokens copied from Phosphor Mic. Word icon per the suite design guide (https://github.com/The-Cate-Tech/phosphor-suite/blob/main/DESIGN-GUIDE.md).

### D10. Stack

Rust + GTK4/libadwaita, plus a polkit helper.

### D11. A command-line front end

`phosphor-drivers` has a plain-text CLI on the same engine as the window, for scripting, SSH and headless use.

### D12. The driver comes from ELRepo, until Dennis has chosen (2026-12-29)

**Not settled.** On the same evening Dennis agreed in another chat to NVIDIA's own source. That advice said nobody offers ready-built, signed drivers for Rocky. ELRepo does, so the question goes back to him with both sides on the table (OPEN-QUESTIONS.md). 0.1.0 is built with ELRepo.

| On Rocky 10.3 | ELRepo | NVIDIA's own source |
|---|---|---|
| Kernel part | Ready built and signed | Built on the PC by DKMS, again after every kernel update |
| Secure Boot | One key, confirmed once | A key made on the PC, confirmed once |
| Also needs | EPEL | EPEL, CRB, a compiler, kernel headers |
| Older cards (GTX 750 to 10) | 580 | 580 |
| Newest version | 595.112.13 | 620.70.10 |
| After a new point release | Can take some days | Builds at once, if NVIDIA's code fits the new kernel |
| Who stands behind it | A volunteer project | NVIDIA. Rocky's own guide uses it |

For ELRepo: nothing to compile, so nothing that can fail to compile on a newcomer's PC. Against it: not the very newest version, a wait after point releases, and trust in a volunteer project's signing key (SECURITY.md).

No NVIDIA driver for 10 was found at RPM Fusion. Phosphor Petra Installer uses NVIDIA's source when Secure Boot is off and ELRepo when it's on. Drivers recognises both.

### D13. One way, not a choice (2026-12-29)

Drivers sets up ELRepo's packages only. A driver from anywhere else is recognised, judged and left alone, and two are never mixed. A card that only NVIDIA's source supports gets told so, with a link to Rocky's own guide.

### D14. The card list is made from NVIDIA's, and built in (2026-12-29)

Changes the plan of a hand-written table per release. NVIDIA ships `supported-gpus.json` with each driver under a licence that allows changed copies. `scripts/make-cards.py` turns three of them into one list. It's part of the program, so the root helper can't be fed another. A card that isn't in it gets no guess.

### D15. Both ways show the same steps (2026-12-29)

Dennis asked for two ways: the app does it, or it explains how. Both come from one plan (`plan.rs`), so what you read is what happens.

### D16. It asks after you log in, rarely (2026-12-29)

A small program looks at the PC 12 seconds after login and is gone again, unless a card has no driver, a driver stopped working, or a setup has just been finished by a restart. "Not now" is good for a week. A problem is shown once per kernel. Settings switches it off.

### D17. Safe Graphics is a copy of the running kernel's entry (2026-12-29)

Made before anything else, with `nomodeset` and the drivers kept out. It has its own file next to Rocky's rescue entry, so it sorts last and never becomes the usual start. (Its name has no dashes after the `0-`. With dashes, GRUB sorted it first; found by looking at a real start list.) The look after each start moves it to the running kernel when updates have removed the one it used. After a setup, the start list shows for ten seconds, once.

### D18. The password for the blue screen (2026-12-29)

The person makes it up. The app asks for 8 to 16 characters and recommends digits, because the blue screen may not know the keyboard's layout. It's passed on, never kept.

### D19. The QR code is plain text (2026-12-29)

It holds the steps themselves, so the phone needs no internet and no app. No password, nothing about the PC.

### D20. "Video on the card" is part of the setup (2026-12-29)

`libva-nvidia-driver` from EPEL, small, on by default, with a switch. Without it, browsers and players don't use the card for video.

### D21. The terminal program links no GTK (2026-12-29)

Same as Doctor and Rewind. A black screen is when it's needed.

### D22. RPM only in 0.1 (2026-12-29)

A setup needs a root helper, which an AppImage or Flatpak can't install. Narrows D5.

### D23. Not part of Petra Setup's first run yet (2026-12-29)

The second open question stays with Dennis; see OPEN-QUESTIONS.md. Until then Drivers is its own package and asks by itself.

### D24. Taking the driver out never takes a kernel along (2026-12-29)

The driver can bring a newer kernel. dnf then counts that kernel's modules as the driver's leftovers and removes them with it, which leaves a kernel that starts without Wi-Fi and much else. Found in a test. Every installed kernel is marked as wanted before the setup ends and before a removal starts.

### D25. The driver comes from ELRepo (2026-12-30)

Settles D12. Dennis was shown both sides again, with the note that the earlier advice for NVIDIA's own source had missed ELRepo's ready-built, signed packages. He chose to merge the two builds on ELRepo's side.

### D26. Two builds became one (2026-12-30)

Two chats built Drivers on the same evening. Dennis asked for the best of both as one RPM.

| From the first build (0.1.0) | From the other (branch `wide-detection`) |
|---|---|
| ELRepo, the card list, the plan that's shown and compared | Looking at every part, with five answers and stable ids |
| The verdict on the card, "Show me how", the question after login | Pages for each part, the phone, the report |
| Last seen working, starting an older kernel | Putting everything back after a failed setup |
| Safe Graphics as a copy of the kernel's entry | Blocking the drivers in the kernel itself, asking which start is the usual one |
| Your own password for the blue screen | A ready-made code, and a blue screen that waits |

Left behind: NVIDIA's own source and building on the PC, and the hook on kernel updates (D29 does its job).

### D27. Drivers for other parts (2026-12-30)

The helper takes only a part's id, looks at the PC again, and finds the packages in its own tables: firmware from Rocky, and the drivers ELRepo ships for hardware Red Hat left out (`elrepo-el10.tsv`, made from the packages themselves). Drive controllers are explained and never changed, because a mistake there costs files. ELRepo's `kmod-wl` claims every Wi-Fi card; the table limits it to Broadcom's.

### D28. The app makes up the password for the blue screen (2026-12-30)

Changes D18. Eight random digits, shown before and after, so there's nothing to invent and nothing to forget. Making up your own is one click away. It's still passed on and never kept, and it isn't in the QR code. The blue screen waits (`mokutil --timeout -1`) instead of leaving after ten seconds.

### D29. Safe Graphics follows the kernel that works (2026-12-30)

Changes D17. Updates never remove the running kernel. So after each good start the entry moves to it, and can't point at a kernel that's gone just when a new one has trouble. The drivers are kept out with `module_blacklist`, the kernel's own no. `modprobe.blacklist` only stops the automatic way, and NVIDIA's tools load the driver by name.

### D30. Shared reading code from Phosphor Doctor (2026-12-30)

`petra-checks`, pinned to one commit: reading a PC in a way that can be tested with made-up ones, the kernel's log, and taking personal details out of a report. The same words mean the same thing in Doctor, Drivers and later Help.

### D31. Check for updates asks PackageKit first (2026-12-30)

The suite's rule since 2026-12-30; the evidence and the options that were turned down are in SOFTWARE-MANAGERS.md in The-Cate-Tech/phosphor-packages. Found with Phosphor Mic on Rocky 10.3: `dnf check-update` run by an ordinary account skips a signed repository (the key isn't in that account's dnf cache and `--assumeno` declines it) and still exits with 0, so the button said "the newest" with an update waiting. PackageKit, the service behind GNOME Software and KDE Discover, holds the key and answers correctly for any account, whichever repository the package came from. So: `pkcon -p get-updates` first; dnf only where that can't be asked, and a repository dnf skipped is reported as "couldn't check". Never `-y`, never a key accepted, nothing installed, no forced refresh (it can ask for a password). The answer is as fresh as PackageKit's cache. To install, the button opens Discover on KDE and GNOME Software elsewhere. Known gap: Fedora Workstation 44 and later, where GNOME Software no longer uses PackageKit; nothing was tested on Fedora.

### D32. Systems built from Rocky count as Rocky (2027-01-01)

Drivers asked for `ID=rocky` in /etc/os-release. A system made of Rocky's own packages under another name, such as the planned Phosphor OS, has the same kernel, firmware and ELRepo drivers, and was refused. Now `ID_LIKE` naming `rocky` counts too: os-release has that field for exactly this. AlmaLinux and RHEL don't name Rocky there and stay as they were. It trusts what the system says about itself: one that says so and ships a kernel of its own would get drivers that don't fit, which Drivers' check against the newest kernel is there to catch.

### D33. Check for updates reads the words, not the exit code (2027-01-01)

The suite's rule as first written believed PackageKit's exit code. Phosphor Local AI 0.21.0 measured both programs on Rocky 10.3 and Fedora 45: `pkcon` ends with 0 when its service is gone, and with 5 both for "no updates" and for a repository it couldn't read; `dnf -q` doesn't print "Ignoring repositories"; dnf 5 marks trouble with `>>>` and names no repository. So the words are read too, `-q` is gone, and anything that isn't a clear answer is "couldn't check". The recorded answers are in the tests.
