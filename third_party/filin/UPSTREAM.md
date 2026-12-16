# filin – Herkunft und Änderungen

- **Quelle:** https://github.com/alexfrih/airdropd
- **Stand:** Commit `4b908baf7c49e9c664ac7314bd07cf7f7a88730c` (13.12.2026)
- **Übernommen:** `crates/filin-rs` (unverändert)
- **Lizenz:** GPL-3.0-only (`LICENSE`)
- **`Cargo.lock`:** aus dem Original, nur um nicht benötigte Pakete gekürzt
  (keine neuen oder geänderten Versionen).

## Änderungen für SnapStation-OS

Keine am Code. SnapStation startet filin über `packaging/airdrop/root/usr/lib/snapstation-airdrop/radio`
(nach dem Vorbild von `tools/airdropd.sh`) mit `--no-http`, also ohne den
lokalen Diagnose-Webserver auf 127.0.0.1:9930.
