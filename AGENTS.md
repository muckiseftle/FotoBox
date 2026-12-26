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
  keine WLAN-Karten. `radio` prüft alle 20 s Bluetooth und schaltet es wieder ein; die Unit gibt nie endgültig auf.
  iPhone-Bezeichnungen wie in Apples Anleitung („10 Minuten für alle“). filin-Zustand (127.0.0.1:9930) liest `airdrop.rs` für Suche und Diagnose.
- `third_party/` ist **GPL-Fremdcode** (NekoDrop-Engine GPL-2.0, filin GPL-3.0) mit eigenen
  Workspaces. Nie als Abhängigkeit in SnapStation-Crates einbinden; Änderungen in der
  jeweiligen `UPSTREAM.md` und bei der Engine in `patches/snapstation.patch` festhalten.
- Bilder fürs Design: `intake.rs` (`apply()` bringt jedes Bild an sein Ziel; `/u/<token>` nimmt eins vom Handy an, nur solange das Fenster
  offen ist), `media.rs` (USB-Laufwerke: hängt sie beim Hinsehen nur lesend ein, wieder aus, wenn niemand mehr schaut),
  `airdrop.rs` (`receive`: Empfang nur, solange das Fenster offen ist). Oberfläche: `image-sheet.ts` (an der Box nie
  `<input type=file>`, dort gibt es keine Dateien), QR-Wege in `phone-code.ts` (auch für den Export).
- Events: Fotos hängen über `photos.session_id` an einem Event (`sessions`-Tabelle);
  `events::active()` liefert das aktive Event – neue Aufnahmen und alle Gästelisten nur darüber.
  ZIP-Export: `zipstore.rs` (stored, streamend, ZIP64), USB: `drives.rs` (lsblk + udisksctl).
- Einstellungen: `crates/snap-web/src/options.rs` ist die Tabelle aller einfachen Einstellungen
  (`GET/PUT /api/options`). `EVENT_KEYS` in `snap-core/src/settings.rs` legt fest, was **pro Event**
  gilt; `settings::event_*` liest erst das Event, dann den Standard. Neues Event = eigene Werte oder
  Kopie eines anderen. Eine neue Einstellung gehört in beide Listen und an **genau eine** Stelle der Oberfläche,
  andere Seiten verweisen mit `linkRow()` darauf. Zeiten stehen gesammelt in `views/times.ts`.
- Export übers Netzwerk: `export_link.rs` (`/e/<token>`, Ablauf, ZIP und Auswahl). Alle Gästeseiten außerhalb
  der PWA (`/d`, `/portal`, `/e`) teilen sich Gerüst und Farben aus `pages.rs`.
- Kamera: `snap-camera/src/finder.rs` entscheidet (USB-Kamera → Webcam → Testbild) und wird vom Kamera-Thread alle 2 s
  gefragt (Anstecken, Abziehen, Störung). USB-Liste aus sysfs: `snap-core/src/usb.rs`. Fehlertexte des Treibers übersetzt
  `gphoto.rs`. **Auf M ist die Kamera Chef:** Die Box schreibt nichts und hellt das Foto nicht auf (`CameraInfo.manual`); sie schaltet den Modus nie selbst um. Nur auf S setzt sie Zeit und ISO-Automatik. `snap-imaging/src/light.rs` misst die Gesichter im fertigen
  Foto (rustface, Modell in `models/`), hellt auf und meldet über `CameraHandle::learn()` die Korrektur fürs nächste. `exposure.rs` (Stufen, `next_time()` wählt die Zeit nach dem Licht im letzten Foto), gesetzt in
  `gphoto.rs::tune()`, nach jedem Foto gegen die EXIF-Werte geprüft (`check_shot`); Oberfläche `views/photo-quality.ts`.
  Einstellen darf nie die Verbindung kosten: Werte nur über `setting()` lesen (NULL-sicher), `caution.rs` merkt sich Abstürze,
  `lost_contact()` → `hands_off` in `actor.rs`; der Treiber lässt sich nicht unterbrechen (`PATIENCE`, `STUCK`). Eigenheiten der
  D7500: `put_in_order()`, `look_around()` und die Doku. Der Dienst meldet sich bei SIGTERM von der Kamera ab. Test ohne Kamera: `docs/kamera-drucker.md`.
- Drucker: Root-Helfer `/usr/lib/snapstation-os/printer-setup` (im `.deb`; udev, Start, Pfad-Unit über
  `SNAP_PRINTER_REQUEST`) richtet USB- und WLAN-Fotodrucker in CUPS ein, Ergebnis in `printer-setup.json`. Ausgaben von
  Systemprogrammen immer mit `LC_ALL=C` lesen: Die Box läuft auf Deutsch, und `lpstat` übersetzt.
  **Nie einen Auftrag wiederholen:** CUPS druckt nach einer Störung sonst erst das alte Foto noch einmal. Deshalb `abort-job`, und
  `print.rs` begleitet jeden Auftrag (`follow`), leert bei Störung die Warteschlange (`clear_queue` → Root-Helfer `printer-clear`)
  und druckt erst dann das nächste.
  Der Treiber korrigiert keine Farben: `light::for_paper()` gleicht Helligkeit und Blaustich für den Druck aus, `proof.rs`
  baut den Probeabzug (`/api/print/proof`).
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
| Ladezustände | `skeleton()` aus `ui.ts` |
| Gesamt-Review eines Screens | `better-interface`, `interface-review` |

## Marke

`docs/brand/marke.md` (Farben, Schriften, Logo, Don'ts) und `docs/brand/brand-board.html`. Einstellungen tragen
immer die Hausfarben (Klasse `.house`), Gäste-Bildschirme das Design des Events (`bg-bg`, `text-ink`, `bg-ink/12`,
`bg-brand`; keine `slate-*`-Klassen). Überschriften mit `font-display`.

## Frontend-Konventionen

- **Aufbau:** `main.ts` trennt Event-Seiten (erst nach Auswahl eines Events erreichbar) und Seiten der Box; Menü in
  `ui.ts` (`EVENT_NAV`, `BOX_NAV`). Seiten bestehen aus `form.ts`-Bausteinen (`section`, `optToggle`, `optStepper`,
  `choice`), die sofort speichern. Timer nur über `every()`/`onLeave()` aus `lifecycle.ts`, sonst laufen sie weiter.
- **Mauszeiger am Gerät:** `pointer.ts` blendet ihn aus (`pointer_hide_seconds`) und setzt eigene Pfeile aus
  `frontend/public/zeiger/`. Der Systemzeiger ist auf SnapStation-OS durchsichtig (Drop-in
  `snapstation-kiosk.service.d/zeiger.conf` im `.deb`), weil cage/Chromium ihn sonst nach dem Start in der
  Bildmitte stehen lassen. Auswahllisten zeichnet deshalb die Seite selbst (`appearance: base-select`).
- **Bildschirmtastatur:** `osk.ts` gilt für alle Textfelder am Gerät. Feste Elemente am unteren Rand rechnen
  `var(--osk-h)` ein.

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
