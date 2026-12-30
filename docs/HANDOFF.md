> Kept as written when the repo was created. Later changes go in DECISIONS.md, not here.

> The first plan, kept as written. Where it differs, [DECISIONS.md](../DECISIONS.md) is right (D13, D17).

# Phosphor Drivers — Handoff

Drivers as a wizard: NVIDIA, Secure Boot keys and Wi-Fi/Bluetooth firmware, with a way back if the screen goes black.

- Repo The-Cate-Tech/phosphor-drivers. App ID io.github.the_cate_tech.PhosphorDrivers. Command `phosphor-drivers`.
- Icon: a black graphics card, side view, with white fin lines and fan rings, "Drivers" in green on the shroud.
- Stack: Rust + GTK4/libadwaita, plus a polkit helper.

## What sets it apart

- Safe Graphics entry: before any GPU driver change, add a boot entry (via grubby) using the current working kernel with `nomodeset`, so a black screen is always recoverable from the boot menu.
- Pre-boot guide on the phone. The Secure Boot MOK enrollment happens on a blue screen before Linux starts, where no app can help. Drivers shows the steps as a QR code, or sends them to Phosphor Link, so they're on the phone during reboot. It never sends the MOK password; the user chooses that and types it themselves.
- Honest matching: hardware is read from PCI/USB IDs and matched against a hand-written table per distro version. If a combination isn't in the table, the app says so instead of guessing.
- Multi-GPU aware: shows which GPU drives the display and which runs compute (for example a 4070 Ti Super plus a 3050), and later mixed NVIDIA + AMD setups.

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

## Phosphor and local models

- The model explains the device list ("your 3050 has no display attached, it's compute only") and answers "do I need this?" It never picks the driver. The table does.
- Bus tools: `inventory`, `status`, `propose_install`, `safe_graphics_status`.
- Fence: never change the bootloader or install packages without approval.

## Licensing notes

- Never bundle or redistribute NVIDIA binaries. Only point to the vendor's or the distro's own repos, and state their licence in the UI before install.
- The PCI ID tables: write your own mapping. If the pci.ids database is used, record its licence.

## Open questions for Dennis

1. Which NVIDIA install route does Petra standardise on for Rocky 10? This must be decided and written in DECISIONS before code.
2. Should Drivers ship inside Petra Setup's first run?
