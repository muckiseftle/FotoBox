# SnapStation-OS

Ein eigenes Betriebssystem für die Fotobox: **Debian 13 („trixie“)** mit
SnapStation vorinstalliert, das direkt in die Kiosk-Anzeige startet.
Optimiert für das **Lenovo ThinkPad X13** (alle Generationen, Intel und AMD),
läuft aber auf praktisch jedem 64-Bit-PC mit UEFI.

## Installation in 4 Schritten

1. **ISO laden:** `SnapStation-OS-<version>-amd64.iso` aus dem
   [neuesten Release](https://github.com/muckiseftle/FotoBox/releases/latest).
2. **USB-Stick erstellen** (mind. 4 GB, wird gelöscht), z. B. mit
   [balenaEtcher](https://etcher.balena.io/) oder
   [Rufus](https://rufus.ie/) (Modus „DD-Image“). Unter Linux:
   `sudo dd if=SnapStation-OS-….iso of=/dev/sdX bs=4M status=progress oflag=sync`
3. **Vom Stick starten:** Stick einstecken, ThinkPad einschalten und
   **F12** drücken → USB-Stick wählen.
   Falls der Stick nicht startet: im BIOS (**F1**) unter *Security → Secure Boot*
   die Option *Allow Microsoft 3rd Party UEFI CA* einschalten.
4. Im Menü **„SnapStation installieren“** wählen. Die Installation läuft ohne
   Fragen durch (ca. 5–10 Minuten). Am Ende den Stick abziehen und mit Enter
   neu starten.

> **Achtung:** Die interne SSD wird dabei vollständig gelöscht.
> Mit **„SnapStation ausprobieren“** startet das System ohne Installation.

Nach dem Neustart erscheint der SnapStation-Startbildschirm und danach direkt
die Fotobox. Beim ersten Start führt SnapStation durch die Einrichtung
(Admin-Passwort, Veranstaltungsname).

## Bedienung

| Was | Wie |
|-----|-----|
| Fotobox (Kiosk) | startet automatisch, Vollbild |
| Admin-Oberfläche | im Kiosk über das Zahnrad, oder von Handy/Laptop: `http://snapstation.local/admin` |
| **Wartungsmenü** | **Strg + Alt + F2**, anmelden als `wartung`, Passwort `snapstation` (muss beim ersten Mal geändert werden) |
| Zurück zur Fotobox | **Strg + Alt + F1** |
| Ausschalten | Einschaltknopf kurz drücken (fährt sauber herunter) |

Das Wartungsmenü bietet: Status (Adresse, Drucker, Kamera), **WLAN
einrichten**, **Gäste-WLAN** an/aus, **Jetzt aktualisieren**,
automatische Updates an/aus, **Firmware-/BIOS-Updates**, Drucker automatisch
einrichten, Anzeige drehen/vergrößern, Protokolle, Fernwartung per SSH,
Neustart/Ausschalten.

## Fotos aufs Handy: Gäste-WLAN

Admin → **Teilen** → **Gäste-WLAN** einschalten. Die Fotobox öffnet dann ein
eigenes WLAN (Standardname `SnapStation-Fotos`, zufälliges Passwort) – kein
Internet und kein Router nötig.

1. Nach der Aufnahme zeigt der Kiosk **einen** QR-Code.
2. Der Gast hält die Handy-Kamera darauf und tippt „Verbinden“.
3. Das Handy öffnet von selbst die Foto-Seite mit **seinem** Foto
   (Speichern/Teilen, darunter alle Fotos der Feier, wenn die Galerie an ist).
   Der Kiosk zeigt „✓ Handy verbunden“; erst dann erscheint klein ein zweiter
   Code als Notlösung, falls sich auf dem Handy nichts geöffnet hat.

So funktioniert es: Im Gäste-WLAN zeigt jede Namensauflösung auf die Fotobox
(10.42.0.1). Der Verbindungstest von iPhone/Android landet deshalb bei der
Fotobox, die mit ihrer Foto-Seite antwortet – das Handy öffnet sie wie die
Anmeldeseite eines Hotel-WLANs. Das Handy, das sich verbindet, während ein
Foto auf dem Bildschirm steht, bekommt genau dieses Foto zugeordnet (bei
Gruppenfotos alle Handys). Wer schon verbunden ist und die Seite offen hat,
bekommt bei jedem neuen Foto den Hinweis „Neues Foto – ist es deins?“.

Hinweise:
- Das Handy behält seine mobilen Daten; das Gäste-WLAN meldet „kein Internet“.
- Solange das Gäste-WLAN an ist, kann sich die Fotobox nicht selbst mit einem
  WLAN verbinden (ein Adapter). Für Updates LAN-Kabel oder USB-Tethering nutzen.
- Technik: `snapstation-hotspot` (NetworkManager, Status mit
  `snapstation-hotspot status`), ausgelöst von `snapstation-hotspot.path`.

## Automatische Updates

* **SnapStation** prüft nach dem Start und jede Nacht (ca. 4 Uhr) die
  GitHub-Releases, lädt das neue `.deb`, prüft die SHA-256-Prüfsumme und
  installiert es. In der Admin-Oberfläche installiert **„Jetzt
  aktualisieren“** sofort – die Seite lädt danach von selbst neu.
* **Debian-Sicherheitsupdates, Kernel und Treiber** kommen täglich über
  `unattended-upgrades`. Es wird nie automatisch neu gestartet; ein neuer
  Kernel ist ab dem nächsten Einschalten aktiv.
* Während einer Veranstaltung lassen sich automatische Updates im
  Wartungsmenü abschalten (oder `SNAP_AUTO_UPDATE=0` in
  `/etc/default/snapstation`).

## Treiber und Hardware

Kernel und Firmware stammen aus **trixie-backports** (neueste Version für
aktuelle ThinkPads) und werden automatisch aktualisiert.

| Bereich | Enthalten |
|---------|-----------|
| Grafik | Intel (i915/Xe), AMD (amdgpu), Mesa, VA-API |
| WLAN/Bluetooth | Intel, Qualcomm/Atheros, Realtek, MediaTek, Broadcom |
| Audio | Intel SOF, Realtek, Cirrus, PipeWire |
| CPU | Intel- und AMD-Microcode, thermald |
| Firmware/BIOS | fwupd (Lenovo-Updates über LVFS) |
| Mobilfunk | ModemManager (WWAN-Modems, soweit von Linux unterstützt) |
| Kamera | DSLR/Systemkamera per USB (gPhoto2), USB-Webcams (UVC) |
| Drucker | CUPS, Gutenprint (Canon SELPHY, DNP, Mitsubishi …), IPP-over-USB |

**Hinweis zur eingebauten Webcam:** Beim X13 **Gen 4 und neuer mit Intel-CPU**
ist die eingebaute Kamera eine MIPI-Kamera (Intel IPU6), die unter Linux nur
eingeschränkt funktioniert. Für die Fotobox ohnehin besser: eine
**USB-Webcam** oder eine **Kamera per USB** (gPhoto2). Ältere Generationen und
AMD-Modelle haben eine normale UVC-Webcam.

USB-Drucker werden beim Einstecken automatisch eingerichtet und der erste
wird Standarddrucker. Feineinstellungen: im Wartungsmenü bzw.
`http://localhost:631` am Gerät.

## Konfigurationsdateien

| Datei | Inhalt |
|-------|--------|
| `/etc/default/snapstation` | Port, Kamera, Auto-Update |
| `/etc/default/snapstation-kiosk` | Startseite, Drehung, Ausgang, Zoom |
| `/var/lib/snapstation/` | Fotos, Datenbank, Einstellungen (bleiben bei Updates erhalten) |
| `/var/lib/snapstation/hotspot.json` | Gäste-WLAN (wird von der Admin-Oberfläche geschrieben) |

## Selbst bauen

Benötigt Linux mit Docker (≈ 10 GB frei, 15–30 Minuten):

```bash
(cd frontend && npm ci && npm run build)
cargo build --release
os/build.sh                       # oder: os/build.sh snapstation_X.Y.Z_amd64.deb
# Ergebnis: os/out/SnapStation-OS-<version>-amd64.iso
```

Aufbau:

| Pfad | Zweck |
|------|-------|
| `os/build.sh` | startet den Bau in einem `debian:trixie`-Container |
| `os/lb-build.sh` | `lb config` + `lb build` (live-build) |
| `os/config/package-lists/` | Paketauswahl inkl. Firmware |
| `os/config/archives/` | Backports-Pinning für Kernel/Firmware |
| `os/config/includes.chroot/` | Kiosk-Dienst, Wartungsmenü, Richtlinien, Startbildschirm |
| `os/config/hooks/normal/` | Benutzer, Sprache, Dienste |
| `os/config/includes.installer/` | Preseed für die fragenfreie Installation |
| `os/config/bootloaders/grub-pc/` | Bootmenü des USB-Sticks |
| `packaging/deb/` | Debian-Paket `snapstation` inkl. Updater |

Bei jedem Release baut GitHub Actions das `.deb` und das ISO automatisch und
hängt beide an das Release an.
