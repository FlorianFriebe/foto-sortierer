# Fahrplan

Jede Etappe hat ein prüfbares Ende. Ist es nicht erreicht, beginnt die nächste nicht.

| Etappe | Stand | Fertig, wenn |
|---|---|---|
| 1 Bestand aufnehmen | erledigt | alle Funktionen und Einstellungen beschrieben sind |
| 2 Design entscheiden | erledigt am 22.12.2026 | der Besitzer das Design freigegeben hat |
| 3 Bau planen | **wartet auf Freigabe** | der Besitzer den Bauplan freigegeben hat |
| 4 Bauen und erproben | offen | alle Zeilen der [Funktionsliste](funktionen.md) geprüft sind |
| 5 Veröffentlichen | offen | Version 1.0.0 zum Download bereitsteht |

Dieses Programm wird zuerst gestaltet und gebaut.

**Vor der Freigabe des Bauplans entsteht kein App-Code.**

## Etappe 2: Design

Entschieden in sechs Abstimmungsrunden mit einem bedienbaren Prototyp. Ergebnis: [design.md](design.md), dort stehen auch die Antworten auf die
offenen Fragen dieser Etappe.

## Etappe 3: Bauplan

Liegt vor: [bauplan.md](bauplan.md) mit 50 Paketen als [Issues](https://github.com/FlorianFriebe/foto-sortierer/issues). Es fehlt die Freigabe durch den Besitzer.
Mit ihr gelten auch die Entscheidungen [0006](entscheidungen/0006-oberflaeche-egui.md), [0007](entscheidungen/0007-gemeinsamer-code-im-projekt.md) und [0008](entscheidungen/0008-stand-und-ausgabe.md).

## Etappe 4: Bauen und erproben

- Paket für Paket nach dem [Bauplan](bauplan.md#7-reihenfolge), nach jeder Etappe eine Fassung zum Ausprobieren
- Erprobung mit Personen, die das Programm nicht kennen

## Etappe 5: Veröffentlichen

- Eigener Download, Update-Prüfung gegen dieses Projekt
- Der Vorgänger verweist auf die neuen Programme, weil er Updates nur im eigenen Projekt sucht
