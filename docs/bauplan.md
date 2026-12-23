# Bauplan

**Stand:** vom Besitzer freigegeben am 22.12.2026.

Der Bauplan sagt, **wie** gebaut wird. **Was** gebaut wird, steht im [Design](design.md) und in der [Funktionsliste](funktionen.md).
Die einzelnen Arbeitspakete sind [Issues](https://github.com/FlorianFriebe/foto-sortierer/issues) und unten verlinkt.

## 1. Grundsätze für den Bau

1. **Erst rechnen, dann zeichnen.** Alles, was sich ohne Fenster prüfen lässt, steckt nicht in der Oberfläche.
2. **Ein Rechenweg.** Was die Vorschau zeigt, rechnet derselbe Code wie die Datei ([0006](entscheidungen/0006-oberflaeche-egui.md)).
3. **Eine Quelle je Tatsache.** Aussehen im Design, Verhalten in der Funktionsliste, Aufbau hier, Arbeitsschritte im Issue.
4. **Nichts ist „fast fertig“.** Ein Paket ist fertig, wenn jede Abnahme als Test oder Beleg vorliegt.
5. **Originale werden nur gelesen.** Das sichert ein Test, siehe [Schutz der Originale](#schutz-der-originale).

## 2. Technik

| Aufgabe | Paket | Fassung |
|---|---|---|
| Fenster und Oberfläche | eframe, egui (wgpu, Ausweg glow) | 0.38 |
| Prüfung ohne Bildschirm | egui_kittest (wgpu, snapshot) | 0.38 |
| JPEG lesen, schreiben | zune-jpeg, jpeg-encoder | 0.5, 0.7 |
| andere Formate, verkleinern | image, fast_image_resize | 0.25, 6 |
| HEIC, AVIF | Windows (WIC) über windows | 0.101 |
| Aufnahmedaten | kamadak-exif | 0.6 |
| Text aufs Bild | parley, swash, hypher (nur Deutsch) | 0.14, 0.2, 0.1 |
| Nebenläufig rechnen | rayon, crossbeam-channel | 1, 0.5 |
| Dateien | serde, serde_json, tempfile | 1, 1, 3 |
| Datum und Uhrzeit | chrono | 0.4 |
| Dateiauswahl | rfd | 0.18 |
| Fehler, Protokoll | thiserror, tracing | 2, 0.1 |

Rust stable, Ausgabe 2024, mindestens 1.95. `Cargo.lock` liegt im Projekt. Ein neues Paket braucht eine Begründung im Pull Request.

## 3. Aufbau

```
Cargo.toml            Arbeitsbereich
crates/kern           Regeln und Rechnen, ohne Dateien, Fenster, Uhr
crates/bild           Fotos lesen, bearbeiten, Text setzen, schreiben, auswerten
crates/ablage         Stand, Einstellungen, Abgleich, Papierkorb, Zwischenspeicher
crates/system         alles, was nur Windows kann, hinter Schnittstellen
crates/oberflaeche    Farben, Bauteile, Ansichten
crates/app            Programmstart, Arbeiter, Zusammenbau
tests/fotos           kleine freie Testbilder, jedes mit Zweck im Namen
```

```mermaid
flowchart LR
  app --> oberflaeche --> bild --> kern
  app --> ablage --> bild
  ablage --> kern
  oberflaeche --> kern
  app --> system --> kern
  app --> bild
  app --> kern
```

Pfeile heißen „nutzt“. Andere Verbindungen sind verboten und werden geprüft. `oberflaeche` liest und schreibt **keine** Dateien. Sie bekommt Bilder und
Zustand und meldet Befehle.

### Der Kreislauf

```
Eingabe → Befehl → kern::anwenden(&mut Zustand, Befehl) → Vec<Auftrag> → Arbeiter → Meldung → Zustand
```

- `Befehl` beschreibt jede Handlung: `Entscheiden(Ja)`, `Rueckgaengig`, `Drehen(1)`, `WerkzeugOeffnen(Zuschnitt)` … Knopf, Taste und Geste erzeugen **denselben** Befehl.
- `anwenden` ist die einzige Stelle, die den Zustand ändert. Sie ist rein: keine Datei, keine Uhr (Zeit kommt als Wert mit).
- Die Oberfläche ruft dafür `app::arbeiter::Arbeiter::befehl` und einmal je Bild `verarbeiten` auf. Zurück kommt, was nur das Fenster tun kann, etwa Dialoge und Hinweise.
- `Auftrag` geht an die Arbeiter: `Laden`, `Vorschau`, `Abgleichen`, `StandSichern`, `Auswerten`.
- Die Oberfläche hält nur, was zum Zeichnen gehört: laufende Bewegungen, Rollstand, offene Aufklappfelder.

### Datenmodell in `kern`

```rust
struct Auswahl { id: AuswahlId, name: String, ordner: Vec<OrdnerWahl>, zeitraum: Zeitraum, sammeln: Sammeln,
    rahmen: Rahmen, volle_aufloesung: bool, ablauf: Ablauf, ziel: Option<u32>, ablage: AblageEinst,
    text: TextEinst, fotos: BTreeMap<FotoId, FotoStand>, verlauf: Vec<Schritt>, aktuell: Option<FotoId>, phase: Phase }
struct FotoStand { entscheidung: Option<Entscheidung>, zugeschnitten: bool, bearbeitung: Option<Bearbeitung>, datei: Option<String> }
struct Bearbeitung { drehung: u8, begradigen: f32, lage: Lage /* Quer, Hochkant, Ganz */, form: Option<[f32; 2]>,
    zoom: f32, mitte: [f32; 2], rand: Rand, licht: Licht, hilfslinie: Hilfslinie, notiz: String, textplatz: Option<[f32; 2]> }
struct Licht { hell: i8, kontrast: i8, waerme: i8, saettigung: i8, automatisch: bool }
enum Schritt { Entschieden { vorher: Vorher, phase: Phase }, Gruppe(Vec<Schritt>), Entfernt { .. }, OrdnerZurueck { .. }, Uebertragen { .. } }
```

`FotoId` ist der Pfad ohne Laufwerksbuchstaben plus Größe und Änderungszeit. So übersteht der Stand einen neuen Buchstaben (S59).
`AuswahlId` entsteht aus dem Zeitpunkt des Anlegens und ist zugleich der Dateiname. `bearbeitung: None` heißt: Es gilt der Vorschlag für das Foto.
Datum und Uhrzeit sind örtliche Zeiten ohne Zone (`chrono::NaiveDateTime`, ohne Uhr). Was Menschen lesen sollen, meldet `Auftrag::Hinweis`.

**Rückgängig** betrifft Entscheidungen, Entferntes, Zurückgesetztes und Übertragenes. Jeder Schritt kommt ans Ende und merkt sich, was vorher galt, auch bei neu entschiedenen Fotos.
Einzelne Regler nimmt es nicht zurück, dafür gibt es „Zurücksetzen“ (wie im Prototyp).

### Rechenwege

**Speichern:** laden (nur nötige Größe) → Ausrichtung aus EXIF → drehen → begradigen → Licht → zuschneiden oder mit Rand einpassen → verkleinern, nie vergrößern → Text → JPEG.
Aufnahmedatum und Farbprofil bleiben erhalten. Ist die Datei größer als erlaubt, sinkt zuerst die Qualität bis 60, dann die Pixelzahl.

**Licht** auf 8-Bit-sRGB, je Schritt auf 0 bis 1 begrenzt, `t = wärme/50`:

1. Wärme: R × (1 + 0,2 t), G × (1 + 0,03 t), B × (1 − 0,24 t)
2. Helligkeit: × (1 + hell/100)
3. Kontrast: (v − 0,5) × (1 + kontrast/100) + 0,5
4. Sättigung um das Grau 0,213 R + 0,715 G + 0,072 B: × (1 + sättigung/50)

„Automatisch“ wertet das Foto wie im Vorgänger aus (`imaging/adjust.rs`) und wirkt **vor** den vier Reglern.

**Text:** Wert für Wert nach [Design, Text](design.md#text). `bild::text` liefert ein Bild mit Transparenz in Anzeigegröße für die Vorschau und in Ausgabegröße für die Datei.

### Arbeiter

Ein Vorrat aus `min(Kerne − 1, 6)` Fäden, eine Warteschlange mit drei Stufen: 1 sichtbares Foto, 2 die nächsten 5 und das letzte, 3 Speichern, Vorschaubilder, Auswertung.
Überholte Aufträge werden verworfen. Meldungen wecken die Oberfläche, sonst zeichnet sie nicht. Vorschau 2048 Pixel, Vorschaubilder 360.

### Dateien

| Ort | Inhalt |
|---|---|
| `%LOCALAPPDATA%\Foto-Sortierer\einstellungen.json` | Aussehen, Bedienung, Tasten, eigene Rahmen, Formate, Stile, Vorlagen |
| `…\auswahlen\<id>.json` | eine Auswahl, dazu `<id>.vorher.json` |
| `…\zwischen\` | Vorschaubilder (höchstens 200 MB), Aufnahmedaten, Fingerabdrücke, darf jederzeit gelöscht werden |
| `…\protokoll.log` | Fehler, ohne Bildinhalte |
| `<Ziel>\Quer`, `\Hochkant` | fertige Bilder |
| `<Ziel>\.foto-sortierer.json` | Kopie des Stands und Liste der selbst geschriebenen Dateien |
| `<Ziel>\.papierkorb` | Entferntes, 14 Tage |

Jede JSON-Datei hat `"version": 1`, wird neu geschrieben und dann umbenannt. Unlesbares wird zur Seite gelegt, die vorige Fassung geladen und gemeldet.
Unbekannte Felder bleiben erhalten.

## 4. Was übernommen wird

Aus dem [Vorgänger](https://github.com/FlorianFriebe/bilderrahmen-swiper/tree/f754f94fc807a7f01a96b88020aaad1940a17a6c/src), mit Tests, umbenannt auf die Begriffe hier:

| Datei | wohin | Änderung |
|---|---|---|
| `imaging/load.rs`, `wic.rs` | bild, system | JPEG über zune-jpeg |
| `imaging/mod.rs`, `save.rs`, `tests.rs` | kern (Lage), bild (Speichern) | ±45°, freie Formate |
| `imaging/adjust.rs` | bild | neue Regler, Automatik und Horizont bleiben |
| `imaging/text.rs` | – | neu mit parley |
| `dupes.rs`, `app/burst.rs` | kern, bild | gleich |
| `daterange.rs` | kern | dazu Monat und letztes Jahr |
| `folders.rs` | ablage | natürliche Sortierung, Suche, Laufwerke |
| `history.rs`, `session.rs` | kern, ablage | neues Format, siehe [0008](entscheidungen/0008-stand-und-ausgabe.md) |
| `workers.rs` | app | Warteschlange mit Stufen |
| `update.rs`, `install.rs`, `report.rs` | system | neuer Name, neue Adresse |
| `ui/` | – | neu |

## 5. So wird geprüft

| Ebene | Was | Wo |
|---|---|---|
| Regeln | jede Zeile der [Funktionsliste](funktionen.md) mit Rechenanteil | `kern`, normale Tests |
| Bilder | Vergleich mit abgelegten Ergebnissen, höchstens 2 Stufen Abweichung je Farbwert | `bild` |
| Abläufe | ganze Wege über `Befehl`, mit echten Dateien in einem Testordner | `app` |
| Bedienung | Klick, Taste, Geste ohne Bildschirm | `oberflaeche`, egui_kittest |
| Aussehen | Maße gegen die Referenz, Bild gegen das letzte freigegebene | `oberflaeche` |
| Windows | übersetzen, alle Tests, startbare `.exe` je Pull Request | GitHub Actions |

### Referenzprüfung

Jedes Bauteil bekommt beim Zeichnen die Kennung aus der Referenz (`author_id` in AccessKit, zum Beispiel `ja`, `pop:farbe_tf`). `pruefe_zustand("text-notiz")` stellt den Zustand mit
denselben Beispielfotos her und vergleicht:

- **Lage** jedes Bauteils mit der Maßliste: höchstens 2 Punkte Abweichung, bei Breiten aus Schrift 4,
- **Farbe und Ecken** genau,
- **Text** genau,
- fehlende und überzählige Bauteile sind Fehler.

Abweichungen mit Grund stehen einzeln in `crates/oberflaeche/tests/ausnahmen.toml`, je mit einem Satz. Zusätzlich entsteht ein Bild mit Vorlage, Nachbau und Unterschied nebeneinander, am Prüflauf als „Vergleich-mit-der-Vorlage“.
Wer eine Ansicht baut, trägt sie in `nachbau` in `crates/oberflaeche/tests/referenz/main.rs` ein und streicht sie aus `offen.txt` daneben.

### Schutz der Originale

Ein gemeinsamer Test legt Fotos schreibgeschützt an, spielt alle Abläufe durch und vergleicht danach Inhalt, Namen und Zeiten. Nur `ablage::ausgabe`, `ablage::stand` und `system` dürfen
Dateien schreiben. `clippy.toml` verbietet `std::fs::remove_file`, `remove_dir_all`, `write` und `rename` überall sonst.

### Grenzen für die Geschwindigkeit

Gemessen auf dem Windows-Rechner von GitHub, dazu einmal je Etappe auf dem PC des Besitzers.

| Vorgang | höchstens |
|---|---|
| nächstes Foto nach Ja oder Nein (vorausgeladen) | 1 Bild Verzögerung |
| ein Bild zeichnen | 8 ms Rechenzeit bei 2560 × 1440 |
| Regler in Anpassen bis zum neuen Bild | 16 ms |
| 24 Megapixel lesen und zeigen | 400 ms |
| Start bis bedienbar | 1 s |
| Ordner mit 5000 Fotos auflisten | 1 s, Aufnahmedaten danach im Hintergrund |
| Arbeitsspeicher bei 5000 Fotos | 800 MB |
| Ruhezustand | 0 Bilder je Sekunde |

Der Vorgänger wird in Paket [A1](https://github.com/FlorianFriebe/foto-sortierer/issues/2) mit denselben Fotos gemessen. Ist er irgendwo schneller, gilt sein Wert. Ergebnisse: [messwerte.md](messwerte.md).

## 6. So arbeitet die KI

1. **Ein Issue, eine Sitzung, ein Pull Request.** Kein Paket ist größer als eine Sitzung. Wird es zu groß, wird es geteilt, nicht gekürzt.
2. **Zuerst lesen:** `CLAUDE.md`, das Issue, die dort genannten Abschnitte und Zustände. Mehr nicht.
3. **Tests zuerst.** Die Abnahme im Issue wird zu Tests, bevor der Code entsteht.
4. **Schnell prüfen:** `cargo test -p <paket>` beim Arbeiten, am Ende alles und `cargo check --target x86_64-pc-windows-gnu`. Damit fallen Windows-Fehler schon hier auf.
5. **Selbst ansehen.** Bei Ansichten das erzeugte Vergleichsbild öffnen und mit der Vorlage vergleichen. Erst dann den Pull Request öffnen.
6. **Nichts erfinden.** Fehlt eine Angabe, gilt der Prototyp. Fehlt sie auch dort, kommt die Frage ins Issue und das Paket wird mit der einfachsten Lösung aus vorhandenen Bauteilen fertig.
7. **Grenzen achten.** Ein Paket ändert nur die Dateien, die es nennt. Braucht es eine andere Schnittstelle, wird zuerst diese geändert, in einem eigenen kleinen Pull Request.
8. **Keine Abkürzungen:** kein `unwrap` außerhalb von Tests, kein `todo!`, kein abgeschalteter Test, keine stillen Fehler.

**Zusammenführen:** Pakete gehen in den Zweig `bau`, sobald alle Prüfungen grün sind. Nach jeder Etappe geht `bau` als ein Pull Request nach `main`, mit einer `.exe` zum Ausprobieren. Den gibt der Besitzer frei.

**Gleichzeitig arbeiten:** Pakete ohne gemeinsame Abhängigkeit können in getrennten Sitzungen laufen, sinnvoll sind höchstens drei. Dateien, die alle brauchen (`Befehl`, `Zustand`, Farben), entstehen
in Etappe A vollständig, damit sich spätere Pakete nicht in die Quere kommen.

### Fertig heißt

- [ ] jede Abnahme im Issue ist durch einen Test oder ein Bild belegt
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `python tools/links.py` sind sauber
- [ ] Referenzprüfung der genannten Zustände in Hell, Dunkel und Klein bestanden
- [ ] alles geht mit Maus **und** Tastatur, jedes Bauteil hat einen Namen für Vorleseprogramme
- [ ] die Zeilen in der [Funktionsliste](funktionen.md) sind abgehakt, `CHANGELOG.md` ergänzt

## 7. Reihenfolge

Sechs Etappen mit je einer lauffähigen Fassung am Ende. Kurzname und Link führen zum Issue mit Umfang, Abnahme und Referenz.

### A: Fundament

Alles, was rechnet, und die Bausteine der Oberfläche. Fertig, wenn alle Zustände der Referenz prüfbar sind.

| Paket | Inhalt | braucht |
|---|---|---|
| [A1](https://github.com/FlorianFriebe/foto-sortierer/issues/2) | Projekt anlegen und Vorgänger messen | – |
| [A2](https://github.com/FlorianFriebe/foto-sortierer/issues/3) | Zustand, Befehle und Rückgängig | [A1](https://github.com/FlorianFriebe/foto-sortierer/issues/2) |
| [A3](https://github.com/FlorianFriebe/foto-sortierer/issues/4) | Zuschnitt berechnen | [A1](https://github.com/FlorianFriebe/foto-sortierer/issues/2) |
| [A4](https://github.com/FlorianFriebe/foto-sortierer/issues/5) | Dateinamen, Zeitraum, Rahmen, Größe | [A1](https://github.com/FlorianFriebe/foto-sortierer/issues/2) |
| [A5](https://github.com/FlorianFriebe/foto-sortierer/issues/6) | Gesten erkennen und auf echtem Touchpad proben | [A2](https://github.com/FlorianFriebe/foto-sortierer/issues/3) |
| [A6](https://github.com/FlorianFriebe/foto-sortierer/issues/7) | Fotos lesen | [A1](https://github.com/FlorianFriebe/foto-sortierer/issues/2) |
| [A7](https://github.com/FlorianFriebe/foto-sortierer/issues/8) | Licht, Rand und fertige Bilder rechnen | [A3](https://github.com/FlorianFriebe/foto-sortierer/issues/4), [A6](https://github.com/FlorianFriebe/foto-sortierer/issues/7) |
| [A8](https://github.com/FlorianFriebe/foto-sortierer/issues/9) | Text setzen | [A7](https://github.com/FlorianFriebe/foto-sortierer/issues/8) |
| [A9](https://github.com/FlorianFriebe/foto-sortierer/issues/10) | Stand und Einstellungen sichern | [A2](https://github.com/FlorianFriebe/foto-sortierer/issues/3) |
| [A10](https://github.com/FlorianFriebe/foto-sortierer/issues/11) | Ordner durchsuchen und Vorschaubilder | [A6](https://github.com/FlorianFriebe/foto-sortierer/issues/7), [A9](https://github.com/FlorianFriebe/foto-sortierer/issues/10) |
| [A11](https://github.com/FlorianFriebe/foto-sortierer/issues/12) | Zielordner abgleichen | [A4](https://github.com/FlorianFriebe/foto-sortierer/issues/5), [A7](https://github.com/FlorianFriebe/foto-sortierer/issues/8), [A9](https://github.com/FlorianFriebe/foto-sortierer/issues/10) |
| [A12](https://github.com/FlorianFriebe/foto-sortierer/issues/13) | Arbeiter im Hintergrund | [A7](https://github.com/FlorianFriebe/foto-sortierer/issues/8), [A10](https://github.com/FlorianFriebe/foto-sortierer/issues/11), [A11](https://github.com/FlorianFriebe/foto-sortierer/issues/12) |
| [A13](https://github.com/FlorianFriebe/foto-sortierer/issues/14) | Ähnliche und doppelte Fotos finden | [A6](https://github.com/FlorianFriebe/foto-sortierer/issues/7), [A10](https://github.com/FlorianFriebe/foto-sortierer/issues/11) |
| [A14](https://github.com/FlorianFriebe/foto-sortierer/issues/15) | Fotos auswerten: Ausschnitt, Gesichter, Schärfe, Horizont, Farben | [A3](https://github.com/FlorianFriebe/foto-sortierer/issues/4), [A6](https://github.com/FlorianFriebe/foto-sortierer/issues/7) |
| [A15](https://github.com/FlorianFriebe/foto-sortierer/issues/16) | Farben, Schrift, Symbole, Bewegung | [A1](https://github.com/FlorianFriebe/foto-sortierer/issues/2) |
| [A16](https://github.com/FlorianFriebe/foto-sortierer/issues/17) | Nachbau automatisch mit der Vorlage vergleichen | [A2](https://github.com/FlorianFriebe/foto-sortierer/issues/3), [A15](https://github.com/FlorianFriebe/foto-sortierer/issues/16) |
| [A17](https://github.com/FlorianFriebe/foto-sortierer/issues/18) | Bauteile | [A15](https://github.com/FlorianFriebe/foto-sortierer/issues/16), [A16](https://github.com/FlorianFriebe/foto-sortierer/issues/17) |
| [A18](https://github.com/FlorianFriebe/foto-sortierer/issues/19) | Fenster, Schritte, Meldungen, Tasten | [A2](https://github.com/FlorianFriebe/foto-sortierer/issues/3), [A17](https://github.com/FlorianFriebe/foto-sortierer/issues/18) |

### B: Aussuchen

Ordner wählen, Ja und Nein, fertige Bilder im Zielordner. Erste Fassung zum Ausprobieren.

| Paket | Inhalt | braucht |
|---|---|---|
| [B19](https://github.com/FlorianFriebe/foto-sortierer/issues/20) | Startseite | [A9](https://github.com/FlorianFriebe/foto-sortierer/issues/10), [A12](https://github.com/FlorianFriebe/foto-sortierer/issues/13), [A18](https://github.com/FlorianFriebe/foto-sortierer/issues/19) |
| [B20](https://github.com/FlorianFriebe/foto-sortierer/issues/21) | Ordner wählen | [A10](https://github.com/FlorianFriebe/foto-sortierer/issues/11), [A18](https://github.com/FlorianFriebe/foto-sortierer/issues/19) |
| [B21](https://github.com/FlorianFriebe/foto-sortierer/issues/22) | Zeitraum wählen | [A4](https://github.com/FlorianFriebe/foto-sortierer/issues/5), [B20](https://github.com/FlorianFriebe/foto-sortierer/issues/21) |
| [B22](https://github.com/FlorianFriebe/foto-sortierer/issues/23) | Karte: Auswahl und Rahmen | [A4](https://github.com/FlorianFriebe/foto-sortierer/issues/5), [B20](https://github.com/FlorianFriebe/foto-sortierer/issues/21) |
| [B23](https://github.com/FlorianFriebe/foto-sortierer/issues/24) | Karte: Ablage und Qualität | [A4](https://github.com/FlorianFriebe/foto-sortierer/issues/5), [B20](https://github.com/FlorianFriebe/foto-sortierer/issues/21) |
| [B24](https://github.com/FlorianFriebe/foto-sortierer/issues/25) | Foto zeigen, wischen, entscheiden | [A5](https://github.com/FlorianFriebe/foto-sortierer/issues/6), [A12](https://github.com/FlorianFriebe/foto-sortierer/issues/13), [A14](https://github.com/FlorianFriebe/foto-sortierer/issues/15), [A18](https://github.com/FlorianFriebe/foto-sortierer/issues/19) |
| [B25](https://github.com/FlorianFriebe/foto-sortierer/issues/26) | Untere Leiste | [B24](https://github.com/FlorianFriebe/foto-sortierer/issues/25) |
| [B26](https://github.com/FlorianFriebe/foto-sortierer/issues/27) | Vorschauleiste | [B24](https://github.com/FlorianFriebe/foto-sortierer/issues/25) |
| [B27](https://github.com/FlorianFriebe/foto-sortierer/issues/28) | Zähler, Ordnerliste, Hinweise | [A13](https://github.com/FlorianFriebe/foto-sortierer/issues/14), [A14](https://github.com/FlorianFriebe/foto-sortierer/issues/15), [B24](https://github.com/FlorianFriebe/foto-sortierer/issues/25) |

### C: Bearbeiten

Zuschnitt, Anpassen, Text, Vollansicht.

| Paket | Inhalt | braucht |
|---|---|---|
| [C28](https://github.com/FlorianFriebe/foto-sortierer/issues/29) | Ausschnitt auf dem Foto ziehen | [A3](https://github.com/FlorianFriebe/foto-sortierer/issues/4), [B25](https://github.com/FlorianFriebe/foto-sortierer/issues/26) |
| [C29](https://github.com/FlorianFriebe/foto-sortierer/issues/30) | Leiste für den Zuschnitt | [C28](https://github.com/FlorianFriebe/foto-sortierer/issues/29) |
| [C30](https://github.com/FlorianFriebe/foto-sortierer/issues/31) | Horizont gerade richten | [A14](https://github.com/FlorianFriebe/foto-sortierer/issues/15), [C28](https://github.com/FlorianFriebe/foto-sortierer/issues/29) |
| [C31](https://github.com/FlorianFriebe/foto-sortierer/issues/32) | Anpassen | [A7](https://github.com/FlorianFriebe/foto-sortierer/issues/8), [B25](https://github.com/FlorianFriebe/foto-sortierer/issues/26) |
| [C32](https://github.com/FlorianFriebe/foto-sortierer/issues/33) | Leiste für den Text | [A8](https://github.com/FlorianFriebe/foto-sortierer/issues/9), [B25](https://github.com/FlorianFriebe/foto-sortierer/issues/26) |
| [C33](https://github.com/FlorianFriebe/foto-sortierer/issues/34) | Text auf dem Foto verschieben und umbrechen | [C32](https://github.com/FlorianFriebe/foto-sortierer/issues/33) |
| [C34](https://github.com/FlorianFriebe/foto-sortierer/issues/35) | Schriftart, Farbauswahl, Stile | [C32](https://github.com/FlorianFriebe/foto-sortierer/issues/33) |
| [C35](https://github.com/FlorianFriebe/foto-sortierer/issues/36) | Vollansicht | [B26](https://github.com/FlorianFriebe/foto-sortierer/issues/27), [C28](https://github.com/FlorianFriebe/foto-sortierer/issues/29), [C31](https://github.com/FlorianFriebe/foto-sortierer/issues/32), [C33](https://github.com/FlorianFriebe/foto-sortierer/issues/34) |

### D: Vergleichen und Ansehen

Ähnliche Fotos, Abschluss, fertige Bilder, Diashow.

| Paket | Inhalt | braucht |
|---|---|---|
| [D36](https://github.com/FlorianFriebe/foto-sortierer/issues/37) | Ähnliche Fotos vergleichen | [A13](https://github.com/FlorianFriebe/foto-sortierer/issues/14), [A14](https://github.com/FlorianFriebe/foto-sortierer/issues/15), [B27](https://github.com/FlorianFriebe/foto-sortierer/issues/28) |
| [D37](https://github.com/FlorianFriebe/foto-sortierer/issues/38) | Abschluss, letzte Kontrolle, zwei Durchgänge | [B27](https://github.com/FlorianFriebe/foto-sortierer/issues/28), [C28](https://github.com/FlorianFriebe/foto-sortierer/issues/29), [C29](https://github.com/FlorianFriebe/foto-sortierer/issues/30) |
| [D38](https://github.com/FlorianFriebe/foto-sortierer/issues/39) | Fertige Bilder ansehen | [A11](https://github.com/FlorianFriebe/foto-sortierer/issues/12), [A18](https://github.com/FlorianFriebe/foto-sortierer/issues/19), [B27](https://github.com/FlorianFriebe/foto-sortierer/issues/28) |
| [D39](https://github.com/FlorianFriebe/foto-sortierer/issues/40) | Groß ansehen und Diashow | [D38](https://github.com/FlorianFriebe/foto-sortierer/issues/39) |

### E: Rund ums Programm

Einstellungen, Tasten, Hilfe, Vorlagen, Updates, Übernahme vom Vorgänger.

| Paket | Inhalt | braucht |
|---|---|---|
| [E40](https://github.com/FlorianFriebe/foto-sortierer/issues/41) | Einstellungen: Aussehen und Bedienung | [B24](https://github.com/FlorianFriebe/foto-sortierer/issues/25), [B26](https://github.com/FlorianFriebe/foto-sortierer/issues/27), [C28](https://github.com/FlorianFriebe/foto-sortierer/issues/29), [C33](https://github.com/FlorianFriebe/foto-sortierer/issues/34), [D39](https://github.com/FlorianFriebe/foto-sortierer/issues/40) |
| [E41](https://github.com/FlorianFriebe/foto-sortierer/issues/42) | Tasten zeigen und ändern | [A18](https://github.com/FlorianFriebe/foto-sortierer/issues/19), [E40](https://github.com/FlorianFriebe/foto-sortierer/issues/41) |
| [E42](https://github.com/FlorianFriebe/foto-sortierer/issues/43) | So geht’s und Einführung | [B24](https://github.com/FlorianFriebe/foto-sortierer/issues/25), [E40](https://github.com/FlorianFriebe/foto-sortierer/issues/41) |
| [E43](https://github.com/FlorianFriebe/foto-sortierer/issues/44) | Vorlagen und Vorgaben für neue Auswahlen | [B22](https://github.com/FlorianFriebe/foto-sortierer/issues/23), [B23](https://github.com/FlorianFriebe/foto-sortierer/issues/24), [E40](https://github.com/FlorianFriebe/foto-sortierer/issues/41) |
| [E44](https://github.com/FlorianFriebe/foto-sortierer/issues/45) | Updates, Verknüpfung, Melden, Absturz | [A18](https://github.com/FlorianFriebe/foto-sortierer/issues/19), [E40](https://github.com/FlorianFriebe/foto-sortierer/issues/41) |
| [E45](https://github.com/FlorianFriebe/foto-sortierer/issues/46) | Stand aus dem Bilderrahmen-Swiper übernehmen | [A9](https://github.com/FlorianFriebe/foto-sortierer/issues/10), [B19](https://github.com/FlorianFriebe/foto-sortierer/issues/20), [C34](https://github.com/FlorianFriebe/foto-sortierer/issues/35) |

### F: Fertigstellen

Geschwindigkeit, Bedienbarkeit, Erprobung, Version 1.0.

| Paket | Inhalt | braucht |
|---|---|---|
| [F46](https://github.com/FlorianFriebe/foto-sortierer/issues/47) | Übergabe mit Foto-Collage | [B22](https://github.com/FlorianFriebe/foto-sortierer/issues/23), [D38](https://github.com/FlorianFriebe/foto-sortierer/issues/39) |
| [F47](https://github.com/FlorianFriebe/foto-sortierer/issues/48) | Geschwindigkeit sichern | [C35](https://github.com/FlorianFriebe/foto-sortierer/issues/36), [D39](https://github.com/FlorianFriebe/foto-sortierer/issues/40) |
| [F48](https://github.com/FlorianFriebe/foto-sortierer/issues/49) | Kleine und große Fenster, Vorlesen, Kontrast | [D36](https://github.com/FlorianFriebe/foto-sortierer/issues/37), [D37](https://github.com/FlorianFriebe/foto-sortierer/issues/38), [E41](https://github.com/FlorianFriebe/foto-sortierer/issues/42), [E42](https://github.com/FlorianFriebe/foto-sortierer/issues/43), [E43](https://github.com/FlorianFriebe/foto-sortierer/issues/44), [E44](https://github.com/FlorianFriebe/foto-sortierer/issues/45) |
| [F49](https://github.com/FlorianFriebe/foto-sortierer/issues/50) | Gesamtprüfung und Erprobung | [E45](https://github.com/FlorianFriebe/foto-sortierer/issues/46), [F46](https://github.com/FlorianFriebe/foto-sortierer/issues/47), [F47](https://github.com/FlorianFriebe/foto-sortierer/issues/48), [F48](https://github.com/FlorianFriebe/foto-sortierer/issues/49) |
| [F50](https://github.com/FlorianFriebe/foto-sortierer/issues/51) | Version 1.0 veröffentlichen | [F49](https://github.com/FlorianFriebe/foto-sortierer/issues/50) |

### Was gleichzeitig geht

- Nach A1 drei Bahnen: **Rechnen** (A2 bis A5), **Bild** (A6 bis A8, A13, A14) und **Oberfläche** (A15 bis A17). A9 bis A12 folgen auf die ersten beiden, A18 auf die dritte.
- In B laufen Ordner (B20 bis B23) und Aussuchen (B24 bis B27) nebeneinander.
- In C laufen Zuschnitt (C28 bis C30), Anpassen (C31) und Text (C32 bis C34) nebeneinander.

## 8. Risiken

| Risiko | Vorsorge |
|---|---|
| Echtes Touchpad verhält sich anders als der Prototyp | Paket [A5](https://github.com/FlorianFriebe/foto-sortierer/issues/6): kleines Probeprogramm zeichnet die Gesten des Besitzers auf, die Aufzeichnung wird zum Test |
| egui rechnet Rollbewegungen weich, Gesten werden ungenau | Gesten lesen die rohen `MouseWheel`-Ereignisse, nicht die geglätteten |
| Schrift läuft in egui anders als im Browser | Abweichung bis 4 Punkte erlaubt, feste Breiten in Leisten |
| Gesichtserkennung von Windows fehlt oder braucht Rechte | Paket [A14](https://github.com/FlorianFriebe/foto-sortierer/issues/15) prüft sie zuerst. Ausweg: rustface, sonst nur Hauttöne wie im Vorgänger |
| Große Ordner auf langsamen Laufwerken | Liste zuerst, alles Weitere im Hintergrund, Test mit 5000 Dateien und künstlicher Verzögerung |
| Zwei Programme schreiben denselben Stand | Sperrdatei, das zweite Fenster holt das erste nach vorn |
