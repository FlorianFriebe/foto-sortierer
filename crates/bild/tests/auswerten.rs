//! Auswertung an gezeichneten Fotos und an einem echten Gruppenbild.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use std::time::Instant;

use bild::auswerten::{
    Gesicht, Urteil, ausschnitt, auswerten, gesichter, horizont, schaerfe, vergleichen,
};
use image::{Rgb, RgbImage};

const BILDSCHIRM: f32 = 16.0 / 9.0;

fn zufall(zahl: &mut u64) -> f32 {
    *zahl ^= *zahl << 13;
    *zahl ^= *zahl >> 7;
    *zahl ^= *zahl << 17;
    (*zahl % 10_000) as f32 / 10_000.0
}

/// Himmel, Wasser und Häuser, um `grad` im Uhrzeigersinn gekippt.
fn landschaft(b: u32, h: u32, grad: f32) -> RgbImage {
    let (sinus, kosinus) = grad.to_radians().sin_cos();
    RgbImage::from_fn(b, h, |x, y| {
        let (x, y) = (x as f32 - b as f32 / 2.0, y as f32 - h as f32 / 2.0);
        let einheit = b as f32 / 480.0;
        let (x, y) = (
            (x * kosinus + y * sinus) / einheit,
            (y * kosinus - x * sinus) / einheit,
        );
        let welle = ((x * 0.31).sin() * (y * 0.47).cos() * 9.0) as i32;
        let [r, g, bl] = if y > 20.0 {
            [30, 70, 110]
        } else if y > -40.0 && x.rem_euclid(90.0) < 34.0 {
            [120, 60, 50]
        } else {
            [170, 200, 230]
        };
        Rgb([r, g, bl].map(|w: i32| (w + welle).clamp(0, 255) as u8))
    })
}

#[test]
fn horizont_auf_ein_halbes_grad() {
    for zehntel in (-95..=95).step_by(5) {
        let grad = zehntel as f32 / 10.0;
        let vorschlag = horizont(&landschaft(960, 640, grad)).unwrap();
        assert!((vorschlag + grad).abs() <= 0.5, "{grad}: {vorschlag}");
    }
    assert_eq!(horizont(&landschaft(960, 640, 0.0)), Some(0.0));
}

#[test]
fn ohne_klaren_horizont_kein_vorschlag() {
    assert_eq!(horizont(&landschaft(960, 640, 14.0)), None);
    assert_eq!(
        horizont(&RgbImage::from_pixel(300, 200, Rgb([90; 3]))),
        None
    );
    let kreise = RgbImage::from_fn(480, 480, |x, y| {
        let weit = (x as f32 - 240.0).hypot(y as f32 - 240.0);
        Rgb([if ((weit / 14.0) as u32).is_multiple_of(2) {
            220
        } else {
            40
        }; 3])
    });
    assert_eq!(horizont(&kreise), None);
    assert_eq!(horizont(&RgbImage::new(1, 1)), None);
}

/// Bewegung während der Aufnahme: Mittel über `weit` Punkte in Richtung `grad`.
fn verwackelt(bild: &RgbImage, weit: i32, grad: f32) -> RgbImage {
    let (sinus, kosinus) = grad.to_radians().sin_cos();
    let (b, h) = (bild.width() as i32, bild.height() as i32);
    RgbImage::from_fn(bild.width(), bild.height(), |x, y| {
        let mut summe = [0_u32; 3];
        for i in 0..weit {
            let i = i as f32 - weit as f32 / 2.0;
            let x = (x as i32 + (i * kosinus).round() as i32).clamp(0, b - 1);
            let y = (y as i32 + (i * sinus).round() as i32).clamp(0, h - 1);
            let punkt = bild.get_pixel(x as u32, y as u32).0;
            summe
                .iter_mut()
                .zip(punkt)
                .for_each(|(s, w)| *s += u32::from(w));
        }
        Rgb(summe.map(|s| (s / weit as u32) as u8))
    })
}

fn portraet() -> RgbImage {
    let ordner = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fotos");
    let nichts = |_: &[u8], _: u64| Err(bild::laden::Fremdfehler::KeinLeser);
    bild::laden::laden(
        &ordner.join("gesicht.jpg"),
        bild::laden::Bedarf::Voll,
        &nichts,
    )
    .unwrap()
    .bild
}

#[test]
fn verwackeltes_ist_immer_schlechter() {
    for (name, scharf) in [
        ("Landschaft", landschaft(1200, 800, 2.0)),
        ("Porträt", portraet()),
    ] {
        let vorher = schaerfe(&scharf);
        for grad in [0.0, 30.0, 45.0, 90.0, 135.0] {
            for weit in [4, 8, 16] {
                let nachher = schaerfe(&verwackelt(&scharf, weit, grad));
                assert!(nachher < vorher, "{name}, {weit} Punkte, {grad}°");
                if weit >= 8 {
                    let urteil = vergleichen(&[nachher, vorher]);
                    let soll = [Urteil::Verwackelt, Urteil::AmSchaerfsten];
                    assert_eq!(
                        urteil, soll,
                        "{name}, {weit} Punkte, {grad}°: {nachher} zu {vorher}"
                    );
                }
            }
        }
    }
}

#[test]
fn ausschnitt_folgt_dem_inhalt() {
    let rechts = RgbImage::from_fn(400, 150, |x, y| {
        if x > 300 && (x / 6 + y / 6) % 2 == 0 {
            Rgb([250; 3])
        } else {
            Rgb([40, 60, 80])
        }
    });
    let [x, y] = ausschnitt(&rechts, 1.0, &[]);
    assert!(x > 0.65 && y == 0.5, "{x} {y}");
    let ruhig = RgbImage::from_pixel(400, 150, Rgb([90; 3]));
    let [x, _] = ausschnitt(&ruhig, 1.0, &[]);
    assert!((x - 0.5).abs() < 0.01, "{x}");
    // passt genau: nichts zu schieben
    assert_eq!(ausschnitt(&rechts, 400.0 / 150.0, &[]), [0.5, 0.5]);
}

/// Wo ein Gesicht mit Luft im Foto liegt und wo der Ausschnitt, in der freien Richtung.
fn passt_hinein(g: &Gesicht, mitte: [f32; 2], bild: (f32, f32), verhaeltnis: f32) -> bool {
    let (ab, laenge, mitte, fenster) = if bild.0 / bild.1 > verhaeltnis {
        (g.x, g.breite, mitte[0], bild.1 * verhaeltnis / bild.0)
    } else {
        (g.y, g.hoehe, mitte[1], bild.0 / verhaeltnis / bild.1)
    };
    let von = (ab - laenge * 0.15).max(0.0);
    let bis = (ab + laenge * 1.15).min(1.0);
    von >= mitte - fenster / 2.0 - 1e-4 && bis <= mitte + fenster / 2.0 + 1e-4
}

#[test]
fn gesichter_werden_nie_angeschnitten_wenn_sie_passen() {
    let mut zahl = 99;
    let foto = landschaft(600, 400, 0.0);
    let mut geprueft = 0;
    for _ in 0..2000 {
        let anzahl = 1 + (zufall(&mut zahl) * 4.0) as usize;
        let gesichter: Vec<_> = (0..anzahl)
            .map(|_| {
                let breite = 0.03 + zufall(&mut zahl) * 0.15;
                let hoehe = breite * 1.5;
                Gesicht {
                    x: zufall(&mut zahl) * (1.0 - breite),
                    y: zufall(&mut zahl) * (1.0 - hoehe),
                    breite,
                    hoehe,
                }
            })
            .collect();
        for verhaeltnis in [BILDSCHIRM, 1.0, 9.0 / 16.0] {
            let fenster = (verhaeltnis / 1.5).min(1.5 / verhaeltnis);
            let strecke = |g: &Gesicht| {
                let quer = verhaeltnis < 1.5;
                let (ab, laenge) = if quer {
                    (g.x, g.breite)
                } else {
                    (g.y, g.hoehe)
                };
                ((ab - laenge * 0.15).max(0.0), (ab + laenge * 1.15).min(1.0))
            };
            let erstes = gesichter.iter().map(|g| strecke(g).0).fold(1.0, f32::min);
            let letztes = gesichter.iter().map(|g| strecke(g).1).fold(0.0, f32::max);
            let mitte = ausschnitt(&foto, verhaeltnis, &gesichter);
            assert!(mitte.iter().all(|m| (0.0..=1.0).contains(m)));
            if letztes - erstes <= fenster {
                geprueft += 1;
                for g in &gesichter {
                    assert!(
                        passt_hinein(g, mitte, (600.0, 400.0), verhaeltnis),
                        "{g:?} bei {verhaeltnis}: Mitte {mitte:?}"
                    );
                }
            }
        }
    }
    assert!(geprueft > 1000, "{geprueft}");
}

#[test]
fn passen_nicht_alle_bleibt_das_groesste_ganz() {
    let foto = landschaft(600, 400, 0.0);
    let gesicht = |x, breite| Gesicht {
        x,
        y: 0.3,
        breite,
        hoehe: 0.2,
    };
    let gesichter = [gesicht(0.02, 0.1), gesicht(0.75, 0.2)];
    let mitte = ausschnitt(&foto, 9.0 / 16.0, &gesichter);
    assert!(passt_hinein(
        &gesichter[1],
        mitte,
        (600.0, 400.0),
        9.0 / 16.0
    ));
}

#[test]
fn auswertung_ist_schnell() {
    let foto = landschaft(2048, 1365, 3.0);
    let uhr = Instant::now();
    let ergebnis = auswerten(&foto, &|_, _, _| None);
    let mitte = ausschnitt(&foto, BILDSCHIRM, &ergebnis.gesichter);
    let dauer = uhr.elapsed().as_millis();
    assert!(ergebnis.gesichter.is_empty() && ergebnis.schaerfe > 0.0);
    assert!(ergebnis.horizont.is_some() && mitte[0] == 0.5);
    println!("MESSWERT Auswertung ohne Gesichter: {dauer} ms");
    assert!(dauer <= 150, "{dauer} ms");
}

/// Der Sucher bekommt ein kleines Bild, die Lage gilt trotzdem fürs ganze.
#[test]
fn gesichter_als_anteil_am_foto() {
    let foto = RgbImage::from_pixel(1280, 960, Rgb([255, 0, 0]));
    let sucher = |grau: &[u8], b: u32, h: u32| {
        assert_eq!((b, h, grau.len()), (640, 480, 640 * 480));
        assert!(grau.iter().all(|g| *g == 76));
        Some(vec![[64, 48, 160, 240]])
    };
    let soll = Gesicht {
        x: 0.1,
        y: 0.1,
        breite: 0.25,
        hoehe: 0.5,
    };
    assert_eq!(gesichter(&foto, &sucher), [soll]);
}
