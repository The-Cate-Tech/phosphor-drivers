# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#
# RPM for RHEL 10 / Rocky 10. Built offline from the vendored tarball, which carries
# this spec:  rpmbuild -ta phosphor-drivers-0.1.0-vendored.tar.gz
%global debug_package %{nil}
%global app_id io.github.the_cate_tech.PhosphorDrivers
# The window's libraries are recommended, not required (D16): the terminal program must
# still run on a PC whose desktop doesn't start.
%global __requires_exclude_from ^%{_libexecdir}/phosphor-drivers-window$

Name:           phosphor-drivers
Version:        0.1.0
Release:        1%{?dist}
Summary:        Finds the parts of a PC that need a driver and sets them up, with a way back
# The programs also contain Rust crates under these licences; see THIRD-PARTY.md.
License:        GPL-3.0-or-later AND MIT AND (MIT OR Apache-2.0) AND (Unlicense OR MIT) AND Unicode-3.0
URL:            https://github.com/The-Cate-Tech/phosphor-drivers
Source0:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendored.tar.gz
# NVIDIA's driver, and so the installing part, is for this kind of PC only.
ExclusiveArch:  x86_64

BuildRequires:  rust >= 1.92
BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  pkgconfig(gtk4) >= 4.14
BuildRequires:  pkgconfig(libadwaita-1) >= 1.5
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib

Requires:       hicolor-icon-theme
Requires:       systemd
Requires:       polkit
Requires:       kmod
Requires:       mokutil
Requires:       grubby
# The names of parts
Requires:       hwdata
Requires:       dnf
Requires:       dnf-plugins-core
Recommends:     gtk4 >= 4.14
Recommends:     libadwaita >= 1.5
# GTK stops at start without it and doesn't ask for it.
Recommends:     libglvnd-gles

%description
Looks at every part of a PC that can need a driver and gives a plain answer for
each: working, can be better, needs you, won't work here, or not sure. Installs the
NVIDIA driver that fits the card on Rocky Linux 10, adds a Safe Graphics entry to
the start menu first, guides through Secure Boot, checks after the restart, and can
take the driver out again. Has a window and a terminal mode. No telemetry.

%prep
%autosetup

%build
make CARGO_FLAGS="--frozen --offline"

%install
%make_install PREFIX=%{_prefix}
install -dm755 %{buildroot}%{_sharedstatedir}/phosphor-drivers

%check
cargo test --release --frozen --offline --workspace
%{buildroot}%{_bindir}/phosphor-drivers --selftest
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop
appstream-util validate-relax --nonet %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml

%preun
# Without the app nobody looks after the extra start entry any more.
if [ "$1" -eq 0 ]; then
    rm -f /boot/loader/entries/*-0-phosphor.conf || :
fi

%files
%license LICENSE THIRD-PARTY.md TRADEMARKS.md
%doc README.md CHANGELOG.md DECISIONS.md PRIVACY.md SECURITY.md
%{_bindir}/phosphor-drivers
%{_libexecdir}/phosphor-drivers-window
%{_libexecdir}/phosphor-drivers-helper
%{_prefix}/lib/kernel/install.d/95-phosphor-drivers.install
%{_datadir}/polkit-1/actions/%{app_id}.policy
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
# Tells Phosphor Local AI that Drivers is here. The folder is shared by all Phosphor apps.
%dir %{_datadir}/phosphor
%dir %{_datadir}/phosphor/tools
%{_datadir}/phosphor/tools/phosphor-drivers.json
%{_mandir}/man1/phosphor-drivers.1*
%{_datadir}/icons/hicolor/*/apps/%{app_id}.*
%dir %{_sharedstatedir}/phosphor-drivers

%changelog
* Tue Dec 29 2026 Dennis Walter Godowsky - 0.1.0-1
- First release
