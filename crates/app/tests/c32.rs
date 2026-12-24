//! Leiste für den Text: Datum, Ort, Notiz und Hintergrund stehen auf der fertigen Datei.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use eframe::egui::{Key, Pos2, Rect, pos2};
use image::RgbImage;
use kern::{
    auswahl::{Hintergrund, TextTeil},
    zustand::Werkzeug,
};
use oberflaeche::{ansicht::aussuchen::karte, kennung};
use programm::{Test, nah};

/// Wo sich zwei fertige Bilder deutlich unterscheiden, als Anteil des Bildes.
fn unterschied(a: &RgbImage, b: &RgbImage) -> Rect {
    assert_eq!(a.dimensions(), b.dimensions());
    let mut wo = Rect::NOTHING;
    for ((x, y, a), b) in a.enumerate_pixels().zip(b.pixels()) {
        if a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 60) {
            wo.extend_with(pos2(x as f32, y as f32));
        }
    }
    let (b, h) = (a.width() as f32, a.height() as f32);
    Rect::from_min_max(
        pos2(wo.min.x / b, wo.min.y / h),
        pos2(wo.max.x / b, wo.max.y / h),
    )
}

/// Wo dieser Text auf dem Foto im Fenster steht, als Anteil des Bildes.
fn auf_dem_foto(t: &Test, text: &str) -> Rect {
    let bild = karte::lage(&t.h.ctx).unwrap().ausschnitt;
    let mut alle = kennung::aufgezeichnet(&t.h.ctx).into_iter();
    let hier = alle.find(|m| {
        bild.contains_rect(m.lage) && m.text.as_ref().is_some_and(|t| t.text.contains(text))
    });
    let lage = hier
        .unwrap_or_else(|| panic!("{text}: {:?}", t.texte()))
        .lage;
    let anteil = |p: Pos2| ((p - bild.min) / bild.size()).to_pos2();
    Rect::from_min_max(anteil(lage.min), anteil(lage.max))
}

#[test]
fn text_mit_hintergrund_kommt_in_die_datei_und_bleibt_bei_zurueck() {
    let mut t = Test::mit_messfotos("c32");
    let originale = t.originale();
    // Die Leiste nur zu öffnen, ändert kein Bild.
    let leer = t.stand();
    t.klick("Text");
    assert_eq!(t.z().werkzeug, Some(Werkzeug::Text));
    assert!(t.stand() == leer);
    let bearbeitet = t.bearbeitung();
    let ohne = t.ja_ergibt(None);
    t.ja_zuruecknehmen(&bearbeitet);

    t.klick("chip:datum");
    t.klick("chip:ort");
    t.tippen("Rügen");
    t.taste(Key::Escape);
    t.klick("chip:notiz");
    t.tippen("Am Strand");
    t.taste(Key::Escape);
    t.klick("pop:tgrund");
    t.klick("Kasten");
    t.schuss("text");
    t.taste(Key::Escape);
    let bearbeitet = t.bearbeitung();
    assert_eq!(bearbeitet.notiz, "Am Strand");
    let text = t.a().text.clone();
    assert!(text.an && text.hat(TextTeil::Datum) && text.hat(TextTeil::Notiz));
    assert_eq!(text.stil.hintergrund, Hintergrund::Kasten);

    t.neu_starten();
    assert_eq!(t.bearbeitung(), bearbeitet);
    assert!(t.a().text == text);
    assert_eq!(t.a().ordner[0].ort, "Rügen");
    let zu_sehen = auf_dem_foto(&t, "Am Strand");
    let mit = t.ja_ergibt(Some(&ohne));
    let wo = unterschied(&ohne, &mit);
    assert!(wo.is_positive(), "kein Text im Bild");
    // Der Kasten ragt ein wenig über die Schrift hinaus.
    assert!(
        wo.expand(0.01).contains_rect(zu_sehen),
        "{wo} statt {zu_sehen}"
    );
    let rand = wo.size() - zu_sehen.size();
    assert!(rand.max_elem() < 0.12, "{wo} statt {zu_sehen}");
    nah(
        &[wo.center().x, wo.center().y],
        &[zu_sehen.center().x, zu_sehen.center().y],
        0.05,
    );

    // Zurück nimmt nur das Ja zurück, auch nach einem Neustart. Danach geht es dort weiter.
    t.neu_starten();
    t.ja_zuruecknehmen(&bearbeitet);
    assert!(t.a().text == text);
    t.taste(Key::T);
    t.tab_bis("text-notiz");
    t.tippen(" im Sommer");
    t.taste(Key::Escape);
    assert_eq!(t.bearbeitung().notiz, "Am Strand im Sommer");
    let laenger = t.ja_ergibt(Some(&mit));
    assert!(unterschied(&mit, &laenger).is_positive());
    // Das nächste Foto trägt sein Datum und den Ort des Ordners, aber nicht diese Notiz.
    t.geladen();
    assert_eq!(t.bearbeitung().notiz, "");
    let texte = t.texte().join(" ");
    assert!(texte.contains("2. Juli 2025") && texte.contains("Rügen"));
    assert!(!texte.contains("Strand"), "{texte}");
    assert_eq!(t.originale(), originale);
}
