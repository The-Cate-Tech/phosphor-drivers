# Phosphor Drivers

Drivers as a wizard: NVIDIA, Secure Boot keys and Wi-Fi/Bluetooth firmware, with a way back if the screen goes black.

> **Status: planning.** No code yet. This repo holds the goals, decisions and plans so the idea is fully written down before development starts. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Cate-Tech.

## End goal

Getting a graphics card, Wi-Fi or Bluetooth working on Rocky/RHEL becomes a guided wizard with a guaranteed way back, so nobody quits Linux over a black screen or a Secure Boot key.

## What it will do

- Safe Graphics entry: before any GPU driver change, add a boot entry (via grubby) using the current working kernel with `nomodeset`, so a black screen is always recoverable from the boot menu.
- Pre-boot guide on the phone. The Secure Boot MOK enrollment happens on a blue screen before Linux starts, where no app can help. Drivers shows the steps as a QR code, or sends them to Phosphor Link, so they're on the phone during reboot. It never sends the MOK password; the user chooses that and types it themselves.
- Honest matching: hardware is read from PCI/USB IDs and matched against a hand-written table per distro version. If a combination isn't in the table, the app says so instead of guessing.
- Multi-GPU aware: shows which GPU drives the display and which runs compute (for example a 4070 Ti Super plus a 3050), and later mixed NVIDIA + AMD setups.

## First release (v0.1)

- A hardware inventory (lspci/lsusb plus the kernel module in use) and status per device: working, missing driver, or firmware missing.
- NVIDIA on Rocky 10: detect Secure Boot state, propose the supported install path for this exact release, handle the MOK, verify after reboot (nvidia-smi plus the module loaded).
- A "last known good" record: the kernel and driver pair that worked.
- All installs shown as commands first, journaled, and undo-able where the package manager allows.

See [ROADMAP.md](ROADMAP.md) for what comes after.

## How it fits the suite

Group: **Newcomer rescue**.

- petra-setup (first run; mixed-GPU module)
- Doctor (GPU rules)
- Phosphor Link (pre-boot MOK guide on the phone)
- Phosphor (multi-GPU awareness)

Every Phosphor app follows the same rules: zero telemetry, works fully without AI, a local model may only propose and a person approves, GPL-3.0-or-later, RHEL/Rocky 10+ first.

## Where things will live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-drivers/` |
| App data and the change journal | `~/.local/share/phosphor-drivers/journal.jsonl` |
| Cache (safe to delete) | `~/.cache/phosphor-drivers/` |
| Phosphor bus socket (off by default) | `$XDG_RUNTIME_DIR/phosphor-drivers.sock` (mode 0600) |
| polkit actions | `io.github.the_cate_tech.PhosphorDrivers.<job>`, one per job, in `/usr/share/polkit-1/actions/io.github.the_cate_tech.PhosphorDrivers.policy` |
| Last-known-good record | `/var/lib/phosphor-drivers/last-good.json` (written by the helper) |
| Hardware tables (shipped) | `/usr/share/phosphor-drivers/tables/<distro>-<version>.toml` |

## Identity

- Command: `phosphor-drivers`
- App ID: `io.github.the_cate_tech.PhosphorDrivers`
- Repo: `The-Cate-Tech/phosphor-drivers`

## Docs

| File | What's in it |
|---|---|
| [ROADMAP.md](ROADMAP.md) | v0.1 scope, what comes later, milestones |
| [DECISIONS.md](DECISIONS.md) | Every decision so far, numbered, with the reason |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Stack, parts, paths, how Phosphor connects |
| [OPEN-QUESTIONS.md](OPEN-QUESTIONS.md) | What must be decided before code |
| [LICENSING.md](LICENSING.md) | Licence, every dependency and how it's used |
| [PRIVACY.md](PRIVACY.md) | Exactly what touches the network, and what never does |
| [TESTING.md](TESTING.md) | The manual and CI test plan |
| [docs/HANDOFF.md](docs/HANDOFF.md) | The original planning brief, kept as written |
| [docs/ICON.md](docs/ICON.md) | Icon spec |
| [CHANGELOG.md](CHANGELOG.md), [TRADEMARKS.md](TRADEMARKS.md) | History, name and icon rules |

## Licence

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. See [LICENSE](LICENSE) and [LICENSING.md](LICENSING.md).
