# 0006: Oberfläche mit egui, ein Rechenweg für Vorschau und Datei

**Stand:** vorgeschlagen, gilt mit der Freigabe des [Bauplans](../bauplan.md)

## Ausgangslage

Das Design braucht freie Formen, Bewegung und eigene Gesten. Das gespeicherte Bild muss genau so aussehen wie die Vorschau. Gebaut wird
vor allem mit KI, also müssen Abläufe und Aussehen ohne Bildschirm prüfbar sein.

## Entscheidung

1. **egui/eframe 0.38** mit wgpu, Ausweg OpenGL. Bauteile werden selbst gezeichnet, nicht aus dem Standard von egui genommen.
2. **Ein Rechenweg:** Licht, Rand, Text und Zuschnitt rechnet nur der Baustein `bild` auf dem Prozessor. Die Oberfläche zeigt sein Ergebnis als Textur und verschiebt, dreht und vergrößert sie nur. Es gibt keine zweite Fassung in Shadern.
3. **parley** setzt den Text aufs Bild (Blocksatz, Umbruch), **hypher** trennt Silben auf Deutsch.

## Geprüft am 22.12.2026

| Versuch | Ergebnis (4 Kerne, ohne Grafikkarte) |
|---|---|
| egui-Fläche ohne Bildschirm bedienen und als Bild rechnen (`egui_kittest`) | läuft, Bild in 245 ms |
| Licht und Farbe auf 2048 × 1365 | 3,5 ms, also flüssig beim Ziehen eines Reglers |
| 24 Megapixel JPEG lesen, verkleinern, schreiben | 110, 66, 120 ms (künstliches Testbild) |
| Blocksatz mit Trennstellen in parley 0.14 | richtig umbrochen, unter 1 ms. Die Trennstellen waren gesetzt, hypher ist noch nicht erprobt. |
| Prüfung für Windows aus Linux (`x86_64-pc-windows-gnu`) | Oberfläche, Bild- und Textpakete werden fehlerfrei geprüft |

Verworfen: **slint** und **iced** (kein Vorwissen aus dem Vorgänger, weniger freie Zeichnung und Prüfung ohne Bildschirm), **eigene Shader** (Vorschau und Datei könnten auseinanderlaufen).

## Folgen

- Vorschau und Datei können nicht voneinander abweichen.
- egui wird nur in eigenen Paketen aktualisiert, nie nebenbei.
