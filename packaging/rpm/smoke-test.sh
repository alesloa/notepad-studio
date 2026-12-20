#!/usr/bin/env bash
# Install the RPM on Fedora and prove the packaged app starts.
#
# Runs as root in a throwaway fedora container (the release workflow's rpm
# job). It installs packages, so do not run it on your own machine:
#
#   packaging/rpm/smoke-test.sh rpm/notepad-studio-<version>-1.x86_64.rpm

set -euo pipefail

RPM="${1:?usage: smoke-test.sh <notepad-studio rpm>}"
case "$RPM" in
  */*) ;;
  *) RPM="./$RPM" ;; # dnf reads a bare name as a package name, not a file
esac

dnf install -y "$RPM" xorg-x11-server-Xvfb xwininfo

echo "==> Package files"
rpm -V notepad-studio
test -f /usr/share/notepad-studio/change.log
test -f /usr/share/applications/notepad-studio.desktop

echo "==> Linked libraries"
if ldd /usr/bin/notepad-studio | grep 'not found'; then
  echo "error: unresolved shared libraries" >&2
  exit 1
fi

# The app dlopens these; the spec Requires them by soname.
echo "==> Run-time libraries"
# Read the cache once: `ldconfig -p | grep -q` races under pipefail.
ld_cache="$(ldconfig -p)"
for lib in libvulkan.so.1 libwayland-client.so.0; do
  if ! grep -q "$lib " <<<"$ld_cache"; then
    echo "error: $lib is not installed" >&2
    exit 1
  fi
done

# Start the app on a virtual X screen (Mesa's software Vulkan). It must open
# an editor window and still be running a few seconds later.
echo "==> Launch"
Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
XVFB_PID=$!
export DISPLAY=:99
# Wait for the display: an app started before Xvfb listens cannot connect.
for _ in $(seq 1 30); do
  xwininfo -root >/dev/null 2>&1 && break
  sleep 1
done
if ! xwininfo -root >/dev/null 2>&1; then
  echo "error: Xvfb did not start" >&2
  exit 1
fi
XDG_RUNTIME_DIR="$(mktemp -d)"
export XDG_RUNTIME_DIR
LOG="$(mktemp)"
notepad-studio >"$LOG" 2>&1 &
APP_PID=$!

window=""
for _ in $(seq 1 90); do
  window="$(xwininfo -root -tree 2>/dev/null | grep -- '- Notepad Studio"' || true)"
  [[ -n "$window" ]] && break
  kill -0 "$APP_PID" 2>/dev/null || break
  sleep 1
done
sleep 5

status=0
if [[ -z "$window" ]]; then
  echo "error: no Notepad Studio window appeared" >&2
  status=1
elif ! kill -0 "$APP_PID" 2>/dev/null; then
  echo "error: notepad-studio exited after opening its window" >&2
  status=1
else
  echo "window: $window"
fi

kill "$APP_PID" "$XVFB_PID" 2>/dev/null || true
if [[ $status -ne 0 ]]; then
  echo "--- notepad-studio output" >&2
  cat "$LOG" >&2
  find / -name panic.log -path '*Notepad Studio*' -exec cat {} + 2>/dev/null >&2 || true
fi
exit $status
