//! Leiste für den Zuschnitt: Format, Zoom, Winkel und Rand aus der Leiste zeigt die fertige Datei.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use eframe::egui::Key;
use kern::auswahl::{Lage, Rand};
use programm::{Test, gezeigter_teil, nah, neigung, stelle};

#[test]
fn format_zoom_winkel_und_rand_kommen_in_die_datei_und_bleiben_bei_zurueck() {
    let mut t = Test::mit_messfotos("c29");
    let originale = t.originale();
    t.klick("Zuschnitt");
    t.klick("Eigenes");
    t.klick("Merken");
    t.klick("1:1");
    t.regler("z", Key::ArrowRight, 5);
    assert!((t.bearbeitung().zoom - 1.5).abs() < 1e-3);
    t.schuss("format-und-zoom");
    let hell = t.heller_teil();
    let bearbeitet = t.bearbeitung();
    assert_eq!(bearbeitet.form, Some([1.0, 1.0]));

    t.neu_starten();
    assert_eq!(t.bearbeitung(), bearbeitet);
    assert_eq!(t.z().einstellungen.formate, [[7.0, 5.0]]);
    let datei = t.ja_ergibt(None);
    assert_eq!(datei.width(), datei.height());
    nah(&gezeigter_teil(&datei), &hell, 0.01);
    nah(&[neigung(&datei)], &[0.0], 0.3);

    // Zurück nimmt nur das Ja zurück, auch nach einem Neustart.
    t.neu_starten();
    t.ja_zuruecknehmen(&bearbeitet);
    t.taste(Key::Z);
    t.regler("fein", Key::ArrowRight, 40);
    let bearbeitet = t.bearbeitung();
    nah(&[bearbeitet.begradigen], &[4.0], 1e-3);
    t.schuss("winkel");
    let datei = t.ja_ergibt(Some(&datei));
    assert_eq!(datei.width(), datei.height());
    nah(&[neigung(&datei)], &[-4.0], 0.3);

    // Das ganze Foto auf Schwarz
    t.ja_zuruecknehmen(&bearbeitet);
    t.klick("zurueck");
    t.klick("Ganz");
    t.klick("rand");
    t.klick("Schwarz");
    t.schuss("ganz");
    t.taste(Key::Escape);
    t.taste(Key::Escape);
    let bearbeitet = t.bearbeitung();
    assert_eq!(
        (bearbeitet.lage, bearbeitet.rand),
        (Lage::Ganz, Rand::Schwarz)
    );
    let datei = t.ja_ergibt(Some(&datei));
    let (b, h) = datei.dimensions();
    nah(&[b as f32 / h as f32], &[16.0 / 9.0], 0.01);
    // 3:2 in 16:9: links und rechts bleibt je ein Zwölfeinhalbstel frei.
    let frei = (1.0 - 1.5 * 9.0 / 16.0) / 2.0;
    for x in [0.5 * frei, 1.0 - 0.5 * frei] {
        let ecke = datei.get_pixel((x * b as f32) as u32, h / 2);
        assert!(ecke.0.iter().all(|k| *k < 12), "{ecke:?}");
    }
    let innen = |x: f32| frei + x * (1.0 - 2.0 * frei);
    for ort in [[0.1, 0.1], [0.5, 0.5], [0.9, 0.9]] {
        nah(&stelle(&datei, [innen(ort[0]), ort[1]]), &ort, 0.01);
    }
    t.neu_starten();
    t.ja_zuruecknehmen(&bearbeitet);
    assert_eq!(t.originale(), originale);
}
