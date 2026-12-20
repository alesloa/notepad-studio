# Fedora RPM, repackaged from the Linux release binary.
#
# packaging/rpm/build-rpm.sh stages the sources and calls rpmbuild with
# app_version taken from Cargo.toml. .github/workflows/release.yml runs it on
# every v* tag and .github/workflows/rpm-repo.yml publishes the dnf repository.

# The binary comes from `cargo build --release` (profile.release strip = true),
# so there is nothing to compile and no debuginfo to extract.
%global debug_package %{nil}
%global _build_id_links none
# No %%changelog section: release notes live in change.log.
%global source_date_epoch_from_changelog 0

Name:           notepad-studio
Version:        %{app_version}
Release:        1
Summary:        Lightweight cross-platform text editor inspired by Notepad++
License:        Apache-2.0
URL:            https://github.com/alesloa/notepad-studio
Source0:        %{name}-%{version}-x86_64.tar.gz
ExclusiveArch:  x86_64

BuildRequires:  desktop-file-utils

# rpmbuild adds the libraries the binary links (xcb, xkbcommon, libc). These
# two are loaded at run time with dlopen, so the generator cannot see them.
Requires:       libvulkan.so.1()(64bit)
Requires:       libwayland-client.so.0()(64bit)
# Owns the hicolor icon directories the icons go into.
Requires:       hicolor-icon-theme
# The app finds fonts through fontconfig's configuration (/etc/fonts/fonts.conf)
# without loading libfontconfig, and it cannot start when it finds no font.
Requires:       fontconfig
# A UI font and a monospace font from the app's fallback lists (gpui's UI
# fallbacks, src/fonts.rs MONO_CANDIDATES).
Requires:       (font(notosans) or font(adwaitasans) or font(cantarell) or font(dejavusans))
Requires:       (font(notosansmono) or font(dejavusansmono) or font(liberationmono))
# A Vulkan driver. Fedora desktops already have one; NVIDIA users may use theirs.
Recommends:     mesa-vulkan-drivers

%description
Notepad Studio is a native text editor modelled on Notepad++: the same menus,
shortcuts, file handling and themes, written in Rust on the GPUI framework.

%prep
%setup -q -n %{name}-%{version}

%build
# Nothing to build: the release workflow already compiled the binary.

%install
install -Dm0755 notepad-studio %{buildroot}%{_bindir}/notepad-studio
# src/changelog.rs reads <prefix>/share/notepad-studio/change.log.
install -Dm0644 change.log %{buildroot}%{_datadir}/%{name}/change.log
install -Dm0644 notepad-studio.desktop \
    %{buildroot}%{_datadir}/applications/notepad-studio.desktop
for size in 16 32 48 64 128 256 512; do
    install -Dm0644 icons/icon_${size}.png \
        %{buildroot}%{_datadir}/icons/hicolor/${size}x${size}/apps/notepad-studio.png
done

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/notepad-studio.desktop

%files
%license LICENSE NOTICE licenses
%{_bindir}/notepad-studio
%{_datadir}/%{name}/
%{_datadir}/applications/notepad-studio.desktop
%{_datadir}/icons/hicolor/*/apps/notepad-studio.png
