# Messwerte

Grundlage für die [Grenzwerte im Bauplan](bauplan.md). Ist der Vorgänger irgendwo schneller, gilt sein Wert.

## Vorgänger: Bilderrahmen-Swiper 3.21.0

Gemessen am 22.12.2026 mit Commit [f754f94](https://github.com/FlorianFriebe/bilderrahmen-swiper/tree/f754f94fc807a7f01a96b88020aaad1940a17a6c), optimierter Bau.
Rechner: GitHub `windows-latest`, AMD EPYC 7763, 4 Kerne, ohne Grafikkarte. Angegeben ist die mittlere von fünf Messungen.

| Vorgang | Vorgänger | Grenzwert im Bauplan | es gilt |
|---|---|---|---|
| 24 Megapixel lesen, verkleinert auf 2048 Punkte | 176 ms | 400 ms bis zur Anzeige | 176 ms für das Lesen, 400 ms bis zur Anzeige |
| Vorschaubild mit 360 Punkten | 171 ms | – | 171 ms |
| 24 Megapixel zuschneiden und in Full HD speichern | 294 ms | – | 294 ms |
| Ordner mit 5000 Fotos auflisten | 25 ms | 1 s | 25 ms für die Dateinamen, 1 s bis zur Anzeige |
| Start, bis das Fenster auf Eingaben wartet | 2983 ms | 1 s | 1 s |

- Das Testfoto ist 6000 × 4000 groß, gezeichnet mit Körnung, 6,6 MB als JPEG.
- Alle Dateien lagen schon im Zwischenspeicher von Windows. Ein langsames Laufwerk ist nicht mitgemessen.
- Der Rechner hat keine Grafikkarte. Der Start ist deshalb auf einem normalen PC kürzer und taugt nur zum Vergleich auf demselben Rechner.

## Foto-Sortierer

| Paket | Vorgang | Wert |
|---|---|---|
| A1 | Start des leeren Fensters | 151 ms |
| A6 | 24 Megapixel lesen, verkleinert auf 2048 Punkte | 142 ms |
| A6 | Vorschaubild mit 360 Punkten | 99 ms |
| A7 | 24 Megapixel zuschneiden und in Full HD speichern | 183 ms |
| A7 | Licht auf 2048 × 1365 Punkte | 5 ms |
| A8 | Text setzen und malen in 2048 Punkten, je nach Hintergrund | 1,5 bis 9,1 ms |
| A14 | Foto auswerten, dazu Gesichter suchen | 25 ms, dazu 75 ms |

## Nachmessen

- Vorgänger: Ablauf [„Messen“](../.github/workflows/messen.yml). Er setzt [vorgaenger.rs](../tools/messen/vorgaenger.rs) in dessen Quelltext ein und ruft `cargo test --release --locked messwerte -- --nocapture` auf.
- Start: `tools/messen/start.ps1 -Programm <Datei.exe> -Titel <Fenstertitel>`, läuft auch in jeder Windows-Prüfung.
