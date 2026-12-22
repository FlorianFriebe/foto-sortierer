# Mitmachen

Das Projekt ist in Planung. Am hilfreichsten sind gerade Rückmeldungen zu Umfang und Bedienung als
[Issue](https://github.com/FlorianFriebe/foto-sortierer/issues/new/choose). App-Code wird erst nach der Freigabe des Bauplans angenommen, siehe
[Fahrplan](docs/fahrplan.md).

## Ablauf einer Änderung

1. Zweig von `main` anlegen, z. B. `doku/begriffe` oder `fix/rueckgaengig`.
2. Eine Sache je Pull Request. Beschreibe, was sich für die Nutzer ändert und wie du es geprüft hast.
3. Die automatische Prüfung muss grün sein.
4. Der Besitzer gibt frei und führt zusammen.

Commits sind deutsch und sagen im ersten Satz, was sich ändert. Was Nutzer bemerken, kommt in die
[CHANGELOG.md](CHANGELOG.md) unter „Unveröffentlicht“.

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
