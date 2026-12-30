# Phosphor Drivers: Licensing

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. The names "Phosphor" and "Phosphor Drivers" and the icon are trademarks; see [TRADEMARKS.md](TRADEMARKS.md).

- **NVIDIA's driver** isn't part of this project, isn't bundled and isn't passed on. dnf downloads it from NVIDIA after the user agrees. Drivers says before the install that NVIDIA's own license applies.
- **NVIDIA chip numbers:** three ranges, written by hand and checked against NVIDIA's published list. The list isn't included.
- **pci.ids and usb.ids:** read from the PC's `hwdata` package while running. Not included.
- **ELRepo table:** hardware numbers read out of ELRepo's GPL-2.0 packages by a script. Facts, no code.
- **libfprint's list of readers:** read from the PC while running. Not included.
- **Tools** (dnf, rpm, dkms, mokutil, fwupdmgr, journalctl): called as separate programs.
- **Rust crates and the letters in the icon:** [THIRD-PARTY.md](THIRD-PARTY.md).
