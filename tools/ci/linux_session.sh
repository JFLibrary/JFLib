#!/bin/bash
# linux_session.sh COMMAND... -- run COMMAND with the desktop the suite's scripts with real windows need, on a
# machine without a screen (.github/workflows/suite.yml): Weston without an output as the Wayland compositor, an X
# server with a virtual monitor beside it (not Xwayland: plattest --test screen wants the root window, the pointer and
# the keyboard), a session bus, a folder of its own as XDG_RUNTIME_DIR.  With lavapipe installed the scripts have a GPU
# as well.  Ends the servers and returns the exit code of COMMAND.
#   apt-get install weston xserver-xorg-core xserver-xorg-video-dummy dbus-x11 libvulkan1 mesa-vulkan-drivers
#   sudo -E tools/ci/linux_session.sh python3 build_rs.py test uigputest --target linux     (root: Xorg wants it)
set -u
here=$(cd "$(dirname "$0")" && pwd)
export XDG_RUNTIME_DIR=$(mktemp -d "${TMPDIR:-/tmp}/suite-session.XXXXXX")
chmod 700 "$XDG_RUNTIME_DIR"
display=${SUITE_DISPLAY:-:47}
as_root=()
[ "$(id -u)" = 0 ] || as_root=(sudo -n)

weston --backend=headless --socket=suite-wl --width=1920 --height=1080 > "$XDG_RUNTIME_DIR/weston.log" 2>&1 &
weston=$!
"${as_root[@]}" Xorg "$display" -config "$here/xorg-dummy.conf" -logfile "$XDG_RUNTIME_DIR/xorg.log" -nolisten tcp -noreset -ac \
  > "$XDG_RUNTIME_DIR/xorg.out" 2>&1 &
xorg=$!

cleanup() {
  kill "$weston" 2> /dev/null
  "${as_root[@]}" kill "$xorg" 2> /dev/null
  wait 2> /dev/null
  "${as_root[@]}" rm -rf "$XDG_RUNTIME_DIR"
}
trap cleanup EXIT

for _ in $(seq 50); do
  [ -S "$XDG_RUNTIME_DIR/suite-wl" ] && [ -S "/tmp/.X11-unix/X${display#:}" ] && break
  sleep 0.2
done
if ! [ -S "$XDG_RUNTIME_DIR/suite-wl" ] || ! [ -S "/tmp/.X11-unix/X${display#:}" ]; then
  echo "linux_session.sh: a server did not start"
  tail -n 20 "$XDG_RUNTIME_DIR/weston.log" "$XDG_RUNTIME_DIR/xorg.out"
  exit 1
fi
WAYLAND_DISPLAY=suite-wl DISPLAY=$display dbus-run-session -- "$@"
