# Foto-Sortierer

[![Prüfung](https://github.com/FlorianFriebe/foto-sortierer/actions/workflows/pruefung.yml/badge.svg)](https://github.com/FlorianFriebe/foto-sortierer/actions/workflows/pruefung.yml)
[![Lizenz: MIT](https://img.shields.io/badge/Lizenz-MIT-blue.svg)](LICENSE)

Windows-Programm, das aus vielen Fotos die besten für einen digitalen Bilderrahmen macht: aussuchen, zuschneiden, als fertige Bilder ablegen.

> **Stand: Design fertig, Bauplan liegt vor.** Es gibt noch keinen Download und keinen App-Code. Bis dahin ist der
> [Bilderrahmen-Swiper](https://github.com/FlorianFriebe/bilderrahmen-swiper/releases/latest) die nutzbare Fassung.

## Wozu

Digitale Bilderrahmen zeigen Fotos in einem festen Format. Fotos aus Handy und Kamera passen selten: anderes
Seitenverhältnis, hochkant, zu groß, viele fast gleiche Aufnahmen. Aussuchen, Zuschneiden und Kopieren sind sonst
drei getrennte Arbeiten mit mehreren Programmen.

**Ergebnis:** Ein Ordner mit fertigen Bildern, der direkt auf den Bilderrahmen kann.

## Was es können soll

- Ordner mit Fotos durchgehen und je Foto entscheiden: Ja oder Nein
- Serien vergleichen und doppelte Fotos erkennen
- Zuschneiden, drehen, begradigen, Licht verbessern, Text aufs Bild
- Fertige Bilder ansehen, nachbearbeiten, als Diashow zeigen
- Mehrere Bilderrahmen mit eigenem Format und Zielordner
- Unterbrechen und später genau dort weitermachen

Originale werden nie verändert, und Fotos verlassen den PC nicht.

## Was nicht dazugehört

- Collagen planen und drucken: dafür gibt es [Foto-Collage](https://github.com/FlorianFriebe/foto-collage)
- Fotos verwalten, verschlagworten oder in eine Cloud laden
- Bildbearbeitung mit Ebenen, Pinseln oder Filtern

So wird das Aussuchen aussehen (Entwurf mit Beispielbildern):

![Entwurf: Aussuchen](docs/design/zustaende/aussuchen-hell.jpg)

## Woher es kommt

Der [Bilderrahmen-Swiper](https://github.com/FlorianFriebe/bilderrahmen-swiper) konnte beides, Sortieren und Collagen. Daraus werden zwei eigenständige Programme:

| Programm | Aufgabe |
|---|---|
| [Foto-Sortierer](https://github.com/FlorianFriebe/foto-sortierer) | Fotos aussuchen und für den digitalen Bilderrahmen zuschneiden |
| [Foto-Collage](https://github.com/FlorianFriebe/foto-collage) | Collagen aus gedruckten Fotos planen |

## Dokumentation

- [Produkt](docs/produkt.md): Zielgruppe, Umfang, Grundsätze
- [Fahrplan](docs/fahrplan.md): Stand und nächste Schritte
- [Design](docs/design.md): Aussehen, Verhalten, Gesten, Tasten
- [Funktionsliste](docs/funktionen.md): was das fertige Programm kann
- [Bauplan](docs/bauplan.md): Technik, Aufbau, Reihenfolge, Prüfung
- [Bestand](docs/bestand/funktionen.md): alle Funktionen und Einstellungen des Vorgängers
- [Entscheidungen](docs/entscheidungen/README.md): was warum entschieden wurde

## Mitmachen

Fehler und Wünsche gern als [Issue](https://github.com/FlorianFriebe/foto-sortierer/issues/new/choose). Wie Änderungen ablaufen, steht in
[CONTRIBUTING.md](CONTRIBUTING.md), Sicherheitslücken bitte nach [SECURITY.md](SECURITY.md) melden.

## Lizenz

[MIT](LICENSE)
