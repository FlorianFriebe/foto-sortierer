//! Reiter „Qualität“ (B23): JPEG-Qualität, geschätzte Größe, Höchstgröße.

use egui::{Align, Ui, vec2};
use kern::{
    auswahl::AblageEinst,
    groesse::{Schaetzung, schaetzen},
};

use super::ablage::setzen;
use super::karte::{GRUPPE, klapp, satz, verlauf_beginnen};
use crate::{
    Aussehen,
    ansicht::Blatt,
    farben::{Tiefe, flaeche},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    teile::{Einheit, Regler, Schalter, Schrift},
};

/// Platz: im Innern der Karte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(a) = z.aktiv() else {
        return;
    };
    let anzahl = a
        .ziel
        .map_or_else(|| z.fotos(a).len(), |ziel| ziel as usize);
    let schaetzung = schaetzen(a, anzahl);
    je_bild(ui, schaetzung);
    ui.add_space(GRUPPE);

    verlauf_beginnen(ui.ctx(), "quali:wert");
    let mut qualitaet = f32::from(a.ablage.qualitaet);
    let regler = Regler::neu("quali", "JPEG-Qualität", &mut qualitaet, 40.0..=100.0)
        .einheit(Einheit::Prozent)
        .ausgang(f32::from(AblageEinst::default().qualitaet));
    if ui.add(regler).changed() {
        setzen(blatt, a, |ablage| {
            ablage.qualitaet = qualitaet.round() as u8;
        });
    }
    ui.add_space(GRUPPE);
    satz(ui, None, in_worten(a.ablage.qualitaet));
    ui.add_space(GRUPPE);

    let mut an = a.ablage.hoechstgroesse_an;
    let schalter = Schalter::neu("sgrenz", "Dateigröße begrenzen", &mut an);
    if ui.add(schalter).changed() {
        setzen(blatt, a, |ablage| ablage.hoechstgroesse_an = an);
    }
    klapp(ui, "grenze", a.ablage.hoechstgroesse_an, |ui| {
        verlauf_beginnen(ui.ctx(), "mb:wert");
        let mut mb = a.ablage.hoechstgroesse_mb;
        let regler = Regler::neu("mb", "Höchstens je Bild", &mut mb, 0.1..=10.0)
            .einheit(Einheit::Megabyte)
            .schritt(0.1)
            .ausgang(AblageEinst::default().hoechstgroesse_mb);
        if ui.add(regler).changed() {
            setzen(blatt, a, |ablage| ablage.hoechstgroesse_mb = mb);
        }
    });
    if let Some(text) = zusammen(schaetzung, anzahl) {
        ui.add_space(GRUPPE);
        satz(ui, None, &text);
    }
}

/// Große Zahl in der Mitte, darunter „je Bild“.
fn je_bild(ui: &mut Ui, schaetzung: Option<Schaetzung>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 77.5));
    let maler = ui.painter();
    flaeche(maler, lage, 16.0, farben.hoch, Tiefe::Flach, &farben);
    melden(ui.ctx(), || {
        Merkmal::neu("mbx", lage).grund(farben.hoch).ecken(16.0)
    });
    let text = schaetzung.map_or_else(
        || "Je nach Foto".to_owned(),
        |s| format!("etwa {} MB", megabyte(s.je_bild_mb, true)),
    );
    let oben = lage.top() + 14.0;
    let gross = lage.with_min_y(oben).with_max_y(oben + 31.2);
    Schrift::neu(26.0, Schnitt::Halbfett, farben.text)
        .gesperrt(-0.02)
        .schreiben(ui, maler, gross, Align::Center, &text);
    let unten = gross.translate(vec2(0.0, 31.2));
    let unten = unten.with_max_y(unten.top() + 20.3);
    Schrift::neu(GRUND, Schnitt::Normal, farben.leise).schreiben(
        ui,
        maler,
        unten,
        Align::Center,
        "je Bild",
    );
}

/// Unter einem Megabyte zählt bei einem einzelnen Bild auch die zweite Stelle.
fn megabyte(mb: f32, genau: bool) -> String {
    let stellen = if genau && mb < 1.0 { 2 } else { 1 };
    format!("{mb:.stellen$}").replace('.', ",")
}

fn in_worten(qualitaet: u8) -> &'static str {
    match qualitaet {
        90.. => "Kein sichtbarer Unterschied zum Original",
        75.. => "Sehr gut, auf dem Bilderrahmen kaum zu unterscheiden",
        60.. => "Ordentlich, feine Details werden weicher",
        _ => "Deutlich schwächer, dafür sehr kleine Dateien",
    }
}

fn zusammen(schaetzung: Option<Schaetzung>, anzahl: usize) -> Option<String> {
    let Some(s) = schaetzung else {
        return Some("Volle Auflösung, die Größe hängt vom Foto ab.".into());
    };
    if anzahl == 0 {
        return None;
    }
    let bilder = if anzahl == 1 {
        "1 Bild".to_owned()
    } else {
        format!("{anzahl} Bilder")
    };
    let greift = if s.grenze_greift {
        " Die Grenze greift, die Qualität sinkt dafür etwas."
    } else {
        ""
    };
    let mb = megabyte(s.zusammen_mb, false);
    Some(format!("Zusammen etwa {mb} MB für {bilder}.{greift}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groessen_und_saetze_wie_im_prototyp() {
        let s = |je_bild_mb, zusammen_mb, grenze_greift| {
            Some(Schaetzung {
                je_bild_mb,
                zusammen_mb,
                grenze_greift,
            })
        };
        assert_eq!(megabyte(0.654, true), "0,65");
        assert_eq!(megabyte(1.26, true), "1,3");
        assert_eq!(
            zusammen(s(0.65, 7.2, false), 11).unwrap(),
            "Zusammen etwa 7,2 MB für 11 Bilder."
        );
        assert_eq!(
            zusammen(s(0.1, 0.1, true), 1).unwrap(),
            "Zusammen etwa 0,1 MB für 1 Bild. Die Grenze greift, die Qualität sinkt dafür etwas."
        );
        assert_eq!(zusammen(s(0.65, 0.0, false), 0), None);
        assert!(zusammen(None, 0).unwrap().starts_with("Volle Auflösung"));
        for (qualitaet, anfang) in [(90, "Kein"), (89, "Sehr"), (74, "Orden"), (59, "Deut")] {
            assert!(in_worten(qualitaet).starts_with(anfang));
        }
    }
}
