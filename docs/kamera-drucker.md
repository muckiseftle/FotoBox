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
2. Moduswahlrad auf **S**. Dann stellt die Fotobox die Belichtung selbst ein. P, A und M gehen auch, mit
   Einschränkungen; Automatik, Effekte und Video nicht.
3. WLAN und Bluetooth (SnapBridge) aus.
4. Voller Akku oder Netzteil: Bei leerem Akku startet das Livebild nicht.

SnapStation stellt die Bildqualität von RAW (NEF) auf JPEG um, denn RAW-Dateien kann die Box nicht zeigen.
Eine JPEG-Einstellung bleibt, wie sie ist. Vor jedem Foto stellt eine Nikon scharf. Findet sie nichts zum
Scharfstellen, löst sie trotzdem aus. Wer immer am selben Platz fotografiert, stellt einmal scharf und schaltet
das Objektiv dann auf **M**.

### Rauschen, Unschärfe, zu dunkle Fotos

Rauschen kommt von einem hohen ISO-Wert, und den braucht die Kamera nur, wenn die Belichtungszeit zu kurz ist.
Unter **Kamera & Drucker → Bildqualität** stehen die Werte des letzten Fotos und die Einstellung dazu:

| Belichtung | Zeit | Wofür |
|------------|------|-------|
| Automatisch (Standard) | 1/200 s, bei wenig Licht 1/100 s, sonst 1/50 s | Feiern: scharf, auch wenn Gäste sich bewegen |
| Wenig Rauschen | 1/50 s | dunkle Räume, Gäste halten still |
| Viel Bewegung | 1/400 s | Tanzende, Sprünge; braucht viel Licht |
| Wie an der Kamera | unverändert | Blitzanlagen |

Die Fotobox setzt außerdem die ISO-Automatik, die Belichtungskorrektur (**Helligkeit**) und die Rauschunterdrückung,
bei A und M auch die Blende. Das Moduswahlrad lässt sich nicht per USB drehen: Steht es falsch, sagt die Seite das.
Steht die Kamera auf M mit festem ISO-Wert, ändert „Automatisch“ nichts, denn so arbeitet man mit Blitzanlagen.
Nach jedem Foto vergleicht die Box die Werte in der Datei mit den gewünschten und meldet, was die Kamera nicht
übernimmt. **Probefoto machen** zeigt ein Bild und einen Ausschnitt in voller Größe, ohne es zu speichern.

Die Kamera gilt als verbunden, bevor die Box etwas an ihr einstellt. Antwortet sie dabei nicht mehr oder stürzt der
Treiber ab, verbindet die Box sie neu, lässt die Einstellungen in Ruhe und sagt das auf der Seite. Ein Tipp auf eine
Stufe oder „Kamera neu suchen“ versucht es wieder.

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
