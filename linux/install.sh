#!/bin/sh
# Installs or updates RightDisplay. "--uninstall" reverts everything.
set -eu
cd "$(dirname "$0")"
[ "$(id -u)" = 0 ] || exec sudo sh ./install.sh "$@"

if [ "${1:-}" = "--uninstall" ]; then
    systemctl disable --now rightdisplay.service 2>/dev/null || true
    rm -f /etc/systemd/system/rightdisplay.service
    rm -f /usr/local/bin/rightdisplay
    rm -f /usr/local/share/applications/rightdisplay.desktop
    rm -f /usr/local/share/icons/hicolor/scalable/apps/rightdisplay.svg
    rm -f /var/lib/rightdisplay/settings.json
    rm -f /var/lib/rightdisplay/profiles.json
    rmdir /var/lib/rightdisplay 2>/dev/null || true
    systemctl daemon-reload
    echo "RightDisplay has been removed."
    exit 0
fi

program=./rightdisplay
[ -f "$program" ] || program=../target/release/rightdisplay
[ -f "$program" ] || { echo "Program missing, please build it first: cargo build --release" >&2; exit 1; }

owner="${SUDO_USER:-root}"
install -Dm755 "$program" /usr/local/bin/rightdisplay
install -Dm644 rightdisplay.service /etc/systemd/system/rightdisplay.service
install -Dm644 rightdisplay.desktop /usr/local/share/applications/rightdisplay.desktop
install -Dm644 rightdisplay.svg /usr/local/share/icons/hicolor/scalable/apps/rightdisplay.svg
# The window writes here without root, the service only reads.
install -d -m755 -o "$owner" /var/lib/rightdisplay
systemctl daemon-reload
systemctl enable rightdisplay.service
systemctl restart rightdisplay.service
echo "Done. You find the settings in the application menu: RightDisplay."
