# Phosphor Drivers: Roadmap

## End goal

Getting a graphics card, Wi-Fi or Bluetooth working on Rocky/RHEL becomes a guided wizard with a guaranteed way back, so nobody quits Linux over a black screen or a Secure Boot key.

## Milestones

| Version | Meaning |
|---|---|
| 0.1 | NVIDIA on Rocky 10 with Secure Boot, Safe Graphics, the look after the restart. |
| 0.2 (now) | An answer for every part, installs firmware and ELRepo's drivers, a report for asking for help. |
| 0.3+ | The "Later" list, one item at a time, each with its own decision entry. |
| 1.0 | Feature-complete for the end goal, tested on a real PC and clean installs, docs current. |

## Next

- Test on real PCs: an NVIDIA card start to finish comes first (TESTING.md).
- Offer a Rewind restore point before the setup.
- Phosphor Help: the ids in ARCHITECTURE.md are made for it.
- Touchpads and capture cards.
- Names a newcomer recognises: a part that only calls itself "Wireless_Device" should show its maker, and a name that lists several products should be shorter. Seen on the first real PC.

## Later

- Mixed NVIDIA + AMD (ROCm userspace beside the NVIDIA driver), shared with Petra Setup's mixed-GPU module.
- Hold kernel updates until the driver supports the new kernel.
- AlmaLinux and RHEL. Their kernels are their own builds, so ELRepo's drivers have to be tried on them first. The check is one function, `Facts::rocky10`.
- Bazzite and other image-based systems. They don't take a driver package by package, and Bazzite brings NVIDIA's in its own image: show what works, and name the right image instead of installing.
- The steps for the blue screen sent to Phosphor Link on the phone, next to the QR code.
