# 0001: Zwei Programme in zwei Projekten

**Stand:** angenommen am 22.12.2026

## Ausgangslage

Der [Bilderrahmen-Swiper](https://github.com/FlorianFriebe/bilderrahmen-swiper) kann zwei verschiedene Dinge: Fotos für einen digitalen Bilderrahmen aussuchen und
Collagen aus gedruckten Fotos planen. Beides teilt sich Startseite, Einstellungen und Zustand. Das macht das Programm schwer
verständlich und Änderungen riskant.

## Entscheidung

Es entstehen zwei eigenständige Programme mit eigenem Projekt, eigenem Download und eigener Version:
[Foto-Sortierer](https://github.com/FlorianFriebe/foto-sortierer) und [Foto-Collage](https://github.com/FlorianFriebe/foto-collage). Der Vorgänger bleibt als Archiv erreichbar.

Verworfen wurde ein gemeinsames Projekt für beide. Es hätte gemeinsamen Code einfacher gemacht, aber Downloads, Versionen
und Fehlermeldungen vermischt.

## Folgen

- Jedes Programm hat einen klaren Zweck und lässt sich allein veröffentlichen.
- Die Programme brauchen eine Übergabe, siehe [Bestand](../bestand/gemeinsam.md#6-wo-beide-heute-zusammenhängen).
- Gemeinsamer Code braucht eine eigene Lösung, siehe [0003](0003-gemeinsamer-code.md).
