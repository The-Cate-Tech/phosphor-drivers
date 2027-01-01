# Phosphor Drivers

<img src="data/icons/hicolor/256x256/apps/io.github.the_cate_tech.PhosphorDrivers.png" width="112" align="right" alt="">

Finds the parts of your PC that need a driver on Rocky Linux 10 and helps you get it, with a way back if the screen stays black. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Cate-Tech.

![What needs you, and what already works](docs/screenshots/overview.png)

## What it does

**For every part that can need a driver** (graphics, Wi-Fi, Bluetooth, network, sound, cameras, controllers, fingerprint readers, printers, drive controllers):

- **One of five plain answers:** working, can be better, needs you, won't work here, not sure. It never says "fine" about something it couldn't see.
- **Installs what's missing:** firmware from Rocky, and drivers from ELRepo for Wi-Fi adapters and controllers. Or shows you the commands.
- **Won't work here?** Then it says what does, such as which Wi-Fi card to look for.
- **No internet because Wi-Fi is what's missing?** It shows the way through your phone.
- **A report for asking for help,** with names, addresses and serial numbers taken out.

**For NVIDIA cards:**

- **Notices** when an NVIDIA card has no driver, and asks once after you log in: set it up for me, show me how, or not now.
- **Set it up for me:** shows every step, asks for your password, does it.
- **Show me how:** the same steps as commands to copy, each with what it does and why.
- **Makes a way back first.** "Safe Graphics" in the start list starts without NVIDIA's driver, so there's always a picture.
- **Helps with Secure Boot.** It stays on. The steps for the blue screen are on your phone by QR code, because no app can help while the PC restarts.
- **Looks after the restart** whether it worked, and tells you if an update breaks it later: which kernel still works, with one button to start that one.
- **Takes the driver out again.**
- Shows which card drives your screen and which is free for AI or video.
- If a setup fails, puts everything back by itself.

It has a terminal mode without GTK. No telemetry, no account, nothing keeps running.

## Which cards

| Card | Driver |
|---|---|
| GeForce GTX 16, RTX 20, 30, 40, 50 and their workstation cousins | The current one, with NVIDIA's open kernel part |
| GeForce GTX 750 to 10 | 580, NVIDIA's last for them |
| Older | None on Rocky 10. The basic driver stays, and the app says so |
| Not in the list yet | The app says so and doesn't guess |

The list is made from NVIDIA's own. Two cards that need different drivers can't run together; the app says that too.

## What it can't do

- Other systems than Rocky Linux 10 on ordinary PCs (x86_64). It still shows what's in the PC there.
- Change a driver that came from somewhere else (NVIDIA's own packages, RPM Fusion, a file from NVIDIA's website). It recognises them, says how they're doing, and leaves them alone.
- Change a drive controller, or the PC's built-in software. It explains the first and hands the second to GNOME Software.
- Promise that a new kernel always has a driver at once. After a new point release, ELRepo can need some days. The app warns before the restart and offers the kernel that works.

## Install

```bash
sudo dnf install https://the-cate-tech.github.io/phosphor-packages/phosphor-repo.rpm
sudo dnf install phosphor-drivers
```

## In the terminal

```
phosphor-drivers status             how the graphics driver is doing
phosphor-drivers list               every part that can need a driver
phosphor-drivers explain PART       what's going on with one of them
phosphor-drivers install PART       install what that part needs
phosphor-drivers setup              set it up: shows every step, then asks
phosphor-drivers how                the same steps, to type yourself
phosphor-drivers remove             take the driver out again
phosphor-drivers use-kernel NAME    start this kernel from now on
```

`phosphor-drivers --help` has the rest.

## Where the driver comes from

NVIDIA's driver isn't in this app. It comes from [ELRepo](https://elrepo.org), ready built and signed for Rocky's kernels, with a few small parts from EPEL. Rocky offers both sources itself. It has NVIDIA's own licence, which the app shows before it installs anything. Why ELRepo, and what speaks against it: [DECISIONS.md](DECISIONS.md), D12 and D25.

NVIDIA and GeForce are trademarks of NVIDIA Corporation, which has nothing to do with this app.

## Build

```bash
make && make test
sudo make install
```

Needs Rust 1.92 and the development packages of GTK 4.14 and libadwaita 1.5.

`PHOSPHOR_DRIVERS_DEMO=missing phosphor-drivers` shows a made-up PC and changes nothing. Also: `installed`, `working`, `broken`, `safe`, `older`, `offline`.

## With Phosphor Local AI

Off until you allow it: `phosphor-drivers link on`. Then Local AI, or another program that runs local models, can read what's in the PC and how the driver is doing, and put the setup on your screen. It can't install or change anything, and it doesn't choose the driver; the list does.

## AI assistance

The code, documents and icon were written with Claude Opus 5.6 (Anthropic), to Dennis Godowsky's design and decisions. The tests in [TESTING.md](TESTING.md) were run by Claude in containers and virtual machines, without an NVIDIA card, except one look at Dennis's own PC, which he ran. The app itself contains no AI.

The policy for the whole suite: [AI-POLICY.md](AI-POLICY.md).

## Docs

[Changelog](CHANGELOG.md), [Decisions](DECISIONS.md), [Architecture](ARCHITECTURE.md), [Privacy](PRIVACY.md), [Security](SECURITY.md), [Testing](TESTING.md), [Licensing](LICENSING.md), [Roadmap](ROADMAP.md), [Open questions](OPEN-QUESTIONS.md)

## Licence

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. See [LICENSE](LICENSE) and [TRADEMARKS.md](TRADEMARKS.md).
