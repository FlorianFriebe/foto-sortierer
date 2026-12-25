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
- Startseite: Alle Auswahlen stehen als Karten mit Fortschritt da, ein Klick macht beim selben Foto weiter. Umbenennen und aus der Liste nehmen geht über das Kartenmenü, auch rückgängig. Fehlt ein Ordner, hilft „Ordner suchen“
- Ordner wählen: hinzufügen oder aus dem Explorer ins Fenster ziehen, per Klick an- und abwählen, per Doppelklick allein starten. Halten mit der rechten Maustaste zeigt die Fotos groß
- Im Kachelmenü siehst du abgelehnte Fotos noch einmal, fängst ganz von vorn an oder nimmst den Ordner aus der Liste
- Zeitraum: alle Fotos, letztes Jahr, ein Jahr, ein Monat oder eigene Daten, auch durch Tippen und Ziehen auf den Säulen je Monat
- Auswahl und Rahmen: Name, Zielmenge, nur quer oder nur hochkant, fünf fertige Rahmen und eigene Maße zum Merken
- Ablage und Qualität: Zielordner, getrennte Ordner für Quer und Hochkant, Dateiname aus sieben Bausteinen mit Vorschau, JPEG-Qualität mit geschätzter Größe und Höchstgröße
- Ist der Zielordner voll, gesperrt oder nicht da, bleibt eine Meldung stehen. „Noch einmal“ holt fehlende Bilder nach
- Vorschauleiste unter dem Foto: rollen, zu einem Foto springen, neu entscheiden, Höhe ändern oder einklappen. Halten mit der rechten Maustaste zeigt ein Foto groß
- Zähler mit Bilderstapel und Ring zur Zielmenge, dazu eine Ordnerliste mit Fortschritt, Zielmenge und Ort
- Hinweise am Foto: fast gleiche Fotos, leicht verwackelt, schon behalten, zu klein, kein Aufnahmedatum
- Im Zielordner liegt immer nur, was gerade zur Auswahl gehört. Grenzt du sie ein, wandern die übrigen Bilder in `.papierkorb` und kommen von selbst zurück, wenn du die Fotos wieder dazunimmst
- Liegt im Zielordner ein neuerer Stand derselben Auswahl, geht es mit ihm weiter. Passen beide nicht zusammen, gilt der auf diesem PC, und der andere bleibt als Sicherung erhalten
- Zuschneiden: Ausschnitt ziehen, an den Ecken oder mit Rad, zwei Fingern und Tasten vergrößern. Doppeltippen öffnet und schließt
- Neun Formate und eigene zum Merken, „Ganz“ mit Rand in Unschärfe, Fotofarbe, Schwarz oder Weiß, Begradigen bis 45°, sieben Hilfslinien
- Horizont: eine Linie auf dem Foto zeichnen oder das Foto von allein gerade richten lassen
- Anpassen: Helligkeit, Kontrast, Wärme und Sättigung, „Automatisch“, Vergleich mit „Vorher“. Auf ähnliche Fotos oder den ganzen Ordner übertragen geht mit einem Klick, auch zurück
- Zurücksetzen bringt den vorgeschlagenen Ausschnitt wieder und lässt sich selbst zurücknehmen
- Textleiste: Datum in vier Schreibweisen, Ort je Ordner, Notiz je Foto, Hintergrund mit Farbe, Stärke und Höhe
- Text auf dem Foto frei ziehen, mit Einrasten und neun festen Plätzen. Breite, Ausrichtung und Umbruch stellst du selbst ein, die Datei bricht genauso um
- Schriftart, Größe und Farbe, auch mit Farben aus dem Foto. Stile merken, umbenennen, ausgeben und einlesen, auch aus dem Bilderrahmen-Swiper, sieben sind dabei
- Vollansicht mit V: nur das Foto, alle Gesten und Tasten gelten weiter
- Ansehen: alle fertigen Bilder je Ordner, nach Quer oder Hochkant gefiltert. Nachbearbeiten, markieren, entfernen und in einen anderen Ordner exportieren, auch über das Menü einer Ordnerkachel
- Vergleichen mit S: alle fast gleichen Fotos nebeneinander, das schärfste ist beschriftet. Groß ansehen und blättern, Zoom und Stelle bleiben dabei gleich. Du wählst, was bleibt, und ein „Rückgängig“ nimmt alles zurück
- Nach dem letzten Foto stehen Zahlen und Dauer da, und es geht weiter zu den fertigen Bildern oder in den nächsten Ordner mit offenen Fotos
- Letzte Kontrolle: „… Bilder kurz ansehen“ sammelt fertige Bilder mit angeschnittenem Gesicht, zu langem Text, ohne Datum, unscharfe und zu kleine. Der Grund steht am Bild
- „Nacheinander“: erst nur aussuchen, danach die behaltenen Bilder der Reihe nach zuschneiden. Eine Pause ist jederzeit möglich
- Fertige Bilder groß ansehen, blättern und von dort aus bearbeiten, danach ist wieder dasselbe Bild groß
- Diashow: Leertaste hält an, Pfeile blättern, Esc beendet. Der Bildschirm bleibt dabei an
- F1 oder ? zeigt alle wichtigen Tasten. Jede Handlung bekommt auf Wunsch bis zu zwei eigene, und Knöpfe und Hinweise nennen immer die, die gerade gilt
- Einführung beim allerersten Foto mit vier Handgriffen, passend zu Touchpad oder Maus. „So geht’s“ in den Einstellungen erklärt fünfzehn Handgriffe mit bewegten Szenen und zeigt die Einführung noch einmal
- Was in der Testversion noch fehlt, sagt beim Anklicken Bescheid

### Entfallen

- Eigener Abgleich mit Stick oder SD-Karte
