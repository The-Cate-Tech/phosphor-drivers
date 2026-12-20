# Phosphor Drivers: Architecture

Planned design. Nothing here is built yet; update this file as code lands.

## Stack

Rust + GTK4/libadwaita, plus a polkit helper.

## Parts

- **Window** (`phosphor-drivers`): GTK4/libadwaita in the Phosphor Modern look.
- **CLI** (`phosphor-drivers <command>`): plain text on the same engine. `--selftest`, `--tool-schema`, `--version` always exist.
- **Engine**: the deterministic core. Everything the app knows comes from here, never from a model.
- **Helper** (`phosphor-drivers-helper`): the only part that runs as root, started by polkit for one narrow job at a time. Each job is journaled.
- **Bus** (off by default): JSON lines over `$XDG_RUNTIME_DIR/phosphor-drivers.sock`. `phosphor-drivers --tool-schema` prints OpenAI-style function definitions so Phosphor or any local model runner can find the tools.

## Where things will live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-drivers/` |
| App data and the change journal | `~/.local/share/phosphor-drivers/journal.jsonl` |
| Cache (safe to delete) | `~/.cache/phosphor-drivers/` |
| Phosphor bus socket (off by default) | `$XDG_RUNTIME_DIR/phosphor-drivers.sock` (mode 0600) |
| polkit actions | `io.github.the_cate_tech.PhosphorDrivers.<job>`, one per job, in `/usr/share/polkit-1/actions/io.github.the_cate_tech.PhosphorDrivers.policy` |
| Last-known-good record | `/var/lib/phosphor-drivers/last-good.json` (written by the helper) |
| Hardware tables (shipped) | `/usr/share/phosphor-drivers/tables/<distro>-<version>.toml` |

## Phosphor and local models

- The model explains the device list ("your 3050 has no display attached, it's compute only") and answers "do I need this?" It never picks the driver. The table does.
- Bus tools: `inventory`, `status`, `propose_install`, `safe_graphics_status`.
- Fence: never change the bootloader or install packages without approval.

Planned bus tools: `inventory`, `status`, `propose_install`, `safe_graphics_status`.

**Fence:** never change the bootloader or install packages without approval.

The model transport is a loopback llama-server or a running Phosphor, both off by default. Models are user-loaded GGUFs and never bundled.

## Suite connections

- petra-setup (first run; mixed-GPU module)
- Doctor (GPU rules)
- Phosphor Link (pre-boot MOK guide on the phone)
- Phosphor (multi-GPU awareness)
