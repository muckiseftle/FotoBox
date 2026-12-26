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
2. Moduswahlrad auf P, S, A oder M.
3. WLAN und Bluetooth (SnapBridge) aus.
4. Voller Akku oder Netzteil: Bei leerem Akku startet das Livebild nicht.

SnapStation stellt die Bildqualität von RAW (NEF) auf JPEG um, denn RAW-Dateien kann die Box nicht zeigen.
Eine JPEG-Einstellung bleibt, wie sie ist. Vor jedem Foto stellt eine Nikon scharf. Findet sie nichts zum
Scharfstellen, löst sie trotzdem aus. Wer immer am selben Platz fotografiert, stellt einmal scharf und schaltet
das Objektiv dann auf **M**.

Fällt die Kamera aus, wartet die Box 8 Sekunden und nimmt dann eine Webcam, falls es eine gibt. Sobald die Kamera
zurück ist, übernimmt sie wieder.

## Canon SELPHY CP1300

- **USB:** einschalten und anstecken. Die Box richtet den Drucker mit dem Gutenprint-Treiber ein: Postkarte
  (10 × 15 cm), randlos, Farben für Fotos.
- **WLAN:** Drucker und Box müssen im selben Netz sein. Unter *Kamera & Drucker* auf **Drucker neu suchen** tippen.

Genauso gehen CP820, CP910, CP1000 und CP1200. Das Hilfsprogramm `ipp-usb` würde diese Drucker am USB belegen,
deshalb sperrt das Paket sie dort (`/usr/share/ipp-usb/quirks/snapstation.conf`).

Bürodrucker im Netzwerk werden angezeigt, aber nur benutzt, wenn sie ausdrücklich ausgewählt sind.

## Fehlersuche auf der Box

```bash
gphoto2 --auto-detect                       # sieht der Treiber die Kamera?
journalctl -u snapstation | grep camera     # Meldungen der App
sudo /usr/lib/snapstation-os/printer-setup  # Drucker jetzt einrichten
LC_ALL=C lpstat -v -p                       # eingerichtete Drucker
```

## Testen ohne Geräte

libgphoto2 bringt eine virtuelle Nikon D750 mit (`./configure --enable-vusb --with-camlibs=ptp2`). Mit
`LD_LIBRARY_PATH` auf diese Version und `VCAMERADIR` auf einen Ordner mit JPEGs benutzt SnapStation sie wie eine
echte Kamera. Ein Livebild kann sie nicht. `SNAP_USB_SYSFS` zeigt auf einen Ordner, der `/sys/bus/usb/devices`
nachstellt, damit lässt sich das An- und Abstecken üben.
