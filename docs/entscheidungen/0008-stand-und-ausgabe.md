# 0008: Stand als Datei je Auswahl, Ausgabe durch Abgleich

**Stand:** vorgeschlagen, gilt mit der Freigabe des [Bauplans](../bauplan.md)

## Ausgangslage

Im Vorgänger liegt der Fortschritt im Zielordner und die Einstellungen in einer Datei von eframe. Jetzt hat jede Auswahl eigene Einstellungen,
und Dateinamen können fortlaufende Nummern enthalten.

## Entscheidung

- Jede Auswahl ist eine JSON-Datei unter `%LOCALAPPDATA%\Foto-Sortierer\auswahlen`. Eine Kopie liegt als `.foto-sortierer.json` im Zielordner.
- Es gibt keinen Speichern-Knopf. Nach jeder Änderung vergleicht der **Abgleich** Soll (alle Ja-Fotos mit Bearbeitung) und Ist (Dateien, die das Programm selbst geschrieben hat) und führt nur den Unterschied aus: schreiben, umbenennen, in den Papierkorb legen.
- Nummern folgen der Aufnahmezeit. Während des Aussuchens bekommt ein neues Bild die nächste freie Nummer. Neu durchgezählt wird erst beim Verlassen von „Aussuchen“.

## Folgen

- Der Abgleich ist nach einem Absturz einfach wiederholbar.
- Fremde Dateien im Zielordner werden nie überschrieben, umbenannt oder entfernt.
- Rückgängig ändert nur den Stand, der Abgleich zieht nach.
