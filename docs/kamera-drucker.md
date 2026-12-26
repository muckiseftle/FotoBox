# Kamera und Drucker

Anstecken genügt: Die Fotobox bemerkt neue Geräte von selbst und zeigt sie unter **Kamera & Drucker**.
Dort steht auch, warum ein angeschlossenes Gerät nicht benutzt wird.

## Spiegelreflex- und Systemkameras

| System | Weg |
|--------|-----|
| SnapStation-OS, Linux | direkt per USB (gPhoto2), zum Beispiel Nikon D7500 |
| Windows, macOS | als Webcam: Software des Herstellers (Nikon Webcam Utility) oder HDMI-Adapter |

An der Kamera:

1. Datenkabel verwenden, reine Ladekabel gehen nicht.
2. Moduswahlrad auf **M** oder **S**, siehe unten. Automatik, Effekte und Video gehen nicht.
3. WLAN und Bluetooth (SnapBridge) aus.
4. Voller Akku oder Netzteil: Bei leerem Akku startet das Livebild nicht.

SnapStation stellt die Bildqualität von RAW (NEF) auf JPEG um, denn RAW-Dateien kann die Box nicht zeigen.
Eine JPEG-Einstellung bleibt, wie sie ist. Vor jedem Foto stellt eine Nikon scharf. Findet sie nichts zum
Scharfstellen, löst sie trotzdem aus. Wer immer am selben Platz fotografiert, stellt einmal scharf und schaltet
das Objektiv dann auf **M**.

### Wer bestimmt: Kamera oder Fotobox?

| Moduswahlrad | Wer stellt ein |
|---|---|
| **M** (auch U1, U2) | **Du an der Kamera.** Die Fotobox ändert weder Zeit, Blende, ISO noch sonst eine Einstellung und hellt das Foto nicht auf. Ausnahme: Steht die Bildqualität auf RAW, stellt sie auf JPEG um. |
| **S** | Die Fotobox wählt die Zeit, die Kamera Blende und ISO. |
| P, A | Die Kamera; die Fotobox setzt nur ISO-Automatik und Helligkeit. |

Die Fotobox liest nur, wo das Rad steht, und schaltet den Modus nie selbst um. Auf M meldet sie, wenn die ISO-Automatik
der Kamera noch an ist: Dann ist der ISO-Wert nicht fest. Eigene Werte als Ausgangspunkt für ein helles Set mit dem
Nikkor 35 mm: f/1,8, 1/160 s, ISO 400.

**Schärfebereich** mit dem Nikkor DX 35 mm f/1,8, rechnerisch (Bildbreite in Klammern):

| Abstand | f/1,8 | f/2,8 | f/4 |
|---|---|---|---|
| 2 m (1,3 m) | 24 cm | 37 cm | 53 cm |
| 2,5 m (1,7 m) | 37 cm | 58 cm | 84 cm |
| 3 m (2 m) | 53 cm | 84 cm | 1,2 m |

### Rauschen, Unschärfe, zu dunkle Fotos

Rauschen kommt von einem hohen ISO-Wert, und den braucht die Kamera nur, wenn die Belichtungszeit zu kurz ist.
Unter **Kamera & Drucker → Bildqualität** stehen die Werte des letzten Fotos und die Einstellung dazu:

| Belichtung | Zeit | Wofür |
|------------|------|-------|
| Automatisch (Standard) | 1/200 s, bei wenig Licht 1/100 s, sonst 1/50 s | Feiern: scharf, auch wenn Gäste sich bewegen |
| Wenig Rauschen | 1/50 s | dunkle Räume, Gäste halten still |
| Viel Bewegung | 1/400 s | Tanzende, Sprünge; braucht viel Licht |
| Wie an der Kamera | unverändert | Blitzanlagen |

Das gilt für die Stellung S. Dort setzt die Fotobox außerdem die ISO-Automatik, die Belichtungskorrektur (**Helligkeit**)
und die Rauschunterdrückung; die Blende wählt die Kamera.

**Dunkle Gesichter aufhellen:** Eine Kamera misst die ganze Szene. Vor einem hellen Hintergrund macht sie die Gäste
deshalb zu dunkel. Die Box sucht im fertigen Foto die Gesichter (ohne Internet, es wird nichts über sie gespeichert),
hellt das Foto passend auf und gibt der Kamera für das nächste die fehlende Helligkeit als Belichtungskorrektur mit. Endet die
ISO-Automatik zu früh, belichtet sie länger und sagt, wo man die Grenze an der Kamera erhöht. Mit ausgetauschtem
Hintergrund (Greenscreen) lernt nur die Kamera, das Foto selbst bleibt unverändert.

**Abzüge:** Der Treiber reicht die Farben unverändert an den Drucker weiter, und der bringt sie dunkler und bläulicher aufs
Papier. Gemessen an einem CP1300 (Abzug neben dem Bildschirm) fehlen von dunkel bis hell rund vier Drittelstufen. Die Box
gleicht das nur für den Druck aus: **Helligkeit der Abzüge** (Standard +4) und **Wärme der Abzüge** (Standard +2).
**Probeabzug drucken** bringt das letzte Foto in acht nummerierten Varianten auf ein Blatt; ein Tipp auf die Nummer übernimmt sie.

Nach jedem Foto vergleicht die Box die Werte in der Datei mit den gewünschten und meldet, was die Kamera nicht
übernimmt. **Probefoto machen** zeigt ein Bild und einen Ausschnitt in voller Größe, ohne es zu speichern.

Die Kamera gilt als verbunden, bevor die Box etwas an ihr einstellt. Antwortet sie dabei nicht mehr oder stürzt der
Treiber ab, verbindet die Box sie neu, lässt die Einstellungen in Ruhe und sagt das auf der Seite. Ein Tipp auf eine
Stufe oder „Kamera neu suchen“ versucht es wieder.

Was sonst noch Fotos verdirbt, bringt die Box vor dem ersten Foto in Ordnung (nicht auf M und nicht bei „Wie an der Kamera“):

| Einstellung an der Kamera | Folge | Die Box stellt |
|---|---|---|
| Belichtungsreihe, HDR | abwechselnd zu dunkle und zu helle Fotos | aus |
| Spiegelvorauslösung (d3) | Foto bis zu 3 s nach „Lächeln“ | aus |
| Adobe RGB | blasse Farben auf Handy und Druck | sRGB |
| Spotmessung | Helligkeit hängt am weißen Hemd | Matrixmessung |
| ein festes Fokusfeld | scharf ist die Wand zwischen zwei Leuten | automatische Messfeldwahl (sucht Gesichter) |

Nur melden kann sie den Ring für die Aufnahmebetriebsart (Selbstauslöser, Mup, Fernauslöser), einen ausgeschalteten
Autofokus und den Akku. Ab 20 % steht der Akkustand auch auf dem Gäste-Bildschirm.

Ein Foto darf höchstens 30 Sekunden dauern, dann bekommt der Gast eine Meldung. Hängt der Treiber zwei Minuten,
startet sich der Dienst neu; der Treiber selbst würde bis zu 1000 Sekunden warten.

### Lange Feiern

- **Strom:** Das Livebild leert den Akku in wenigen Stunden. Für die D7500 gibt es das Netzteil EH-5 mit dem
  Akkufacheinsatz EP-5B. Nachbauten („Dummy-Akku“) melden der Kamera einen sinkenden Akkustand, bei etwa 1 % geht
  das Livebild aus. Dann das Netzteil kurz aus- und einstecken.
- **10 Minuten:** So lange läuft das Livebild einer Nikon am Stück (c4 „Ausschaltzeit des Monitors“ → „Live-View“).
  Danach startet die Box es neu, jedes Foto setzt die Zeit zurück.
- **Wärme:** Während der Diashow ruht das Livebild.
- **Speicherkarte:** nicht nötig, solange im Systemmenü die „Auslösesperre“ auf „Aus“ steht (Werkseinstellung).

Quellen: [Messungen an einer D7500](https://github.com/deniswsrosa/nikon-remote/blob/main/docs/d7500-ptp-notes.md),
[Nikon-Handbuch](https://onlinemanual.nikonimglib.com/d7500/de/).

Fällt die Kamera aus, wartet die Box 8 Sekunden und nimmt dann eine Webcam, falls es eine gibt. Sobald die Kamera
zurück ist, übernimmt sie wieder.

## Canon SELPHY CP1300

- **USB:** einschalten und anstecken. Die Box richtet den Drucker mit dem Gutenprint-Treiber ein: Postkarte
  (10 × 15 cm), randlos, Farben für Fotos.
- **WLAN:** Drucker und Box müssen im selben Netz sein. Unter *Kamera & Drucker* auf **Drucker neu suchen** tippen.

Genauso gehen CP820, CP910, CP1000 und CP1200. Das Hilfsprogramm `ipp-usb` würde diese Drucker am USB belegen,
deshalb sperrt das Paket sie dort (`/usr/share/ipp-usb/quirks/snapstation.conf`).

Der randlose Druck schneidet rundum etwa 3 % ab. Die Rahmen der Fotobox halten so viel Abstand, bei eigenen
Rahmen gehören Texte mindestens 5 % vom Rand weg.

**Störungen:** Fehlt Papier oder Farbe, sagt die Fotobox das am Bildschirm und wirft die wartenden Aufträge weg. Nach dem
Beheben einfach wieder auf **Drucken** tippen. Ein Foto wird nie von selbst ein zweites Mal gedruckt, und ein neues wartet nie
hinter einem hängengebliebenen alten. Von Hand geht das unter **Drucken → Warteschlange leeren**.

Bürodrucker im Netzwerk werden angezeigt, aber nur benutzt, wenn sie ausdrücklich ausgewählt sind.

## Fehlersuche auf der Box

```bash
gphoto2 --auto-detect                       # sieht der Treiber die Kamera?
journalctl -u snapstation | grep camera     # Meldungen der App
journalctl -u snapstation | grep status=    # Abstürze: „code=dumped“
sudo /usr/lib/snapstation-os/printer-setup  # Drucker jetzt einrichten
LC_ALL=C lpstat -v -p                       # eingerichtete Drucker
```

## Testen ohne Geräte

libgphoto2 bringt eine virtuelle Nikon D750 mit (`./configure --enable-vusb --with-camlibs=ptp2`). Mit
`LD_LIBRARY_PATH` auf diese Version und `VCAMERADIR` auf einen Ordner mit JPEGs benutzt SnapStation sie wie eine
echte Kamera. Ein Livebild kann sie nicht. `SNAP_USB_SYSFS` zeigt auf einen Ordner, der `/sys/bus/usb/devices`
nachstellt, damit lässt sich das An- und Abstecken üben.
