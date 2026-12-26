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
einrichten**, **Gäste-WLAN / AirDrop** an/aus, **Jetzt aktualisieren**,
automatische Updates an/aus, **Firmware-/BIOS-Updates**, Drucker automatisch
einrichten, Anzeige drehen/vergrößern, Protokolle, Fernwartung per SSH,
Neustart/Ausschalten.

## Events, Export und Admin-Zugang

- **Events:** Jede Feier ist ein eigenes Event mit eigenen Fotos, eigenem
  Design und eigenen Einstellungen (Admin → **Events**). Erst ein Event
  auswählen, dann erscheinen seine Einstellungen. Nach jedem Start fragt die
  Fotobox, welches Event läuft – weiter, ein anderes fortsetzen oder neu
  anlegen. Das geht nur mit dem Admin-Passwort; abschaltbar unter Events.
- **Ohne Tastatur:** Ist das Gerät umgeklappt, erscheint beim Antippen eines
  Textfelds die Bildschirmtastatur. Beim Tippen auf der echten Tastatur weicht
  sie. Einstellen unter **Bedienung & Schutz**.
- **Export:** pro Event als **ZIP** – direkt herunterladen oder auf einen
  **USB-Stick/USB-Festplatte** schreiben (Ordner `SnapStation`). Die Fotos
  werden ohne erneute Kompression gepackt; auf FAT32-Sticks teilt die Box das
  ZIP in Teile unter 4 GB. Danach **Sicher entfernen** tippen.
- **Logo, Hintergrund und Rahmen** (Design, Hintergrund): **Hochladen** öffnet an
  der Box ein Fenster mit allen Wegen. **USB-Laufwerk:** Stick oder Festplatte
  anstecken, sie erscheint ohne Neuladen und wird nur zum Lesen eingehängt
  (NTFS, exFAT, FAT32, ext4; nicht APFS und BitLocker), darf also einfach wieder ab.
  **AirDrop:** am iPhone Teilen → AirDrop → Name der Fotobox. **Gäste-WLAN**
  oder **WLAN vor Ort:** QR-Code scannen und auf dem Handy ein Bild aussuchen.
- **Export übers Netzwerk:** Events → **Fotos exportieren** → **QR-Code
  erzeugen**. Handy oder Laptop öffnet damit alle Fotos des Events: ansehen,
  auswählen, einzeln oder als ZIP laden. Es geht übers Gäste-WLAN (ohne
  Internet) oder über das WLAN, in dem die Box hängt. Wer den Link hat, sieht
  alle Fotos des Events; er läuft ab (1 Stunde bis 1 Woche oder ohne Ende) und
  lässt sich jederzeit schließen.
- **Admin am Kiosk:** Wer in der Kiosk-Ansicht ist, ist am Gerät abgemeldet –
  Gäste sehen beim Zahnrad nur die Anmeldung. Tippt länger niemand
  (einstellbar), sperren sich die Einstellungen von selbst. Das Passwort ändert
  man unter **Bedienung & Schutz** (mit dem alten Passwort).
- **Internet:** Admin → **Internet** verbindet die Box mit einem WLAN und
  legt fest, welche WLAN-Karte Gäste-WLAN bzw. AirDrop macht. Mit zwei Karten
  (z. B. ein USB-WLAN-Stick dazu) laufen Internet-WLAN, Gäste-WLAN und AirDrop
  nebeneinander. Die Rechte dafür (NetworkManager, udisks) gibt die
  polkit-Regel `/usr/share/polkit-1/rules.d/50-snapstation.rules` nur dem
  Dienstbenutzer `snapstation`.

## Fotos aufs Handy: Gäste-WLAN

Admin → **Foto aufs Handy** → **Gäste-WLAN** wählen. Die Fotobox öffnet dann ein
eigenes WLAN (Standardname `SnapStation-Fotos`, zufälliges Passwort) – kein
Internet und kein Router nötig.

1. Nach der Aufnahme zeigt der Kiosk **einen** QR-Code (WLAN) mit drei
   Schritten.
2. Der Gast hält die Handy-Kamera darauf und tippt „Verbinden“.
3. Das Handy öffnet von selbst die Foto-Seite mit **seinem** Foto. Der Kiosk
   blendet dabei auf „✓ Handy verbunden“ um; öffnet sich nichts, blendet ein
   Tipp den Foto-QR-Code ein – es ist immer nur ein Code zu sehen.
4. **Foto speichern** öffnet am iPhone das Teilen-Menü → „Bild sichern“ legt
   es in die Fotos-App (im Anmeldefenster mancher iOS-Versionen geht nur
   „lange drücken → Zu Fotos hinzufügen“).

Wie lange das Foto stehen bleibt, stellt Admin → **Zeiten** →
„Foto und QR-Code zeigen“ ein (Standard 30 s, mit sichtbarem Countdown).
Admin → Foto aufs Handy → **Vor der Feier testen** misst für jedes Handy die Zeit
vom WLAN-Beitritt bis zur ersten Anfrage und bis zur Foto-Seite (auch im
Protokoll: `journalctl -u snapstation | grep Gäste-WLAN`). Ein Handy, das das
WLAN neu betritt, wird sofort mit dem Foto auf dem Bildschirm verbunden –
auch wenn es kurz vorher schon einmal da war. Zum Testen am iPhone zwischen
zwei Versuchen „Dieses Netzwerk ignorieren“ wählen: iOS öffnet die
Anmeldeseite eines bekannten Netzes sonst nicht immer von selbst.

So funktioniert es: Im Gäste-WLAN zeigt jede Namensauflösung auf die Fotobox
(10.42.0.1). Der Verbindungstest von iPhone/Android landet deshalb bei der
Fotobox, die mit ihrer Foto-Seite antwortet – das Handy öffnet sie wie die
Anmeldeseite eines Hotel-WLANs. Das Handy, das sich verbindet, während ein
Foto auf dem Bildschirm steht, bekommt genau dieses Foto zugeordnet (bei
Gruppenfotos alle Handys). Wer schon verbunden ist und die Seite offen hat,
bekommt bei jedem neuen Foto den Hinweis „Neues Foto – ist es deins?“.

Hinweise:
- Das Handy behält seine mobilen Daten; das Gäste-WLAN meldet „kein Internet“.
- Mit nur einer WLAN-Karte kann sich die Fotobox nicht gleichzeitig selbst
  mit einem WLAN verbinden. Mit einem USB-WLAN-Stick geht beides (Admin →
  Internet), sonst LAN-Kabel oder USB-Tethering.
- Technik: `snapstation-hotspot` (NetworkManager, Status mit
  `snapstation-hotspot status`), ausgelöst von `snapstation-hotspot.path`.

## Fotos aufs Handy: AirDrop (Beta)

Statt des Gäste-WLANs kann die Fotobox Fotos **per AirDrop direkt aufs
iPhone** schicken – ohne WLAN-Wechsel, ohne QR-Code. Einschalten: Admin →
**Foto aufs Handy** → **AirDrop** (Name der Fotobox wählbar, z. B. „Fotobox Lisa &
Tom“). Eine WLAN-Karte kann nur eines: Gäste-WLAN oder AirDrop. Mit zwei
Karten gibt es „Gäste-WLAN + AirDrop“; welche Karte AirDrop macht, steht
unter Admin → Internet.

1. Der Gast stellt am iPhone ein: Einstellungen → Allgemein → AirDrop →
   **„10 Minuten für alle“**.
2. Nach der Aufnahme tippt er im Kiosk auf **AirDrop** und wählt sein iPhone.
3. Am iPhone „Annehmen“ – das Foto liegt in der Fotos-App.

So funktioniert es: Apple-Geräte sprechen AirDrop über ein eigenes
WLAN-Protokoll (AWDL) und werden per Bluetooth geweckt. Das Zusatzpaket
`snapstation-airdrop` bildet beides unter Linux nach – die WLAN-Karte wird
zur AWDL-Schnittstelle `awdl0`, Bluetooth sendet den Weckruf, und die
AirDrop-Engine schickt das Foto. Grundlage sind die Open-Source-Projekte
NekoDrop (Engine) und airdropd/filin (Funk), siehe `third_party/`.

Grenzen (bitte vor dem Einsatz mit dem eigenen iPhone ausprobieren):
- **Beta.** Geprüft (laut airdropd) sind Intel-WLAN (iwlwifi, z. B. AX201)
  und USB-Sticks mit AR9170 (carl9170); Realtek rtw88/rtw89 klappt nicht.
  SnapStation selbst ist bisher nur in virtuellen Maschinen geprüft. Admin →
  Internet zeigt, welcher Chip steckt; Admin → Foto aufs Handy →
  **Vor der Feier testen** sucht bis zu 30 Sekunden wirklich nach Geräten und sagt in Klartext, woran
  es liegt (technischer Bericht speicherbar).
- Nur **iPhone, iPad und Mac**. Android-Handys nutzen weiter den QR-Code.
- Das iPhone muss auf „10 Minuten für alle“ stehen („Nur Kontakte“ sieht die Fotobox
  nicht).
- Die Karte, die AirDrop macht, kann nichts anderes. Mit nur einer Karte gibt
  es **kein Gäste-WLAN und kein WLAN für die Fotobox selbst** – dann einen
  USB-WLAN-Stick dazu oder LAN-Kabel/USB-Tethering.

Sicherheit: Die Fotobox nimmt nur etwas an, solange im Admin das Fenster
**Hochladen → AirDrop** offen ist: ein Bild bis 40 MB, das erst nach
**Verwenden** ins Design kommt. Sonst lauscht auf `awdl0` kein Dienst. Eine
Firewall (`nft list table inet snapstation_awdl`) lässt dort nur die Ports der
Engine (8771–8779), Antworten auf eigene Verbindungen und die Gerätesuche
(mDNS) herein. Die AirDrop-Schnittstelle der Fotobox ist nur am Kiosk und für den
Admin erreichbar, und sie verschickt nur Fotos aus dem Fotoordner.

Technik: `snapstation-airdrop.service` (Status:
`snapstation-hotspot status`, Protokoll: `journalctl -u snapstation-airdrop`),
eingeschaltet über `snapstation-hotspot`. Die WLAN-Karte wählt Admin →
Internet; ohne Wahl gilt `WIFI_IFACE=…` aus `/etc/default/snapstation-airdrop`,
sonst die erste freie Karte.

Kanal: iPhones treffen sich je nach Land auf Kanal 44 (Europa) oder 149 (z. B.
USA). Der Funk beginnt mit dem Kanal des Landes und wechselt, wenn die Suche
nach 9 Sekunden niemanden hört, auf den anderen. Der Kanal, auf dem zuletzt ein
Gerät gefunden wurde, wird gemerkt. Fest einstellen: `CELL_FREQS="5220"`.

## Automatische Updates

* **SnapStation** prüft nach dem Start und jede Nacht (ca. 4 Uhr) die
  GitHub-Releases, lädt das neue `.deb` (und das AirDrop-Paket), prüft die
  SHA-256-Prüfsummen und installiert sie. In der Admin-Oberfläche installiert **„Jetzt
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
| Drucker | CUPS, Gutenprint (Canon SELPHY, DNP, Mitsubishi …), IPP-over-USB, SELPHY auch im WLAN; [Details](../docs/kamera-drucker.md) |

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
| `/var/lib/snapstation/hotspot.json` | Gäste-WLAN / AirDrop (wird von der Admin-Oberfläche geschrieben) |
| `/var/lib/snapstation/airdrop-status.json` | Zustand des AirDrop-Funks |
| `/var/lib/snapstation/airdrop-channel` | Kanal, auf dem AirDrop zuletzt ein Gerät gefunden hat (44/149) |
| `/var/lib/snapstation/airdrop-radio.log` | Protokoll des AirDrop-Funks (für die Diagnose) |
| `/etc/default/snapstation-airdrop` | optional: `CELL_FREQS`, `WIFI_IFACE` für AirDrop (Admin → Internet hat Vorrang) |

## Selbst bauen

Benötigt Linux mit Docker (≈ 10 GB frei, 15–30 Minuten):

```bash
(cd frontend && npm ci && npm run build)
cargo build --release
os/build.sh                       # oder: os/build.sh snapstation_X.Y.Z_amd64.deb [snapstation-airdrop_X.Y.Z_amd64.deb]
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
