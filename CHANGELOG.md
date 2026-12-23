# Änderungen

Aufbau nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach
[Semantic Versioning](https://semver.org/lang/de/).

## [Unveröffentlicht]

### Hinzugefügt

- Design festgelegt: 39 Zustände als Bild mit Maßen, bedienbarer Prototyp, Farben, Gesten, Tasten
- Funktionsliste und Bauplan mit 50 Paketen
- Projekt angelegt: Produktbeschreibung, Fahrplan, Entscheidungen und Bestandsaufnahme des Vorgängers
- Projektgerüst mit sechs Paketen, leeres Fenster, Testbilder, Prüfungen auf Windows und Linux
- `probe.exe`: Touchpad-Probe in fünf Schritten, legt eine Textdatei mit den Fingerbewegungen neben sich ab. Wischen und Spreizen sind danach eingestellt
- Stand und Einstellungen werden laufend gesichert, die vorige Fassung bleibt erhalten; das Programm läuft nur einmal
- Fertige Bilder: Der Zielordner folgt jeder Entscheidung, Fremdes darin bleibt unberührt. Entferntes liegt 14 Tage in `.papierkorb`
- Ordner werden mit Fortschritt durchsucht, Vorschaubilder kommen beim nächsten Mal aus einem Zwischenspeicher
- Laden und Speichern laufen im Hintergrund, die nächsten fünf Fotos liegen immer schon bereit
- Fotos lesen: JPG, PNG, WebP, BMP, TIFF, GIF, dazu HEIC und AVIF über Windows. Aufrecht, in den richtigen Farben, mit Aufnahmedatum und verständlichen Fehlern
- Fotos auswerten: Vorschlag für den Ausschnitt, der Gesichter schützt, Schärfe im Vergleich, Horizont, Farben aus dem Foto
- Fertige Bilder: Zuschnitt, Drehen und Begradigen, Licht, Rand bei „Ganz“, JPEG mit Qualität, Höchstgröße und Aufnahmedatum
- Text im Bild: Datum, Ort und Notiz in vier Schriften, mit Umbruch, Silbentrennung, Blocksatz und fünf Hintergründen
- Ähnliche Fotos werden im Hintergrund zusammengefasst, doppelte erkannt und verwackelte im Vergleich gefunden, beim nächsten Start ohne neues Rechnen
- Oberfläche: Farbtafel mit fünf Akzenten in Hell und Dunkel, Inter, Phosphor-Symbole, federnde Bewegung
- Vergleich mit der Vorlage: Jede fertige Ansicht wird Teil für Teil mit den freigegebenen Bildern abgeglichen
- Bauteile wie im Prototyp: Knöpfe, Umschaltungen, Regler, Felder, Listen, Karten, Fortschritt und Fotos, dazu eine Musterseite
- Fenster mit Kopfzeile und den drei Schritten, Meldungen mit „Rückgängig“, alle Tasten, Vollbild mit F11, gemerkte Fenstergröße; ohne passende Grafik zeichnet OpenGL
- Einstellungen öffnen sich mit ihren sechs Bereichen; das Programm lädt und sichert im Hintergrund und wählt Ordner mit dem Dialog von Windows
- Aussuchen: wischen, ziehen oder tippen für Ja und Nein, das nächste Foto liegt schon dahinter, Rückgängig ohne Grenze, leiser Ton auf Wunsch
- Untere Leiste: Rückgängig, Drehen, Quer oder Hochkant, Nein, Ja und die drei Werkzeuge, mit Tastenhinweisen. Sie wächst weich nach oben, wenn du ein Werkzeug öffnest
- Ein Ordner, der auf die `.exe` gezogen wird, öffnet sich gleich zum Aussuchen; ein bekannter Ordner geht dort weiter, wo du aufgehört hast

### Entfallen

- Eigener Abgleich mit Stick oder SD-Karte
