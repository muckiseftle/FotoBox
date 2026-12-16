# nekodrop-airdrop – Herkunft und Änderungen

- **Quelle:** https://github.com/zheznanohana/nekodrop
- **Stand:** Commit `94c2b3487415157fdee91697445487132a37fe53` (16.12.2026)
- **Übernommen:** `rust/crates/nekodrop-airdrop` und `rust/crates/nekodrop-transfer`
- **Lizenz:** GPL-2.0-only (`LICENSE`)
- **`Cargo.lock`:** aus dem Original, nur um nicht benötigte Pakete gekürzt
  (keine neuen oder geänderten Versionen).

## Änderungen für SnapStation-OS

Vollständig als Diff in `patches/snapstation.patch`.

1. **Bluetooth-Weckruf unter Linux** (`src/beacon.rs`, `Cargo.toml`):
   Das Original sendet die AirDrop-Bluetooth-Anzeige nur unter Windows (WinRT).
   Neu: unter Linux über BlueZ (`org.bluez.LEAdvertisingManager1` auf dem
   Systembus, Typ `broadcast`, Apple-Herstellerdaten, 100 ms Intervall). Braucht
   kein root. Ohne diese Anzeige schalten iPhones AWDL gar nicht erst ein.
2. **Nur senden** (`src/cli.rs`, Schalter `--send-only`):
   Es lauscht kein HTTPS-Empfänger, es wird nichts per mDNS angekündigt und
   nichts empfangen. Die Fotobox kann damit nur Fotos verschicken, nie welche
   annehmen.
3. `nekodrop-transfer/Cargo.toml`: Beispielprogramm außerhalb des Crates entfernt.
