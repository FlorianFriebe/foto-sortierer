"""Zeigt, welche Pakete frei sind, und reserviert eines.

python tools/pakete.py              Übersicht
python tools/pakete.py nehmen B19   Paket reservieren und Zweig paket/b19 anlegen
python tools/pakete.py dateien      Geänderte Dateien nennen, die nicht zum Paket des Zweigs gehören
python tools/pakete.py pruefen      Issues und Bauplan vergleichen, gemeinsame Dateien finden

Maßgeblich sind die Issues: Ein Paket ist fertig, wenn sein Issue geschlossen ist.
Haltepunkte (H1, H2, …) sind Pakete, auf die alles Weitere wartet.
"""

import fnmatch
import itertools
import json
import os
import re
import secrets
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ADRESSE = "https://api.github.com/repos/FlorianFriebe/foto-sortierer/issues?state=all&per_page=100&page={}"


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")


def git_muss(*args):
    lauf = git(*args)
    if lauf.returncode:
        sys.exit(f"git {args[0]} ist gescheitert:\n{lauf.stderr.strip()}")
    return lauf.stdout


def issues():
    alle = []
    for seite in itertools.count(1):
        anfrage = urllib.request.Request(ADRESSE.format(seite))
        if schluessel := os.environ.get("GH_TOKEN"):
            anfrage.add_header("Authorization", f"Bearer {schluessel}")
        with urllib.request.urlopen(anfrage, timeout=30) as antwort:
            teil = json.load(antwort)
        alle += teil
        if len(teil) < 100:
            return alle


def dateien(text):
    """Pfade aus dem Abschnitt „Dateien“, mit aufgelösten {a,b}."""
    abschnitt = re.search(r"^## Dateien\n+(.*?)(?=^## |^---|\Z)", text, flags=re.S | re.M)
    pfade = set()
    for pfad in re.findall(r"`([^`]+)`", abschnitt[1] if abschnitt else ""):
        klammer = re.fullmatch(r"(.*)\{(.*)\}(.*)", pfad)
        if klammer:
            pfade |= {klammer[1] + mitte + klammer[3] for mitte in klammer[2].split(",")}
        else:
            pfade.add(pfad)
    return pfade


def pakete(liste):
    ergebnis = {}
    for issue in liste:
        name = re.match(r"([A-FH]\d+) (.+)", issue["title"])
        if not name or "pull_request" in issue:
            continue
        text = (issue["body"] or "").replace("\r", "")
        braucht = re.search(r"\*\*Braucht vorher:\*\*(.*)", text)
        ergebnis[issue["number"]] = {
            "kurz": name[1],
            "titel": name[2],
            "fertig": issue["state"] == "closed",
            "braucht": {int(n) for n in re.findall(r"#(\d+)", braucht[1] if braucht else "")},
            "grund": "**Bahn:** Grundstruktur" in text,
            "dateien": dateien(text),
        }
    return ergebnis


def reserviert():
    zeilen = git_muss("ls-remote", "--heads", "origin", "refs/heads/paket/*").splitlines()
    return {zeile.rsplit("/", 1)[1].upper() for zeile in zeilen}


def offen(alle, paket):
    return sorted(n for n in paket["braucht"] if n not in alle or not alle[n]["fertig"])


def uebersicht(alle):
    vergeben = reserviert()
    gruppen = {"Frei": [], "In Arbeit": [], "Grundstruktur, baut Claude im Projekt": [], "Wartet": []}
    for nummer, p in sorted(alle.items()):
        if p["fertig"]:
            continue
        zeile = f"  {p['kurz']:4} #{nummer:<3} {p['titel']}"
        fehlt = offen(alle, p)
        if p["kurz"] in vergeben:
            gruppen["In Arbeit"].append(zeile)
        elif p["grund"]:
            gruppen["Grundstruktur, baut Claude im Projekt"].append(zeile)
        elif fehlt:
            gruppen["Wartet"].append(f"{zeile} (auf {', '.join(f'#{n}' for n in fehlt)})")
        else:
            gruppen["Frei"].append(zeile)
    for name, zeilen in gruppen.items():
        print(f"{name}: {len(zeilen)}", *zeilen, "", sep="\n")
    return 0


def nehmen(alle, kurz):
    kurz = kurz.upper()
    p = next((p for p in alle.values() if p["kurz"] == kurz), None)
    if p is None:
        sys.exit(f"{kurz} gibt es nicht.")
    if p["fertig"]:
        sys.exit(f"{kurz} ist schon fertig.")
    if p["grund"]:
        sys.exit(f"{kurz} gehört zur Grundstruktur und wird von Claude im Projekt gebaut.")
    if fehlt := offen(alle, p):
        sys.exit(f"{kurz} wartet noch auf {', '.join(f'#{n}' for n in fehlt)}.")
    if kurz in reserviert():
        sys.exit(f"{kurz} ist schon in Arbeit. Nimm ein anderes Paket.")
    if git_muss("status", "--porcelain").strip():
        sys.exit("Es gibt ungesicherte Änderungen. Sichere sie zuerst.")
    zweig = f"paket/{kurz.lower()}"
    git_muss("fetch", "origin", "bau")
    git_muss("switch", "--no-track", "-c", zweig, "origin/bau")
    # Die Kennung macht jeden Commit einmalig. Sonst wären zwei Versuche in derselben Sekunde
    # gleich, und beide kämen an.
    git_muss("commit", "--allow-empty", "-m", f"{kurz}: Paket begonnen ({secrets.token_hex(4)})")
    # leere Erwartung: nur anlegen, nie einen vorhandenen Zweig ändern
    lauf = git("push", f"--force-with-lease=refs/heads/{zweig}:", "-u", "origin", zweig)
    if lauf.returncode:
        sys.exit(f"Reservieren ist gescheitert, vielleicht war jemand schneller:\n{lauf.stderr.strip()}")
    print(f"{kurz} gehört dir, Zweig {zweig}. Der Pull Request geht nach bau.")
    return 0


def fremde(alle):
    """Was der Zweig gegenüber bau ändert, obwohl das Paket es nicht nennt."""
    zweig = git_muss("rev-parse", "--abbrev-ref", "HEAD").strip()
    kurz = zweig.removeprefix("paket/")
    p = next((p for p in alle.values() if p["kurz"] == kurz.upper()), None)
    if p is None or zweig == kurz:
        sys.exit(f"{zweig} ist kein Zweig eines Pakets.")
    git_muss("fetch", "origin", "bau")
    # mit -z, sonst schreibt git Umlaute in Pfaden um; ohne Umbenennungen, sonst fehlt der alte Name
    geaendert = git_muss("diff", "--name-only", "--no-renames", "-z", "origin/bau...HEAD").split("\0")
    eigene = re.compile(rf"docs/pakete/{kurz}\.md|crates/[^/]+/tests/(.*/)?{kurz}([.\-_/].*)?")
    fremd = [
        pfad
        for pfad in geaendert
        if pfad and not eigene.fullmatch(pfad) and not any(fnmatch.fnmatch(pfad, d) for d in p["dateien"])
    ]
    print("\n".join(fremd) or f"{kurz.upper()} ändert nur eigene Dateien.")
    return 1 if fremd else 0


def vorher(alle, nummer):
    """Alles, was vor einem Paket fertig sein muss, auch mittelbar."""
    gesehen, rest = set(), [nummer]
    while rest:
        for n in alle[rest.pop()]["braucht"] & alle.keys():
            if n not in gesehen:
                gesehen.add(n)
                rest.append(n)
    return gesehen


def pruefen(alle):
    fehler = []
    plan = {}
    for zeile in (ROOT / "docs/bauplan.md").read_text(encoding="utf-8").splitlines():
        if treffer := re.match(r"\| \[[A-FH]\d+\]\(\S+/issues/(\d+)\) \| .* \| (.*) \|$", zeile):
            plan[int(treffer[1])] = {int(n) for n in re.findall(r"/issues/(\d+)", treffer[2])}
    for n in sorted(plan.keys() | alle.keys()):
        if n not in plan or n not in alle:
            fehler.append(f"#{n} fehlt im {'Bauplan' if n not in plan else 'Projekt'}")
        elif plan[n] != alle[n]["braucht"]:
            fehler.append(f"#{n}: Bauplan sagt {sorted(plan[n])}, Issue sagt {sorted(alle[n]['braucht'])}")
    davor = {n: vorher(alle, n) for n in alle}
    fehler += [f"#{n} wartet auf sich selbst" for n in alle if n in davor[n]]
    for a, b in itertools.combinations(sorted(alle), 2):
        if alle[a]["grund"] or alle[b]["grund"] or a in davor[b] or b in davor[a]:
            continue
        if gemeinsam := alle[a]["dateien"] & alle[b]["dateien"]:
            fehler.append(f"#{a} und #{b} können gleichzeitig laufen, ändern aber beide {sorted(gemeinsam)}")
    print("\n".join(fehler) or f"{len(alle)} Pakete geprüft, alles passt zusammen.")
    return 1 if fehler else 0


def main(args):
    alle = pakete(issues())
    if not args:
        return uebersicht(alle)
    if args[0] == "nehmen" and len(args) == 2:
        return nehmen(alle, args[1])
    if args == ["dateien"]:
        return fremde(alle)
    if args == ["pruefen"]:
        return pruefen(alle)
    print(__doc__.strip())
    return 2


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
