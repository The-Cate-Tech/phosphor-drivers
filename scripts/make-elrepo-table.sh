#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#
# Writes crates/drivers-engine/src/elrepo-el10.tsv from the drivers ELRepo really ships.
# Run it on Rocky 10 before each release; it needs dnf-plugins-core, kmod and cpio.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=$PWD/crates/drivers-engine/src/elrepo-el10.tsv
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; cd "$T"
dnf -q download --repofrompath=elr,https://elrepo.org/linux/elrepo/el10/x86_64/ --repo=elr --setopt=elr.gpgcheck=0 \
  kmod-game-controllers kmod-mt76_usb kmod-rtw88_usb kmod-rtw89_usb kmod-r8125 kmod-r8126 kmod-r8127 kmod-r8168 \
  kmod-mlx4 kmod-mpt3sas kmod-megaraid_sas kmod-isci
{ echo "# ELRepo drivers for Enterprise Linux 10: package, driver, the hardware it answers to."
  echo "# Made by scripts/make-elrepo-table.sh from the packages' own module aliases, $(date +%F)."
  for r in *.rpm; do
    n=$(rpm -qp --qf '%{name}' "$r" 2>/dev/null); mkdir -p "x/$n"
    (cd "x/$n" && rpm2cpio "../../$r" | cpio -idm --quiet)
    find "x/$n" -name '*.ko*' | while read -r ko; do
      m=$(basename "$ko"); modinfo -F alias "$ko" | while read -r a; do printf '%s\t%s\t%s\n' "$n" "${m%%.ko*}" "$a"; done
    done
  done | sort -u
  # Broadcom's own driver says it fits every Wi-Fi card there is. It only fits Broadcom's.
  printf 'kmod-wl\twl\tpci:v000014E4d*sv*sd*bc02sc80i*\n'
} > "$OUT"
wc -l "$OUT"
