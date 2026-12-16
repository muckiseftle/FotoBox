# Fremdcode für AirDrop (GPL)

Dieses Verzeichnis enthält **nicht** SnapStation-Code, sondern zwei fremde
Open-Source-Programme, die das Paket `snapstation-airdrop` bildet. Sie haben
eigene Lizenzen und eigene Cargo-Workspaces und werden **nie** in SnapStation
(MIT OR Apache-2.0) hineinkompiliert. SnapStation startet die Engine als
eigenen Prozess und spricht mit ihr nur über JSON-Zeilen (stdin/stdout).

| Verzeichnis | Programm | Herkunft | Lizenz |
|-------------|----------|----------|--------|
| `nekodrop-airdrop/` | AirDrop-Engine (Senden, mDNS, Bluetooth-Weckruf) | [NekoDrop](https://github.com/zheznanohana/nekodrop) | GPL-2.0-only |
| `filin/` | AWDL-Funkschicht (macht aus der WLAN-Karte `awdl0`) | [airdropd](https://github.com/alexfrih/airdropd) | GPL-3.0-only |

Die beiden Lizenzen sind untereinander nicht kompatibel. Deshalb bleiben es
zwei getrennte Programme, die nur über die Netzwerkschnittstelle `awdl0`
zusammenarbeiten.

Was gegenüber dem Original geändert wurde, steht in der jeweiligen
`UPSTREAM.md` (bei der Engine zusätzlich als `patches/snapstation.patch`).

Gebaut wird mit `packaging/airdrop/build-deb.sh`.
