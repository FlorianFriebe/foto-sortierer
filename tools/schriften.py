"""Erzeugt die Schriften der Oberfläche in crates/oberflaeche/schriften.

Aufruf: python tools/schriften.py <Ordner von Inter 4.1> <Ordner von @phosphor-icons/web 2.1.1>
Braucht fonttools. Quellen und Lizenzen, die Texte liegen danach neben den Schriften:
  Inter 4.1, SIL Open Font License 1.1: https://github.com/rsms/inter/releases/tag/v4.1
  Phosphor 2.1.1, MIT: https://www.npmjs.com/package/@phosphor-icons/web

Inter bekommt gleich breite Ziffern als Vorgabe. Inter-Medium-Ziffern enthält nur Ziffern, die
verschieden breit sind, für kurze Beschriftungen wie „16:9“. Phosphor behält nur die Zeichen, die
crates/oberflaeche/src/symbole.rs nennt. Ein neues Symbol: dort eintragen, hier neu erzeugen.
"""

import json
import re
import shutil
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

WURZEL = Path(__file__).resolve().parent.parent / "crates/oberflaeche"
ZIEL = WURZEL / "schriften"


def sparen(schrift, zeichen, merkmale):
    o = subset.Options(layout_features=merkmale, notdef_outline=True, name_IDs=[0, 1, 2, 4, 5, 6, 13, 14])
    s = subset.Subsetter(o)
    s.populate(unicodes=zeichen)
    s.subset(schrift)


def inter(quelle, schnitt):
    schrift = TTFont(quelle / f"extras/ttf/Inter-{schnitt}.ttf")
    gsub = schrift["GSUB"].table
    tausch = {}
    for merkmal in gsub.FeatureList.FeatureRecord:
        if merkmal.FeatureTag == "tnum":
            for nummer in merkmal.Feature.LookupListIndex:
                for teil in gsub.LookupList.Lookup[nummer].SubTable:
                    tausch.update(getattr(teil, "ExtSubTable", teil).mapping)
    for tabelle in schrift["cmap"].tables:
        if tabelle.isUnicode():
            for z in "0123456789":
                tabelle.cmap[ord(z)] = tausch.get(tabelle.cmap[ord(z)], tabelle.cmap[ord(z)])
    sparen(schrift, list(schrift.getBestCmap()), ["ccmp", "kern", "locl", "mark", "mkmk"])
    breiten = {schrift["hmtx"][schrift.getBestCmap()[ord(z)]][0] for z in "0123456789"}
    assert len(breiten) == 1, breiten
    schrift.save(ZIEL / f"Inter-{schnitt}.ttf")


def ziffern(quelle, schnitt):
    schrift = TTFont(quelle / f"extras/ttf/Inter-{schnitt}.ttf")
    sparen(schrift, [ord(z) for z in "0123456789:,"], ["kern"])
    schrift.save(ZIEL / f"Inter-{schnitt}-Ziffern.ttf")


def phosphor(quelle, schnitt, namen):
    ordner = quelle / "src" / schnitt.lower()
    codes = {}
    for eintrag in json.loads((ordner / "selection.json").read_text())["icons"]:
        for name in eintrag["properties"]["name"].split(","):
            codes[name.strip().removesuffix(f"-{schnitt.lower()}")] = eintrag["properties"]["code"]
    for name, code in namen.items():
        assert codes[name] == code, f"{name}: {codes[name]:x} statt {code:x}"
    schrift = TTFont(ordner / f"Phosphor-{schnitt}.ttf")
    sparen(schrift, list(namen.values()), [])
    # In der Quelle steht der linke Rand überall auf 0, egui rückt die Symbole dadurch nach links
    for name, (breite, _) in schrift["hmtx"].metrics.items():
        umriss = schrift["glyf"][name]
        umriss.recalcBounds(schrift["glyf"])  # auch xMin steht in der Quelle auf 0
        schrift["hmtx"][name] = (breite, getattr(umriss, "xMin", 0))
    schrift.save(ZIEL / f"Phosphor-{schnitt}.ttf")


def main():
    quelle_inter, quelle_phosphor = map(Path, sys.argv[1:3])
    ZIEL.mkdir(exist_ok=True)
    for schnitt in ("Regular", "Medium", "SemiBold"):
        inter(quelle_inter, schnitt)
    ziffern(quelle_inter, "Medium")
    text = (WURZEL / "src/symbole.rs").read_text(encoding="utf-8")
    namen = {n: int(c, 16) for c, n in re.findall(r"'\\u\{(\w+)\}',\s*// ([a-z-]+)", text)}
    assert namen, "keine Symbole gefunden"
    for schnitt in ("Bold", "Fill"):
        phosphor(quelle_phosphor, schnitt, namen)
    shutil.copy(quelle_inter / "LICENSE.txt", ZIEL / "Inter-Lizenz.txt")
    shutil.copy(quelle_phosphor / "LICENSE", ZIEL / "Phosphor-Lizenz.txt")


if __name__ == "__main__":
    main()
