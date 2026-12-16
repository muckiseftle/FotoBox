#!/bin/bash
# Baut das SnapStation-OS (Debian 13 + Kiosk) als bootfähiges ISO.
#
#   os/build.sh [snapstation_X.Y.Z_amd64.deb [snapstation-airdrop_X.Y.Z_amd64.deb …]]
#
# Ohne Argument werden die Pakete gebaut: snapstation aus
# target/release/snapstation, dazu snapstation-airdrop (AirDrop, GPL-Zusatz).
# Benötigt Docker (privilegierter Container für live-build).
# Ergebnis: os/out/SnapStation-OS-<version>-amd64.iso
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
out="$repo/os/out"
mkdir -p "$out"

debs=("$@")
if [ ${#debs[@]} -eq 0 ]; then
    [ -x "$repo/target/release/snapstation" ] ||
        { echo "Erst bauen: (cd frontend && npm run build) && cargo build --release" >&2; exit 1; }
    debs+=("$("$repo/packaging/deb/build-deb.sh" "$repo/target/release/snapstation" "$out" | tail -n 1)")
    debs+=("$("$repo/packaging/airdrop/build-deb.sh" "$out" | grep '\.deb$' | tail -n 1)")
fi

# Alle Pakete in ein Verzeichnis, das in den Bau-Container eingehängt wird.
pkgdir="$out/packages"
rm -rf "$pkgdir"
mkdir -p "$pkgdir"
for d in "${debs[@]}"; do
    [ -f "$d" ] || { echo "Paket fehlt: $d" >&2; exit 1; }
    cp "$d" "$pkgdir/"
done

docker run --rm --privileged \
    -v "$repo:/repo:ro" \
    -v "$pkgdir:/deb:ro" \
    -v "$out:/out" \
    debian:trixie \
    bash /repo/os/lb-build.sh /repo /deb /out
