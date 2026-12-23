"""Erzeugt die Testbilder unter tests/fotos. Alles ist gezeichnet, nichts stammt von echten Fotos.

Aufruf: python tools/testfotos.py (braucht Pillow und pillow-heif)
"""

import io
import struct
from pathlib import Path

import pillow_heif
from PIL import Image, ImageDraw

ZIEL = Path(__file__).resolve().parent.parent / "tests" / "fotos"
DATUM = "2025:07:12 14:30:05"


def motiv(b=480, h=320):
    """Verlauf mit vier verschiedenen Ecken, damit Drehen und Spiegeln auffallen."""
    klein = Image.new("RGB", (48, 32))
    klein.putdata([(40 + x * 3, 90 + y * 3, 200 - x * 2) for y in range(32) for x in range(48)])
    bild = klein.resize((b, h), Image.Resampling.BICUBIC)
    z, e = ImageDraw.Draw(bild), h // 5
    for ort, farbe in zip([(0, 0), (b - e, 0), (0, h - e), (b - e, h - e)], ["red", "lime", "blue", "white"]):
        z.rectangle([*ort, ort[0] + e - 1, ort[1] + e - 1], fill=farbe)
    return bild


def exif(ausrichtung=None, datum=None):
    e = Image.Exif()
    if ausrichtung:
        e[0x0112] = ausrichtung
    if datum:
        e.get_ifd(0x8769)[0x9003] = datum
    return e


def profil_p3():
    """Kleines Farbprofil mit den Grundfarben von Display P3 (D50) und Gamma 2,2."""
    s15 = lambda x: struct.pack(">i", round(x * 65536))
    xyz = lambda *w: b"XYZ \0\0\0\0" + b"".join(map(s15, w))
    text = lambda t: b"desc\0\0\0\0" + struct.pack(">I", len(t) + 1) + t + b"\0" + bytes(78)
    felder = {
        b"desc": text(b"Test P3"),
        b"cprt": b"text\0\0\0\0" + b"gemeinfrei\0",
        b"wtpt": xyz(0.9642, 1.0, 0.8249),
        b"rXYZ": xyz(0.5151, 0.2412, -0.0011),
        b"gXYZ": xyz(0.2920, 0.6922, 0.0419),
        b"bXYZ": xyz(0.1571, 0.0666, 0.7841),
    }
    for f in (b"rTRC", b"gTRC", b"bTRC"):
        felder[f] = b"curv\0\0\0\0" + struct.pack(">IH", 1, round(2.2 * 256))
    tafel, daten, ort = b"", b"", 128 + 4 + 12 * len(felder)
    for name, d in felder.items():
        tafel += name + struct.pack(">II", ort + len(daten), len(d))
        daten += d + bytes(-len(d) % 4)
    kopf = struct.pack(">I4sI4s4s4s", ort + len(daten), bytes(4), 0x02400000, b"mntr", b"RGB ", b"XYZ ")
    kopf += struct.pack(">6H", 2025, 1, 1, 0, 0, 0) + b"acsp" + bytes(28)
    kopf += s15(0.9642) + s15(1.0) + s15(0.8249) + bytes(48)
    return kopf + struct.pack(">I", len(felder)) + tafel + daten


def main():
    ZIEL.mkdir(parents=True, exist_ok=True)
    bild = motiv()
    # So gespeichert, dass nach dem Ausrichten immer das Motiv herauskommt
    t = Image.Transpose
    zurueck = {1: None, 2: t.FLIP_LEFT_RIGHT, 3: t.ROTATE_180, 4: t.FLIP_TOP_BOTTOM,
               5: t.TRANSPOSE, 6: t.ROTATE_90, 7: t.TRANSVERSE, 8: t.ROTATE_270}
    for nr, weg in zurueck.items():
        b = bild if weg is None else bild.transpose(weg)
        b.save(ZIEL / f"ausrichtung-{nr}.jpg", quality=90, exif=exif(ausrichtung=nr))
    bild.save(ZIEL / "mit-datum.jpg", quality=90, exif=exif(1, DATUM))
    bild.save(ZIEL / "ohne-datum.jpg", quality=90)
    bild.save(ZIEL / "datum-unsinn.jpg", quality=90, exif=exif(1, "0000:00:00 00:00:00"))
    bild.save(ZIEL / "farbprofil-p3.jpg", quality=90, icc_profile=profil_p3())
    bild.convert("L").save(ZIEL / "grau.jpg", quality=90)
    bild.convert("CMYK").save(ZIEL / "cmyk.jpg", quality=90)
    bild.save(ZIEL / "progressiv.jpg", quality=90, progressive=True)
    bild.transpose(t.ROTATE_90).save(ZIEL / "hochkant.jpg", quality=90)
    motiv(6000, 4000).save(ZIEL / "24-megapixel.jpg", quality=75)
    Image.new("RGB", (1, 1), (200, 100, 50)).save(ZIEL / "1x1.png")
    durch = bild.convert("RGBA")
    durch.putalpha(Image.linear_gradient("L").resize(bild.size))
    durch.save(ZIEL / "durchsichtig.png")
    bild.save(ZIEL / "bild.webp", quality=85)
    bild.save(ZIEL / "bild.tiff", compression="tiff_lzw")
    bild.resize((120, 80)).save(ZIEL / "bild.bmp")
    bild.save(ZIEL / "zwei-bilder.gif", save_all=True, append_images=[Image.new("RGB", bild.size, "black")])
    pillow_heif.register_heif_opener()
    bild.save(ZIEL / "bild.heic", quality=90, exif=exif(1, DATUM))
    bild.save(ZIEL / "bild.avif", quality=90, exif=exif(1, DATUM).tobytes())
    puffer = io.BytesIO()
    bild.save(puffer, "JPEG", quality=90)
    daten = puffer.getvalue()
    (ZIEL / "falsche-endung.png").write_bytes(daten)
    (ZIEL / "beschaedigt.jpg").write_bytes(daten[: len(daten) // 3])
    (ZIEL / "leer.jpg").write_bytes(b"")
    (ZIEL / "kein-bild.jpg").write_text("Das ist kein Bild.\n", encoding="utf-8")


if __name__ == "__main__":
    main()
