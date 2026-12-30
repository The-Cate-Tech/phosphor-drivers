# Phosphor Drivers: Licensing

## This project

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. The names "Phosphor" and "Phosphor Drivers" and the icon are trademarks; see [TRADEMARKS.md](TRADEMARKS.md).

## NVIDIA's driver isn't in here

This app contains and passes on nothing of NVIDIA's driver. dnf fetches it from ELRepo, on the user's word, after the app has said that it has NVIDIA's own licence and where to read it.

## What's used (checked 2026-12-30)

| What | Licence | How |
|---|---|---|
| NVIDIA's `supported-gpus.json` | Zlib-style, below | The card list `crates/drivers-core/src/cards.tsv` is made from it: changed, shortened, and not NVIDIA's own file |
| ELRepo's packages | None of their code | `elrepo-el10.tsv` lists which hardware numbers each of their drivers says it supports: facts, read from the packages |
| `petra-checks` from Phosphor Doctor | GPL-3.0-or-later | Same author, compiled in |
| Rust crates | MIT, Apache-2.0, Unlicense, Unicode-3.0, BSD-3-Clause | Compiled in; listed in [THIRD-PARTY.md](THIRD-PARTY.md) |
| GTK 4, libadwaita | LGPL-2.1-or-later | From the system, linked dynamically by the window only |
| hwdata (`pci.ids`, `usb.ids`) | GPL-2.0-or-later | From the system, read while running |
| dnf, rpm, polkit, systemd, grubby, mokutil, dracut, gnupg, sudo | Their own | From the system, called as separate programs |
| Inter | OFL-1.1 | Only the outlines of seven letters, in the icon |

## The terms of supported-gpus.json

Copyright (c) 2020 NVIDIA Corporation

This software is provided 'as-is', without any express or implied warranty. In no event will the authors be held liable for any damages arising from the use of this software.

Permission is granted to anyone to use this software for any purpose, including commercial applications, and to alter it and redistribute it freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not claim that you wrote the original software. If you use this software in a product, an acknowledgment in the product documentation would be appreciated but is not required.
2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the original software.
3. This notice may not be removed or altered from any source distribution.
