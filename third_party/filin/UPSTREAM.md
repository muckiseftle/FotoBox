# filin – Herkunft und Änderungen

- **Quelle:** https://github.com/alexfrih/airdropd
- **Stand:** Commit `2279801b106d0d4ac962b4778150490a7ae132f4` (23.12.2026)
- **Übernommen:** `crates/filin-rs` (unverändert)
- **Lizenz:** GPL-3.0-only (`LICENSE`)
- **`Cargo.lock`:** aus dem Original, nur um nicht benötigte Pakete gekürzt
  (keine neuen oder geänderten Versionen).

## Änderungen für SnapStation-OS

Keine am Code. SnapStation startet filin über `packaging/airdrop/root/usr/lib/snapstation-airdrop/radio`
(nach dem Vorbild von `tools/airdropd.sh`). Der kleine Webserver auf
127.0.0.1:9930 ist nur auf der Box selbst erreichbar; der SnapStation-Server
liest dort `/peers` und `/status` (wie viele Geräte der Funk hört) für die
Suche und die AirDrop-Diagnose.
