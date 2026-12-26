# Marke SnapStation

Überblick mit Beispielen: [`brand-board.html`](brand-board.html) im Browser öffnen.

**Positionierung:** Für Gastgeber, die mitfeiern wollen statt Technik zu betreuen, ist SnapStation
die Fotobox, bei der ein Tipp reicht und jedes Event aussieht wie das eigene.

## Farben

| Name | HEX | Aufgabe | Kontrast auf Dunkelkammer / Kabine |
|------|-----|---------|------------------------------------|
| Dunkelkammer | `#17131f` | Hintergrund, Text auf hellen Flächen | – |
| Kabine | `#272133` | Karten, Flächen | – |
| Fotopapier | `#f4f1f8` | Text, Fotorand | 16,3 / 13,9 |
| Blitz | `#ffd447` | die eine wichtigste Aktion | 12,8 / 10,9 |
| Vorhang | `#ff7a8a` | Löschen, Fehler | 7,3 / 6,2 |
| Nachbild | `#8fe0c8` | verbunden, erledigt | 11,9 / 10,1 |

Leiser Text `#b3aac2` (8,2 / 7,0), Rahmen von Eingabefeldern `#8a7f9e` (4,9 auf Dunkelkammer).

Die Einstellungen (`.house` in `frontend/src/style.css`) zeigen immer diese Farben. Die Bildschirme
für Gäste nehmen Akzent und Hintergrund aus dem Design des Events; Textfarbe und Kontrast rechnet
`frontend/src/theme.ts` aus.

## Schriften

| Schrift | Einsatz | Schnitte | Ersatz |
|---------|---------|----------|--------|
| Bricolage Grotesque | Überschriften, Eventnamen, Zahlen | 700, 800 | Instrument Sans, system-ui |
| Instrument Sans | Text, Knöpfe, Felder | 400–600 | system-ui, sans-serif |

Beide SIL Open Font License 1.1, Dateien und Lizenztexte in `frontend/public/fonts/`.

## Logo

Zwei Sucherecken um die Linse, zusammen ein S. Ecken in Fotopapier (auf hellem Grund Dunkelkammer),
Linse in Blitz, keine weiteren Farben. Das App-Symbol zeigt dasselbe Zeichen auf Dunkelkammer. Dateien in
`logo/`, App-Symbole erzeugt `branding/generate-icons.mjs`. Rundum mindestens eine Linsenbreite Abstand,
Bildmarke nicht kleiner als 16 px.

## Wiedererkennung

Der Countdown füllt einen Fotostreifen Bild für Bild, fertige Fotos liegen auf weißem Fotopapier.

## Bitte nicht

1. Zwei gelbe Knöpfe in einer Ansicht.
2. Das Logo umfärben oder farbig auf Fotos setzen; dafür gibt es die einfarbige Fassung.
3. Farbe als einziges Signal; immer Symbol und Text dazu.
