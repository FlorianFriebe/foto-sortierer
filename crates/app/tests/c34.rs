//! Schrift, Farbe und Stile bis in die Datei, und alle Werkzeuge nacheinander an einem Foto.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use std::time::Duration;

use eframe::egui::{Key, PointerButton, Rect, Vec2, pos2, vec2};
use image::{Rgb, RgbImage, imageops};
use kern::{
    auswahl::{Bearbeitung, Hintergrund, Schriftart},
    befehl::Hinweis,
    zustand::Werkzeug,
};
use oberflaeche::ansicht::aussuchen::{karte, text::auf_dem_foto};
use programm::{FOTO, GROSS, Test, foto, nah, unterschied};

/// Eine der üblichen Farben. Im Messfoto kommt sie nicht vor.
const BLAU: [u8; 3] = [0x1f, 0x5f, 0xa8];

fn gefaerbt(bild: &RgbImage, farbe: [u8; 3]) -> usize {
    let nah = |p: &&Rgb<u8>| p.0.iter().zip(farbe).all(|(a, b)| a.abs_diff(b) < 14);
    bild.pixels().filter(nah).count()
}

#[test]
fn schrift_farbe_und_stil_kommen_in_die_datei_und_bleiben_bei_zurueck() {
    let mut t = Test::mit_messfotos("c34");
    let originale = t.originale();
    t.klick("Text");
    t.klick("chip:notiz");
    t.tippen("Am Strand");
    t.taste(Key::Escape);
    let schlicht = t.bearbeitung();
    let weiss = t.ja_ergibt(None);
    assert!(gefaerbt(&weiss, [255; 3]) > 500);
    assert_eq!(gefaerbt(&weiss, BLAU), 0);
    t.ja_zuruecknehmen(&schlicht);

    t.klick("pop:schriftart");
    t.schuss("schriften");
    t.klick("Handschrift");
    t.regler("tg", Key::ArrowRight, 10);
    t.klick("pop:farbe_tf");
    t.schuss("farbauswahl");
    t.klick("fw:#1f5fa8");
    t.taste(Key::Escape);
    // Alles auf einmal unter einem Namen gemerkt
    t.klick("pop:stile");
    t.tab_bis("stn");
    t.tippen("Urlaub");
    t.klick("stilneu");
    t.schuss("schrift");
    let text = t.a().text.clone();
    let stil = text.stil.clone();
    assert_eq!(
        (stil.schriftart, stil.groesse, stil.farbe),
        (Schriftart::Handschrift, 150, BLAU)
    );

    t.neu_starten();
    assert!(t.a().text == text);
    let gemerkt = &t.z().einstellungen;
    assert_eq!(gemerkt.stile.len(), 1);
    assert_eq!(gemerkt.stile[0].name, "Urlaub");
    assert!(gemerkt.stile[0].stil == stil);
    assert_eq!(gemerkt.farben_zuletzt, [BLAU]);
    let blau = t.ja_ergibt(Some(&weiss));
    assert!(gefaerbt(&blau, BLAU) > 500);
    assert_eq!(gefaerbt(&blau, [255; 3]), 0);
    assert!(unterschied(&weiss, &blau).is_positive());

    // Ein mitgelieferter Stil sieht anders aus, der gemerkte bringt genau die Datei von eben.
    t.neu_starten();
    t.ja_zuruecknehmen(&schlicht);
    assert!(t.a().text == text);
    t.taste(Key::T);
    t.klick("pop:stile");
    t.klick("stil:0");
    assert!(t.a().text.stil != stil);
    let anders = t.ja_ergibt(Some(&blau));
    assert_eq!(gefaerbt(&anders, BLAU), 0);
    t.ja_zuruecknehmen(&schlicht);
    t.klick("pop:stile");
    t.schuss("stile");
    t.klick("Urlaub");
    assert!(t.a().text.stil == stil);
    assert!(t.ja_ergibt(Some(&anders)) == blau, "nicht dieselbe Datei");
    assert_eq!(t.originale(), originale);
}

/// Mittlere Abweichung je Farbwert zwischen dem Fenster in `lage` und der verkleinerten Datei,
/// verschoben um so viele Punkte. Gezählt wird nur in `teil`, einem Anteil des Bildes, und ohne
/// die runden Ecken der Karte.
fn abweichung(fenster: &RgbImage, lage: Rect, datei: &RgbImage, teil: Rect, weg: [i32; 2]) -> f32 {
    let (b, h) = (lage.width().round() as u32, lage.height().round() as u32);
    let soll = imageops::resize(datei, b, h, imageops::FilterType::Triangle);
    let (mut summe, mut zahl) = (0.0, 0.0);
    for (x, y, punkt) in soll.enumerate_pixels() {
        let (am_rand, oben) = (x.min(b - 1 - x), y.min(h - 1 - y));
        let ort = pos2(x as f32 / b as f32, y as f32 / h as f32);
        if am_rand.min(oben) < 6 || (am_rand < 30 && oben < 30) || !teil.contains(ort) {
            continue;
        }
        let hier = [(lage.min.x, x, weg[0]), (lage.min.y, y, weg[1])]
            .map(|(ecke, i, weg)| (ecke.round() as i32 + i as i32 + weg) as u32);
        let ist = fenster.get_pixel(hier[0], hier[1]);
        for i in 0..3 {
            summe += (f32::from(ist[i]) - f32::from(punkt[i])).abs();
            zahl += 1.0;
        }
    }
    summe / zahl
}

/// Das Fenster und wo darin das Bild liegt, wenn alles nachgeladen und jede Meldung weg ist.
fn vorschau(t: &mut Test) -> (RgbImage, Rect) {
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(100));
        t.ruhen();
    }
    let lage = karte::lage(&t.h.ctx).unwrap().ausschnitt;
    let bild = image::DynamicImage::ImageRgba8(t.h.render().unwrap());
    (bild.into_rgb8(), lage)
}

/// Zuschnitt, Horizont, Anpassen und Text an einem Foto: Die Datei zeigt, was im Fenster zu sehen
/// war, und Schritt für Schritt geht es zurück bis zum Anfang.
#[test]
fn alle_werkzeuge_an_einem_foto_und_zurueck_bis_zum_anfang() {
    let mut t = Test::mit_fotos("c34-alles", GROSS, 3, |ordner| {
        for nr in 1..=3 {
            let name = format!("IMG_{nr}.jpg");
            foto(ordner, &name, (2400, 1600), nr, 0.0, Some(nr));
        }
        vec![ordner.to_owned()]
    });
    t.mit_maus_starten();
    let originale = t.originale();
    let leer = t.bearbeitung();
    let unberuehrt = t.ja_ergibt(None);
    t.ja_zuruecknehmen(&leer);

    // Horizont, dann Zuschnitt
    t.taste(Key::X);
    let um = Vec2::angled(3_f32.to_radians()) * 160.0;
    t.ziehen(FOTO, um);
    t.knopf(FOTO + um, PointerButton::Primary, false);
    t.ruhen();
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
    t.klick("4:3");
    t.regler("z", Key::ArrowRight, 3);
    t.taste(Key::Escape);
    // Anpassen, auch für die anderen Fotos
    t.taste(Key::L);
    t.regler("hell", Key::ArrowRight, 20);
    t.regler("sat", Key::ArrowRight, 25);
    t.klick("Auf ganzen Ordner");
    let mit_licht = |t: &Test| {
        let fotos = t.z().fotos(t.a());
        let hell = |f: &&_| t.z().bearbeitung(t.a(), f).licht.hell == 20;
        fotos.iter().map(|f| &f.id).filter(hell).count()
    };
    assert_eq!(mit_licht(&t), 3);
    t.taste(Key::Escape);
    // Text mit Schrift, Stil und Platz
    t.taste(Key::T);
    t.klick("chip:notiz");
    t.tippen("Ein Tag am Meer");
    t.taste(Key::Escape);
    t.klick("pop:stile");
    t.klick("stil:1");
    t.klick("pop:schriftart");
    t.klick("Schmal");
    t.klick("tp:0.5/0");
    t.klick("pop:tgrund");
    t.klick("Kasten");
    t.taste(Key::Escape);
    t.schuss("alles");
    t.taste(Key::Escape);
    assert_eq!(t.z().werkzeug, None);

    let fertig = t.bearbeitung();
    let text = t.a().text.clone();
    nah(&[fertig.begradigen, fertig.zoom], &[-3.0, 1.3], 0.06);
    assert_eq!(fertig.form, Some([4.0, 3.0]));
    assert_eq!((fertig.licht.hell, fertig.licht.saettigung), (20, 25));
    assert_eq!(fertig.notiz, "Ein Tag am Meer");
    assert_eq!(text.stil.schriftart, Schriftart::Schmal);
    assert_eq!(text.stil.hintergrund, Hintergrund::Kasten);

    // Nach einem Neustart zeigt das Fenster dasselbe wie danach die Datei.
    t.neu_starten();
    assert_eq!(t.bearbeitung(), fertig);
    assert!(t.a().text == text);
    let (_, satz) = auf_dem_foto(t.z(), t.z().aktuell().unwrap()).unwrap();
    let [x, y, b, h] = satz.kasten;
    let kasten = Rect::from_min_size(pos2(x, y), vec2(b, h));
    let ganz = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let (fenster, lage) = vorschau(&mut t);
    let datei = t.ja_ergibt(Some(&unberuehrt));
    let form = datei.width() as f32 / datei.height() as f32;
    nah(&[form, lage.aspect_ratio()], &[4.0 / 3.0; 2], 0.01);
    for (was, teil) in [("Bild", ganz), ("Text", kasten)] {
        let hier = abweichung(&fenster, lage, &datei, teil, [0, 0]);
        println!("{was}: {hier}");
        assert!(hier < 6.0, "{was}: {hier}");
        for weg in [[3, 0], [-3, 0], [0, 3], [0, -3]] {
            let daneben = abweichung(&fenster, lage, &datei, teil, weg);
            assert!(daneben > hier * 1.2, "{was} {weg:?}: {daneben} und {hier}");
        }
    }

    // Zurück, auch nach einem Neustart: erst das Ja, dann das Übertragene, dann der Horizont.
    t.neu_starten();
    t.ja_zuruecknehmen(&fertig);
    t.taste(Key::Backspace);
    assert_eq!((mit_licht(&t), t.bearbeitung()), (1, fertig.clone()));
    t.taste(Key::Backspace);
    assert_eq!(t.bearbeitung().begradigen, 0.0);
    assert_eq!(t.bearbeitung().licht, fertig.licht);
    t.hinweise_leeren();
    t.taste(Key::Backspace);
    assert_eq!(t.p().hinweise, [Hinweis::NichtsRueckgaengig]);
    // Regler, Format und Text stellt jede Leiste selbst zurück.
    t.taste(Key::L);
    t.klick("zurueck");
    t.taste(Key::Escape);
    t.taste(Key::Z);
    t.klick("zurueck");
    t.taste(Key::Escape);
    t.taste(Key::T);
    t.klick("chip:notiz");
    if t.a().text.an {
        t.klick("chip:notiz");
    }
    t.taste(Key::Escape);
    assert!(!t.a().text.an);
    // Nur die Notiz bleibt gemerkt, falls sie wieder eingeschaltet wird.
    let ohne_notiz = |t: &Test| Bearbeitung {
        notiz: String::new(),
        ..t.bearbeitung()
    };
    assert_eq!(ohne_notiz(&t), leer);
    assert_eq!(mit_licht(&t), 0);
    assert!(
        t.ja_ergibt(Some(&datei)) == unberuehrt,
        "nicht wie am Anfang"
    );
    t.taste(Key::Backspace);
    assert_eq!((t.ja(), t.aktuell()), (0, "IMG_1"));
    assert_eq!(ohne_notiz(&t), leer);
    assert_eq!(t.originale(), originale);
}
