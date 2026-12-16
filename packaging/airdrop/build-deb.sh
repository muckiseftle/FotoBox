#!/bin/bash
# Baut das Debian-Paket snapstation-airdrop_<version>_amd64.deb und das
# Quellarchiv snapstation-airdrop_<version>_source.tar.gz (GPL: der Quelltext
# gehört neben das Programm).
#
#   packaging/airdrop/build-deb.sh <ausgabe-verzeichnis>
#
# Inhalt: AirDrop-Engine (third_party/nekodrop-airdrop, GPL-2.0-only),
# AWDL-Funk filin (third_party/filin, GPL-3.0-only), Startskript und Unit.
# Beide Programme bleiben getrennte Prozesse und werden nicht mit SnapStation
# gelinkt.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
out=${1:?Ausgabeverzeichnis fehlt}
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)
target=${CARGO_TARGET_DIR:-$repo/target/third_party}

(cd "$repo/third_party/nekodrop-airdrop" &&
    CARGO_TARGET_DIR="$target/nekodrop-airdrop" cargo build --release --locked -p nekodrop-airdrop)
(cd "$repo/third_party/filin" &&
    CARGO_TARGET_DIR="$target/filin" cargo build --release --locked -p filin-rs)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
pkg="$stage/snapstation-airdrop_${version}_amd64"

cp -a "$here/root" "$pkg"
lib="$pkg/usr/lib/snapstation-airdrop"
install -Dm755 "$target/nekodrop-airdrop/release/nekodrop-airdrop" "$lib/nekodrop-airdrop"
install -Dm755 "$target/filin/release/filin" "$lib/filin"
chmod 755 "$lib/radio"

doc="$pkg/usr/share/doc/snapstation-airdrop"
install -Dm644 "$repo/third_party/README.md" "$doc/README.md"
install -Dm644 "$repo/third_party/nekodrop-airdrop/UPSTREAM.md" "$doc/nekodrop-airdrop.UPSTREAM.md"
install -Dm644 "$repo/third_party/nekodrop-airdrop/patches/snapstation.patch" "$doc/nekodrop-airdrop.patch"
install -Dm644 "$repo/third_party/filin/UPSTREAM.md" "$doc/filin.UPSTREAM.md"
install -Dm644 "$repo/third_party/nekodrop-airdrop/LICENSE" "$doc/GPL-2.0"
install -Dm644 "$repo/third_party/filin/LICENSE" "$doc/GPL-3.0"
cat >"$doc/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: snapstation-airdrop
Source: https://github.com/muckiseftle/FotoBox/releases/tag/v$version
Comment: Der vollständige Quelltext liegt als snapstation-airdrop_${version}_source.tar.gz
 im selben Release und im Repository unter third_party/ und packaging/airdrop/.

Files: usr/lib/snapstation-airdrop/nekodrop-airdrop
Copyright: NekoDrop contributors (https://github.com/zheznanohana/nekodrop)
           SnapStation contributors (Linux-Bluetooth, Nur-Senden)
License: GPL-2.0-only
 Siehe /usr/share/doc/snapstation-airdrop/GPL-2.0

Files: usr/lib/snapstation-airdrop/filin usr/lib/snapstation-airdrop/radio
Copyright: airdropd contributors (https://github.com/alexfrih/airdropd)
           SnapStation contributors (radio, angepasst aus tools/airdropd.sh)
License: GPL-3.0-only
 Siehe /usr/share/doc/snapstation-airdrop/GPL-3.0

Files: *
Copyright: SnapStation contributors
License: MIT OR Apache-2.0
EOF

mkdir -p "$pkg/DEBIAN"
for f in postinst prerm postrm; do install -m755 "$here/DEBIAN/$f" "$pkg/DEBIAN/$f"; done
size=$(du -sk --exclude=DEBIAN "$pkg" | cut -f1)
sed -e "s/@VERSION@/$version/" -e "s/@SIZE@/$size/" "$here/DEBIAN/control.in" >"$pkg/DEBIAN/control"

mkdir -p "$out"
dpkg-deb --root-owner-group -Zxz --build "$pkg" "$out/snapstation-airdrop_${version}_amd64.deb" >/dev/null

# Quellarchiv: genau das, woraus das Paket gebaut wurde.
tar -C "$repo" --sort=name --owner=0 --group=0 --numeric-owner \
    --exclude=target --transform "s,^,snapstation-airdrop-$version/," \
    -czf "$out/snapstation-airdrop_${version}_source.tar.gz" \
    third_party packaging/airdrop LICENSE-MIT LICENSE-APACHE
echo "$out/snapstation-airdrop_${version}_amd64.deb"
