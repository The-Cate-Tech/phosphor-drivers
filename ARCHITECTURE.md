# Phosphor Drivers: Architecture

## Parts

| Part | What |
|---|---|
| `crates/drivers-core` | The engine. `facts.rs` reads the PC, `cards.rs` knows what each NVIDIA card needs, `judge.rs` turns that into one verdict, `plan.rs` makes the steps, `safe.rs` writes the start list's entry, `state.rs` is root's notes, `demo.rs` has made-up PCs for tests and pictures |
| `crates/phosphor-drivers-helper` | The only part that runs as root: `setup`, `trust`, `safe-graphics`, `remove`, `use-kernel`, and `boot-check` for systemd |
| `crates/phosphor-drivers` | The terminal program (`main.rs`, no GTK), the window (`gui/`), and what they share: `runner.rs` (asks for permission), `notice.rs` (when to say something), `connector.rs` and `bus.rs` (Phosphor Link) |
| `scripts/make-cards.py` | Makes `cards.tsv` from NVIDIA's lists |

## How a setup goes

1. Your account reads the PC and makes a plan. You read it and say yes.
2. polkit asks for a password. The helper reads the PC and makes the plan again. Not the same: it stops.
3. Safe Graphics goes into the start list.
4. ELRepo's and EPEL's release packages are installed from Rocky, and their signing keys are compared with the ones in this program.
5. dnf installs the driver. The helper looks whether it fits the newest kernel.
6. With Secure Boot on, the key is handed to the firmware's waiting list with `mokutil`.
7. You restart and say yes on the blue screen. `phosphor-drivers-check.service` looks how it went.

## Files

| What | Where |
|---|---|
| Settings, and which notices were seen | `~/.config/phosphor-drivers/settings.json` |
| What the setup installed | `/var/lib/phosphor-drivers/setup.json` |
| Kernel and driver that last worked | `/var/lib/phosphor-drivers/last-good.json` |
| What was seen at the last start | `/var/lib/phosphor-drivers/boot.json` |
| Every change | `/var/lib/phosphor-drivers/journal.jsonl` |
| Safe Graphics | `/boot/loader/entries/<machine>-0-phosphor_safe_graphics.conf` |
| The look after logging in | `/etc/xdg/autostart/io.github.the_cate_tech.PhosphorDrivers.Notice.desktop` |

## Phosphor Link

`/usr/share/phosphor/tools/phosphor-drivers.json` tells Local AI that Drivers is here; `phosphor-drivers call TOOL JSON` answers. Off until `phosphor-drivers link on`. A window that's open listens on `$XDG_RUNTIME_DIR/phosphor-drivers.sock` (0600), so `call propose_install` can use it. Tools: `inventory`, `status`, `propose_install`, `safe_graphics_status`. The contract is `docs/CONNECTOR.md` in phosphor-doctor.
