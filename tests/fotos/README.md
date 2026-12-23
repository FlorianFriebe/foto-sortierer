# Testbilder

Alle Bilder außer `gesicht.jpg` sind gezeichnet und frei (MIT wie das Projekt). Neu erzeugen: `python tools/testfotos.py`.

Das Motiv ist ein Verlauf mit vier Ecken: oben links rot, oben rechts hellgrün, unten links blau, unten rechts weiß.
So muss **jedes** Bild `ausrichtung-1` bis `-8` nach dem Lesen aussehen.

| Datei | Zweck |
|---|---|
| `ausrichtung-*.jpg` | alle acht Ausrichtungen aus EXIF |
| `mit-datum.jpg` | Aufnahmedatum 12.07.2025, 14:30:05 |
| `ohne-datum.jpg`, `datum-unsinn.jpg` | kein oder unbrauchbares Aufnahmedatum |
| `farbprofil-p3.jpg` | gleiche Zahlen, anderes Farbprofil: muss kräftiger erscheinen |
| `grau.jpg`, `cmyk.jpg`, `progressiv.jpg` | Sonderfälle bei JPEG |
| `hochkant.jpg` | 320 × 480 ohne Ausrichtung |
| `24-megapixel.jpg` | 6000 × 4000 |
| `1x1.png`, `durchsichtig.png` | kleinstes Bild, Durchsichtigkeit |
| `bild.webp`, `bild.tiff`, `bild.bmp`, `zwei-bilder.gif` | weitere Formate, bei GIF zählt das erste Bild |
| `bild.heic`, `bild.avif` | mit Aufnahmedatum, lassen sich nur unter Windows lesen |
| `gesicht.jpg` | Porträt der Astronautin Eileen Collins, NASA, gemeinfrei, aus den Beispieldaten von scikit-image: Gesichter, Schärfe |
| `falsche-endung.png` | JPEG mit falscher Endung |
| `beschaedigt.jpg`, `leer.jpg`, `kein-bild.jpg` | müssen einen verständlichen Fehler ergeben |
