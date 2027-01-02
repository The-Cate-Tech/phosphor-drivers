# Changelog

## 0.2.1 — 2027-01-01

- **Check for updates gives a real answer.** It could say "the newest" when nobody had been able to look: `dnf`, run by an ordinary account, leaves the signed Phosphor repository out and still ends as if all were well. It now asks the system's package service first (PackageKit, the one behind GNOME Software and KDE Discover) and `dnf` only where that can't be asked. It reads what they say, not only how they end, and says "couldn't check" when a software source couldn't be read. With an update waiting it opens Discover on KDE and GNOME Software elsewhere.
- **Works on systems built from Rocky 10.** Drivers looked only for the name "rocky", so on a Rocky-based system with its own name, such as the planned Phosphor OS, it refused to set up NVIDIA or install anything. It now also accepts a system whose `ID_LIKE` names Rocky.

## 0.2.0 — 2026-12-30

Two builds of Drivers were made side by side on December 29. This is the best of both in one. 0.1.0 never went into the store.

New:

- An answer for every part that can need a driver: Wi-Fi, network, Bluetooth, sound, cameras, controllers, fingerprint readers, printers, drive controllers, other graphics cards, and updates for the PC's built-in software. Each is working, can be better, needs you, won't work here, or not sure.
- A page for each part: what's going on, a button where the app can help, the same by hand, and what the app saw.
- Installs missing firmware from Rocky, and drivers from ELRepo for Wi-Fi adapters and controllers that Rocky's kernel leaves out.
- No internet because Wi-Fi is what's missing: how to use your phone's.
- A report for asking for help, with names, addresses and serial numbers taken out.
- In the terminal: `explain`, `install`, `phone`, `report`.
- Phosphor Link: `explain`, and stable ids for every part and every fix, for Phosphor Help.

Safer:

- If a setup fails or the driver doesn't fit the newest kernel, everything is put back by itself.
- Nothing can load NVIDIA's driver in Safe Graphics any more, not even NVIDIA's own tools.
- Checks that Safe Graphics isn't the usual start, and keeps it on the kernel that works.

Easier:

- The app makes up the password for the blue screen, and shows it again before the restart. You can still use your own.
- The blue screen waits for you instead of leaving after ten seconds.
- The window sees that a key is waiting for the blue screen. Before, only root could.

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
