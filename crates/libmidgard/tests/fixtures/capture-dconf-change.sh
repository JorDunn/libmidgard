#!/bin/sh
# Capture the `Change` blobs that `dconf write` sends to dconf's writer,
# without touching the real desktop session or the real dconf database.
#
#   sh capture-dconf-change.sh > dconf-change.txt
#
# Each output line is `Change <n>: <hex bytes>`, one per write, in the order
# below. `system.rs`'s tests compare the encoder with these bytes.
#
# Isolation: `env -i` drops DBUS_SESSION_BUS_ADDRESS and everything else;
# HOME, XDG_CONFIG_HOME and XDG_RUNTIME_DIR all point into a fresh temp
# directory; `dbus-run-session` starts a private bus, and the
# `dconf-service` it activates writes its database under that directory.
set -eu

if [ "${1:-}" != "--inside" ]; then
  T=$(mktemp -d)
  mkdir -p "$T/home" "$T/config" "$T/runtime"
  chmod 700 "$T/runtime"
  env -i PATH=/usr/bin HOME="$T/home" XDG_CONFIG_HOME="$T/config" \
    XDG_RUNTIME_DIR="$T/runtime" T="$T" \
    dbus-run-session -- sh "$0" --inside 2>/dev/null
  # dbus-monitor prints each `ay` body as lines of space-separated hex
  # pairs after the method-call header; join them per call.
  awk '/member=Change/ { n++; printf "%sChange %d:", (n > 1 ? "\n" : ""), n; next }
       /^ +[0-9a-f][0-9a-f]( [0-9a-f][0-9a-f])*$/ { printf " %s", $0 }
       END { print "" }' "$T/monitor.txt" | tr -s ' '
  rm -rf "$T"
  exit 0
fi

# Inside the private bus.
dbus-monitor --session \
  "type='method_call',interface='ca.desrt.dconf.Writer',member='Change'" \
  > "$T/monitor.txt" &
mon=$!
sleep 0.5
for nick in prefer-dark prefer-light default; do
  dconf write /org/gnome/desktop/interface/color-scheme "'$nick'"
done
# A 232-byte key: the entry's and the array's framing offsets both widen
# to 2 bytes (259 bytes in all).
dconf write "/$(printf 'k%.0s' $(seq 231))" "'prefer-dark'"
sleep 0.5
kill "$mon"
