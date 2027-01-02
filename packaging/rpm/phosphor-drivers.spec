# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#
# RPM for RHEL 10 / Rocky 10 / AlmaLinux 10. Built offline from the vendored
# tarball, which carries this spec:
#   rpmbuild -ta phosphor-drivers-0.2.1-vendored.tar.gz
# A package names the computer that built it; this says none.
%global _buildhost localhost
%global debug_package %{nil}
%global app_id io.github.the_cate_tech.PhosphorDrivers
# The window's libraries are recommended, not required: a black screen must be fixable from
# a text console, and a server has none.
%global __requires_exclude_from ^%{_libexecdir}/phosphor-drivers-window$

Name:           phosphor-drivers
Version:        0.2.1
Release:        1%{?dist}
Summary:        Finds what needs a driver and sets it up, with a way back
# Drivers with its Rust crates (THIRD-PARTY.md). The card list is derived from NVIDIA's
# supported-gpus.json (Zlib). NVIDIA's driver itself is not in here.
License:        GPL-3.0-or-later AND MIT AND (MIT OR Apache-2.0) AND Apache-2.0 AND (Unlicense OR MIT) AND Unicode-3.0 AND BSD-3-Clause AND Zlib
URL:            https://github.com/The-Cate-Tech/phosphor-drivers
Source0:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendored.tar.gz

BuildRequires:  rust >= 1.92
BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  pkgconfig(gtk4) >= 4.14
BuildRequires:  pkgconfig(libadwaita-1) >= 1.5
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib
BuildRequires:  systemd-rpm-macros

Requires:       hicolor-icon-theme
Requires:       dnf
Requires:       polkit
Requires:       systemd
Requires:       sudo
# Names of devices; the start list; Secure Boot; the fingerprints of signing keys; dracut
Requires:       hwdata
Requires:       grubby
Requires:       mokutil
Requires:       gnupg2
Requires:       dracut
Requires:       grub2-tools-minimal
Recommends:     gtk4 >= 4.14
Recommends:     libadwaita >= 1.5
# GTK stops at start without it and doesn't ask for it.
Recommends:     libglvnd-gles

%description
Looks at every part of the PC that can need a driver and gives each one a plain
answer. Sets up the NVIDIA driver from ELRepo, installs missing firmware and drivers
for Wi-Fi adapters and controllers, or shows how to do it by hand. Adds a Safe
Graphics line to the start list first, helps with Secure Boot's blue screen, looks
after the restart whether it worked, and takes the driver out again. Has a window and
a terminal mode. NVIDIA's driver is not included. No telemetry.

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
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop %{buildroot}%{_sysconfdir}/xdg/autostart/%{app_id}.Notice.desktop
appstream-util validate-relax --nonet %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml

%post
%systemd_post phosphor-drivers-check.service
# So the first look doesn't have to wait for a restart.
if [ $1 -eq 1 ] && [ -d /run/systemd/system ]; then
    systemctl start --no-block phosphor-drivers-check.service >/dev/null 2>&1 || :
fi

%preun
%systemd_preun phosphor-drivers-check.service

%postun
%systemd_postun phosphor-drivers-check.service
# The driver stays, and so does the Safe Graphics line: it's of use without this app too.
if [ $1 -eq 0 ]; then
    rm -f %{_sharedstatedir}/phosphor-drivers/boot.json %{_sharedstatedir}/phosphor-drivers/job.lock || :
fi

%files
%{_unitdir}/phosphor-drivers-check.service
%{_presetdir}/50-phosphor-drivers.preset
%config(noreplace) %{_sysconfdir}/xdg/autostart/%{app_id}.Notice.desktop
%license LICENSE LICENSING.md THIRD-PARTY.md TRADEMARKS.md
%doc README.md CHANGELOG.md DECISIONS.md PRIVACY.md SECURITY.md
%{_bindir}/phosphor-drivers
%{_libexecdir}/phosphor-drivers-window
%{_libexecdir}/phosphor-drivers-helper
%{_datadir}/polkit-1/actions/%{app_id}.policy
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
%dir %{_datadir}/phosphor
%dir %{_datadir}/phosphor/tools
%{_datadir}/phosphor/tools/phosphor-drivers.json
%{_mandir}/man1/phosphor-drivers.1*
%{_datadir}/icons/hicolor/*/apps/%{app_id}.*
%dir %{_sharedstatedir}/phosphor-drivers

%changelog
* Fri Jan 01 2027 Dennis Walter Godowsky - 0.2.1-1
- Check for updates gives a real answer
- Works on systems built from Rocky 10

* Wed Dec 30 2026 Dennis Walter Godowsky - 0.2.0-1
- An answer for every part that can need a driver, not only NVIDIA cards
- Installs missing firmware, and drivers from ELRepo for Wi-Fi adapters and controllers
- Puts everything back by itself if a setup fails

* Tue Dec 29 2026 Dennis Walter Godowsky - 0.1.0-1
- First release
