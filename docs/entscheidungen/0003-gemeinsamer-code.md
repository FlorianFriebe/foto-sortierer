# 0003: Umgang mit gemeinsamem Code

**Stand:** offen, Entscheidung in Etappe 3

## Ausgangslage

Beide Programme brauchen das Laden von Fotos, den Papierkorb, Updates, Fehlerberichte und die Bausteine der Oberfläche
(siehe [Bestand](../bestand/gemeinsam.md#4-code)).

## Möglichkeiten

| Weg | Vorteil | Nachteil |
|---|---|---|
| Gemeinsames Rust-Paket in einem dritten Projekt, eingebunden mit fester Version | eine Korrektur gilt für beide | ein Projekt mehr, Änderungen brauchen zwei Schritte |
| In beiden Projekten je eine Kopie | sofort startklar, unabhängig | Korrekturen gehen leicht in einem vergessen |

**Vorschlag:** gemeinsames Paket.
