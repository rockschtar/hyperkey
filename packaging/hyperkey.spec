# Built by COPR. srpm.sh fills in the version from Cargo.toml.
%global app_id io.github.rockschtar.hyperkey

Name:           hyperkey
Version:        @VERSION@
Release:        1%{?dist}
Summary:        Hyper key for Linux

# Hyperkey itself is GPL-3.0-or-later, the rest are the Rust crates built in.
# The build log lists them, see cargo_license_summary.
License:        GPL-3.0-or-later AND MIT AND (Apache-2.0 OR MIT) AND (Unlicense OR MIT)
URL:            https://github.com/rockschtar/hyperkey
Source0:        %{name}-%{version}.tar.gz
Source1:        %{name}-%{version}-vendor.tar.xz

ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo-rpm-macros >= 24
BuildRequires:  desktop-file-utils
BuildRequires:  gcc
BuildRequires:  gettext
BuildRequires:  polkit-devel
BuildRequires:  systemd-rpm-macros
BuildRequires:  pkgconfig(gtk4)
BuildRequires:  pkgconfig(libadwaita-1) >= 1.4

Requires:       /usr/bin/pkexec
Requires:       hicolor-icon-theme
%{?systemd_requires}

%description
Hold Caps Lock (or another key) for Ctrl+Alt+Shift+Super, tap it for Escape.
Works below the desktop, with a small settings app.

%prep
%autosetup -a1
%cargo_prep -v vendor

%build
%cargo_build
%{cargo_license_summary}
%{cargo_license} > LICENSE.dependencies
%{cargo_vendor_manifest}
po/compile.sh stage

%install
install -Dpm 0755 -t %{buildroot}%{_bindir} target/release/hyperkey target/release/hyperkey-daemon
install -Dpm 0644 -t %{buildroot}%{_unitdir} packaging/hyperkey.service
install -Dpm 0644 -t %{buildroot}%{_datadir}/applications stage/%{app_id}.desktop
install -Dpm 0644 -t %{buildroot}%{_datadir}/polkit-1/actions stage/%{app_id}.policy
install -Dpm 0644 -t %{buildroot}%{_datadir}/icons/hicolor/scalable/apps packaging/%{app_id}.svg
mkdir -p %{buildroot}%{_datadir}/locale
cp -a stage/share/locale/. %{buildroot}%{_datadir}/locale/
%find_lang %{name}

%check
%cargo_test
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop

# Does not enable the service: the user does that in the app.
%post
%systemd_post hyperkey.service

%preun
%systemd_preun hyperkey.service

%postun
%systemd_postun_with_restart hyperkey.service

%files -f %{name}.lang
%license LICENSE LICENSE.dependencies cargo-vendor.txt
%doc README.md
%{_bindir}/hyperkey
%{_bindir}/hyperkey-daemon
%{_unitdir}/hyperkey.service
%{_datadir}/applications/%{app_id}.desktop
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
%{_datadir}/polkit-1/actions/%{app_id}.policy

# srpm.sh adds the entry for the current release.
%changelog
