#!/usr/bin/env bash
# Build the Fedora RPM from the Linux release tarball.
#
# Runs on Fedora with rpm-build and desktop-file-utils installed. The release
# workflow runs it in a fedora container after the Linux job. By hand:
#
#   packaging/rpm/build-rpm.sh Notepad-Studio-linux-x86_64.tar.gz [out-dir]
#
# The RPM version comes from Cargo.toml, so it matches the binary's
# consts::VERSION. The tarball must come from the same commit.

set -euo pipefail

TARBALL="${1:?usage: build-rpm.sh <Notepad-Studio-linux-x86_64.tar.gz> [out-dir]}"
OUT_DIR="${2:-.}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

if [[ ! -f "$TARBALL" ]]; then
  echo "error: $TARBALL not found" >&2
  exit 1
fi

# First `version = "..."` line is [package].version ([workspace.package] has none).
VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$REPO_ROOT/Cargo.toml" | head -n 1)"
if [[ -z "$VERSION" ]]; then
  echo "error: no version in $REPO_ROOT/Cargo.toml" >&2
  exit 1
fi
# RPM versions cannot hold '-'; '~' sorts a pre-release before the release.
VERSION="${VERSION//-/\~}"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

PAYLOAD="$WORK/notepad-studio-$VERSION"
mkdir -p "$PAYLOAD/icons" "$WORK/SOURCES"
tar -xzf "$TARBALL" -C "$PAYLOAD" notepad-studio change.log
cp "$REPO_ROOT/assets/notepad-studio.desktop" "$PAYLOAD/"
cp "$REPO_ROOT"/assets/linux/icon_*.png "$PAYLOAD/icons/"
cp -R "$REPO_ROOT/LICENSE" "$REPO_ROOT/NOTICE" "$REPO_ROOT/licenses" "$PAYLOAD/"
tar -czf "$WORK/SOURCES/notepad-studio-$VERSION-x86_64.tar.gz" \
  -C "$WORK" "notepad-studio-$VERSION"

rpmbuild -bb \
  --define "_topdir $WORK" \
  --define "app_version $VERSION" \
  "$REPO_ROOT/packaging/rpm/notepad-studio.spec"

mkdir -p "$OUT_DIR"
cp "$WORK"/RPMS/x86_64/*.rpm "$OUT_DIR/"
ls -l "$OUT_DIR"/*.rpm
