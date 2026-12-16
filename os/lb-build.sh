#!/bin/bash
# Läuft im Debian-Container (siehe build.sh) und baut das ISO mit live-build.
#   lb-build.sh <repo-verzeichnis> <paket-verzeichnis> <ausgabe-verzeichnis>
# Das Paketverzeichnis enthält snapstation_*.deb und optional weitere lokale
# Pakete (snapstation-airdrop_*.deb), die mit ins System kommen.
set -euo pipefail
repo=$1 debdir=$2 out=$3
found=("$debdir"/snapstation_*_amd64.deb)
deb=${found[0]}
[ -f "$deb" ] || { echo "snapstation_*.deb fehlt in $debdir" >&2; exit 1; }
version=$(dpkg-deb -f "$deb" Version)
stamp=$(date -u +%Y%m%d)

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq live-build debian-archive-keyring ca-certificates cpio xz-utils >/dev/null

work=/build
rm -rf "$work"
mkdir -p "$work"
cd "$work"

lb config \
    --mode debian \
    --distribution trixie \
    --architectures amd64 \
    --archive-areas "main contrib non-free non-free-firmware" \
    --mirror-bootstrap http://deb.debian.org/debian \
    --mirror-chroot http://deb.debian.org/debian \
    --mirror-binary http://deb.debian.org/debian \
    --security true \
    --updates true \
    --backports true \
    --linux-flavours amd64 \
    --firmware-binary false \
    --firmware-chroot false \
    --debian-installer live \
    --debian-installer-distribution trixie \
    --debian-installer-gui false \
    --bootloaders "grub-efi,grub-pc" \
    --uefi-secure-boot enable \
    --memtest none \
    --zsync false \
    --checksums sha256 \
    --apt-indices false \
    --cache-packages false \
    --bootappend-live "boot=live components quiet splash locales=de_DE.UTF-8 keyboard-layouts=de timezone=Europe/Berlin hostname=snapstation username=user" \
    --bootappend-install "priority=critical language=de country=DE locale=de_DE.UTF-8 keymap=de hostname=snapstation domain=local" \
    --iso-application "SnapStation OS" \
    --iso-publisher "SnapStation – https://github.com/muckiseftle/FotoBox" \
    --iso-volume "SNAPSTATION" \
    --image-name "snapstation-os" \
    >/dev/null

# Projekt-Konfiguration über die erzeugte Standard-Konfiguration legen
cp -r "$repo/os/config/." config/
chown -R root:root config
mkdir -p config/packages.chroot config/includes.chroot/usr/share/plymouth/themes/snapstation
cp "$debdir"/*.deb config/packages.chroot/
# Lokale Zusatzpakete auch installieren (die Paketliste nennt nur snapstation)
for extra in "$debdir"/*.deb; do
    name=$(dpkg-deb -f "$extra" Package)
    [ "$name" = snapstation ] && continue
    echo "$name" >>config/package-lists/local-extras.list.chroot
done
cp "$repo/branding/icon-256.png" config/includes.chroot/usr/share/plymouth/themes/snapstation/watermark.png
# Bootmenü-Hintergrund mit SnapStation-Logo (live-build rendert ihn als splash.png)
icon_b64=$(base64 -w0 "$repo/branding/icon-256.png")
cat >config/bootloaders/splash.svg <<SVG
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="640" height="480">
  <rect width="640" height="480" fill="#0b0f17"/>
  <image x="264" y="36" width="112" height="112" xlink:href="data:image/png;base64,$icon_b64"/>
  <text x="320" y="190" text-anchor="middle" font-family="DejaVu Sans" font-weight="bold" font-size="28" fill="#ffffff">SnapStation</text>
  <text x="320" y="214" text-anchor="middle" font-family="DejaVu Sans" font-size="13" fill="#94a3b8">Version $version  ·  Debian 13</text>
</svg>
SVG
cat >config/includes.chroot/etc/snapstation-os-release <<REL
SNAPSTATION_OS_VERSION=$version
SNAPSTATION_OS_BUILD=$stamp
REL

lb build 2>&1 | tee build.log | grep -E '^(P:|E:|W:)' || true
iso=$(ls -1 ./*.iso 2>/dev/null | head -n 1)
[ -n "$iso" ] || { tail -n 80 build.log; echo "ISO-Bau fehlgeschlagen" >&2; exit 1; }

mkdir -p "$out"
name="SnapStation-OS-${version}-amd64.iso"
mv "$iso" "$out/$name"
cp build.log "$out/snapstation-os-build.log"
cp ./*.packages "$out/SnapStation-OS-${version}.packages" 2>/dev/null || true
ls -la "$out"
