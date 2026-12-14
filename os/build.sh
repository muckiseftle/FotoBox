#!/bin/bash
# Baut das SnapStation-OS (Debian 13 + Kiosk) als bootfähiges ISO.
#
#   os/build.sh [snapstation_X.Y.Z_amd64.deb]
#
# Ohne Argument wird das .deb aus target/release/snapstation gebaut.
# Benötigt Docker (privilegierter Container für live-build).
# Ergebnis: os/out/SnapStation-OS-<version>-amd64.iso
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
out="$repo/os/out"
mkdir -p "$out"

deb=${1:-}
if [ -z "$deb" ]; then
    [ -x "$repo/target/release/snapstation" ] ||
        { echo "Erst bauen: (cd frontend && npm run build) && cargo build --release" >&2; exit 1; }
    deb=$("$repo/packaging/deb/build-deb.sh" "$repo/target/release/snapstation" "$out" | tail -n 1)
fi
deb=$(cd "$(dirname "$deb")" && pwd)/$(basename "$deb")

docker run --rm --privileged \
    -v "$repo:/repo:ro" \
    -v "$(dirname "$deb"):/deb:ro" \
    -v "$out:/out" \
    debian:trixie \
    bash /repo/os/lb-build.sh /repo "/deb/$(basename "$deb")" /out
