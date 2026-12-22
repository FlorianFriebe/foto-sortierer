# Bestand: Funktionen, Einstellungen, Aufbau

Stand: [Bilderrahmen-Swiper](https://github.com/FlorianFriebe/bilderrahmen-swiper) 3.21.0, aufgenommen am 22.12.2026 aus dem Code und der laufenden App.
Beschrieben ist, was heute da ist, nicht was kommen soll. Was beide Programme brauchen (Farben, Schrift,
Update, Hilfe …), steht in [gemeinsam.md](gemeinsam.md). Die Kennungen (S1, S2 …) dienen zum Verweisen.

Alle Dateinamen beziehen sich auf den Ordner [`src/` des Vorgängers](https://github.com/FlorianFriebe/bilderrahmen-swiper/tree/f754f94fc807a7f01a96b88020aaad1940a17a6c/src).

## 1. Ablauf

Startseite → Ordner wählen → Aussuchen (mit Bearbeiten) → Abschluss → Galerie → Stick oder SD-Karte.

## 2. Funktionen

### Ordner

| Nr. | Funktion | So löst man sie aus | Umsetzung |
|---|---|---|---|
| S1 | Ordner hinzufügen, mehrere zugleich, mit Unterordnern | Aus dem Explorer ziehen, auf die Fläche oder Kachel „Ordner hinzufügen“ klicken. Ein gezogenes Foto zählt als sein Ordner. | `app/library.rs` `add_checked`, `add_root`; `ui/home/drop.rs`, `ui/frame.rs` `handle_drops` |
| S2 | Ordner ohne Fotos ablehnen | von selbst, mit Meldung | `add_checked` |
| S3 | Ordner an- und abwählen | Klick auf die Kachel | `ui/home/tiles.rs`, `cfg.unchecked` |
| S4 | Nur diesen Ordner starten | Doppelklick auf die Kachel | `start_folder` |
| S5 | Fotos eines Ordners vorab groß ansehen | rechte Maustaste halten (ab 0,22 s), Mausrad blättert | `app/media.rs` `peek`, `ui/viewer.rs` |
| S6 | Behaltene eines Ordners exportieren | kurzer Rechtsklick oder ⋯ → „Exportieren …“ | `export_folder` |
| S7 | Aussortierte nochmal zeigen | Ordner-Menü | `history.rs` `reset_folder` |
| S8 | Ganz von vorn (Behaltene bleiben im Zielordner, bis neu entschieden ist) | Ordner-Menü | `reset_folder`, `status.frueher` |
| S9 | Ordner aus der Liste entfernen (Fotos bleiben) | Ordner-Menü | `remove_folder`, `cfg.excluded` |
| S10 | Los mit allen gewählten Ordnern | großer Knopf „Weiter: … Fotos aussuchen“, Enter | `start_session` |

### Weitermachen

| Nr. | Funktion | So löst man sie aus | Umsetzung |
|---|---|---|---|
| S11 | Pausieren, Stand merken | Haus oben links | `session.rs`, `app.pause` |
| S12 | Fortsetzen an derselben Stelle | Klick auf die Karte; auch auf der Startseite | `resume_session` |
| S13 | Umbenennen, aus dem Verlauf entfernen | Stift, Papierkorb an der Karte | `ui/home/sessions.rs` |
| S14 | Alle zeigen / weniger zeigen | Link über den Karten | `ui/home/mod.rs` |

Höchstens 8 offene Auswahlen. Gemerkt werden Ordner, Foto, Auflösung, Seitenverhältnisse, Dateigröße, Text,
Zeitraum und Zielordner. Fertige Auswahlen verschwinden von selbst.

### Aussuchen

| Nr. | Funktion | Maus | Taste | Umsetzung |
|---|---|---|---|---|
| S15 | Behalten | grüner Knopf, nach rechts wischen | → oder D | `app/decide.rs` `decide`, `commit`, `record` |
| S16 | Weg | roter Knopf, nach links wischen | ← oder A | wie S15 |
| S17 | Rückgängig, auch nach Neustart | „Zurück“ oder Knopf in der Meldung | Rücktaste, Strg+Z | `history.rs` `undo` |
| S18 | Bilderband: blättern, zu einem Foto springen | ziehen, Mausrad, Klick | – | `ui/swipe/strip.rs`, `jump_to` |
| S19 | Entschiedenes Foto ansehen und neu entscheiden | Klick im Band; die alte Entscheidung gilt, bis neu entschieden ist | – | `look_at` |
| S20 | Foto groß ansehen | rechte Maustaste auf dem Band halten | – | `peek` |
| S21 | Anderer Ordner der Auswahl | Klick auf den Ordnernamen oben | – | `folder_jump` in `ui/swipe/topbar.rs` |
| S22 | Serie vergleichen | gelber Hinweis | S | `app/burst.rs`, `ui/burst.rs` |
| S23 | Schon behaltenes Motiv zeigen | gelber Hinweis; Klick oder rechts halten zeigt es groß | – | `duplicate_of`, `dupes.rs` |
| S24 | Hinweise: schon entschieden, kein Aufnahmedatum, Foto zu klein | erscheinen von selbst | – | `note_chip` |
| S25 | Abschluss mit Zahlen, Dauer und nächstem Ordner | nach dem letzten Foto | – | `ui/home/header.rs`, `suggestion` |

- Fotos kommen nach Aufnahmedatum, bei gleicher Zeit nach Dateiname.
- Serie: höchstens 2 s Abstand, oder ähnliche Nachbarfotos mit höchstens 10 min Abstand.
- Doppelt: fast identisches Bild, oder ähnliches Bild mit gleicher Aufnahmezeit.
- „Zu klein“ heißt: weniger als drei Viertel der eingestellten Auflösung.

In der Serienansicht: Klick markiert, Enter bestätigt, Esc oder „Einzeln durchgehen“ führt zurück.

### Bearbeiten

| Nr. | Funktion | Maus | Taste | Umsetzung |
|---|---|---|---|---|
| S26 | Drehen um 90° | „Drehen“ | R, andersherum L oder Umschalt+R | `app/edit.rs` `rotate` |
| S27 | Quer oder Hochkant | „Format“ oder oben die beiden Symbole | H | `toggle_orientation` |
| S28 | Ganz: ganzes Foto mit Rand | Pfeil an „Format“ | F | `toggle_fill`; ein Hochkant-Foto wird dabei Quer |
| S29 | Ausschnitt verschieben | hellen Rahmen ziehen, auch rechte Maustaste | – | `ui/swipe/crop.rs` |
| S30 | Ausschnitt größer oder kleiner | Ecke ziehen, Mausrad, zwei Finger | + / − | `crop.rs`; Zoom 1- bis 8-fach |
| S31 | Ausschnitt zurücksetzen | Doppelklick | 0 | `reset_crop` |
| S32 | Schlauer Ausschnitt für neue Fotos | von selbst, abschaltbar | – | `imaging/mod.rs`: Kanten und Hauttöne, Bildmitte bevorzugt |
| S33 | Rand bei Ganz für dieses Foto, „Als Standard“, „Standard nehmen“ | Pfeil an „Format“ | – | `ui/dialogs/panels.rs`, `imaging/adjust.rs` |
| S34 | Begradigen mit Regler, ±15°, „Gerade“ | Pfeil an „Drehen“ | – | `panels.rs` |
| S35 | Vorschlag zum Begradigen | Knopf im Feld | B | `apply_straighten` |
| S36 | Horizont selbst ziehen | Strg halten und Linie ziehen | – | `crop.rs` |
| S37 | Automatisch verbessern | Pfeil an „Drehen“ | E | `toggle_enhance` |
| S38 | Helligkeit, Kontrast (je −50 bis 50), zurücksetzen | Pfeil an „Drehen“ | – | `panels.rs` |
| S39 | Hilfslinien wechseln, drehen und spiegeln | – | O, Umschalt+O | `ui/swipe/overlay.rs` |
| S40 | Text an oder aus | „Text“ | T | `toggle_text` |
| S41 | Ort für den Ordner, Notiz für das Foto | Pfeil an „Text“ | – | `panels.rs` `text_panel` |
| S42 | Stil-Editor | Text-Feld oder Text-Popup → „Stil bearbeiten …“ | – | `ui/textstyles.rs`, `textstyle.rs` |

### Zwei Durchgänge

| Nr. | Funktion | So löst man sie aus | Umsetzung |
|---|---|---|---|
| S43 | Schnell sortieren: nur Zurück, Weg, Behalten, Drehen | Ablauf „2 Durchgänge“ | `quick_sort` in `app/reedit.rs` |
| S44 | Feinschliff der Behaltenen | Knopf auf der Abschlussseite, dort auch „Später“ | `start_polish` |
| S45 | Im Feinschliff: weiter (speichert), zurück, herausnehmen, beenden | → / ← / Entf / Esc und Knöpfe | `swipe_keys` in `ui/frame.rs` |

### Galerie

| Nr. | Funktion | Maus | Taste | Umsetzung |
|---|---|---|---|---|
| S46 | Öffnen | grüner Zähler, Schritt 3, Fuß der Startkarte | G | `open_gallery` |
| S47 | Filter Alle, Quer, Hochkant | Segmente oben | – | `ui/gallery.rs` |
| S48 | Markieren | Strg+Klick, Umschalt+Klick für einen Bereich | Strg+A, Esc hebt auf | `gallery_sel` |
| S49 | Groß ansehen, blättern | Doppelklick; rechts halten zeigt kurz | ← →, Leertaste | `ui/viewer.rs` |
| S50 | Nachbearbeiten, Dateiname bleibt | Stift am Bild | Esc bricht ab | `start_reedit` |
| S51 | Eins, Markierte oder alle Gezeigten entfernen | Papierkorb am Bild, Knopf oben | Rückgängig wie S17 | `discard_kept`, `discard_many` |
| S52 | Exportieren in einen Ordner | Knopf oben (Markierte, sonst alle Gezeigten) | – | `export_files` |
| S53 | Diashow | Knopf ▶ | Leertaste, ← →, Esc | `start_slideshow` |
| S54 | Zielordner öffnen | Ordner-Symbol | – | `open_folder` |

### Stick und Zielordner

| Nr. | Funktion | So löst man sie aus | Umsetzung |
|---|---|---|---|
| S55 | Stick oder SD-Karte abgleichen: Neues kopieren, Vorhandenes lassen | USB-Symbol → Stick; auch auf der Abschlussseite | `system.rs` `copy_plan`, `start_copy` |
| S56 | Anderen Ordner als Ziel wählen | Popup → „Anderen Ordner wählen …“ | `ui/popups/copy.rs` |
| S57 | Platz prüfen, aufs Speichern warten, Fortschritt, Hinweis zum Auswerfen | von selbst im Popup | wie S56 |
| S58 | Im Zielordner gelöschte Bilder gelten als aussortiert | von selbst | `sync_target` |
| S59 | Neuer Laufwerksbuchstabe: Fortschritt mitnehmen | Ordner neu hinzufügen | `remap_drives` in `folders.rs` |
| S60 | Mehrere Formate mit eigenem Zielordner: anlegen, wechseln, umbenennen, entfernen | Format-Popup; Rechtsklick entfernt | `app/profiles.rs`, `ui/popups/profile.rs` |

## 3. Einstellungen

„Wo“ nennt die heutige Stelle.

### Format und Größe (Popup „Format“ in der Leiste unter dem Start-Knopf)

| Name | Auswahl | Voreinstellung | Wirkung | Feld |
|---|---|---|---|---|
| Auflösung | Keine Vorgabe; 7″ 1024×600, 8″ 1024×768, 10″ 1280×800, 10″ 1366×768, Full HD, 1920×1200, 2048×1536, 4K; eigene | Keine Vorgabe | Legt Seitenverhältnis und größte Pixelmaße fest. Kleine Fotos werden nie vergrößert. | `frame` |
| Quer | 16:9, 16:10, 4:3, 3:2, 5:4, 1:1, eigenes | 16:9 | nur bei „Keine Vorgabe“ | `ratio_quer` |
| Hochkant | 9:16, 10:16, 3:4, 2:3, 4:5, 1:1, eigenes | 9:16 | nur bei „Keine Vorgabe“ | `ratio_hoch` |
| Max. Datei | Unbegrenzt, 0,3 / 0,5 / 1 / 2 / 3 / 5 / 10 MB | Unbegrenzt | senkt erst die Qualität, dann die Größe | `max_mb` |
| Ausschnitt automatisch aufs Wichtigste legen | an, aus | an | S32 | `smart_crop` |
| Ränder füllen | Unscharfes Foto, Fotofarbe, Schwarz, Weiß | Unscharfes Foto | Standard für „Ganz“ | `fill_bg` |
| Unschärfe | 0 bis 100 | 40 | nur bei „Unscharfes Foto“ | `fill_bg` |
| Name | Text | „Format“ | Name des Formats | `profiles` |
| Bilder-Ziel | kein Ziel, 50, 100, 200, 300, 500, 1000, 2000, eigene Menge | kein Ziel | Zähler und Meldung beim Erreichen. **Steht im Zahnrad**, gilt aber je Format. | `goal` |

Je Format eigens gespeichert: Zielordner, Seitenverhältnisse, Auflösung, Dateigröße, Bilder-Ziel.
Für alle Formate gemeinsam: Rand, Unschärfe, automatischer Ausschnitt, Text.

### Durchgang (Leiste unter dem Start-Knopf)

| Name | Auswahl | Voreinstellung | Wirkung | Feld |
|---|---|---|---|---|
| Zeitraum | alle, ein Jahr (bis zu vier zur Wahl), eigener Zeitraum von/bis | alle | nur Fotos aus dieser Zeit | `date_filter` |
| Ablauf | 1 Durchgang, 2 Durchgänge | 1 Durchgang | S43 bis S45 | `two_pass` |

### Text aufs Bild (Popup „Text“, Text-Feld, Stil-Editor)

| Name | Auswahl | Voreinstellung | Wirkung | Feld |
|---|---|---|---|---|
| Text | Aus, Datum, Datum + Ort | Aus | wird fest ins gespeicherte Bild gezeichnet | `text.enabled` |
| Datumsformat | 15.07.2024, 15. Juli 2024, Juli 2024, 2024, kein Datum | 15.07.2024 | | `text.date_fmt` |
| Ort | an, aus | an | | `text.place` |
| Ort-Text | frei, je Ordner | Ordnername | gilt für alle Fotos des Ordners | `places` |
| Notiz | keine, je Bild | je Bild | | `text.note` |
| Stil | 7 mitgelieferte und eigene | Schatten | | `text.look`, `text_styles` |
| Stil nur für diesen Ordner | an, aus | aus | Ordner-Stil geht vor | `folder_looks` |

Stil-Editor:

| Name | Auswahl | „Schatten“ |
|---|---|---|
| Schrift | Modern, Klassisch, Handschrift, Plakativ | Modern |
| Großbuchstaben | an, aus | aus |
| Größe | 1,5 bis 9 % der kurzen Bildseite | 3,2 % |
| Farbe | Weiß, Creme, Gold, Hellblau, Grau, Schwarz, eigene | Weiß |
| Hintergrund | ohne, Schatten, dunkles Band, Glas | Schatten |
| Deckkraft | 20 bis 100 % | 96 % |
| Position | neun Stellen | unten links |
| Abstand zum Rand | 0 bis 10 % | wie Vorlage |

Mitgeliefert: Dezent, Schatten, Dunkles Band, Glas, Klassisch, Handschrift, Plakativ. Eigene Stile lassen sich
speichern, löschen, als `.textstil` ausgeben und einlesen.

### Zuschnitt

| Name | Auswahl | Voreinstellung | Wo | Feld |
|---|---|---|---|---|
| Hilfslinien | aus, Drittel, Goldener Schnitt, Raster, Diagonale, Goldenes Dreieck, Goldene Spirale | Drittel | **nur Taste O** | `guide` |
| Hilfslinien gedreht | vier Lagen | normal | **nur Umschalt+O** | `guide_flip` |

### Diashow (Zahnrad in der Galerie)

| Name | Auswahl | Voreinstellung | Feld |
|---|---|---|---|
| Dauer | 2 bis 60 s | 8 s | `slide_secs` |
| Übergang | Überblenden, Schieben, Keiner | Überblenden | `slide_trans` |
| Reihenfolge | der Reihe nach, zufällig | der Reihe nach | `slide_shuffle` |
| Bilder | Alle, Quer, Hochkant | Alle | `slide_orient` |
| Aufnahmedatum einblenden | an, aus | aus | `slide_date` |
| Im Vollbild | an, aus | an | `slide_full` |

### Stick (Popup am USB-Symbol)

| Name | Auswahl | Voreinstellung | Wirkung | Feld |
|---|---|---|---|---|
| Reihenfolge auf dem Rahmen | nach Datum, zufällig, nach Ordner | nach Datum | bei „zufällig“ und „nach Ordner“ steht eine vierstellige Nummer vor dem Dateinamen | `copy_order` |
| Unterordner Quer und Hochkant | an, aus | an | aus: alles in einem Ordner | `copy_keep_folders` |
| Nicht mehr behaltene Bilder vom Stick nehmen | an, aus | an | entfernt nur Dateien, die das Programm selbst dort abgelegt hat | `copy_remove_stale` |

### Zielordner (Zahnrad)

Voreinstellung `Bilder\Bilderrahmen` (`target`). Neue Formate bekommen daneben `Bilderrahmen <Name>`.

## 4. Anordnung

Kleinstes Fenster 820 × 560, beim ersten Start 1280 × 820.

**Startseite** (`ui/start.rs`, heute für beide Programme): Überschrift „Was möchtest du machen?“, darunter
zwei gleich breite Karten. Je Karte: Kurztext, drei bzw. vier Schritte, „Weitermachen“ mit Vorschaubild,
großer Knopf, Fußzeile. Zahnrad oben rechts.

**Ordner wählen** (`ui/home/`), von oben nach unten, mittig:
1. Pille: Haus · Sortieren · Schritte 1 bis 3 · grüner Zähler. Rechts das Update, falls vorhanden.
2. Überschrift, bei gesetztem Ziel eine Zeile mit dem Stand
3. „Weitermachen“ mit Karten, ein oder zwei nebeneinander
4. „Neue Auswahl“: Ordner-Kacheln in bis zu 4 Spalten, zuletzt „Ordner hinzufügen“. Ohne Ordner nur die große Ablagefläche.
5. großer Start-Knopf
6. Leiste, 680 breit: Zeitraum · Ablauf · Text · Format · Zahnrad

**Aussuchen** (`ui/swipe/`), von oben nach unten:
1. Leiste, mittig: Haus · Zahnrad · Quer/Hochkant · Schritt-Hinweis · Ordner mit Fortschritt · grüner Zähler
2. Hinweise zum Foto, je einer pro Zeile: Serie, Schon behalten, Sonstiges
3. Foto-Karte mit hellem Ausschnitt, Rest dunkel. Das Text-Feld (320 breit) schwebt links daneben.
4. Bilderband
5. Leiste unten: links „Zurück“ · Mitte „Weg“ und „Behalten“ · rechts Drehen, Format, Text, je mit kleinem Pfeil

Unter 760 Höhe werden Abstände und Band kleiner, damit das Foto groß bleibt.

**Serie** (`ui/burst.rs`): Überschrift und Hinweis, Fotos in 2 bis 4 Spalten, unten „Einzeln durchgehen“ und
der Knopf mit der Anzahl.

**Abschluss** (`ui/home/header.rs`): „Fertig mit …“, Zahlen, darunter genau ein großer Knopf (Feinschliff,
nächster Ordner oder Stick) und ein kleiner.

**Galerie** (`ui/gallery.rs`): oben links „Zurück“, Mitte Pille, rechts Ordner · USB · Diashow · Zahnrad.
Zweite Zeile: Mitte Filter, rechts Exportieren und Entfernen. Darunter Kacheln ab 260 Breite.

**Diashow** (`ui/viewer.rs`): Bild auf dunklem Grund, unten mittig Zurück · Pause · Weiter · Zähler. Die
Leiste verschwindet nach 2,5 s ohne Mausbewegung.

**Stil-Editor** (`ui/textstyles.rs`): links Stile, Mitte echte Vorschau, rechts Einstellungen, unten
Speichern, Ausgeben, Einlesen, Abbrechen und Übernehmen.

## 5. Umsetzung

**Speichern eines Fotos** (`imaging/save.rs`): laden → drehen → begradigen → Licht → zuschneiden oder ganz
einpassen → verkleinern → Text → JPEG mit Qualität 92. Ist die Datei zu groß, sinkt die Qualität bis 72,
danach die Bildgröße. Aufnahmedatum und Farbprofil bleiben erhalten.

**Dateinamen:** `JJJJ-MM-TT_HHMMSS_<Original>.jpg` in `Quer/` oder `Hochkant/`. Beim Nachbearbeiten bleibt der
Name gleich.

**Fortschritt** (`folders.rs`): `.bilderrahmen_status.json` im Zielordner, zweite Fassung unter
`%LOCALAPPDATA%\Bilderrahmen-Swiper\sicherung`. Geschrieben wird bei Änderungen etwa alle 2 s.

**Rückgängig** (`history.rs`): Stapel mit Entscheidungen, Entferntem und Zurücksetzen. Bilder wandern nach
`.papierkorb` im Zielordner und bleiben dort 14 Tage. Originale werden nie angefasst.

**Schnelles Blättern** (`workers.rs`): eigene Threads laden 5 Fotos voraus (2048 px), speichern im Hintergrund,
rechnen Vorschaubilder (360 px) und lesen Aufnahmedaten.

**Zwischenspeicher** unter `%LOCALAPPDATA%\Bilderrahmen-Swiper`: Vorschaubilder (höchstens 200 MB),
`aufnahmedaten.txt`, `fingerabdruecke.txt`.

**Tests:** Abläufe in `app/tests.rs`, Bilder in `imaging/tests.rs`, Stick in `system.rs`.

## 6. Auffälligkeiten

Gefunden im Durchgang mit Testfotos bei 1280 × 800, hell und dunkel. Mit * nur im Code gesehen.

**Kann Schaden anrichten oder überraschen**
- Text-Feld öffnen schaltet den Text für alle weiteren Bilder ein (`toggle_text_panel`).
- Serie: Enter ohne Auswahl sortiert alle Fotos der Serie aus.
- Aufräumen auf dem Stick ist von Anfang an eingeschaltet.

**Führung**
- Der Haken an einem Schritt zeigt nur, dass man weiter hinten steht, nicht dass er erledigt ist (`ui/kit/area.rs`).
- Beim Aussuchen und in der Serie fehlt die Pille mit den Schritten.
- Nach dem letzten Foto springt die Anzeige auf Schritt 1 zurück.
- Der erste Klick auf „Weiter“ öffnet das Format-Popup statt zu starten.
- Beim ersten Start unterbrechen vier Hinweise den Weg zum ersten Foto.

**Finden und Verstehen**
- Stick und Diashow haben in der Galerie nur Symbole.
- Begradigen und Licht liegen hinter einem kleinen Pfeil an „Drehen“.
- Quer/Hochkant gibt es an drei Stellen.
- Hilfslinien lassen sich nur per Taste wechseln.*
- Das Bilder-Ziel steht im Zahnrad, gehört aber zum Format.*
- „Zurück“ heißt beim Aussuchen Rückgängig, im Feinschliff und in der Galerie Zurückblättern oder Verlassen.*

**Darstellung**
- „Ordner hinzufügen“ und Texte im Stick-Popup sind abgeschnitten.
- Seite 2 der Einführung schneidet das Bilderband an.
- Symbole in Nebenknöpfen sitzen etwa 4 Punkte zu weit links.
- Der Erfolgs-Hinweis trägt ein rotes X.
- Weiße Schrift auf Grün ist schwer lesbar (Kontrast 2,28).

**In der laufenden App nicht angesehen:** Stil-Editor, Diashow, Feinschliff, sehr breite Fenster. Diese
Teile sind nur aus dem Code beschrieben.
