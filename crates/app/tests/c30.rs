//! Horizont: gezeichnet oder von allein gefunden, die fertige Datei ist gerade.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use eframe::egui::{Key, Modifiers, PointerButton, Vec2};
use image::{Rgb, RgbImage};
use kern::{befehl::Hinweis, zustand::Werkzeug};
use programm::{FOTO, GROSS, Test, nah, neigung, speichern};

#[test]
fn gezeichneter_horizont_kommt_in_die_datei_und_bleibt_bei_zurueck() {
    let mut t = Test::mit_messfotos("c30");
    let originale = t.originale();
    // Die Linie fällt nach rechts um fünf Grad, wie der Horizont auf einem schiefen Foto.
    t.taste(Key::X);
    assert!(t.z().horizont);
    let um = Vec2::angled(5_f32.to_radians()) * 160.0;
    t.ziehen(FOTO, um);
    t.schuss_jetzt("linie");
    t.knopf(FOTO + um, PointerButton::Primary, false);
    t.ruhen();
    t.schuss("gerade");
    let bearbeitet = t.bearbeitung();
    nah(&[bearbeitet.begradigen], &[-5.0], 0.051);

    t.neu_starten();
    assert_eq!(t.bearbeitung(), bearbeitet);
    let gerade = t.ja_ergibt(None);
    nah(&[neigung(&gerade)], &[5.0], 0.3);

    // Die Rücktaste nimmt erst das Ja zurück, dann den Winkel, auch nach einem Neustart.
    t.neu_starten();
    t.ja_zuruecknehmen(&bearbeitet);
    t.taste(Key::Backspace);
    assert_eq!(t.bearbeitung().begradigen, 0.0);
    let schief = t.ja_ergibt(Some(&gerade));
    nah(&[neigung(&schief)], &[0.0], 0.3);
    assert_eq!(t.originale(), originale);
}

/// Um so viele Pixel liegt die Kante zwischen Himmel und Meer rechts tiefer als links.
fn gefaelle(bild: &RgbImage) -> f32 {
    let kante = |x: u32| {
        let hell = (0..bild.height()).filter(|y| bild.get_pixel(x, *y).0[2] > 160);
        hell.count() as f32
    };
    let b = bild.width();
    kante(b * 9 / 10) - kante(b / 10)
}

#[test]
fn von_allein_gefundener_horizont_kommt_in_die_datei() {
    let mut t = Test::mit_fotos("c30-allein", GROSS, 1, |ordner| {
        let meer = RgbImage::from_fn(2400, 1600, |x, y| {
            let kante = 800.0 + (x as f32 - 1200.0) * 4_f32.to_radians().tan();
            Rgb(if (y as f32) < kante {
                [150, 190, 230]
            } else {
                [30, 60, 90]
            })
        });
        speichern(ordner, "IMG_1.jpg", &meer, 1);
        vec![ordner.to_owned()]
    });
    t.mit_maus_starten();
    t.hinweise_leeren();
    t.taste_mit(Key::X, Modifiers::SHIFT);
    t.bis("Horizont", |t| !t.p().hinweise.is_empty());
    let bearbeitet = t.bearbeitung();
    nah(&[bearbeitet.begradigen], &[-4.0], 0.3);
    assert!(matches!(t.p().hinweise[..], [Hinweis::Begradigt(_)]));
    assert_eq!(t.z().werkzeug, None, "von allein öffnet nichts");
    t.ruhen();
    t.schuss("allein");
    let gerade = t.ja_ergibt(None);
    let grad = (gefaelle(&gerade) / (gerade.width() as f32 * 0.8)).atan();
    nah(&[grad.to_degrees()], &[0.0], 0.3);

    t.ja_zuruecknehmen(&bearbeitet);
    t.taste(Key::Z);
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
    t.klick("undo");
    assert_eq!(t.bearbeitung().begradigen, 0.0);
    let schief = t.ja_ergibt(Some(&gerade));
    let grad = (gefaelle(&schief) / (schief.width() as f32 * 0.8)).atan();
    nah(&[grad.to_degrees()], &[4.0], 0.3);
}
