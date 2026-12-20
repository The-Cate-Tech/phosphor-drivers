# Phosphor Drivers: Roadmap

## End goal

Getting a graphics card, Wi-Fi or Bluetooth working on Rocky/RHEL becomes a guided wizard with a guaranteed way back, so nobody quits Linux over a black screen or a Secure Boot key.

## Milestones

| Version | Meaning |
|---|---|
| 0.0 (now) | Planning repo. Docs only. Open questions answered here first. |
| 0.1 | First usable release: the scope below, all packages, tested on Rocky 10 first. |
| 0.2+ | The "Later" list, one item at a time, each with its own decision entry. |
| 1.0 | Feature-complete for the end goal, tested on Petra and clean installs, docs current. |

## v0.1 scope

- A hardware inventory (lspci/lsusb plus the kernel module in use) and status per device: working, missing driver, or firmware missing.
- NVIDIA on Rocky 10: detect Secure Boot state, propose the supported install path for this exact release, handle the MOK, verify after reboot (nvidia-smi plus the module loaded).
- A "last known good" record: the kernel and driver pair that worked.
- All installs shown as commands first, journaled, and undo-able where the package manager allows.

## Later

- AMD/Intel checks (mostly "already working": say so).
- Mixed NVIDIA + AMD (ROCm userspace beside the NVIDIA driver), shared with Petra Setup's mixed-GPU module.
- Wi-Fi/Bluetooth firmware packages.
- Hold kernel updates until the driver supports the new kernel.

## Before code starts

1. Answer [OPEN-QUESTIONS.md](OPEN-QUESTIONS.md) and move each answer into [DECISIONS.md](DECISIONS.md).
2. Verify and record every licence listed in [LICENSING.md](LICENSING.md).
3. Make the icon with `tools/make-icon.py` per [docs/ICON.md](docs/ICON.md).
4. Copy the design tokens from Phosphor Mic.
