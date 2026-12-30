# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#   make                  build
#   make test             unit tests
#   make selftest         does it work on this PC? (changes nothing)
#   sudo make install     install (the RPM uses this too)
#   sudo make uninstall
#
# The helper and its polkit policy name each other by full path, so libexec is fixed.

PREFIX  ?= /usr
LIBEXEC := /usr/libexec
ID      := io.github.the_cate_tech.PhosphorDrivers
OUT     := target/release
SIZES   := 16 24 32 48 64 128 256 512
CARGO_FLAGS ?= --locked

.PHONY: all test selftest licenses install uninstall tarballs clean

all:
	cargo build --release $(CARGO_FLAGS)

test:
	cargo test --workspace $(CARGO_FLAGS)

selftest: all
	$(OUT)/phosphor-drivers --selftest

licenses:
	bash build-aux/gen-third-party.sh

install:
	install -Dm755 $(OUT)/phosphor-drivers $(DESTDIR)$(PREFIX)/bin/phosphor-drivers
	install -Dm755 $(OUT)/phosphor-drivers-window $(DESTDIR)$(LIBEXEC)/phosphor-drivers-window
	install -Dm755 $(OUT)/phosphor-drivers-helper $(DESTDIR)$(LIBEXEC)/phosphor-drivers-helper
	install -Dm644 data/$(ID).policy $(DESTDIR)/usr/share/polkit-1/actions/$(ID).policy
	install -Dm644 data/$(ID).desktop $(DESTDIR)$(PREFIX)/share/applications/$(ID).desktop
	install -Dm644 data/$(ID).metainfo.xml $(DESTDIR)$(PREFIX)/share/metainfo/$(ID).metainfo.xml
	install -Dm644 data/phosphor-drivers.tools.json $(DESTDIR)/usr/share/phosphor/tools/phosphor-drivers.json
	install -Dm644 data/phosphor-drivers-check.service $(DESTDIR)/usr/lib/systemd/system/phosphor-drivers-check.service
	install -Dm644 data/$(ID).Notice.desktop $(DESTDIR)/etc/xdg/autostart/$(ID).Notice.desktop
	install -Dm644 data/50-phosphor-drivers.preset $(DESTDIR)/usr/lib/systemd/system-preset/50-phosphor-drivers.preset
	install -Dm644 docs/phosphor-drivers.1 $(DESTDIR)$(PREFIX)/share/man/man1/phosphor-drivers.1
	install -Dm644 data/icons/hicolor/scalable/apps/$(ID).svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(ID).svg
	for s in $(SIZES); do install -Dm644 data/icons/hicolor/$${s}x$$s/apps/$(ID).png $(DESTDIR)$(PREFIX)/share/icons/hicolor/$${s}x$$s/apps/$(ID).png; done

uninstall:
	rm -f $(PREFIX)/bin/phosphor-drivers $(LIBEXEC)/phosphor-drivers-window $(LIBEXEC)/phosphor-drivers-helper
	rm -f /usr/share/polkit-1/actions/$(ID).policy $(PREFIX)/share/applications/$(ID).desktop
	rm -f $(PREFIX)/share/metainfo/$(ID).metainfo.xml $(PREFIX)/share/man/man1/phosphor-drivers.1
	rm -f /usr/lib/systemd/system/phosphor-drivers-check.service /usr/lib/systemd/system-preset/50-phosphor-drivers.preset
	rm -f /etc/xdg/autostart/$(ID).Notice.desktop
	rm -f /usr/share/phosphor/tools/phosphor-drivers.json
	rm -f $(PREFIX)/share/icons/hicolor/*/apps/$(ID).*

tarballs:
	bash build-aux/make-tarballs.sh

clean:
	rm -rf target dist
