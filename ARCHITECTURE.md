# Phosphor Drivers: Architecture

## Parts

| Part | What it does |
|---|---|
| `crates/drivers-engine` | Everything the app knows. Reads the PC and gives answers. No GTK, no network, changes nothing |
| `crates/phosphor-drivers` | The terminal program, and the window (`src/gui`) |
| `crates/phosphor-drivers-helper` | The only part that runs as root. Four jobs |
| `petra-checks` | Shared crate from phosphor-doctor: the made-up PC, running tools with a time limit, redaction |

In the engine:

- `scan.rs`: PCI, USB and HID parts, the kernel's messages, rfkill, fwupd
- `nvidia.rs`: which driver a card needs, what's in the way, how it went after the restart
- `tables.rs`: the kernel's list of drivers, ELRepo's, firmware packages, names
- `jobs.rs`: what can be changed, and the exact commands

## How a part gets its answer

1. Does a driver hold it, and did something come out of it (a network card, a sound card)?
2. If not: does the running kernel have a driver for it (`modules.alias`)? Then look for missing firmware in the kernel's messages.
3. If not: does ELRepo have one?
4. If not: it won't work here. If the kernel's list couldn't be read, the answer is "not sure".

## Where things live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-drivers/settings.json` |
| Waiting for a restart | `~/.local/share/phosphor-drivers/pending.json`, `~/.config/autostart/` |
| What was changed | `/var/lib/phosphor-drivers/journal.jsonl`, written by the helper, readable by all |
| Safe Graphics | `/boot/loader/entries/*-0-phosphor.conf` |
| Kernel hook | `/usr/lib/kernel/install.d/95-phosphor-drivers.install` |
| polkit actions | `io.github.the_cate_tech.PhosphorDrivers.<job>` |
| Phosphor Link (off by default) | `$XDG_RUNTIME_DIR/phosphor-drivers.sock`, mode 0600 |

## Phosphor and local models

The connector is the one described in phosphor-doctor's docs/CONNECTOR.md. Tools: `scan`, `explain`, `propose_fix`, `safe_graphics_status`, `report`. A model can look and explain. It can ask for one of the fixes that Drivers itself offers at that moment. The question goes to the window, and nothing runs without a person's click and an administrator's password. Which driver fits comes from the tables, never from a model.
