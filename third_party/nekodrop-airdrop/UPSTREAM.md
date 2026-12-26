# nekodrop-airdrop – Herkunft und Änderungen

- **Quelle:** https://github.com/zheznanohana/nekodrop
- **Stand:** Tag `v3.7.1`, Commit `62b2dd3fd45dfdcb44f6901e393b833d71104b3d` (26.12.2026)
- **Übernommen:** `rust/crates/nekodrop-airdrop`, `rust/crates/nekodrop-transfer` und
  `rust/crates/nekodrop-appleid-tpm` (nur für Windows, unter Linux leer; die Engine verweist darauf)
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
2. **Nur senden, Empfang auf Abruf** (`src/cli.rs`, Schalter `--send-only`):
   Es lauscht kein HTTPS-Empfänger, es wird nichts per mDNS angekündigt und
   nichts empfangen. Der Befehl `{"do":"receive","on":true}` schaltet den
   Empfang zur Laufzeit ein und mit `false` wieder aus. So nimmt die Fotobox
   nur an, solange im Admin jemand auf ein Bild wartet.
3. `nekodrop-transfer/Cargo.toml`: Beispielprogramm außerhalb des Crates entfernt.
