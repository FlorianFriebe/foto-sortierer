# Bestand: gemeinsame Teile und Trennung

Stand: [Bilderrahmen-Swiper](https://github.com/FlorianFriebe/bilderrahmen-swiper) 3.21.0, aufgenommen am 22.12.2026. Ergänzt [funktionen.md](funktionen.md) um das, was
nicht nur zu einem der beiden neuen Programme gehört.

- **P1** = [Foto-Sortierer](https://github.com/FlorianFriebe/foto-sortierer)
- **P2** = [Foto-Collage](https://github.com/FlorianFriebe/foto-collage)
- **beide** = jedes Programm braucht es selbst

Dateinamen beziehen sich auf den Ordner [`src/` des Vorgängers](https://github.com/FlorianFriebe/bilderrahmen-swiper/tree/f754f94fc807a7f01a96b88020aaad1940a17a6c/src).

## 1. Funktionen, die beide Programme brauchen

| Nr. | Funktion | So löst man sie aus | Umsetzung |
|---|---|---|---|
| G1 | Startseite mit Weitermachen | beim Start, Haus | `ui/start.rs`, `app/areas.rs`; zwei Karten entfallen, „Weitermachen“ bleibt je Programm |
| G2 | Farbthema | Zahnrad | `ui/style.rs` |
| G3 | Schriftgröße | Zahnrad; Strg + / − / 0 (in der Collage zoomt das die Fläche) | `ui/frame.rs` `zoom_ui` |
| G4 | Vollbild | F11 | `ui/frame.rs` |
| G5 | Kürzel-Übersicht | ?, F1, Zahnrad | `ui/dialogs/shortcuts.rs` |
| G6 | Tasten ändern, zwei je Aktion, Standard wiederherstellen | Kürzel-Übersicht → „Tasten ändern …“ | `app/keys.rs`, `ui/dialogs/keys.rs`; heute nur fürs Sortieren |
| G7 | Einführung, erneut zeigen | beim ersten Aussuchen, Zahnrad | `ui/dialogs/intro.rs`; heute nur fürs Sortieren |
| G8 | Verknüpfung im Startmenü und auf dem Desktop | Frage beim ersten Start, Zahnrad | `install.rs` |
| G9 | Neue Version melden, laden, prüfen, neu starten | Hinweis oben rechts, Zahnrad | `update.rs`, `system.rs` `check_update` |
| G10 | Problem melden | Zahnrad, nach Absturz | `report.rs` |
| G11 | Hinweis nach einem Absturz | beim nächsten Start | `install.rs` `take_crash`, `ui/dialogs/welcome.rs` |
| G12 | Fehlerprotokoll öffnen | Zahnrad | `system.rs` `log` |
| G13 | Einstellungen (Zahnrad) öffnen | Zahnrad, Strg+B | `ui/popups/gear.rs` |
| G14 | JPG, PNG, WebP, BMP, TIFF, GIF, HEIC und AVIF lesen. HEIC und AVIF über Windows, dafür müssen dort die Erweiterungen installiert sein. | von selbst | `imaging/load.rs`, `wic.rs` |
| G15 | Ausweichen auf OpenGL, wenn die Grafik nicht startet | von selbst | `main.rs` |

## 2. Gespeicherte Felder

`Config` in `src/app/mod.rs`. Gespeichert vom Fenster-Baukasten (eframe) in einer Datei. Hier stehen nur die Felder, die Foto-Sortierer braucht.

| Feld | nötig für | Voreinstellung | Bedeutung |
|---|---|---|---|
| `roots` | P1 | leer | hinzugefügte Ordner |
| `unchecked` | P1 | leer | abgewählte Ordner |
| `excluded` | P1 | leer | aus der Liste entfernte Ordner |
| `target` | P1 | `Bilder\Bilderrahmen` | Zielordner |
| `ratio_quer`, `ratio_hoch` | P1 | 16:9, 9:16 | Seitenverhältnisse |
| `max_mb` | P1 | 0 (unbegrenzt) | größte Datei |
| `goal` | P1 | 0 (kein Ziel) | Bilder-Ziel |
| `frame` | P1 | leer | Auflösung des Rahmens |
| `text` | P1 | aus | Text aufs Bild |
| `places` | P1 | leer | Ort je Ordner |
| `keys` | beide | leer (Standard) | geänderte Tasten |
| `intro_done`, `intro_version` | beide | nein, 0 | Einführung gesehen |
| `ui_scale` | beide | 100 % | Schriftgröße, 70 bis 180 % |
| `theme` | beide | wie Windows | auch Dunkel, Hell, Sand, Salbei, Nachtblau |
| `copy_keep_folders`, `copy_order`, `copy_remove_stale` | P1 | an, nach Datum, an | Stick |
| `sessions` | P1 | leer | Weitermachen |
| `date_filter` | P1 | keiner | Zeitraum |
| `fill_bg` | P1 | unscharf, 40 | Rand bei Ganz |
| `guide`, `guide_flip` | P1 | Drittel, normal | Hilfslinien beim Zuschnitt |
| `text_styles`, `folder_looks` | P1 | leer | eigene Stile, Stil je Ordner |
| `profiles`, `profile` | P1 | leer, 0 | Formate |
| `two_pass` | P1 | aus | zwei Durchgänge |
| `smart_crop` | P1 | an | schlauer Ausschnitt |
| `slide_secs`, `slide_trans`, `slide_shuffle`, `slide_orient`, `slide_date`, `slide_full` | P1 | 8 s, Überblenden, aus, Alle, aus, an | Diashow |
| `profile_asked` | P1 | nein | Format beim ersten Start gezeigt |
| `install_asked` | beide | nein | Frage nach Verknüpfungen beantwortet |

## 3. Tasten

Änderbar sind heute 16 Aktionen:

| Aktion | Taste | Kennung |
|---|---|---|
| Behalten | →, D | `keep` |
| Weg | ←, A | `skip` |
| Rückgängig | Rücktaste | `undo` |
| Drehen rechts, links | R, L | `rot_r`, `rot_l` |
| Quer / Hochkant | H | `orient` |
| Ganz | F | `fill` |
| Text an / aus | T | `text` |
| Serie vergleichen | S | `burst` |
| Hinein-, herauszoomen | +, − | `zoom_in`, `zoom_out` |
| Ausschnitt zurücksetzen | 0 | `reset` |
| Behaltene ansehen | G | `gallery` |
| Hilfslinien | O | `guide` |
| Begradigen | B | `straighten` |
| Automatisch verbessern | E | `enhance` |

**Fest, überall:** Strg+Z, Strg+B, Strg + / − / 0, F1 oder ?, F11, Esc.
**Fest, nur hier:** Enter (starten, Serie bestätigen), Entf (Feinschliff), Strg+A (Galerie), Leertaste und ← → (Diashow).

## 4. Code

| Dateien in `src/` | gehört zu |
|---|---|
| `main.rs`, `util.rs`, `install.rs`, `report.rs`, `update.rs`, `wic.rs`, `design_check.rs` | beide |
| `system.rs` | beide; der Stick-Abgleich darin nur P1 |
| `workers.rs` | beide; P2 braucht nur die Vorschaubilder |
| `history.rs` | P1; P2 braucht daraus den Papierkorb |
| `folders.rs` | P1; P2 braucht daraus Bildlisten und Namen |
| `session.rs`, `daterange.rs`, `dupes.rs`, `textstyle.rs` | P1 |
| `imaging/mod.rs`, `imaging/load.rs`, `imaging/tests.rs` | beide |
| `imaging/save.rs`, `imaging/adjust.rs`, `imaging/text.rs` | P1; P2 braucht `text.rs` für die Schrift im Aufhängeplan |
| `app/mod.rs`, `app/areas.rs`, `app/keys.rs`, `app/textures.rs`, `app/tests.rs` | beide, wird aufgeteilt |
| `app/library.rs`, `decide.rs`, `edit.rs`, `reedit.rs`, `burst.rs`, `media.rs`, `profiles.rs` | P1 |
| `app/wall_sort.rs`, `ui/home/banner.rs` | Übergabe |
| `ui/mod.rs`, `frame.rs`, `style.rs`, `icons.rs`, `start.rs`, `kit/` | beide |
| `ui/home/` (ohne Streifen), `ui/swipe/`, `ui/gallery.rs`, `burst.rs`, `viewer.rs`, `textstyles.rs` | P1 |
| `ui/popups/mod.rs`, `gear.rs`, `ui/dialogs/` (ohne `panels.rs`) | beide |
| `ui/popups/profile.rs`, `text.rs`, `copy.rs`, `ui/dialogs/panels.rs` | P1 |

## 5. Dateien auf dem Rechner

| Ort | Inhalt | gehört zu |
|---|---|---|
| Einstellungsdatei von eframe | alles aus Abschnitt 2 | heute gemeinsam |
| `<Zielordner>\Quer`, `\Hochkant` | fertige Bilder | P1 |
| `<Zielordner>\.bilderrahmen_status.json` | Fortschritt | P1 |
| `<Zielordner>\.papierkorb` | Entferntes, 14 Tage | P1 |
| `%LOCALAPPDATA%\Bilderrahmen-Swiper\` | Vorschaubilder, Protokoll, Sicherung, Aufnahmedaten, Fingerabdrücke | heute gemeinsam |
| `%LOCALAPPDATA%\Programs\Bilderrahmen-Swiper\` | abgelegtes Programm | heute gemeinsam |

## 6. Wo beide heute zusammenhängen

Diese Stellen müssen beim Trennen gelöst werden. P1 meint darin das Sortieren, P2 die Collage:

1. **Ein gemeinsamer Zustand:** `SwiperApp` und `Config` enthalten beides.
2. **Aussuchen für eine Collage:** Die Collage legt ein Format im Sortieren an und hält Ziel und Zuschnitt laufend gleich. Getrennte Programme brauchen dafür eine Übergabe mit Name, Zielordner, Seitenverhältnis und Anzahl.
3. **Zurück in die Collage:** Neue Bilder erkennt die Collage am Ordner. Das funktioniert auch zwischen zwei Programmen.
4. **„Schon sortiert“:** Die Collage liest die behaltenen Bilder direkt aus dem Sortieren. Getrennt müsste sie den Zielordner kennen oder die Bilder übergeben bekommen.
5. **Zuschnitt ändern:** Geht heute nur über das Sortieren. Ohne den Foto-Sortierer fehlt der Collage ein eigener Zuschnitt; der Bildausschnitt im Rahmen (C20) bleibt.
6. **Ausgabeordner:** Die Collage speichert neben dem Zielordner des Sortierens und braucht künftig einen eigenen Ort.
7. **Update und Verknüpfung:** Der Name `Bilderrahmen-Swiper.exe` und die Projektadresse sind fest eingetragen.
