# Phosphor Drivers: Testing

Dennis ran 0.2.0 on one real PC (first table below). Everything else was run by Claude (Anthropic) in containers and virtual machines, **without an NVIDIA card**. No real card has run on a driver that this app set up yet. That's the first thing to try on a spare PC.

## Automatic, on every push

`cargo fmt`, `cargo clippy -D warnings`, the unit tests, then the self-test with networking removed (`unshare -rn`), on Rocky 10. CI also makes sure the terminal program links no GTK.

## On a real PC (0.2.0, 2026-12-30)

Run by Dennis on his desktop with Rocky 10 and an NVIDIA driver that was already there. It only looked; nothing was set up or changed.

| What | Result |
|---|---|
| `sudo dnf install --refresh phosphor-drivers` from the public Phosphor repository | Installed, and the check after each start is switched on |
| `phosphor-drivers list` | "Everything Drivers knows about is working", with nothing it couldn't look at |
| Found, each marked as working | RTX 4070 Ti SUPER, its sound part, MediaTek MT7921K Wi-Fi and its Bluetooth, Realtek RTL8125 network, AMD sound, a USB sound card (PCM2900C), an NVMe drive, AMD's SATA controller |
| NVMe drives, compared with `lspci` | One in both |

Seen there: the Bluetooth part calls itself "Wireless_Device", and the NVMe drive's name lists four products. Neither helps a newcomer (ROADMAP). The window, the notice after logging in and every change are still open on this PC.

## Done for 0.2.0 (2026-12-30)

**Rocky 10.3 virtual machine with UEFI and Secure Boot on.** An NVIDIA RTX 4070 Ti SUPER and an Xbox 360 controller were laid over the machine's lists of parts; the packages, the kernels and the blue screen were real. To save hours on this slow machine, `lsinitrd` (which only lists what's in a start file) was a stand-in during installs, and start files weren't compressed.

| What | Result |
|---|---|
| A driver from ELRepo that doesn't fit the newest kernel | Taken out again, with its source. Only the trusted signing key stays |
| The controller's driver, installed by the part's name | Works. The page said "Not sure" afterwards; fixed, now it says to restart |
| The NVIDIA driver right after it, before a restart | The key gets the newest password. It would have failed before; fixed |
| The password in logs or files | Not found |
| The blue screen | Waited more than two minutes, then took the newest password. It skips "Press any key" now; the steps say so |
| After it | The kernel accepts both drivers. NVIDIA's says there's no NVIDIA GPU |
| Safe Graphics | Starts, no NVIDIA part running, the usual start stays the usual start |
| Driver taken out from inside Safe Graphics | Gone, with everything it brought. The controller's driver and its source stay, and the newer kernel stays complete and starts |

**Rocky 10.3 containers:** install with and without GTK, update from 0.1.0, self-test, every job with wrong words, Phosphor Link off and on, removal. **Window:** every made-up state, and 380 px wide.

## Done for 0.1.0 (2026-12-29)

**Rocky 10.3 virtual machine with UEFI and Secure Boot on**, SELinux enforcing. Two NVIDIA cards (an RTX 4070 Ti SUPER and an RTX 3050) were laid over the machine's device list; everything else was real, down to the packages and the blue screen. ELRepo was reached by its https address, because the test network allows nothing else.

| What | Result |
|---|---|
| Setup on a PC where nothing was ever installed | Works. The first try stopped safely, because rpm didn't know Rocky's own key yet; fixed |
| Safe Graphics in the real start list | It was at the top; fixed, now below everything but "UEFI Firmware Settings" |
| Blue screen missed on purpose | "Secure Boot is blocking the NVIDIA driver", and the kernel does refuse it |
| Key handed over again, blue screen followed step by step | Trusted. The kernel accepts the driver, which then says there's no NVIDIA GPU |
| Safe Graphics started | A picture, no NVIDIA part running, and the app says where you are |
| Driver taken out from inside Safe Graphics | Start settings, start list and start files are as before. dnf also took part of the newer kernel along; fixed, and tested again below |
| The command for Safe Graphics from "Show me how" | Adds the line; the usual start stays the usual start |
| The password for the blue screen in logs or files | Not found |

**Rocky 10.3 containers:**

| What | Result |
|---|---|
| ELRepo's packages, their module and its signature for the newest kernel | Fits, signed by ELRepo |
| Setup and removal, RTX card | Afterwards exactly the packages from before, and both sources gone again. Only the trusted signing keys stay |
| The same when the driver brings a newer kernel | The new kernel stays, complete |
| The same with a GTX 1080 | 580.196.11, and gone again |
| Install on a bare Rocky, no GTK; the self-test; removal | Works |
| The window in every made-up state, also 380 px wide | Works |
| The QR code | Read back word for word |
| Phosphor Link: off, on, every tool, an unknown tool | Works; nothing personal in the answers |

## Not yet tested

- [ ] A real card, start to finish: setup, restart, games, video, CUDA
- [ ] A screen that really stays black, and the way back from it
- [ ] The 580 driver on a real older card
- [ ] A laptop with two kinds of graphics
- [ ] The notice after logging in, on a real desktop
- [ ] GNOME's own password window
- [ ] A new kernel without a driver, on a real PC
- [ ] Missing Wi-Fi firmware and the phone's internet, on a real PC (the rules are tested with made-up ones)
- [ ] A real controller or Wi-Fi adapter on ELRepo's driver
- [ ] Putting everything back after a failed NVIDIA setup, on a real PC (tested with the controller's driver, same steps)
- [ ] The 0.2.0 drivers block in Safe Graphics with a real card

## Try the window without touching anything

`PHOSPHOR_DRIVERS_DEMO=missing phosphor-drivers` shows a made-up PC. Also: `installed`, `working`, `broken`, `safe`, `older`, `offline`.

## 0.2.1: the update check (2027-01-01)

By Claude, in a Rocky 10.3 container. Dennis has not tested this version.

- Tested: all 49 unit tests and the lint on Rocky 10.3.
- The check is tested against what PackageKit and dnf really said on Rocky 10.3 and Fedora 45, recorded with Phosphor Local AI 0.21.0: an update waiting, nothing waiting, the service gone, the signing key missing, the repository out of reach.
- The RPM was built without internet, then tested on a clean Rocky 10.3 (2027-01-02): the public version installed from the live repository, updated to this one through PackageKit, started, and removed. The same check code, run there as an ordinary account, said newest, then named this version when it was offered, then newest again. With PackageKit missing it said it couldn't check.
- Not tested: the button clicked in Phosphor Drivers's window, on GNOME or on KDE.

## Systems built from Rocky, after the change of 2027-01-01 (not released)

By Claude, in a Rocky 10.3 container. Dennis has not tested it.

- Tested: formatting, lint and all unit tests pass, with new ones for a system that calls itself `phosphor-os` with `ID_LIKE="rocky rhel centos fedora"`, and for AlmaLinux, which is still not taken for Rocky.
- Not tested: setting up a real NVIDIA card on such a system, AlmaLinux, Bazzite. No RPM was built from this change.
