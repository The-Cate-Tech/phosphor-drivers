# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#   make                  build
#   make test             unit tests
#   make selftest         does it work on this PC? (only reads)
#   sudo make install     install (the RPM uses this too)
#   sudo make uninstall
#
# The helper and its polkit policy name each other by full path, so libexec is fixed:
# there is no "just for me" install that could change anything.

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
	install -Dm755 data/95-phosphor-drivers.install $(DESTDIR)/usr/lib/kernel/install.d/95-phosphor-drivers.install
	install -Dm644 docs/phosphor-drivers.1 $(DESTDIR)$(PREFIX)/share/man/man1/phosphor-drivers.1
	install -Dm644 data/icons/hicolor/scalable/apps/$(ID).svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(ID).svg
	for z in $(SIZES); do \
		install -Dm644 data/icons/hicolor/$${z}x$${z}/apps/$(ID).png \
			$(DESTDIR)$(PREFIX)/share/icons/hicolor/$${z}x$${z}/apps/$(ID).png; \
	done

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/phosphor-drivers $(DESTDIR)$(LIBEXEC)/phosphor-drivers-window $(DESTDIR)$(LIBEXEC)/phosphor-drivers-helper \
	      $(DESTDIR)/usr/share/polkit-1/actions/$(ID).policy $(DESTDIR)$(PREFIX)/share/applications/$(ID).desktop \
	      $(DESTDIR)$(PREFIX)/share/metainfo/$(ID).metainfo.xml $(DESTDIR)$(PREFIX)/share/man/man1/phosphor-drivers.1 \
	      $(DESTDIR)/usr/share/phosphor/tools/phosphor-drivers.json $(DESTDIR)/usr/lib/kernel/install.d/95-phosphor-drivers.install \
	      $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(ID).svg
	for z in $(SIZES); do rm -f $(DESTDIR)$(PREFIX)/share/icons/hicolor/$${z}x$${z}/apps/$(ID).png; done

tarballs:
	bash build-aux/make-tarballs.sh

clean:
	cargo clean
