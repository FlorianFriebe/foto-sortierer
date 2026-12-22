# Anleitung für KI-Assistenten

Windows-Programm, das aus vielen Fotos die besten für einen digitalen Bilderrahmen macht: aussuchen, zuschneiden, als fertige Bilder ablegen.

**Stand: Etappe 3.** Das Design ist freigegeben, der Bauplan noch nicht. Es gibt bewusst noch keinen App-Code. Lege keinen an, bis der
Besitzer den Bauplan freigegeben hat ([Fahrplan](docs/fahrplan.md)).

## Zuerst lesen

1. [docs/produkt.md](docs/produkt.md): Zweck, Umfang, Grundsätze, Begriffe
2. [docs/fahrplan.md](docs/fahrplan.md): Stand und offene Fragen
3. [docs/entscheidungen](docs/entscheidungen/README.md): was feststeht
4. [docs/design.md](docs/design.md): Aussehen und Verhalten, mit Referenzbildern und Maßen in `docs/design/zustaende`
5. [docs/funktionen.md](docs/funktionen.md): jede Funktion und ihr Paket
6. [docs/bauplan.md](docs/bauplan.md): Technik, Aufbau, Prüfung, Reihenfolge

Beim Bauen: das Issue des Pakets, die dort genannten Stellen und [„So arbeitet die KI“](docs/bauplan.md#6-so-arbeitet-die-ki). Was der Vorgänger kann, steht im
[Bestand](docs/bestand/funktionen.md).

Code zum Nachlesen: [Bilderrahmen-Swiper](https://github.com/FlorianFriebe/bilderrahmen-swiper/tree/f754f94fc807a7f01a96b88020aaad1940a17a6c), Schwesterprojekt: [Foto-Collage](https://github.com/FlorianFriebe/foto-collage).

## Regeln

- Mit dem Besitzer Deutsch sprechen. Doku, Commits und Texte im Programm sind deutsch, im Programm in Du-Form.
- Originale werden nie verändert. Dateien nie direkt löschen, sondern in den Papierkorb legen.
- Nicht auf `main` pushen oder zusammenführen, ohne dass der Besitzer es freigegeben hat.
- Keine Funktion aus dem Bestand weglassen oder ändern, ohne zu fragen.
- Der Bestand beschreibt den Vorgänger und wird nur bei Fehlern berichtigt. Neues gehört in Produkt, Design, Funktionsliste oder Entscheidungen.
- Genau nach Design bauen. Fehlt eine Angabe, gilt der Prototyp in `docs/design/prototyp`.
- Fragen zum Design klickbar und neutral stellen, nichts vorauswählen.

## Prüfen

`python tools/links.py` vor jedem Commit an der Doku. Sobald es eine `Cargo.toml` gibt: `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`.
