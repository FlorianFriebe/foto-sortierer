//! Ähnliche Fotos vergleichen im ganzen Programm (D36): von der Serie im Ordner bis in die
//! fertigen Dateien und mit einem Zurück wieder heraus.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // schreibt nur in einen Ordner, der danach verschwindet

mod programm;

use std::{fs, path::Path};

use eframe::egui::{Key, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use image::{RgbImage, imageops};
use kern::{
    auswahl::{Bearbeitung, Entscheidung},
    befehl::Hinweis,
};
use oberflaeche::kennung;
use programm::{FOTO, GROSS, KLEIN, Test, motiv, speichern};

/// Je Foto der Serie: so weit ist das Motiv verschoben, und so viel davon ist verwischt.
const SERIE: [(f32, f32); 3] = [(0.0, 0.25), (150.0, 0.0), (300.0, 0.9)];

fn aus_der_serie(nr: usize) -> RgbImage {
    let (weiter, anteil) = SERIE[nr];
    let mut bild = motiv(2400, 1600, 8, weiter);
    let weich = imageops::fast_blur(&bild, 4.0);
    for (scharf, weich) in bild.iter_mut().zip(weich.iter()) {
        let wert = f32::from(*scharf) * (1.0 - anteil) + f32::from(*weich) * anteil;
        *scharf = wert.round() as u8;
    }
    bild
}

/// Eine Serie zwischen zwei anderen Fotos. Zu sehen ist ihr erstes, die Schärfe steht fest.
fn mit_serie(name: &'static str) -> Test {
    mit_serie_in(name, GROSS)
}

fn mit_serie_in(name: &'static str, groesse: Vec2) -> Test {
    let mut t = Test::mit_fotos(name, groesse, 5, |ordner: &Path| {
        speichern(ordner, "IMG_1.jpg", &motiv(2400, 1600, 1, 0.0), 1);
        for nr in 0..3 {
            speichern(
                ordner,
                &format!("IMG_{}.jpg", nr + 2),
                &aus_der_serie(nr),
                5,
            );
        }
        speichern(ordner, "IMG_5.jpg", &motiv(2400, 1600, 11, 0.0), 9);
        vec![ordner.to_owned()]
    });
    t.mit_maus_starten();
    t.klick("nein");
    t.geladen();
    assert_eq!(t.aktuell(), "IMG_2");
    t.bis("Serie", |t| t.sichtbar("3 fast gleiche Fotos"));
    t.bis("Schärfe", |t| {
        let z = t.z();
        let alle = z.aehnliche(t.a(), z.aktuell().unwrap());
        t.p().arbeiter.urteile(&alle).len() == 3
    });
    t.ruhen();
    t
}

/// Entscheidung und geltende Bearbeitung jedes Fotos, dazu die Länge des Verlaufs.
fn offen(t: &Test) -> (Vec<(Option<Entscheidung>, Bearbeitung)>, usize) {
    let (z, a) = (t.z(), t.a());
    let fotos = z.fotos(a).into_iter();
    let je_foto = fotos.map(|f| (a.entscheidung(&f.id), z.bearbeitung(a, &f.id)));
    (je_foto.collect(), a.verlauf.len())
}

/// Welches Foto der Serie in dieser fertigen Datei steckt: das mit dem kleinsten Unterschied.
fn welches(daten: &[u8]) -> usize {
    let fertig = image::load_from_memory(daten).unwrap().into_rgb8();
    assert_eq!(fertig.dimensions(), (1920, 1080));
    let fertig = imageops::thumbnail(&fertig, 192, 108);
    let abstand = |nr: usize| -> u64 {
        // Ohne Bearbeitung nimmt 16:9 die ganze Breite
        let foto = aus_der_serie(nr);
        (0..=250)
            .step_by(25)
            .map(|oben| {
                let teil = imageops::crop_imm(&foto, 0, oben, 2400, 1350).to_image();
                let klein = imageops::thumbnail(&teil, 192, 108);
                let paare = klein.as_raw().iter().zip(fertig.as_raw());
                paare.map(|(a, b)| u64::from(a.abs_diff(*b))).sum()
            })
            .min()
            .unwrap()
    };
    (0..3).min_by_key(|nr| abstand(*nr)).unwrap()
}

#[test]
fn zwei_waehlen_fertig_und_mit_einem_zurueck_alles_wieder_offen() {
    let mut t = mit_serie("vergleich");
    let (originale, vorher) = (t.originale(), offen(&t));
    assert!(t.ziel().is_empty());
    t.klick("Vergleichen");
    let fotos = t.z().vergleich.clone().unwrap().fotos;
    assert_eq!(fotos.len(), 3);
    t.bis("alle drei geladen", |t| {
        fotos.iter().all(|f| t.p().arbeiter.foto(f).is_some())
    });
    t.ruhen();
    // Das zweite ist am schärfsten, das dritte verwackelt
    let marken = t.texte();
    let zahl = |text: &str| marken.iter().filter(|m| *m == text).count();
    assert_eq!((zahl("Am schärfsten"), zahl("Leicht verwackelt")), (1, 1));
    t.schuss("uebersicht");

    // Das erste mit der Maus groß ansehen und behalten, das zweite mit der Tastatur
    t.klick("sbild");
    t.rad(FOTO, vec2(0.0, 3.0), Modifiers::NONE);
    t.ruhen();
    t.schuss("gross");
    t.klick("swahl");
    t.taste(Key::ArrowRight);
    assert!(t.sichtbar("Am schärfsten") && t.sichtbar("2 von 3"));
    t.taste(Key::Space);
    t.klick("szu");
    assert!(t.sichtbar("Fertig: 2 Ja, 1 Nein"));
    t.schuss("gewaehlt");
    t.taste(Key::Enter);
    assert!(t.z().vergleich.is_none());
    assert_eq!((t.ja(), t.aktuell()), (2, "IMG_5"));
    assert_eq!(t.a().entscheidung(&fotos[2]), Some(Entscheidung::Nein));

    t.bis("fertige Bilder", |t| t.ziel().len() == 2);
    let mut drin: Vec<_> = t.ziel().values().map(|d| welches(d)).collect();
    drin.sort_unstable();
    assert_eq!(drin, [0, 1], "{:?}", t.ziel().keys());

    // Ein Schritt nimmt alle drei zurück, und die Dateien gehen
    t.taste(Key::Backspace);
    assert_eq!(offen(&t), vorher);
    assert_eq!((t.ja(), t.aktuell()), (0, "IMG_2"));
    t.bis("fertige Bilder fort", |t| t.ziel().is_empty());
    assert_eq!(t.originale(), originale);
}

#[test]
fn halten_zeigt_kurz_gross_und_esc_geht_einzeln_weiter() {
    let mut t = mit_serie("halten");
    let vorher = t.stand();
    let schritte = |t: &mut Test, zahl: usize| (0..zahl).for_each(|_| t.h.step());
    t.h.key_press(Key::S);
    schritte(&mut t, 7);
    t.schuss_jetzt("flug-auf");
    t.ruhen();
    let ort = t.ort("sbild").unwrap();
    t.klick_auf(ort + vec2(0.0, -300.0));
    t.knopf(ort, PointerButton::Primary, true);
    schritte(&mut t, 26);
    t.schuss_jetzt("flug-gross");
    t.ruhen();
    assert!(t.ort("sgr").is_some() && t.ort("szu").is_none());
    t.schuss_jetzt("gehalten");
    t.knopf(ort, PointerButton::Primary, false);
    schritte(&mut t, 5);
    t.schuss_jetzt("flug-zurueck");
    t.ruhen();
    assert!(t.ort("sgr").is_none() && t.z().vergleich.is_some());
    t.taste(Key::Escape);
    assert!(t.z().vergleich.is_none() && t.stand() == vorher);
    assert_eq!(t.aktuell(), "IMG_2");
}

/// Zwölf Fotos, vier davon hochkant, im kleinsten Fenster: Nichts ragt hinaus, alles ist bedienbar.
#[test]
fn zwoelf_fotos_passen_ins_kleine_fenster() {
    let mut t = Test::mit_fotos("zwoelf", KLEIN, 12, |ordner: &Path| {
        for nr in 0..12 {
            let groesse = if nr % 3 == 1 { (600, 900) } else { (900, 600) };
            let bild = motiv(groesse.0, groesse.1, 8, nr as f32 * 5.0);
            speichern(ordner, &format!("IMG_{:02}.jpg", nr + 1), &bild, 5);
        }
        vec![ordner.to_owned()]
    });
    t.klick("neu");
    t.klick("pop:dazu");
    t.gelesen();
    t.klick("los");
    t.klick("zort");
    t.klick("los");
    t.einfuehrung_ueberspringen();
    t.geladen();
    t.bis("Serie", |t| t.sichtbar("12 fast gleiche Fotos"));
    t.taste(Key::S);
    let fotos = t.z().vergleich.clone().unwrap().fotos;
    assert_eq!(fotos.len(), 12);
    let fenster = Rect::from_min_size(Pos2::ZERO, KLEIN);
    let drin = |t: &Test, teil: &str, zahl: usize| {
        let teile = kennung::aufgezeichnet(&t.h.ctx).into_iter();
        let hier: Vec<_> = teile.filter(|m| m.teil.starts_with(teil)).collect();
        assert_eq!(hier.len(), zahl, "{teil}");
        for m in hier {
            assert!(fenster.contains_rect(m.lage), "{} bei {}", m.teil, m.lage);
        }
    };
    drin(&t, "sbild", 12);
    drin(&t, "wahl:", 12);
    t.schuss("uebersicht");
    // Über die Ziffern hinaus geht es mit der Maus und in der großen Ansicht
    t.klick("wahl:11");
    t.taste(Key::Num9);
    t.klick("sbild");
    t.taste(Key::ArrowLeft);
    assert!(t.sichtbar("12 von 12"));
    drin(&t, "bar unten dock sdock", 1);
    drin(&t, "swahl", 1);
    t.schuss("gross");
    t.taste(Key::Space);
    assert_eq!(t.z().vergleich.as_ref().unwrap().gewaehlt.len(), 1);
    t.taste(Key::Enter);
    assert_eq!((t.ja(), t.a().verlauf.len()), (1, 1));
    assert_eq!(t.a().entscheidung(&fotos[8]), Some(Entscheidung::Ja));
    assert!(t.sichtbar("1 Ja, 11 Nein. Deine Originale sind unverändert."));
}

/// So viele Klicks auf eine Stelle, je zwei Bilder gedrückt und losgelassen.
fn klicks(t: &mut Test, ort: Pos2, anzahl: usize) {
    for _ in 0..anzahl {
        for pressed in [true, false] {
            t.knopf(ort, PointerButton::Primary, pressed);
            t.h.step();
            t.h.step();
        }
    }
}

/// Der zweite Klick eines Doppelklicks entscheidet nicht das nächste Foto. Danach geht es so
/// schnell wie immer.
#[test]
fn doppelklick_im_vergleich_entscheidet_nichts_ungesehen() {
    for (name, groesse) in [
        ("vergleich-doppelt", GROSS),
        ("vergleich-doppelt-klein", KLEIN),
    ] {
        let mut t = mit_serie_in(name, groesse);
        for (teil, gross) in [("sok", false), ("sok", true), ("einzeln", false)] {
            let wo = format!("{teil}, groß: {gross}, {groesse}");
            t.klick("Vergleichen");
            let vorher = offen(&t);
            if teil == "sok" {
                t.taste(Key::Num1);
            }
            if gross {
                t.klick("sbild");
            }
            // Groß liegt derselbe Knopf noch einmal darüber
            let teile = kennung::aufgezeichnet(&t.h.ctx).into_iter();
            let ort = teile.rev().find(|m| m.teil == teil).unwrap();
            klicks(&mut t, ort.lage.center(), 2);
            t.ruhen();
            assert_eq!(t.z().vergleich, None, "{wo}");
            assert_eq!(t.z().werkzeug, None, "{wo}");
            let schritte = vorher.1 + usize::from(teil == "sok");
            let ist = offen(&t);
            assert_eq!(ist.1, schritte, "{wo}");
            assert_eq!(ist.0[4], vorher.0[4], "{wo}: auch nicht gedreht");
            if teil == "sok" {
                t.taste(Key::Backspace);
                assert_eq!(offen(&t), vorher, "{wo}");
            }
        }
        // Jetzt liegen vier offene Fotos da, drei schnelle Klicks gelten alle
        t.geladen();
        let schritte = offen(&t).1;
        let nein = t.ort("nein").unwrap();
        klicks(&mut t, nein, 3);
        t.ruhen();
        assert_eq!(offen(&t).1, schritte + 3);
    }
}

/// Ein Foto der Serie ist beschädigt, seit sie gefunden wurde. Es hält die anderen nicht auf, auch
/// nicht, wenn es selbst gewählt ist, und eine Meldung nennt es.
#[test]
fn beschaedigtes_foto_haelt_den_vergleich_nicht_auf() {
    let mut t = mit_serie("vergleich-kaputt");
    let pfad = t.ordner.path().join("Fotos").join("IMG_3.jpg");
    t.neu_starten_mit(|| {
        // Gleich groß und gleich alt, damit die Serie noch aus dem Zwischenspeicher kommt
        let vorher = fs::metadata(&pfad).unwrap();
        fs::write(&pfad, vec![7; vorher.len() as usize]).unwrap();
        let datei = fs::File::options().write(true).open(&pfad).unwrap();
        datei.set_modified(vorher.modified().unwrap()).unwrap();
    });
    let originale = t.originale();
    t.bis("Startseite", |t| t.sichtbar("1 von 5 entschieden"));
    t.weitermachen("1 von 5 entschieden");
    t.geladen();
    t.klick("Vergleichen");
    let vorher = offen(&t);
    let fotos = t.z().vergleich.clone().unwrap().fotos;
    assert_eq!(fotos.len(), 3);
    t.bis("Fehler", |t| t.p().bilder.fehler(&fotos[1]).is_some());
    // Auch groß geht es daran vorbei
    t.klick("sbild");
    for stelle in ["2 von 3", "3 von 3"] {
        t.taste(Key::ArrowRight);
        assert!(t.sichtbar(stelle), "{:?}", t.texte());
    }
    t.taste(Key::Escape);

    t.taste(Key::Num1);
    t.taste(Key::Num2);
    t.taste(Key::Enter);
    assert_eq!((t.ja(), t.aktuell()), (2, "IMG_5"));
    let genannt = |h: &Hinweis| matches!(h, Hinweis::Fehler(text) if text.starts_with("IMG_3 "));
    t.bis("Meldung", |t| t.p().hinweise.iter().any(genannt));
    t.bis("das andere Bild", |t| t.ziel().len() == 1);

    t.taste(Key::Backspace);
    assert_eq!(offen(&t), vorher);
    t.bis("kein Bild mehr", |t| t.ziel().is_empty());
    assert_eq!(t.originale(), originale);
}
