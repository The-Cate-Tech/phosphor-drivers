# Phosphor Drivers: Roadmap

## End goal

Getting a graphics card, Wi-Fi or Bluetooth working on Rocky/RHEL becomes a guided wizard with a guaranteed way back, so nobody quits Linux over a black screen or a Secure Boot key.

## Milestones

| Version | Meaning |
|---|---|
| 0.1 (now) | First release: NVIDIA on Rocky 10 with Secure Boot, Safe Graphics, the look after the restart, the list of devices. RPM. |
| 0.2+ | The "Later" list, one item at a time, each with its own decision entry. |
| 1.0 | Feature-complete for the end goal, tested on Petra and clean installs, docs current. |

## Later

- Mixed NVIDIA + AMD (ROCm userspace beside the NVIDIA driver), shared with Petra Setup's mixed-GPU module.
- Wi-Fi/Bluetooth firmware packages.
- Hold kernel updates until the driver supports the new kernel.
- AlmaLinux and RHEL.
- The steps for the blue screen sent to Phosphor Link on the phone, next to the QR code.
