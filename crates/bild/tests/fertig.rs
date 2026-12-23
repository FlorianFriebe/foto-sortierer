//! Vom Foto zum fertigen Bild: Licht, Rand, Zuschnitt, Packen.
//!
//! Die Vergleichsbilder liegen in `tests/vergleich`. Neu ablegen nach einer gewollten Änderung:
//! `VERGLEICH_NEU=1 cargo test -p bild --test fertig`, dann ansehen.
#![allow(clippy::disallowed_methods, clippy::unwrap_used)] // Tests legen eigene Dateien an

use std::path::{Path, PathBuf};
use std::time::Instant;

use bild::laden::{Bedarf, Foto, Fremdfehler, laden};
use bild::licht::{Tonwerte, anwenden};
use bild::rechnen::{noetige_seite, rechnen};
use bild::schreiben::{Packen, Packfehler, packen};
use image::{Rgb, RgbImage};
use kern::auswahl::{Bearbeitung, Lage, Licht, Rahmen, Rand};
use kern::rahmen::ausgabe;
use kern::zuschnitt::lage;

fn ordner() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vergleich")
}

fn foto(name: &str, bedarf: Bedarf) -> Foto {
    let pfad = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fotos")
        .join(name);
    laden(&pfad, bedarf, &|_, _| Err(Fremdfehler::KeinLeser)).unwrap()
}

fn selbst(bild: RgbImage) -> Foto {
    let mut foto = foto("1x1.png", Bedarf::Voll);
    foto.groesse = bild.dimensions();
    foto.bild = bild;
    foto
}

fn vergleichen(name: &str, bild: &RgbImage) {
    let pfad = ordner().join(format!("{name}.png"));
    if std::env::var_os("VERGLEICH_NEU").is_some() {
        std::fs::create_dir_all(ordner()).unwrap();
        bild.save(&pfad).unwrap();
        return;
    }
    let soll = image::open(&pfad).unwrap().into_rgb8();
    assert_eq!(bild.dimensions(), soll.dimensions(), "{name}");
    let weiteste = bild
        .iter()
        .zip(soll.iter())
        .map(|(a, b)| a.abs_diff(*b))
        .max();
    assert!(weiteste <= Some(2), "{name}: {weiteste:?} Stufen daneben");
}

fn rahmen(breite: u32, hoehe: u32) -> Rahmen {
    Rahmen::neu("Test", breite, hoehe)
}

#[test]
fn vergleichsbilder_fuer_jeden_regler() {
    let f = foto("gesicht.jpg", Bedarf::Voll);
    let mit = |licht| Bearbeitung {
        licht,
        form: Some([1.0, 1.0]),
        ..Bearbeitung::default()
    };
    let r = rahmen(160, 160);
    let bild = |licht| rechnen(&f, &mit(licht), &r, (160, 160));
    let null = Licht::default();
    let ohne = bild(null);
    vergleichen("licht-0", &ohne);
    for wert in [-50, 0, 50] {
        let alle = [
            ("hell", Licht { hell: wert, ..null }),
            (
                "kontrast",
                Licht {
                    kontrast: wert,
                    ..null
                },
            ),
            (
                "waerme",
                Licht {
                    waerme: wert,
                    ..null
                },
            ),
            (
                "saettigung",
                Licht {
                    saettigung: wert,
                    ..null
                },
            ),
        ];
        for (name, licht) in alle {
            if wert == 0 {
                assert_eq!(bild(licht), ohne, "{name}");
            } else {
                vergleichen(&format!("licht-{name}{wert:+}"), &bild(licht));
            }
        }
    }
    let automatisch = Licht {
        automatisch: true,
        ..null
    };
    vergleichen("licht-automatisch", &bild(automatisch));
}

#[test]
fn vergleichsbilder_fuer_jeden_rand() {
    let f = foto("gesicht.jpg", Bedarf::Voll);
    for (name, rand) in [
        ("unscharf-0", Rand::Unscharf(0)),
        ("unscharf-40", Rand::Unscharf(40)),
        ("unscharf-100", Rand::Unscharf(100)),
        ("fotofarbe", Rand::Fotofarbe),
        ("schwarz", Rand::Schwarz),
        ("weiss", Rand::Weiss),
    ] {
        let b = Bearbeitung {
            lage: Lage::Ganz,
            rand,
            ..Bearbeitung::default()
        };
        let bild = rechnen(&f, &b, &rahmen(1920, 1080), (240, 135));
        vergleichen(&format!("rand-{name}"), &bild);
    }
}

#[test]
fn vergleichsbilder_fuer_den_zuschnitt() {
    let f = foto("ohne-datum.jpg", Bedarf::Voll);
    let null = Bearbeitung::default();
    for (name, b) in [
        ("mitte", null.clone()),
        (
            "gedreht",
            Bearbeitung {
                drehung: 1,
                lage: Lage::Hochkant,
                ..null.clone()
            },
        ),
        (
            "begradigt",
            Bearbeitung {
                begradigen: 7.5,
                zoom: 1.4,
                mitte: [0.2, 0.9],
                ..null.clone()
            },
        ),
        (
            "gedreht-begradigt",
            Bearbeitung {
                drehung: 3,
                begradigen: -20.0,
                ..null.clone()
            },
        ),
        (
            "ganz-begradigt",
            Bearbeitung {
                lage: Lage::Ganz,
                begradigen: 5.0,
                rand: Rand::Schwarz,
                ..null
            },
        ),
    ] {
        let z = lage(f.groesse, &b, &rahmen(240, 135));
        let ziel = ausgabe(&z, f.groesse, &rahmen(240, 135), false);
        vergleichen(
            &format!("zuschnitt-{name}"),
            &rechnen(&f, &b, &rahmen(240, 135), ziel),
        );
    }
}

/// Jede Stelle im fertigen Bild zeigt genau die Stelle im Foto, die `kern` dafür nennt.
#[test]
fn zuschnitt_stimmt_mit_kern_ueberein() {
    let bild = RgbImage::from_fn(900, 600, |x, y| {
        Rgb([(x * 255 / 899) as u8, (y * 255 / 599) as u8, 128])
    });
    let f = selbst(bild);
    let r = rahmen(1600, 1000);
    for drehung in 0..4 {
        for begradigen in [0.0, 0.1, -12.0, 45.0] {
            for (form, zoom) in [(Lage::Quer, 1.0), (Lage::Hochkant, 2.3), (Lage::Quer, 8.0)] {
                let b = Bearbeitung {
                    drehung,
                    begradigen,
                    lage: form,
                    zoom,
                    mitte: [0.3, 0.8],
                    ..Bearbeitung::default()
                };
                let z = lage(f.groesse, &b, &r);
                let ziel = if form == Lage::Quer {
                    (320, 200)
                } else {
                    (200, 320)
                };
                let fertig = rechnen(&f, &b, &r, ziel);
                for (x, y) in [(3, 3), (100, 100), (190, 10), (20, 190), (197, 197)] {
                    let ort = [
                        (x as f32 + 0.5) / ziel.0 as f32,
                        (y as f32 + 0.5) / ziel.1 as f32,
                    ];
                    let [u, v] = z.ins_foto(ort);
                    let ist = fertig.get_pixel(x, y).0;
                    let daneben = |ist: u8, soll: f32| (f32::from(ist) - soll * 255.0).abs();
                    assert!(
                        daneben(ist[0], u) < 2.0 && daneben(ist[1], v) < 2.0,
                        "{b:?} bei {x},{y}: {ist:?} statt {u} {v}"
                    );
                }
            }
        }
    }
}

/// Vorschau und Datei gehen denselben Weg. Auch aus der kleinen Fassung sieht man dasselbe.
#[test]
fn vorschau_gleicht_der_datei() {
    let b = Bearbeitung {
        begradigen: 3.0,
        licht: Licht {
            waerme: 20,
            kontrast: 10,
            ..Licht::default()
        },
        ..Bearbeitung::default()
    };
    let r = rahmen(1280, 800);
    let z = lage((6000, 4000), &b, &r);
    let ziel = ausgabe(&z, (6000, 4000), &r, false);
    assert_eq!(ziel, (1280, 800));

    let klein = foto("24-megapixel.jpg", Bedarf::Hoechstens(2048));
    let gross = foto(
        "24-megapixel.jpg",
        Bedarf::Mindestens(&|_| noetige_seite(&z, ziel)),
    );
    assert!(gross.bild.width() >= noetige_seite(&z, ziel));
    let vorschau = rechnen(&klein, &b, &r, ziel);
    assert_eq!(vorschau, rechnen(&klein, &b, &r, ziel));
    let datei = rechnen(&gross, &b, &r, ziel);
    let abstand: u64 = vorschau
        .iter()
        .zip(datei.iter())
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    assert!((abstand as f64) < 0.5 * datei.len() as f64, "{abstand}");
}

#[test]
fn verschiedene_zielgroessen_zeigen_dasselbe() {
    let f = foto("gesicht.jpg", Bedarf::Voll);
    for ganz in [Lage::Ganz, Lage::Hochkant] {
        let b = Bearbeitung {
            lage: ganz,
            ..Bearbeitung::default()
        };
        let r = rahmen(1920, 1080);
        let (klein, gross) = if ganz == Lage::Ganz {
            ((192, 108), (768, 432))
        } else {
            ((108, 192), (270, 480))
        };
        let klein = rechnen(&f, &b, &r, klein);
        let gross = rechnen(&f, &b, &r, gross);
        let gross = image::imageops::resize(
            &gross,
            klein.width(),
            klein.height(),
            image::imageops::FilterType::Lanczos3,
        );
        let abstand: u64 = klein
            .iter()
            .zip(gross.iter())
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        assert!((abstand as f64) < 3.0 * klein.len() as f64, "{ganz:?}");
    }
}

fn koernig(b: u32, h: u32) -> RgbImage {
    let mut zahl = 1_u32;
    RgbImage::from_fn(b, h, |x, y| {
        zahl = zahl.wrapping_mul(1664525).wrapping_add(1013904223);
        let korn = (zahl >> 26) as u8;
        Rgb([(x % 190) as u8 + korn, (y % 190) as u8 + korn, 90 + korn])
    })
}

fn wie(qualitaet: u8, hoechstens: Option<u64>) -> Packen {
    Packen {
        qualitaet,
        hoechstens,
        aufnahme: "2025-07-12T14:30:05".parse().unwrap(),
    }
}

#[test]
fn datei_bleibt_unter_der_hoechstgroesse() {
    let bild = koernig(1280, 800);
    let frei = packen(&bild, &wie(92, None)).unwrap();
    assert_eq!((frei.groesse, frei.qualitaet), ((1280, 800), 92));
    let mut vorher = u64::MAX;
    for mb in [2.0, 0.6, 0.4, 0.25, 0.1] {
        let grenze = (mb * 1e6) as u64;
        let g = packen(&bild, &wie(92, Some(grenze))).unwrap();
        let menge = g.daten.len() as u64;
        assert!(menge <= grenze && menge <= vorher, "{mb} MB: {menge}");
        // Erst die Qualität, dann die Pixel
        assert!(g.groesse == (1280, 800) || g.qualitaet == 60, "{mb} MB");
        // Der Platz wird auch genutzt
        assert!(
            menge as f64 > grenze as f64 * 0.8 || g.qualitaet == 92,
            "{mb} MB: {menge}"
        );
        vorher = menge;
        let gelesen = image::load_from_memory(&g.daten).unwrap();
        assert_eq!((gelesen.width(), gelesen.height()), g.groesse);
    }
    // Wer weniger als 60 % einstellt, behält das
    let g = packen(&bild, &wie(40, Some(100_000))).unwrap();
    assert!(g.qualitaet == 40 && g.daten.len() <= 100_000);
    let winzig = packen(&bild, &wie(92, Some(300)));
    assert_eq!(winzig.unwrap_err(), Packfehler::GrenzeZuKlein(300));
}

#[test]
fn datum_und_farben_ueberstehen_das_packen() {
    let vorher = foto("ohne-datum.jpg", Bedarf::Voll);
    let g = packen(&vorher.bild, &wie(100, None)).unwrap();
    let ordner = tempfile::tempdir().unwrap();
    let pfad = ordner.path().join("fertig.jpg");
    std::fs::write(&pfad, &g.daten).unwrap();
    let f = laden(&pfad, Bedarf::Voll, &|_, _| Err(Fremdfehler::KeinLeser)).unwrap();
    assert!(f.aufnahme.aus_foto);
    assert_eq!(f.aufnahme.zeit, wie(92, None).aufnahme);
    assert_eq!(f.groesse, (480, 320));
    let abstand: u64 = f
        .bild
        .iter()
        .zip(vorher.bild.iter())
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    assert!((abstand as f64) < 1.0 * f.bild.len() as f64, "{abstand}");
}

/// Mittlere und kürzeste Dauer in ms. Für Grenzwerte zählt die kürzeste: Laufen andere Tests
/// gleichzeitig, werden einzelne Runden langsamer, schneller als möglich wird keine.
fn dauer(runden: usize, mut was: impl FnMut()) -> (f64, f64) {
    let mut zeiten: Vec<_> = (0..runden)
        .map(|_| {
            let uhr = Instant::now();
            was();
            uhr.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    zeiten.sort_by(f64::total_cmp);
    (zeiten[runden / 2], zeiten[0])
}

#[test]
fn licht_und_speichern_sind_schnell() {
    let mut bild = koernig(2048, 1365);
    let licht = Licht {
        hell: 5,
        kontrast: 10,
        waerme: 10,
        saettigung: 10,
        automatisch: true,
    };
    let tonwerte = Tonwerte::aus(&bild);
    let (mittel, kurz) = dauer(25, || anwenden(&mut bild, &licht, tonwerte));
    println!("MESSWERT Licht auf 2048 × 1365: {mittel:.1} ms");
    assert!(kurz <= 16.0, "{kurz} ms");

    let ordner = tempfile::tempdir().unwrap();
    let pfad = ordner.path().join("24mp.jpg");
    // Dasselbe Foto wie bei der Messung des Vorgängers
    let mut zahl = 1_u32;
    let gross = RgbImage::from_fn(6000, 4000, |x, y| {
        zahl = zahl.wrapping_mul(1664525).wrapping_add(1013904223);
        let korn = (zahl >> 28) as u8;
        Rgb([x / 30, y / 20, (x + y) / 50].map(|w| w as u8 + korn))
    });
    let mut daten = Vec::new();
    jpeg_encoder::Encoder::new(&mut daten, 92)
        .encode(&gross, 6000, 4000, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    std::fs::write(&pfad, daten).unwrap();
    let b = Bearbeitung::default();
    let r = rahmen(1920, 1080);
    let (mittel, _) = dauer(7, || {
        let ziel = |groesse| ausgabe(&lage(groesse, &b, &r), groesse, &r, false);
        let seite = |groesse| noetige_seite(&lage(groesse, &b, &r), ziel(groesse));
        let nichts = |_: &[u8], _: u64| Err(Fremdfehler::KeinLeser);
        let foto = laden(&pfad, Bedarf::Mindestens(&seite), &nichts).unwrap();
        let bild = rechnen(&foto, &b, &r, ziel(foto.groesse));
        assert_eq!(bild.dimensions(), (1920, 1080));
        packen(&bild, &wie(92, None)).unwrap();
    });
    println!("MESSWERT 24 Megapixel zuschneiden und in Full HD packen: {mittel:.0} ms");
}
