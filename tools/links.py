"""Prüft die Verweise zwischen den Markdown-Dateien: Datei vorhanden, Überschrift vorhanden."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LINK = re.compile(r"\]\(([^)\s]+)\)")


def anchors(path):
    text = re.sub(r"```.*?```", "", path.read_text(encoding="utf-8"), flags=re.S)
    heads = re.findall(r"^#+ +(.+)$", text, flags=re.M)
    return {re.sub(r"[^\w\- ]", "", h.lower()).strip().replace(" ", "-") for h in heads}


def main():
    errors = []
    files = [p for p in ROOT.rglob("*.md") if "target" not in p.relative_to(ROOT).parts]
    for page in files:
        for link in LINK.findall(page.read_text(encoding="utf-8")):
            if re.match(r"[a-z]+:", link):
                continue
            name, _, anchor = link.partition("#")
            goal = (page.parent / name).resolve() if name else page
            where = page.relative_to(ROOT).as_posix()
            if not goal.exists():
                errors.append(f"{where}: {link} gibt es nicht")
            elif anchor and goal.suffix == ".md" and anchor not in anchors(goal):
                errors.append(f"{where}: Überschrift #{anchor} fehlt in {goal.name}")
    print("\n".join(errors) or f"{len(files)} Dateien geprüft, alle Verweise stimmen.")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
