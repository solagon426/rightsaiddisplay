#!/bin/sh
# Installs or updates RightSaidDisplay. "--uninstall" reverts everything.
set -eu
cd "$(dirname "$0")"
[ "$(id -u)" = 0 ] || exec sudo sh ./install.sh "$@"

if [ "${1:-}" = "--uninstall" ]; then
    systemctl disable --now rightsaiddisplay.service 2>/dev/null || true
    rm -f /etc/systemd/system/rightsaiddisplay.service
    rm -f /usr/local/bin/rightsaiddisplay
    rm -f /usr/local/share/applications/rightsaiddisplay.desktop
    rm -f /usr/local/share/icons/hicolor/scalable/apps/rightsaiddisplay.svg
    rm -f /var/lib/rightsaiddisplay/settings.json
    rm -f /var/lib/rightsaiddisplay/profiles.json
    rmdir /var/lib/rightsaiddisplay 2>/dev/null || true
    systemctl daemon-reload
    echo "RightSaidDisplay has been removed."
    exit 0
fi

program=./rightsaiddisplay
[ -f "$program" ] || program=../target/release/rightsaiddisplay
[ -f "$program" ] || { echo "Program missing, please build it first: cargo build --release" >&2; exit 1; }

owner="${SUDO_USER:-root}"
# The window writes here without root, the service only reads.
install -d -m755 -o "$owner" /var/lib/rightsaiddisplay

# Earlier versions ran under other names and would fight over the display
for old in rightdisplay kuehlerdisplay; do
    if [ -e "/etc/systemd/system/$old.service" ] || [ -e "/usr/local/bin/$old" ]; then
        systemctl disable --now "$old.service" 2>/dev/null || true
        rm -f "/etc/systemd/system/$old.service" "/usr/local/bin/$old" \
            "/usr/local/share/applications/$old.desktop" "/usr/local/share/icons/hicolor/scalable/apps/$old.svg"
        echo "Removed the earlier version $old."
    fi
done
# RightDisplay used the same settings format, so keep them
for f in settings.json profiles.json; do
    if [ -f "/var/lib/rightdisplay/$f" ] && [ ! -e "/var/lib/rightsaiddisplay/$f" ]; then
        install -m644 -o "$owner" "/var/lib/rightdisplay/$f" "/var/lib/rightsaiddisplay/$f"
        echo "Took over $f from RightDisplay."
    fi
done
for old in rightdisplay kuehlerdisplay; do
    rm -f "/var/lib/$old/settings.json" "/var/lib/$old/profiles.json" "/var/lib/$old/settings.new" \
        "/var/lib/$old/profiles.new" "/var/lib/$old/einstellungen.json"
    rmdir "/var/lib/$old" 2>/dev/null || true
done

install -Dm755 "$program" /usr/local/bin/rightsaiddisplay
install -Dm644 rightsaiddisplay.service /etc/systemd/system/rightsaiddisplay.service
install -Dm644 rightsaiddisplay.desktop /usr/local/share/applications/rightsaiddisplay.desktop
install -Dm644 rightsaiddisplay.svg /usr/local/share/icons/hicolor/scalable/apps/rightsaiddisplay.svg
systemctl daemon-reload
systemctl enable rightsaiddisplay.service
systemctl restart rightsaiddisplay.service
echo "Done. You find the settings in the application menu: RightSaidDisplay."
