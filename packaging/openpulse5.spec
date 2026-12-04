Name:           openpulse5
Version:        %{pulse_version}
Release:        1
Summary:        Desktop lighting controller for the JBL Pulse 5
License:        LicenseRef-Unspecified
URL:            https://github.com/Andreas154/OpenPulse-5
Source0:        openpulse5
Source1:        io.github.Andreas154.OpenPulse5.desktop
Source2:        io.github.Andreas154.OpenPulse5.svg
Source3:        README.md
Requires:       bluez
Requires:       libxkbcommon
Requires:       libxkbcommon-x11
Requires:       libwayland-client.so.0()(64bit)
Requires:       libGL.so.1()(64bit)
Requires:       libEGL.so.1()(64bit)

%global debug_package %{nil}
%global __brp_strip %{nil}
%global __brp_strip_comment_note %{nil}
%global __brp_mangle_shebangs %{nil}

%description
An unofficial native desktop app for controlling the Pulse 5 lighting over
Bluetooth. Supports light-show themes, per-zone toggles and custom colors.

%install
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/openpulse5
install -Dm644 %{SOURCE1} %{buildroot}%{_datadir}/applications/io.github.Andreas154.OpenPulse5.desktop
install -Dm644 %{SOURCE2} %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.Andreas154.OpenPulse5.svg
install -Dm644 %{SOURCE3} %{buildroot}%{_docdir}/openpulse5/README.md

%files
%{_bindir}/openpulse5
%{_datadir}/applications/io.github.Andreas154.OpenPulse5.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.Andreas154.OpenPulse5.svg
%doc %{_docdir}/openpulse5/README.md
