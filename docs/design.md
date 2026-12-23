# Design

**Stand:** vom Besitzer freigegeben am 22.12.2026 nach sechs Abstimmungsrunden („genau so bauen“).

Diese Seite legt fest, wie der Foto-Sortierer aussieht und sich verhält. Drei Quellen gehören zusammen. Widersprechen sie
sich, gilt die weiter oben stehende:

1. diese Seite,
2. die [Referenz](design/zustaende): 39 Zustände als Bild (hell, dunkel, zum Teil klein) und als Maßliste (`.json`),
3. der [Prototyp](design/prototyp), bedienbar über `design/prototyp/index.html`. Er zeigt Abläufe und Bewegung.

Der Prototyp ist eine Vorlage, kein Code zum Übernehmen. Die Referenz entsteht mit `node tools/design/referenz.js`.

## 1. Maße lesen

- Eine Einheit im Prototyp (`px`) ist ein Punkt in egui bei 100 % Schriftgröße.
- `lage` ist `[links, oben, breite, höhe]` ab der linken oberen Fensterecke.
- Die obersten 32 Punkte sind die Titelleiste von Windows. Sie wird nicht nachgebaut. Der Inhalt beginnt bei Punkt 32 der Referenz.
- `teil` ist die Kennung des Bauteils. Dieselbe Kennung trägt es im Programm, siehe [Bauplan](bauplan.md#referenzprüfung).
- Kleinstes Fenster 980 × 620, beim ersten Start 1280 × 820. Unter 1120 Breite entfallen der Ring am Zähler und kleine Zusatzzeilen.

## 2. Farben

Alle Bauteile nutzen nur diese Werte. Hell und dunkel folgen Windows, umschaltbar.

| Name | Hell | Dunkel | Wofür |
|---|---|---|---|
| grund | `#e6e6e4` | `#141414` | Fensterfläche |
| flaeche | `#fbfbfa` | `#262626` | Leisten, Karten |
| hoch | `#ecece9` | `#363636` | Knöpfe in Leisten, Felder |
| druck | `#dededa` | `#434343` | gedrückt, überfahren |
| wahl | `#ffffff` | `#575757` | gewählter Teil einer Umschaltung |
| text | `#171717` | `#f4f4f3` | Schrift |
| leise | `#5a5a57` | `#b2b2af` | Nebentext |
| akz / aufakz | `#18744a` / `#ffffff` | `#5ed197` / `#052313` | Akzent und Schrift darauf |
| aw / aufaw | `#cfeadb` / `#0c3f27` | `#1f4631` / `#c9f3db` | gewählt |
| rot / aufrot | `#b8332b` / `#ffffff` | `#ff9d93` / `#3a0805` | Nein-Zeichen |
| rw / aufrw | `#fadcd8` / `#7a1b15` | `#562824` / `#ffd9d4` | Nein-Knopf |
| warn | `#b45f06` | `#ffb648` | Hinweiszeichen |

Weitere Akzente (akz, aufakz, aw, aufaw, je hell und dunkel): Grün (Vorgabe), Blau, Violett, Kupfer, Grau, Werte in `AKZ` im Prototyp.
**„Ja“ bleibt immer grün**, gleich welcher Akzent gewählt ist.

Kanten und Schatten: `kante` ist innen oben 1 Punkt hell (`#ffffff`, dunkel `#ffffff17`) und innen unten 1 Punkt dunkel (`#0000000d`,
dunkel `#00000040`). `sch` ist `0 1 2 #00000014` und `0 10 28 -6 #0000002b`, dunkel `#00000066` und `#000000a6`.

## 3. Schrift, Ecken, Symbole

- Inter in 400, 500, 600. Grundgröße 14, Überschrift 22/600, Kartenüberschrift 20, klein 12 und 13. Zahlen gleich breit.
- Knöpfe und Felder 40 hoch mit Ecken 12, Leisten Ecken 18, Karten 22, Fotos 14 (Einstellung: 0, 14 oder 28). Beim Drücken werden Knöpfe runder und auf 96 % kleiner.
- Symbole: Phosphor in 20 Punkten, kräftige Linie. Gewähltes wird **sofort** gefüllt gezeigt, ohne Füllbewegung. Werkzeuge und Umschaltungen behalten dabei die Linie, nur ihre Fläche wechselt. Kreuz ohne Kasten.
- Tastenhinweis: 19 hoch, Ecken 6, 11/600, Grund 11 % der Schriftfarbe. Abschaltbar.
- Regler: Balken 12 hoch, in der unteren Leiste 10, in schmalen Spalten 8, mit Ecken 6, gefüllter Teil in Akzent, senkrechter Strich als Griff. Regler mit Minuswerten füllen ab der Mitte. Der Wert daneben ist ein Eingabefeld. Doppelklick setzt auf den Ausgangswert. Beim Ziehen rastet er nahe 0 ein.
- Jedes Bauteil in jedem Zustand (normal, überfahren, gedrückt, mit Tastatur gewählt, gesperrt) steht in `docs/design/teile`, erzeugt mit `node tools/design/teile.js`.

## 4. Bewegung

| Art | Dauer | Kurve |
|---|---|---|
| Foto entscheiden, nach rechts oder links | 340 ms | `cubic-bezier(.4,0,.9,.6)`, Ziel: max(420, 80 % der Breite) seitlich, 24 tiefer, 7° gedreht, ausgeblendet |
| Foto fliegt zur Auswahl (Einstellung) | 480 ms | `cubic-bezier(.4,0,.15,1)` |
| nächstes Foto erscheint | 320 ms | Feder, von 97 % |
| Foto ändert Größe oder Lage | 500 ms | Feder |
| Werkzeug öffnet sich in der Leiste | 340 ms | `cubic-bezier(.3,0,.1,1)`, wächst nach oben |
| Aufklappfeld auf, zu | 440, 140 ms | Feder, von 70 %; zu linear |
| Umschaltung gleitet | 450 ms | Feder |
| Foto fliegt zwischen Ansichten | 400 bis 600 ms | `cubic-bezier(.3,0,.1,1)` |
| Meldung | 520 ms ein, 3,2 s sichtbar, 200 ms aus | Feder |

- **Feder „Weich“** (Vorgabe): Stützstellen 0; 5 % .075; 10 % .228; 15 % .39; 20 % .537; 30 % .751; 40 % .874; 50 % .939; 60 % .971; 80 % .994; 100 % 1, Dauer × 0,95. „Ruhig“: `cubic-bezier(.2,0,0,1)` × 0,7. „Lebhaft“: Kurve `lebhaft` im Prototyp × 1. „Aus“: alles sofort.
- Wer schneller als alle 450 ms entscheidet, bekommt halb so lange Übergänge. Eine Eingabe wartet **nie** auf eine Bewegung.
- Rückgängig läuft denselben Weg zurück. Ist in Windows „Animationseffekte“ aus, gilt „Aus“.

## 5. Ansichten

### Start
Referenz `start`. Große Karte „Neue Auswahl“, darunter „Weitermachen“ mit einer Karte je offener Auswahl: Fächer aus drei Bildern, Name, Zeit, Fortschritt, Zahl der Bilder.

### Ordner
Referenz `ordner-*`. Links Ordnerkacheln und Zeitraum, rechts die Karte mit vier Reitern: Auswahl, Rahmen, Ablage, Qualität. Darunter Summe und „Aussuchen starten“ (Enter), gesperrt ohne Fotos.
- Zeitraum: Alle, Letztes Jahr, Jahr, Monat, Eigener. Die Säulen zeigen Fotos je Monat. Tippen wählt einen Monat, Ziehen mehrere.
- Der Dateiname entsteht aus Bausteinen (Datum, Uhrzeit, Originalname, Eigener Name, Nummer, Ordner, Ort), Reihenfolge durch Ziehen oder Pfeiltasten, mit Beispiel und Ordnervorschau.
- Quer und Hochkant liegen in getrennten Ordnern oder zusammen.

### Aussuchen
Referenz `aussuchen*`. Oben links Haus und Ordner, Mitte die drei Schritte, rechts Zähler, Vollansicht, Zahnrad. In der Mitte das Foto. Darunter Griff, Vorschauleiste und die untere Leiste.
- Untere Leiste, höchstens 904 breit: Rückgängig, Drehen, Quer/Hochkant · **Nein** und **Ja** · Zuschnitt, Anpassen, Text. Werkzeuge öffnen sich **in** dieser Leiste. Es gibt kein Fenster neben dem Bild.
  Höhe 70, mit Zuschnitt oder Anpassen 196, mit Text 254. Die Knöpfe bleiben dabei stehen, der alte Inhalt blendet in 140 ms aus, der neue ein. Schließen läuft denselben Weg zurück. Sind Namen ausgeschaltet, stehen sie im Hinweis beim Überfahren. Eine selbst vergebene Taste, die nicht auf den Knopf passt, fehlt dort.
- Das nächste Foto liegt dahinter, stark zurückgenommen (90 % Grundfarbe darüber, 3 weich, 35 % Sättigung), und wird beim Wischen deutlicher.
- Farbschein beim Wischen: rechts grün, links rot, am Rand höchstens 75 % Deckkraft, ab 170 Punkten Weg. Nach innen klingt er auf 30 % der Fensterbreite aus.
- Vorschauleiste schwebt ohne Kasten. Nur der Strich in der Mitte klappt sie ein oder aus. Ziehen am Strich ändert die Höhe von 30 bis 130, unter 18 klappt sie zu. Vor jedem neuen Ordner steht ein Trennstrich. Ist das aktuelle Foto aus dem Blick gescrollt, erscheint „Zum aktuellen Foto“.

### Zuschnitt
Referenz `zuschnitt-*`. Zeile 1: Umschaltung Quer/Hoch, danach Rahmen, Ganz, 16:9, 16:10, 3:2, 4:3, 5:4, 1:1, 2:1, 21:9, eigene, „Eigenes“. Zeile 2: Zoom 1 bis 8, Begradigen −45° bis 45° in Zehnteln, „Horizont zeichnen“, Horizont von allein, Hilfslinien, Zurücksetzen.
- Außerhalb des Ausschnitts 62 % schwarz, Rahmen 1,5 weiß, Ecken als Winkel 22 lang und 4 stark, Griffläche 44 × 44.
- Horizont: Linie auf dem Foto ziehen, der Winkel steht daneben. Unter 24 Punkten Länge passiert nichts. Steile Linien richten senkrecht aus.
- Beim Begradigen wird das Foto so weit vergrößert, dass keine leere Ecke entsteht: `cos r + sin r · max(a, 1/a)`.

### Anpassen
Referenz `anpassen*`. Helligkeit, Kontrast, Wärme, Sättigung (−50 bis 50). Darunter Vorher/Nachher, Automatisch, „Auf ähnliche übertragen“ (nur bei ähnlichen Fotos), „Auf ganzen Ordner“, Zurücksetzen.

### Text
Referenz `text-*`. Fünf feste Spalten. Die Höhe der Leiste bleibt in jedem Zustand gleich, Ungültiges wird blass.
1. **Inhalt:** Datum, Ort, Notiz mit Häkchen. Darunter steht immer genau **ein** Feld: Datumsformat (4), Ort (gilt für den Ordner) oder Notiz (nur dieses Foto). Klick auf ein eingeschaltetes, nicht gezeigtes Wort zeigt nur sein Feld, erst ein zweiter Klick schaltet es aus.
2. **Schrift:** Klar, Elegant, Handschrift, Schmal; Größe 50 bis 300 %; Weiß, Warm, Schwarz, eigene Farbe; „Stile“.
3. **Hintergrund:** Ohne, Schatten, Verlauf, Unschärfe, Kasten; Farbe, Stärke, Höhe.
4. **Textbox:** links, zentriert, rechts, Blocksatz; Breite 15 bis 100 %; Umbruch „An Wörtern“, „Mit Silbentrennung“, „Nur bei Enter“ (zu lange Zeilen werden kleiner).
5. **Platz:** neun Felder. Auf dem Foto lässt sich der Text frei ziehen, er rastet unter 9 Punkten an Rand und Mitte ein. Ziehen an den Seiten ändert die Breite, die andere Seite bleibt stehen.

Schriftgröße in Pixeln = Größe/100 × 4,4 % der kurzen Bildseite, Zeilenhöhe 1,3, Innenrand 3,5 % oben und unten, 4 % links und rechts. Datum und Ort stehen in einer Zeile mit „ · “, die Notiz darunter.
Die Farbauswahl zeigt zuerst Farben aus dem Foto, dann Fläche, Farbton, zuletzt genutzte Farben und den Farbwert.

### Vollansicht
Referenz `vollansicht*`. Nur das Foto, auch im Zuschnitt. Alle Gesten und Tasten gelten. Anpassen und Text zeigen ihre Leiste. Der kleine Knopf oben rechts erscheint bei Mausbewegung für 1,6 s.

### Ähnliche vergleichen
Referenz `aehnliche*`. Antippen öffnet groß, Halten ab 320 ms zeigt nur kurz. Pfeile blättern, Leertaste oder Ziffer wählt, mehrere sind möglich. Zoom und Stelle bleiben beim Blättern stehen. „Fertig“ ist gesperrt, bis mindestens eines gewählt ist.

### Ansehen
Referenz `ansehen*`. Zeilen je Ordner, Filter Alle, Quer, Hochkant. Am Bild: Bearbeiten und „Nicht mehr behalten“. Unten: Weiter aussuchen, Diashow, Ordner öffnen. Groß mit denselben Werkzeugen.

### Einstellungen
Referenz `einstellungen-*`. Links sechs Bereiche, rechts Zeilen im Raster: Text links, Bedienteil in einer festen Spalte von 296. Jede Änderung wirkt sofort.

## 6. Gesten

| Eingabe | Wirkung | Grenze |
|---|---|---|
| Foto ziehen | Ja rechts, Nein links | 110 Punkte, oder 45 Punkte bei über 0,7 Punkten je ms |
| Zwei Finger seitlich | wie Ziehen, auch im Zuschnitt | 190 Punkte, danach gesperrt, bis die Bewegung endet oder nach dem Abklingen neu ansetzt. Ein Schwung entscheidet genau ein Foto |
| Zwei Finger hoch oder runter, Mausrad | Zoom im Zuschnitt | Faktor `exp(-Δ·0,004)` |
| Zwei Finger spreizen, Strg + Mausrad | öffnet den Zuschnitt und zoomt | Faktor `exp(-Δ·0,0015)`, eingestellt nach einer Touchpad-Aufzeichnung: Windows meldet das Spreizen in Rasten zu 100 Punkten |
| Doppeltippen | öffnet oder schließt den Zuschnitt | 400 ms |
| Doppeltippen und halten | greift den Ausschnitt; außen an einer Ecke ändert es die Größe | Ecke: über 30 % aus der Mitte in beide Richtungen |
| in der Vorschauleiste wischen | blättert nur dort | eine Geste gehört 180 ms lang dem Bereich, in dem sie begann |

„Wie weit du wischen musst“ ändert die Wege: Leicht × 0,6, Normal × 1, Fest × 1,5.

## 7. Tasten

| Taste | Wirkung | Taste | Wirkung |
|---|---|---|---|
| → D | Ja | ← A | Nein |
| Rücktaste, Strg+Z | Rückgängig | V | Vollansicht |
| R, Umschalt+R | drehen rechts, links | H | Quer oder Hochkant |
| F | ganzes Foto | Z | Zuschnitt |
| X, Umschalt+X | Horizont zeichnen, von allein | + − | Zoom |
| L | Anpassen | O | Vorher oder Nachher |
| E | automatisch verbessern | 0 | zurücksetzen |
| T, 1, 2, 3 | Text, Datum, Ort, Notiz | B | Vorschauleiste |
| S | Ähnliche vergleichen | G | Ansehen |
| I, Umschalt+I | Hilfslinien wechseln, drehen | F1, ? | Tasten zeigen |
| F11 | Vollbild von Windows | Strg+Komma | Einstellungen |

Esc schließt immer nur das Oberste. In Textfeldern gelten die Tasten nicht. Gegenüber dem Vorgänger haben sich O, B und L geändert.

## 8. Antworten auf die offenen Fragen

| Frage aus Etappe 2 | Antwort |
|---|---|
| Einstellungen je Rahmen oder für alle? | Rahmen, Ablage, Name, Qualität und Ziel gehören zur Auswahl. Aussehen und Bedienung gelten für alles. |
| Was fragt der erste Start? | Nur die kurze Einführung, überspringbar. Alles andere erst, wenn es gebraucht wird. |
| Welche versteckten Funktionen werden sichtbar? | Begradigen, Licht, Hilfslinien und Diashow haben beschriftete Knöpfe. |
| Enter bei Ähnlichen ohne Auswahl? | Nichts. Der Knopf ist gesperrt und sagt „Noch keins gewählt“. |
| Aufräumen auf dem Stick? | Entfällt, die Stick-Funktion gibt es nicht mehr ([0004](entscheidungen/0004-ohne-stick.md)). |
| Welcher Schritt ist erledigt? | Der Haken erscheint nur, wenn der Schritt fertig ist: Ordner, sobald eine Auswahl läuft; Aussuchen, wenn kein Foto offen ist. |

## 9. Ergänzungen ohne eigene Vorlage

Diese Funktionen gibt es im Vorgänger oder sie wurden gewünscht, standen aber nicht im Prototyp. Sie nutzen **nur vorhandene Bauteile**.
Festgelegt beim Schreiben des Bauplans, Änderungswünsche sind bis zum jeweiligen Paket willkommen.

| Funktion | Platz und Verhalten |
|---|---|
| Menü einer Ordnerkachel | Rechtsklick oder Menütaste: Fotos ansehen, Nur diesen Ordner starten, Behaltene exportieren, Neins noch einmal zeigen, Ganz von vorn, Aus der Liste nehmen |
| Menü einer Auswahl auf der Startseite | Rechtsklick oder Menütaste: Umbenennen, Als Vorlage merken, Aus der Liste nehmen (fertige Bilder bleiben) |
| Kurz groß ansehen | rechte Maustaste halten auf Ordnerkachel, Vorschauleiste oder fertigem Bild; das Mausrad blättert |
| Rand bei „Ganz“ | im Zuschnitt steht statt „Zoom“ die Auswahl „Rand“: Unscharf, Fotofarbe, Schwarz, Weiß; bei Unscharf darin der Regler |
| Weitere Hilfslinien | kleiner Pfeil am letzten Feld der Umschaltung öffnet: Raster, Goldener Schnitt, Diagonale, Dreieck, Spirale, dazu „Drehen“. Das Feld trägt dann den gewählten Namen. |
| Schon behalten, Kein Datum, Zu klein | Hinweis an derselben Stelle wie „fast gleiche Fotos“ |
| Großbuchstaben | Schalter unten in der Schriftliste |
| Stile ausgeben, einlesen, löschen, nur für diesen Ordner | in der Liste „Stile“, je Stil über Rechtsklick, „Einlesen“ unten |
| Markieren in Ansehen | Strg+Klick, Umschalt+Klick, Strg+A. Die untere Leiste zeigt dann Anzahl, Exportieren, Entfernen, Aufheben. |
| Diashow einstellen | Einstellungen → Bedienung, Gruppe „Diashow“ |
| Schlauer Ausschnitt, Gesichter schützen | Einstellungen → Bedienung, Gruppe „Zuschneiden und Text“, beide an |
| Letzte Kontrolle | nach dem letzten Foto: Zeile „3 Bilder kurz ansehen“, öffnet Ansehen gefiltert auf Bilder mit Hinweis (Gesicht angeschnitten, unscharf, zu klein, Text zu lang, kein Datum) |
| Abschluss | dazu Dauer und nächster Ordner mit offenen Fotos |
| Vorlagen | Reiter Auswahl, unter dem Namen: Liste „Vorlage“ und „Als Vorlage merken“ |
| Einführung | vier Handgriffe aus „So geht’s“ als Karte über dem Foto, „Weiter“ und „Überspringen“ |
| Neue Version, Absturzhinweis | Meldung oben rechts auf der Startseite |
