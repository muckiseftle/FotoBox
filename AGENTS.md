# SnapStation – Hinweise für KI-Agenten

Rust-Backend (`crates/`, `snap-bin/`) + Vanilla-TypeScript-PWA mit Tailwind v4 (`frontend/`).
Das Frontend wird nach `crates/snap-web/assets` gebaut und per `rust-embed` eingebettet.

## SnapStation-OS und Pakete

- `packaging/deb/` baut `snapstation_<version>_amd64.deb` (systemd-Dienst, `snapstation-update`
  mit Timer + Pfad-Unit). Release-Assets: `.deb` steht in `SHA256SUMS-linux.txt`.
- `os/` ist eine live-build-Konfiguration (Debian 13) für das Kiosk-ISO, gebaut mit `os/build.sh`
  (Docker, privilegiert). Wartungskonto heißt `wartung` (`admin` ist im Debian-Installer reserviert).
- Gäste-WLAN: `SNAP_HOTSPOT_CONFIG` → Server schreibt `hotspot.json`, Root-Helfer
  `snapstation-hotspot` (Pfad-Unit) baut den NetworkManager-Hotspot (10.42.0.1, DNS zeigt alles
  auf die Box). `hotspot.rs`: Captive-Portal-Weiterleitung, `/portal`, Handy↔Foto-Zuordnung.
- AirDrop (Beta, Alternative zum Gäste-WLAN): Paket `snapstation-airdrop` aus
  `packaging/airdrop/` (Funk-Starter `radio`, Unit `snapstation-airdrop.service`). Der
  Root-Helfer schaltet exklusiv zwischen Hotspot und AirDrop um (`"airdrop": true` in
  `hotspot.json`). `airdrop.rs` startet die Engine (`SNAP_AIRDROP_ENGINE`) als Kindprozess,
  spricht JSON-Zeilen mit ihr; `/api/airdrop*` nur für localhost (Kiosk) oder Admin.
  Kanal: `radio` startet nach Land (EU 44, sonst teils 149); hört die Suche niemanden, legt der
  Server `airdrop-hop` an und der Funk wechselt. `awdlibss0`/`awdl0`/`mon0` sind Hilfsschnittstellen,
  keine WLAN-Karten. filin-Zustand (127.0.0.1:9930) liest `airdrop.rs` für Suche und Diagnose.
- `third_party/` ist **GPL-Fremdcode** (NekoDrop-Engine GPL-2.0, filin GPL-3.0) mit eigenen
  Workspaces. Nie als Abhängigkeit in SnapStation-Crates einbinden; Änderungen in der
  jeweiligen `UPSTREAM.md` und bei der Engine in `patches/snapstation.patch` festhalten.
- Events: Fotos hängen über `photos.session_id` an einem Event (`sessions`-Tabelle);
  `events::active()` liefert das aktive Event – neue Aufnahmen und alle Gästelisten nur darüber.
  ZIP-Export: `zipstore.rs` (stored, streamend, ZIP64), USB: `drives.rs` (lsblk + udisksctl).
- Netzwerk-Seite: `wifi.rs` (nmcli). Rechte für den Dienstbenutzer kommen aus
  `packaging/deb/root/usr/share/polkit-1/rules.d/50-snapstation.rules`.
- Läuft der Server mit `SNAP_UPDATE_REQUEST`, installiert nicht die App sich selbst, sondern das
  System (`/api/update/apply` legt nur die Anforderungsdatei an).

## Skills

Projekt-Skills liegen in `.agents/skills/` (für Claude Code verlinkt nach `.claude/skills/`),
Herkunft und Version in `skills-lock.json`. Aktualisieren: `npx skills update -p`.

Für UI-Arbeit am Frontend diese Skills heranziehen:

| Aufgabe | Skill |
|---------|-------|
| Animationen, Übergänge, Druck-Feedback | `better-motion`, `animate`, `emil-design-eng` |
| Farben, Kontrast, Tokens | `better-colors` |
| Oberflächen, Icons, Schatten, Radien | `better-ui` |
| Tastatur, Fokus, ARIA, reduzierte Bewegung | `better-accessibility` |
| Handy / installierte PWA | `mobile-native` |
| Ladezustände | `crosshair-skeleton` (sparsam!), sonst `skeleton()` aus `ui.ts` |
| Gesamt-Review eines Screens | `better-interface`, `interface-review` |

## Frontend-Konventionen

- **Bausteine aus `frontend/src/ui.ts` verwenden**, keine eigenen Klassenketten:
  `cls.button` (eine primäre Aktion pro Ansicht), `cls.ghost`, `cls.danger`, `cls.glass` (auf dem Kamerabild),
  `cls.input`, `cls.card`, `cls.muted`; `icon()` / `label()` statt Emojis;
  `statusLine()` für Meldungen (Ton + Icon + `aria-live`), `busy()` für laufende Aktionen,
  `skeleton()` / `fadeImg()` für Ladezustände, `emptyState()` für Leer- und Fehlerzustände.
- **Farben:** Akzent nur über `brand` / `on-brand` (themebar, Kontrast wird in `theme.ts` berechnet).
  Keine festen `sky-*`-Akzente. Farbe ist nie das einzige Signal.
- **Motion:** Tokens aus `style.css` (`animate-enter`, `animate-fade-in`, `animate-dialog-in`, `ease-out-soft`).
  Druck-Feedback `scale 0.96 / 150 ms`, nur benannte Properties transitionieren (nie `transition-all`).
  Häufige Interaktionen (Navigation, Hover) ohne Bewegung. `prefers-reduced-motion` ist global abgefangen.
- **Mobile:** `h-dvh`/`min-h-dvh` statt `100vh`, Safe-Area-Insets an Rändern, Touch-Ziele ≥ 44 px.

## Prüfen

```bash
cd frontend && npx tsc --noEmit -p . && npm run build
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```
