# Fahrplan

Jede Etappe hat ein prüfbares Ende. Ist es nicht erreicht, beginnt die nächste nicht.

| Etappe | Stand | Fertig, wenn |
|---|---|---|
| 1 Bestand aufnehmen | erledigt | alle Funktionen und Einstellungen beschrieben sind |
| 2 Design entscheiden | **als Nächstes** | der Besitzer das Design freigegeben hat |
| 3 Bau planen | offen | der Besitzer den Bauplan freigegeben hat |
| 4 Bauen und erproben | offen | alle Funktionen aus dem [Bestand](bestand/funktionen.md) geprüft sind |
| 5 Veröffentlichen | offen | Version 1.0.0 zum Download bereitsteht |

Dieses Programm wird zuerst gestaltet und gebaut.

**Vor der Freigabe des Designs entsteht kein App-Code.**

## Etappe 2: Design

Der Besitzer entscheidet das Design anhand des Bestands. Das Ergebnis wird `docs/design.md`. Zu klären:

- Wo stehen Einstellungen, die je Format gelten, und wo die, die für alle gelten?
- Was fragt das Programm beim ersten Start, und was erst, wenn es gebraucht wird?
- Welche heute versteckten Funktionen (Begradigen, Licht, Hilfslinien, Diashow) werden sichtbar?
- Was tut Enter in der Serie ohne Auswahl?
- Soll das Aufräumen auf dem Stick von Anfang an eingeschaltet sein?
- Wie zeigt das Programm, welcher Schritt wirklich erledigt ist?

Die bekannten Schwächen stehen im [Bestand, Abschnitt 6](bestand/funktionen.md#6-auffälligkeiten).

## Etappe 3: Bauplan

- Aufbau des Projekts und Reihenfolge der Ansichten
- Gemeinsamer Code mit [Foto-Collage](https://github.com/FlorianFriebe/foto-collage), siehe [Entscheidung 0003](entscheidungen/0003-gemeinsamer-code.md)
- Übergabe zwischen beiden Programmen
- Übernahme von Einstellungen und Stand aus dem Vorgänger
- Messwerte des Vorgängers als Grenze für die Geschwindigkeit

## Etappe 4: Bauen und erproben

- Ansicht für Ansicht, jede mit Tests für ihre Abläufe
- Erprobung mit Personen, die das Programm nicht kennen

## Etappe 5: Veröffentlichen

- Eigener Download, Update-Prüfung gegen dieses Projekt
- Der Vorgänger verweist auf die neuen Programme, weil er Updates nur im eigenen Projekt sucht
