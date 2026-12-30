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

### D12. One list of jobs, one place that builds commands

The helper knows four jobs: install, hand over the key, go back, remove Safe Graphics. It takes a name, never a command. The commands are built in `drivers-engine/src/jobs.rs`, and the window, the terminal and the helper all use those lines, so what's shown is what runs.

### D13. Safe Graphics uses `module_blacklist`, not `nomodeset` (changes the plan)

The plan was an entry with `nomodeset`. NVIDIA's `nvidia-boot-update` script (in nvidia-kmod-common) takes that word out of every start entry, at the install and at every driver update, so the way out would have been gone exactly when it's needed. The entry now switches the graphics modules off by name. The kernel's built-in simpledrm then shows the picture that the PC's firmware set up. It must never be what the PC starts by default, and two tries at a name got that wrong. With this PC's id in the name, it sorted above the kernels on a system made from an image, where the ids differ. With capital letters in front, GRUB put it last but `grubby` put it first, because the two sort differently. Now it's named like Rocky's rescue entry: the start of the kernel entry's own name, then `-0-phosphor`. The helper also asks `grubby` afterwards, and takes the entry out and installs nothing if it would be the default. A kernel-install hook points it at another kernel when its own is removed.

### D14. NVIDIA cards go by chip number, in three groups

`0x1e00` and up: current driver. `0x1340` to `0x1dff`: 580. Below: none. Checked on 2026-12-29 against `supported-gpus.json` in NVIDIA's 620.70.10 package: all 2,332 entries fall in the right group. Check again before each release.

### D15. The NVIDIA route on Rocky 10 (Dennis, 2026-12-29)

NVIDIA's own repository. Current cards: `nvidia-open`. Maxwell, Pascal and Volta: `cuda-drivers-580`, held there. The whole package rather than the desktop-only one, because NVENC and CUDA (video and AI programs) are in the rest.

The hold is `includepkgs=*-3:580.*` on NVIDIA's source. Tried and rejected: `dnf versionlock` on the main packages, because the newest release obsoletes other package names and every system update then stops with an error; and `*580.*`, which hides everything. With the chosen filter, 580 updates still arrive (580.178.04 to 580.196.11 was tried) and other updates aren't held up.

CRB isn't switched on: a trial install without it needs nothing from there.

### D16. Two programs

`phosphor-drivers` links no GTK, so it runs on the text console of a PC whose desktop doesn't start. The window is a separate program, and its libraries are only recommended.

### D17. The Secure Boot code is made by Drivers: eight digits, shown once (changes the plan)

The plan said the user makes up a password. The blue screen always has an American keyboard layout and shows nothing while typing, so a made-up password fails on many keyboards without a reason. Digits are in the same place on nearly all of them. The code isn't saved, isn't in the phone's picture, and is useless after the blue screen. `mokutil --timeout -1` makes the blue screen wait, instead of giving up after ten seconds.

### D18. Drivers opens once after the restart

An autostart entry in the user's own folder, deleted as soon as the driver works. If the PC started with Safe Graphics, "Go back" is the first button.

### D19. Only the newest kernel, and only when it's running

NVIDIA's package builds for the kernel that's running. If a newer one waits for a restart, that one would start without a driver. So Drivers asks for the restart first.

### D20. If it wasn't built, it comes out again

The package installs without an error even if the driver couldn't be built. Drivers looks at the result itself, and takes the driver out again if it's missing.

### D21. Never a second source

If a driver from RPM Fusion, ELRepo or NVIDIA's downloaded installer is there, Drivers leaves it alone and says so.

### D22. Detect everything, install only what was tried

0.1 installs NVIDIA's driver. Everything else gets steps with commands. A button follows after a test on real hardware. Drive controllers and firmware updates never get one.

### D23. The ELRepo table is made from ELRepo's own packages

`scripts/make-elrepo-table.sh` reads the hardware lists out of the drivers. One entry is changed by hand: Broadcom's `wl` claims every Wi-Fi card there is, and is limited to Broadcom's.

### D24. petra-checks comes from the phosphor-doctor repo

Pinned to one commit. It has the made-up PC for tests, the time-limited way to run tools, and the redaction.

### D25. Fix ids never change

`nvidia-install-current` and the others are for Phosphor Help, Phosphor Local AI and scripts. They're names of Drivers' own fixes. Nobody can send a command.

### D26. RPM only, for now

Like Doctor: a helper with administrator rights and a hook in the kernel's updates can't come from an AppImage or a Flatpak.

### D27. Whether the key waits is also read from the helper's notes

An ordinary account can't see a waiting Secure Boot request: `mokutil` tells it "not enrolled". Drivers would have kept asking for a step that was already done. So a key handed over since the PC was started counts as waiting.
