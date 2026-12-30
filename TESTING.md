# Phosphor Drivers: Testing

Run by Claude (Opus 5.6) on 2026-12-29 and 30. Dennis hasn't tested it yet.

## Tried: Rocky 10.3 virtual machine, Secure Boot on, SELinux enforcing

UEFI, an ordinary account, polkit's real password question in a terminal. The NVIDIA card was made up: an extra entry in the list of PCI parts. The driver, its download, its build and its signature were real.

| What | Result |
|---|---|
| Install the current driver (620.70.10) on a stock system | Worked. Built and signed for the running kernel |
| Safe Graphics is in the start menu and isn't the default | Worked at the third try; see D13 |
| NVIDIA's setup edits all start entries | Safe Graphics still works |
| Hand the key over, go through the blue screen with the code | Worked. The blue screen waited over five minutes |
| After it, does Secure Boot let the driver in? | Yes. It loads and then says "No NVIDIA GPU found", which is right here |
| Start with Safe Graphics | The kernel refuses `nvidia`. The next start is a normal one |
| Go back, from Safe Graphics | No package, source, start entry or setting left. EPEL and the build tools stay |
| Install with a compiler that fails | Noticed that nothing was built, though the installer reported no error. Took the driver out: the same packages, sources and start entries as before |
| The kernel hook, with an entry whose kernel is gone | Points it at the installed kernel |

## Tried: Rocky 10.3 containers

- Install, run and remove the RPM, with and without GTK. Only BaseOS and AppStream needed.
- Both drivers installed and compiled for kernel 6.12.0-264.29.1: 620.70.10 (open) and 580.178.04.
- 580 stays on 580: an ordinary update brought 580.196.11 and left 620 alone. Without the hold, the same update would have replaced it with 620.
- The chip ranges against NVIDIA's list: 2,332 of 2,332.
- The window with a made-up PC, 860 and 380 pixels wide. The phone picture was read back by a QR reader.
- What the helper refuses, as root and as an ordinary user.

31 unit tests, on made-up PCs. `phosphor-drivers --selftest` runs on any PC and changes nothing.

## Not tried

- **Any real NVIDIA card.** Neither a desktop on the driver, nor "It worked" after a real restart.
- **The 580 install through Drivers from start to end.** Its commands were run by hand in a container.
- **What Safe Graphics looks like with a real card.** The virtual machine's own screen driver took over there.
- The window's own install, with GNOME's password question. The same code ran in the terminal.
- Opening by itself after a restart, on a real desktop.
- Hybrid laptops, two NVIDIA cards, RHEL, real Wi-Fi without a driver, missing firmware, real controllers, fingerprint readers, firmware updates, tethering with a phone.
- ELRepo's drivers: the steps come from its packages, nobody has followed them here.
- Phosphor Link with Phosphor Local AI.
- A screen reader.

## On a real PC with an NVIDIA card

1. `phosphor-drivers scan --all`: is every part there, with the right name and answer?
2. On a PC that already has NVIDIA's driver: does it say "Working", with the right version and source, and offer no install?
3. On a fresh Rocky 10.3 with nouveau: install from the window, follow the blue screen with a phone, restart.
4. Does Drivers open by itself and say "It worked"? Then `nvidia-smi`.
5. Restart, choose Safe Graphics. Is there a picture? Does Drivers open with "Go back" first?
6. Go back, restart. Is the desktop on nouveau?
7. A GTX 900 or 10 series card: the same, and `dnf upgrade` afterwards stays on 580.
