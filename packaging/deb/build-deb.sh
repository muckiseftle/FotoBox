#!/bin/bash
# Baut das Debian-Paket snapstation_<version>_amd64.deb.
#
#   packaging/deb/build-deb.sh <snapstation-binary> <ausgabe-verzeichnis>
#
# Das Paket installiert den Server als systemd-Dienst (Port 80), den
# Updater (snapstation-update + Timer) und ist Grundlage des SnapStation-OS.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
bin=${1:?Pfad zum snapstation-Binary fehlt}
out=${2:?Ausgabeverzeichnis fehlt}
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
pkg="$stage/snapstation_${version}_amd64"

cp -a "$here/root" "$pkg"
install -Dm755 "$bin" "$pkg/usr/bin/snapstation"
install -Dm644 "$repo/branding/icon-256.png" "$pkg/usr/share/icons/hicolor/256x256/apps/snapstation.png"
install -Dm644 "$repo/README.md" "$pkg/usr/share/doc/snapstation/README.md"
chmod 755 "$pkg/usr/sbin/snapstation-update"

mkdir -p "$pkg/DEBIAN"
for f in postinst prerm postrm conffiles; do cp "$here/DEBIAN/$f" "$pkg/DEBIAN/$f"; done
chmod 755 "$pkg/DEBIAN/postinst" "$pkg/DEBIAN/prerm" "$pkg/DEBIAN/postrm"

size=$(du -sk --exclude=DEBIAN "$pkg" | cut -f1)
sed -e "s/@VERSION@/$version/" -e "s/@SIZE@/$size/" "$here/DEBIAN/control.in" >"$pkg/DEBIAN/control"

mkdir -p "$out"
dpkg-deb --root-owner-group -Zxz --build "$pkg" "$out/snapstation_${version}_amd64.deb"
echo "$out/snapstation_${version}_amd64.deb"
