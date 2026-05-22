Name:           mawaqit
Version:        0.1.0
Release:        1%{?dist}
Summary:        Islamic productivity app for i3/X11
License:        MIT
URL:            https://github.com/example/mawaqit

BuildRequires:  rust
BuildRequires:  cargo
BuildRequires:  sqlite-devel
BuildRequires:  libX11-devel
BuildRequires:  libXi-devel
BuildRequires:  libXext-devel
BuildRequires:  libXrandr-devel
BuildRequires:  libXfixes-devel
BuildRequires:  libXcomposite-devel
BuildRequires:  alsa-lib-devel
BuildRequires:  pulseaudio-libs-devel
BuildRequires:  fontconfig-devel
BuildRequires:  freetype-devel
BuildRequires:  dbus-devel
BuildRequires:  pkgconf-pkg-config

Requires:       sqlite
Requires:       webkit2gtk4.1

%description
Mawaqit is an Islamic productivity desktop application for i3/X11 on Fedora
Linux. It provides prayer time notifications, adhan playback, congregation
(Jamah) reminders, eyecare breaks, dhikr (Zikr) sessions, and customisable
desktop overlays — all without requiring an internet connection.

%prep
%setup -q -n mawaqit

%build
cargo build --release --workspace

%install
install -Dm755 target/release/mawaqit-daemon   %{buildroot}%{_bindir}/mawaqit-daemon
install -Dm755 target/release/mawaqit-overlay  %{buildroot}%{_bindir}/mawaqit-overlay
install -Dm755 target/release/mawaqit-gui      %{buildroot}%{_bindir}/mawaqit-gui
install -Dm644 init/mawaqit-daemon.service \
    %{buildroot}%{_userunitdir}/mawaqit-daemon.service
install -Dm644 packaging/mawaqit.desktop \
    %{buildroot}%{_datadir}/applications/mawaqit.desktop

%files
%license LICENSE
%{_bindir}/mawaqit-daemon
%{_bindir}/mawaqit-overlay
%{_bindir}/mawaqit-gui
%{_userunitdir}/mawaqit-daemon.service
%{_datadir}/applications/mawaqit.desktop

%post
systemctl --user daemon-reload || true

%preun
systemctl --user stop mawaqit-daemon || true
systemctl --user disable mawaqit-daemon || true

%changelog
* Wed Jan 01 2025 Mawaqit Packager <packager@example.com> - 0.1.0-1
- Initial RPM release
