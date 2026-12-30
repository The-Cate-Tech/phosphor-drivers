# Phosphor Drivers: Roadmap

## End goal

Getting a graphics card, Wi-Fi or Bluetooth working on Rocky/RHEL becomes a guided wizard with a guaranteed way back, so nobody quits Linux over a black screen or a Secure Boot key.

## Milestones

| Version | Meaning |
|---|---|
| 0.1 (now) | First release: NVIDIA on Rocky 10 with Secure Boot, Safe Graphics, the look after the restart, the list of devices. RPM. |
| 0.2+ | The "Later" list, one item at a time, each with its own decision entry. |
| 1.0 | Feature-complete for the end goal, tested on Petra and clean installs, docs current. |

## Next: an answer for every device

Agreed on 2026-12-29. 0.1 covers graphics, network, Wi-Fi, Bluetooth and sound. Still to come:

- One of five answers for each device: works, works better with a driver, needs a driver, won't work here, not sure.
- Fingerprint readers, webcams, touchpads, controllers, capture cards, storage controllers, printers (handed to Phosphor Scan), devices the EL10 kernel no longer supports, and Wi-Fi that's only switched off.
- No internet because Wi-Fi is what's missing: the way through a phone's USB tethering.
- A stable name for every state and fix, and a device report without personal details, for Phosphor Help.
- Offer a Rewind restore point before the setup.

## Later

- Mixed NVIDIA + AMD (ROCm userspace beside the NVIDIA driver), shared with Petra Setup's mixed-GPU module.
- Wi-Fi/Bluetooth firmware packages.
- Hold kernel updates until the driver supports the new kernel.
- AlmaLinux and RHEL.
- The steps for the blue screen sent to Phosphor Link on the phone, next to the QR code.
