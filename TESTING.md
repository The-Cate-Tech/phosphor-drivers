# Phosphor Drivers: Testing

All tests below were run by Claude (Anthropic) in containers and virtual machines, **without an NVIDIA card**. No real card has run on a driver that this app set up yet. That's the first thing to try on a real PC.

## Automatic, on every push

`cargo fmt`, `cargo clippy -D warnings`, the unit tests, then the self-test with networking removed (`unshare -rn`), on Rocky 10. CI also makes sure the terminal program links no GTK.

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
- [ ] AMD and Intel cards in the list, missing Wi-Fi firmware

## Try the window without touching anything

`PHOSPHOR_DRIVERS_DEMO=missing phosphor-drivers` shows a made-up PC. Also: `installed`, `working`, `broken`, `safe`, `older`.
