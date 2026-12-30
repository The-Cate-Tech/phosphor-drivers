# Phosphor Drivers

<img src="data/icons/hicolor/128x128/apps/io.github.the_cate_tech.PhosphorDrivers.png" align="right" alt="">

**New to Linux, and something in your PC doesn't work right?** Drivers looks at every part that can need a driver and gives each one a plain answer. Where it can help, it shows every step first, and there's always a way back.

For Rocky Linux 10. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Dennis Godowsky, a.k.a. Cate-Tech.

![Every part of the PC with a plain answer](docs/screenshots/list.png)

## Install

Add the Phosphor repository once. After that, Drivers installs and updates like everything else:

```bash
sudo dnf install https://the-cate-tech.github.io/phosphor-packages/phosphor-repo.rpm
sudo dnf install phosphor-drivers
```

## If your screen is black

1. Hold the power button until the PC is off, and start it again.
2. In the start menu, choose **Safe Graphics** at the bottom. If no menu shows, tap Esc while the PC starts.
3. Drivers opens by itself. Choose **Go back to how it was**.

Without a desktop, the same thing in the terminal:

```bash
phosphor-drivers go-back
```

## The five answers

| Answer | What it means |
|---|---|
| **Needs you** | It doesn't work yet, and you can do something about it |
| **Can be better** | It works, and a driver would make it work better |
| **Won't work here** | There's no driver for it on Rocky 10. Drivers says what does work instead |
| **Not sure** | Drivers doesn't guess. It says what it saw |
| **Working** | Nothing to do |

## What it looks at

| | Finds, for example |
|---|---|
| NVIDIA graphics | which driver fits the card, Secure Boot blocking it, a new kernel without a driver, an older card about to get the wrong update |
| AMD and Intel graphics | missing firmware |
| Wi-Fi and Bluetooth | no driver, missing firmware, switched off by a key or a setting |
| Wired network, sound, cameras | no driver, or a driver that didn't start |
| Game controllers | Xbox, PlayStation and Nintendo drivers that Rocky's kernel leaves out |
| Fingerprint readers | whether Linux knows the reader |
| Printers | hands over to Phosphor Scan |
| Drive controllers | explains, and never changes anything |
| The PC's built-in software | updates waiting in GNOME Software |

If Wi-Fi is the part that's missing, Drivers shows how to get online with a phone and its USB cable.

## What it installs

In this version, only **NVIDIA's driver, and only on Rocky Linux 10**. For everything else it shows the steps with the commands, and you run them. The rest gets a button once it's been tried on real hardware.

- RTX and GTX 16 cards get NVIDIA's current driver, with the open kernel modules.
- GTX 750 Ti, 900 and 10 series and Titan V cards get version 580, the last one that works with them, and stay on it. Without that, an ordinary system update would replace it with one that leaves the screen black.
- Older cards stay on the basic driver. NVIDIA has stopped making drivers for them.

Before the driver goes in, Drivers adds **Safe Graphics** to the start menu. Afterwards it checks that the driver was really built, and takes the driver out again if it wasn't. After the restart it opens once and says whether it worked.

![Every step, before anything happens](docs/screenshots/plan.png)

## In the terminal

```bash
phosphor-drivers scan
phosphor-drivers scan --all
phosphor-drivers fix nvidia-install-current
phosphor-drivers go-back
phosphor-drivers --help
```

## Private

No telemetry, no account. Drivers has no network code; only dnf downloads something, after you agree. See [PRIVACY.md](PRIVACY.md).

## What hasn't been tested

This is a first release. The whole path was tried in a virtual machine with a made-up NVIDIA card, **not yet on a PC with a real one**. [TESTING.md](TESTING.md) says exactly what was tried and what wasn't.

## Build it

On Rocky 10 with CRB switched on:

```bash
sudo dnf install rust cargo gcc make git-core gtk4-devel libadwaita-devel
make
sudo make install
```

## AI assistance

The code, documents and icon of 0.1.0 were written with Claude Opus 5.6 (Anthropic), to Dennis Godowsky's direction and decisions. The tests in [TESTING.md](TESTING.md) were run by Claude in containers and a virtual machine. The app itself contains no AI.

## Docs

[Changelog](CHANGELOG.md), [Decisions](DECISIONS.md), [Architecture](ARCHITECTURE.md), [Privacy](PRIVACY.md), [Security](SECURITY.md), [Testing](TESTING.md), [Licensing](LICENSING.md), [Roadmap](ROADMAP.md), [Open questions](OPEN-QUESTIONS.md)

## Licence

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. See [LICENSE](LICENSE) and [TRADEMARKS.md](TRADEMARKS.md). NVIDIA is a trademark of NVIDIA Corporation; this project isn't connected to it.
