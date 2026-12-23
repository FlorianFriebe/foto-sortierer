//! Text im Bild: gleiche Umbrüche und Maße wie im Prototyp, nichts ragt heraus, schnell genug.
#![allow(clippy::disallowed_methods, clippy::unwrap_used)]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bild::text::{Angaben, datum, fuer_foto, inhalt, setzen};
use chrono::NaiveDate;
use image::{Rgb, RgbImage};
use kern::auswahl::{
    Ausrichtung, Datumsformat, Hintergrund, Schriftart, TextEinst, TextStil, Umbruch,
};
use serde::Deserialize;

/// Ein Fall aus `tools/design/text.js`.
#[derive(Deserialize)]
struct Fall {
    name: String,
    verhaeltnis: f32,
    platz: [f32; 2],
    text: String,
    stil: TextStil,
    zeilen: Vec<String>,
    kasten: [f32; 4],
}

fn faelle() -> Vec<Fall> {
    serde_json::from_str(include_str!("text/prototyp.json")).unwrap()
}

const LANG: &str = "Am ersten Ferientag sind wir früh aufgestanden und mit dem Rad bis zum \
    Leuchtturm gefahren. Oben war es windig, aber man konnte bis zu den Inseln sehen. Danach gab es \
    Kakao und Waffeln, und am Abend saßen alle zusammen auf der Terrasse, bis die Sonne im Meer \
    verschwunden war. Nächstes Jahr wollen wir unbedingt wieder hierher fahren, am liebsten für zwei \
    ganze Wochen und mit allen Kindern. Das wird bestimmt noch schöner als dieses Mal.";

#[test]
fn umbrueche_und_kasten_wie_im_prototyp() {
    let mut fehler = Vec::new();
    for fall in faelle() {
        let satz = setzen(&fall.text, &fall.stil, fall.platz, fall.verhaeltnis);
        // Den Trennstrich setzt der Browser, er steht nicht in dessen Text
        let zeilen: Vec<_> = satz
            .zeilen()
            .map(|z| z.trim_end_matches('\u{2010}').to_string())
            .collect();
        if zeilen != fall.zeilen {
            fehler.push(format!("{}: {zeilen:?} statt {:?}", fall.name, fall.zeilen));
        }
        // Senkrecht in Bildbreiten umgerechnet
        let mass = [1.0, 1.0 / fall.verhaeltnis, 1.0, 1.0 / fall.verhaeltnis];
        let ab = (0..4).map(|i| (satz.kasten[i] - fall.kasten[i]).abs() * mass[i]);
        let ab = ab.fold(0.0, f32::max);
        if ab > 0.01 {
            fehler.push(format!(
                "{}: Kasten {:?} statt {:?}",
                fall.name, satz.kasten, fall.kasten
            ));
        }
    }
    assert!(fehler.is_empty(), "{}", fehler.join("\n"));
}

/// Legt die Bilder neben die aus dem Browser: `TEXT_BILDER=<Ordner von text.js>`.
#[test]
fn bilder_wie_im_prototyp() {
    let Ok(ordner) = std::env::var("TEXT_BILDER").map(PathBuf::from) else {
        return;
    };
    for fall in faelle() {
        let lesen = |name: String| image::open(ordner.join(name)).unwrap().to_rgb8();
        let mut bild = lesen(format!("{}-leer.png", fall.name));
        let soll = lesen(format!("{}.png", fall.name));
        setzen(&fall.text, &fall.stil, fall.platz, fall.verhaeltnis).zeichnen(&mut bild);
        let ab: f64 = bild
            .iter()
            .zip(soll.iter())
            .map(|(a, b)| f64::from(a.abs_diff(*b)))
            .sum();
        println!("{}: im Mittel {:.2}", fall.name, ab / bild.len() as f64);
        bild.save(ordner.join(format!("{}-rust.png", fall.name)))
            .unwrap();
    }
}

#[test]
fn bricht_in_jeder_groesse_gleich_um() {
    // Der Satz kennt nur das Seitenverhältnis. Gerundete Größen dürfen daran nichts ändern.
    for fall in faelle() {
        let zeilen = |breite: u32| {
            let hoehe = (breite as f32 / fall.verhaeltnis).round();
            let satz = setzen(&fall.text, &fall.stil, fall.platz, breite as f32 / hoehe);
            satz.zeilen().map(String::from).collect::<Vec<_>>()
        };
        assert_eq!(zeilen(480), zeilen(3840), "{}", fall.name);
    }
}

/// Alles, was gemalt wird, liegt auch mit Rand außen herum noch im Bild.
#[test]
fn kein_buchstabe_ragt_heraus() {
    let notiz: String = LANG.chars().take(400).collect();
    assert_eq!(notiz.chars().count(), 400);
    let texte = [
        notiz.as_str(),
        "Donaudampfschifffahrtsgesellschaft",
        "Ägypten 🏖️ fjord",
    ];
    for text in texte {
        for verhaeltnis in [16.0 / 9.0, 9.0 / 16.0, 1.0] {
            for schriftart in [
                Schriftart::Klar,
                Schriftart::Elegant,
                Schriftart::Handschrift,
                Schriftart::Schmal,
            ] {
                for (umbruch, breite) in [
                    (Umbruch::AnWoertern, 100),
                    (Umbruch::MitSilbentrennung, 15),
                    (Umbruch::NurBeiEnter, 100),
                ] {
                    let stil = TextStil {
                        schriftart,
                        umbruch,
                        breite,
                        groesse: 300,
                        hintergrund: Hintergrund::Ohne,
                        ..Default::default()
                    };
                    let satz = setzen(text, &stil, [1.0, 1.0], verhaeltnis);
                    let [x, y, b, h] = satz.kasten;
                    let fall = format!("{text:.12} {verhaeltnis} {schriftart:?} {umbruch:?}");
                    assert!(x >= -0.001 && y >= -0.001, "{fall}: {:?}", satz.kasten);
                    assert!(
                        x + b <= 1.001 && y + h <= 1.001,
                        "{fall}: {:?}",
                        satz.kasten
                    );
                    let mut bild = RgbImage::new((400.0 * verhaeltnis) as u32, 400);
                    satz.zeichnen(&mut bild);
                    let (breite, hoehe) = bild.dimensions();
                    let bemalt = |x: u32, y: u32| bild.get_pixel(x, y).0 != [0; 3];
                    assert!(bild.iter().any(|w| *w > 20), "{fall}: leer");
                    assert!(
                        (0..breite).all(|x| !bemalt(x, 0) && !bemalt(x, hoehe - 1))
                            && (0..hoehe).all(|y| !bemalt(0, y) && !bemalt(breite - 1, y)),
                        "{fall}: berührt den Rand"
                    );
                }
            }
        }
    }
}

#[test]
fn text_ist_schnell_gesetzt_und_gemalt() {
    let leer = RgbImage::from_pixel(2048, 1152, Rgb([90, 120, 80]));
    let text = "12. Juli 2025 · Sankt Peter-Ording\nAbends am Strand mit Oma und Opa";
    let mut langsamste = (Duration::ZERO, Hintergrund::Ohne);
    for hintergrund in [
        Hintergrund::Ohne,
        Hintergrund::Schatten,
        Hintergrund::Verlauf,
        Hintergrund::Unschaerfe,
        Hintergrund::Kasten,
    ] {
        let stil = TextStil {
            hintergrund,
            ..Default::default()
        };
        let mut bild = leer.clone();
        let mut runde = || {
            bild.copy_from_slice(&leer);
            let start = Instant::now();
            setzen(text, &stil, [0.0, 1.0], 2048.0 / 1152.0).zeichnen(&mut bild);
            start.elapsed()
        };
        // Beim ersten Mal werden die Schriften gelesen
        runde();
        let mut zeiten: Vec<_> = (0..25).map(|_| runde()).collect();
        zeiten.sort();
        println!(
            "MESSWERT Text setzen und malen, 2048 Punkte, {hintergrund:?}: {:.1} ms",
            zeiten[12].as_secs_f32() * 1000.0
        );
        // Andere Tests laufen gleichzeitig und bremsen, deshalb zählt die schnellste Runde
        if zeiten[0] > langsamste.0 {
            langsamste = (zeiten[0], hintergrund);
        }
    }
    assert!(
        langsamste.0 < Duration::from_millis(10),
        "{:?} dauert {:?}",
        langsamste.1,
        langsamste.0
    );
}

#[test]
fn blocksatz_fuellt_jede_zeile_ausser_der_letzten() {
    let stil = TextStil {
        ausrichtung: Some(Ausrichtung::Block),
        hintergrund: Hintergrund::Ohne,
        breite: 50,
        ..Default::default()
    };
    let satz = setzen(LANG, &stil, [0.0, 0.0], 16.0 / 9.0);
    let mut bild = RgbImage::new(1600, 900);
    satz.zeichnen(&mut bild);
    let zeilen = satz.zeilen().count();
    let hoch = satz.groesse * 1.3 * 9.0;
    let rechts = |zeile: usize| {
        let ab = 3.5 * 9.0 + zeile as f32 * hoch;
        (0..bild.width())
            .rev()
            .find(|x| (ab as u32..(ab + hoch) as u32).any(|y| bild.get_pixel(*x, y).0[0] > 120))
            .unwrap()
    };
    // Die Hälfte der Breite ohne den Abstand rechts
    let kante = 800 - 36;
    for zeile in 0..zeilen - 1 {
        assert!(
            rechts(zeile).abs_diff(kante) <= 4,
            "Zeile {zeile}: {}",
            rechts(zeile)
        );
    }
    assert!(rechts(zeilen - 1) < kante - 20);
}

#[test]
fn emojis_kommen_aus_der_schrift_des_rechners() {
    let stil = TextStil {
        hintergrund: Hintergrund::Ohne,
        ..Default::default()
    };
    let mut bild = RgbImage::new(960, 540);
    setzen("🌈🌈🌈", &stil, [0.0, 1.0], 16.0 / 9.0).zeichnen(&mut bild);
    let bunt = bild
        .pixels()
        .filter(|p| p.0.iter().max().unwrap() - p.0.iter().min().unwrap() > 60)
        .count();
    println!("Regenbogen: {bunt} bunte Punkte");
    if cfg!(windows) {
        assert!(bunt > 100, "nur {bunt} bunte Punkte");
    }
}

#[test]
fn inhalt_wie_eingestellt() {
    let tag = NaiveDate::from_ymd_opt(2025, 7, 5);
    let angaben = Angaben {
        datum: tag,
        ort: " Sankt Peter-Ording ",
        notiz: "\nMit Oma\nam Meer ",
    };
    let mut einst = TextEinst {
        an: true,
        notiz: true,
        ..Default::default()
    };
    let text = |einst: &TextEinst, angaben: &Angaben| {
        inhalt(einst, &einst.stil, angaben).unwrap_or_default()
    };
    assert_eq!(
        text(&einst, &angaben),
        "5. Juli 2025 · Sankt Peter-Ording\nMit Oma\nam Meer"
    );
    let ohne_datum = Angaben {
        datum: None,
        ..angaben
    };
    assert_eq!(
        text(&einst, &ohne_datum),
        "Sankt Peter-Ording\nMit Oma\nam Meer"
    );
    einst.stil.grossbuchstaben = true;
    einst.notiz = false;
    let strasse = Angaben {
        ort: "Straße",
        ..angaben
    };
    assert_eq!(text(&einst, &strasse), "5. JULI 2025 · STRASSE");
    einst.ort = false;
    assert_eq!(inhalt(&einst, &einst.stil, &ohne_datum), None);
    einst.an = false;
    assert_eq!(inhalt(&einst, &einst.stil, &angaben), None);

    let tag = tag.unwrap();
    assert_eq!(datum(tag, Datumsformat::Lang), "5. Juli 2025");
    assert_eq!(datum(tag, Datumsformat::Kurz), "05.07.2025");
    assert_eq!(datum(tag, Datumsformat::Monat), "Juli 2025");
    assert_eq!(datum(tag, Datumsformat::Jahr), "2025");
}

#[test]
fn eigener_stil_und_platz_gehen_vor() {
    let angaben = Angaben {
        ort: "Föhr",
        ..Default::default()
    };
    let mut einst = TextEinst {
        an: true,
        ..Default::default()
    };
    let gross = TextStil {
        grossbuchstaben: true,
        groesse: 200,
        ..Default::default()
    };
    let satz = fuer_foto(&einst, None, None, &angaben, 1.5).unwrap();
    assert_eq!(satz.zeilen().collect::<Vec<_>>(), ["Föhr"]);
    assert_eq!(satz.kasten[0], 0.0);
    let satz = fuer_foto(&einst, Some(&gross), Some([1.0, 0.0]), &angaben, 1.5).unwrap();
    assert_eq!(satz.zeilen().collect::<Vec<_>>(), ["FÖHR"]);
    assert!((satz.kasten[0] + satz.kasten[2] - 1.0).abs() < 1e-4 && satz.kasten[1] == 0.0);
    assert!((satz.groesse - 8.8).abs() < 1e-4);
    einst.an = false;
    assert!(fuer_foto(&einst, None, None, &angaben, 1.5).is_none());
}
