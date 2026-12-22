# 0007: Gemeinsame Bausteine liegen in diesem Projekt

**Stand:** vorgeschlagen, gilt mit der Freigabe des [Bauplans](../bauplan.md). Beantwortet [0003](0003-gemeinsamer-code.md).

## Ausgangslage

Vorgeschlagen war ein drittes Projekt für gemeinsamen Code. Solange nur ein Programm gebaut wird, kostet es Zeit und bringt nichts.

## Entscheidung

Der Foto-Sortierer besteht aus mehreren Rust-Paketen in **einem** Projekt. `kern`, `bild`, `ablage`, `system` und die Grundbausteine der Oberfläche kennen das
Aussuchen nicht näher als nötig. Foto-Collage bindet sie später über eine feste Version dieses Projekts ein.

## Folgen

- Kein drittes Projekt, eine Korrektur gilt trotzdem für beide.
- Änderungen an diesen Paketen dürfen Foto-Collage nicht überraschen: Es zählt die festgelegte Version.
