<p align="center">
  <a href="https://github.com/muckiseftle/FotoBox/releases/latest"><img src="docs/bilder/titel.webp" width="100%" alt="SnapStation. Die Fotobox für Gastgeber, die mitfeiern wollen."></a>
</p>

<p align="center">
  <a href="https://github.com/muckiseftle/FotoBox/releases/latest"><img src="https://img.shields.io/github/v/release/muckiseftle/FotoBox?label=Version&labelColor=272133&color=ffd447" alt="Aktuelle Version"></a>
  <a href="https://github.com/muckiseftle/FotoBox/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/muckiseftle/FotoBox/ci.yml?branch=main&label=Tests&labelColor=272133" alt="Status der Tests"></a>
  <a href="#lizenz"><img src="https://img.shields.io/badge/Lizenz-MIT%20oder%20Apache--2.0-8fe0c8?labelColor=272133" alt="Lizenz: MIT oder Apache-2.0"></a>
</p>

<p align="center">
  <a href="#loslegen"><b>Loslegen</b></a> &nbsp;·&nbsp;
  <a href="#das-kann-sie"><b>Funktionen</b></a> &nbsp;·&nbsp;
  <a href="os/README.md"><b>Fertige Fotobox mit SnapStation-OS</b></a> &nbsp;·&nbsp;
  <a href="#für-entwickler"><b>Für Entwickler</b></a>
</p>

SnapStation macht aus einem Laptop mit Kamera eine Fotobox. Gäste lösen selbst aus, sehen ihr Bild
sofort, nehmen es per QR-Code mit oder drucken es. Alles läuft auf dem Gerät: keine Cloud, kein Konto,
und auf der Feier muss es kein Internet geben.

## So läuft es auf der Feier

<table>
  <tr>
    <td width="33%" valign="top"><img src="docs/bilder/schritt-1.webp" width="100%" alt="Startbildschirm mit Live-Bild und großem Auslöser"><br><b>1. Tippen</b><br>Das Live-Bild läuft, ein großer Knopf löst aus.</td>
    <td width="33%" valign="top"><img src="docs/bilder/schritt-2.webp" width="100%" alt="Countdown bei 2, darunter füllt sich ein Fotostreifen"><br><b>2. Lächeln</b><br>Der Countdown füllt einen Fotostreifen, der Bildschirm blitzt mit.</td>
    <td width="33%" valign="top"><img src="docs/bilder/schritt-3.webp" width="100%" alt="Fertiges Foto mit QR-Code und Druckknopf"><br><b>3. Mitnehmen</b><br>QR-Code scannen oder drucken. Danach ist die Box von selbst bereit für die Nächsten.</td>
  </tr>
</table>

## Jedes Event sieht aus wie das eigene

<p><img src="docs/bilder/events.webp" width="100%" alt="Dieselbe Fotobox mit drei Designs: Hochzeit, Geburtstag und Sommerfest"></p>

Farben, Logo, Hintergrund, Fotorahmen und alle Einstellungen gehören zum Event. Wer das Event wechselt,
wechselt das ganze Design. Die Fotos bleiben sauber getrennt.

## Das Foto kommt aufs Handy

<p><img src="docs/bilder/handy.webp" width="100%" alt="Fertiges Foto auf der Box, dasselbe Foto auf dem Handy und die Übersicht aller Fotos eines Events"></p>

| Weg | Für wen | Was es braucht |
|:--|:--|:--|
| **Gäste-WLAN** | jedes Handy | nur die Box mit SnapStation-OS, kein Internet. Einmal scannen, verbinden, das Foto öffnet sich |
| **Netz vor Ort** | jedes Handy | Box und Gäste im selben WLAN |
| **AirDrop** (Beta) | iPhone, iPad, Mac | SnapStation-OS und eine passende WLAN-Karte |
| **E-Mail** | alle | Internet und ein E-Mail-Konto zum Versenden |

Nach der Feier holst du alle Fotos auf einmal: als ZIP, auf einen USB-Stick oder über einen QR-Code, mit dem
man alle Bilder ansehen, auswählen und laden kann.

## Einstellen ohne Tastatur

<p><img src="docs/bilder/einstellungen.webp" width="100%" alt="Design-Einstellungen eines Events und die Anmeldung mit Bildschirmtastatur"></p>

Erst das Event wählen, dann erscheinen seine Einstellungen. Ist der Laptop zum Tablet umgeklappt, kommt beim
Tippen eine Bildschirmtastatur. Es geht auch bequem vom Handy oder von einem anderen Rechner im selben Netz.

**Logo und Hintergrund** kommen so auf die Box: USB-Stick oder Festplatte anstecken (NTFS, exFAT und FAT32 öffnen
sich von selbst), mit dem Handy einen QR-Code scannen oder das Bild per AirDrop schicken.

## Das kann sie

| Bereich | Das ist drin |
|:--|:--|
| **Aufnehmen** | Webcam oder Spiegelreflex (unter Linux), Live-Bild, Countdown mit Ton, Bildschirm als Blitz, Collagen |
| **Gestalten** | Looks wie Schwarz-Weiß und Sepia, Rahmen mit Name und Datum, eigene Logos und Rahmen |
| **Hintergrund tauschen** | Greenscreen mit weichen Kanten, stellt sich auf Knopfdruck selbst ein |
| **Drucken** | auf Knopfdruck oder automatisch, mit Limit pro Foto und klaren Meldungen wie „kein Papier“ |
| **Zeigen** | Galerie zum Blättern, Diashow, wenn niemand vor der Box steht, Deutsch und Englisch |
| **Schützen** | Einstellungen nur mit Passwort, sie sperren sich nach einer Pause von selbst |

## Loslegen

| System | Datei | So geht es |
|:--|:--|:--|
| **Windows** | [SnapStation-Setup.exe](https://github.com/muckiseftle/FotoBox/releases/latest/download/SnapStation-Setup.exe) | Installieren und starten |
| **macOS** | [SnapStation-macos.dmg](https://github.com/muckiseftle/FotoBox/releases/latest/download/SnapStation-macos.dmg) | Öffnen, dann `Installieren.command` doppelklicken |
| **Linux** | [SnapStation-linux-x86_64.tar.gz](https://github.com/muckiseftle/FotoBox/releases/latest/download/SnapStation-linux-x86_64.tar.gz) | Entpacken, `./snapstation` starten oder mit `sudo bash install.sh` fest einrichten |
| **Debian, Ubuntu** | [`snapstation_…_amd64.deb`](https://github.com/muckiseftle/FotoBox/releases/latest) | `sudo apt install ./snapstation_….deb`, läuft als Dienst auf Port 80 und aktualisiert sich selbst |
| **Eigenes Gerät** | [`SnapStation-OS-…-amd64.iso`](https://github.com/muckiseftle/FotoBox/releases/latest) | Auf einen USB-Stick schreiben und davon starten |

Unter Windows, macOS und Linux öffnet sich danach der Browser mit `http://localhost:8080`. Event-Name, Passwort und Sprache eingeben, fertig.

### Fertige Fotobox mit SnapStation-OS

Ein eigenes System auf Basis von Debian 13, zugeschnitten auf Laptops wie das Lenovo ThinkPad X13. Es
installiert sich vom USB-Stick ohne Rückfragen in etwa 10 Minuten. Danach startet das Gerät direkt in die
Fotobox und hält sich selbst aktuell. **[Zur Anleitung](os/README.md)**

> [!CAUTION]
> Die Installation löscht alles, was vorher auf der Festplatte des Geräts war.

### Hilfe beim Start

<details>
<summary><b>macOS meldet „SnapStation ist beschädigt“</b></summary>
<br>

Die App ist in Ordnung. Sie hat nur kein bezahltes Apple-Zertifikat, und macOS nennt solche Downloads
pauschal beschädigt. `Installieren.command` im DMG erledigt das für dich. Von Hand geht es so: App nach
„Programme“ ziehen und einmal im Terminal ausführen:

```bash
xattr -cr /Applications/SnapStation.app
```

Beim ersten Start fragt macOS nach der Kamera. Bitte erlauben.
</details>

<details>
<summary><b>Safari meldet „Modus HTTPS-Only“ (WebKitErrorDomain:305)</b></summary>
<br>

SnapStation läuft auf deinem Gerät über HTTP. Manche Safari-Versionen blockieren das wegen eines
[bekannten Fehlers](https://bugs.webkit.org/show_bug.cgi?id=284559). Entweder unter Safari → Einstellungen →
Erweitert die Warnung vor HTTP-Websites ausschalten oder `http://localhost:8080` in Chrome oder Firefox öffnen.
</details>

<details>
<summary><b>Als App aufs Handy oder auf den Rechner legen</b></summary>
<br>

| Gerät | So geht es |
|:--|:--|
| iPhone, iPad | In Safari **Teilen** → **Zum Home-Bildschirm** |
| Android | In Chrome Menü **⋮** → **App installieren** oder **Zum Startbildschirm hinzufügen** |
| Mac | In Safari **Ablage** → **Zum Dock hinzufügen** |
| Windows, Linux, Mac | In Chrome oder Edge das **Installieren-Symbol** in der Adressleiste |

Vom Handy erreichst du die Box unter `http://<IP-des-Rechners>:8080`, wenn beide im selben WLAN sind.
</details>

<details>
<summary><b>Welche Kameras und Drucker gehen?</b></summary>
<br>

| System | Webcam | Spiegelreflex (gphoto2) | Drucker |
|:--|:--|:--|:--|
| Linux | ja | ja | alle, die CUPS kennt, auch Fotodrucker |
| macOS | ja | noch nicht | alle, die CUPS kennt |
| Windows | ja | nein | alle installierten Drucker |

Kameras und Fotodrucker wie die Canon SELPHY CP1300 erkennt die Fotobox beim Anstecken. Mehr dazu:
[Kamera und Drucker](docs/kamera-drucker.md).

SnapStation nimmt eine Spiegelreflex, wenn eine angeschlossen ist, sonst die Webcam. Ohne Kamera oder Drucker
läuft alles mit einer Testkamera weiter, praktisch zum Einrichten zu Hause.
</details>

## Sicherheit und Privatsphäre

- Fotos bleiben auf der Box. Jedes Foto hat einen eigenen Link, den man nicht erraten kann.
- Der Link für ein ganzes Event zeigt allen, die ihn haben, alle Fotos dieses Events. Er läuft auf Wunsch ab und
  lässt sich jederzeit schließen.
- Einstellungen sind durch ein Passwort geschützt (Argon2, Sitzung in einem HttpOnly-Cookie).
- AirDrop nimmt nur etwas an, solange du in den Einstellungen auf ein Bild fürs Design wartest. Verwendet wird es
  erst, wenn du es dort bestätigst.
- Die Box ist für das eigene Netz gedacht und spricht HTTP. Wer sie ins Internet stellt, braucht einen
  Reverse-Proxy mit TLS davor.

## Für Entwickler

Ein einziges Programm in Rust (Tokio, Axum, SQLite), die Oberfläche in TypeScript mit Tailwind ist darin
eingebettet. Zum Bauen brauchst du Rust (stable) und Node.js ab Version 20.

```bash
cd frontend && npm install && npm run build && cd ..
cargo run -p snap-bin --release
```

<details>
<summary><b>Aufbau des Projekts</b></summary>
<br>

| Ordner | Inhalt |
|:--|:--|
| `frontend/` | Oberfläche: Vite, TypeScript, Tailwind, PWA |
| `crates/snap-core/` | Datenbank, Events, Einstellungen |
| `crates/snap-camera/` | Webcam, gphoto2, Testkamera |
| `crates/snap-imaging/` | Greenscreen, Looks, Rahmen, Collagen |
| `crates/snap-print/` | Drucken unter Linux, macOS und Windows |
| `crates/snap-web/` | Webserver, Live-Bild, Anmeldung, Export |
| `snap-bin/` | Das Programm `snapstation` |
| `os/`, `packaging/` | SnapStation-OS und Pakete |
| `docs/brand/` | [Marke](docs/brand/marke.md): Farben, Schriften, Logo |

Ein einzelner Baustein besitzt die Kamera und versorgt damit alle Bildschirme. So kommen sich Live-Bild und
Auslösen nicht in die Quere.
</details>

<details>
<summary><b>Umgebungsvariablen</b></summary>
<br>

Normalerweise brauchst du keine davon, alles lässt sich in der Oberfläche einstellen.

| Variable | Standard | Zweck |
|:--|:--|:--|
| `SNAP_BIND` | `0.0.0.0:8080` | Adresse und Port |
| `SNAP_DATA_DIR` | `./data`, als Linux-Dienst `/var/lib/snapstation` | Datenbank und Fotos |
| `SNAP_NO_OPEN` | leer | gesetzt: Browser nicht automatisch öffnen |
| `SNAP_CAMERA` | automatisch | `webcam`, `gphoto` oder `mock` erzwingen |
| `SNAP_PRINTER` | automatisch | `mock` erzwingt den Testdrucker |
</details>

<details>
<summary><b>Prüfen und veröffentlichen</b></summary>
<br>

```bash
cd frontend && npx tsc --noEmit -p . && npm run build && cd ..
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Eine neue Version entsteht, sobald auf `main` eine höhere Versionsnummer steht (in `Cargo.toml` und
`installer/windows/snapstation.iss`). GitHub baut dann alle Pakete und das ISO.
</details>

## Lizenz

Wahlweise [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE). Das Modell der Gesichtserkennung
([SeetaFace](crates/snap-imaging/models/LICENSE-SeetaFace)) steht unter BSD-2-Clause. Das optionale AirDrop-Paket in
[`third_party/`](third_party/README.md) enthält eigenständige Programme unter GPL-2.0 und GPL-3.0. Sie laufen
getrennt und sind nicht Teil von SnapStation.

<sub>Die Bildschirmfotos zeigen die echte Oberfläche mit gezeichneten Beispielfotos.</sub>
