# Changelog

## 0.1.0 — 2026-12-29

First release.

- Notices an NVIDIA card without a driver and asks once after logging in: set it up, show how, or not now.
- Sets up the driver from ELRepo: the current one for GTX 16 and RTX cards, 580 for GTX 750 to 10. Every step is shown first.
- "Show me how": the same steps as commands to copy, with what each one does.
- Safe Graphics in the start list, before anything else is changed.
- Secure Boot stays on. Hands over the driver's key, explains the blue screen, and puts the steps on your phone with a QR code.
- Looks after the restart whether the driver runs, remembers the kernel and driver that last worked together, and says so when an update breaks it.
- Takes the driver out again, with everything it brought.
- Shows which card drives the screen and which is free, and the state of Wi-Fi, network, Bluetooth and sound.
- Everything in the terminal too, without GTK.
- Phosphor Link for Phosphor Local AI and other local models: read and suggest only, off by default.

## 0.0.0 — 2026-12-20

- Planning repo created.
