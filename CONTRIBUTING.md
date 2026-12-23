# Mitmachen

Das Projekt ist im Bau. Am hilfreichsten sind gerade Rückmeldungen zu Umfang und Bedienung als
[Issue](https://github.com/FlorianFriebe/foto-sortierer/issues/new/choose). Gebaut wird nach dem
[Bauplan](docs/bauplan.md).

## Ablauf einer Änderung

1. Zweig von `bau` anlegen, z. B. `doku/begriffe` oder `fix/rueckgaengig`. Auf `main` liegt nur, was der Besitzer
   freigegeben hat. Für Pakete aus dem Bauplan gilt [Gleichzeitig bauen](docs/bauplan.md#gleichzeitig-bauen).
2. Eine Sache je Pull Request. Beschreibe, was sich für die Nutzer ändert und wie du es geprüft hast.
3. Die automatische Prüfung muss grün sein.
4. Der Pull Request geht nach `bau`. Von dort nach `main` gibt der Besitzer frei.

Commits sind deutsch und sagen im ersten Satz, was sich ändert. Was Nutzer bemerken, kommt in die
[CHANGELOG.md](CHANGELOG.md) unter „Unveröffentlicht“, bei Paketen in ihren Bericht.

## Prüfen

```
python tools/links.py
```

prüft die Verweise in der Doku. Sobald es Code gibt, kommen dazu:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Regeln

- Die Grundsätze in [docs/produkt.md](docs/produkt.md) gelten immer.
- Größere Entscheidungen bekommen eine Datei in [docs/entscheidungen](docs/entscheidungen/README.md).
- Bitte keine privaten Fotos in Issues oder Tests. Nimm frei verwendbare Bilder.
