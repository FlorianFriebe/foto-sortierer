//! Leiste für Licht und Farbe (C31).
//!
//! Oben die vier Regler, darunter Vorher/Nachher, Automatisch, Übertragen und Zurücksetzen.
//! Gerechnet wird außerhalb: Jede Änderung geht als Befehl an `kern`, das Foto folgt von selbst.

use egui::{Align, Align2, Layout, Rect, Ui, UiBuilder, pos2, vec2};
use kern::{auswahl::Licht, befehl::Befehl};

use crate::{
    Aussehen,
    ansicht::Blatt,
    symbole::Symbol,
    tasten::Aktion,
    teile::{Art, Knopf, Regler, Reglerart, Teil, Umschaltung, Untergrund, taste},
};

/// `.hoch .zus { padding: 10px 12px; gap: 10px }`
const RAND: egui::Vec2 = vec2(12.0, 10.0);
const ZEILE: f32 = 44.0;
const ZEILENLUFT: f32 = 10.0;
/// Zwischen den Reglern
const REGLERLUFT: f32 = 24.0;
/// Zwischen den Knöpfen
const LUFT: f32 = 8.0;
const KNOPF: f32 = 40.0;
/// `.vn { min-width: 190px }`
const VORHER_NACHHER: f32 = 190.0;

type Wert = fn(&mut Licht) -> &mut i8;
const REGLER: [(&str, &str, Wert); 4] = [
    ("hell", "Helligkeit", |l| &mut l.hell),
    ("kon", "Kontrast", |l| &mut l.kontrast),
    ("war", "Wärme", |l| &mut l.waerme),
    ("sat", "Sättigung", |l| &mut l.saettigung),
];

/// Platz: im Werkzeugfeld der unteren Leiste.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let platz = ui.max_rect().shrink2(RAND);
    let oben = platz.with_max_y(platz.top() + ZEILE);
    let unten = oben.translate(vec2(0.0, ZEILE + ZEILENLUFT));
    regler(ui, oben, blatt);
    knoepfe(ui, unten, blatt);
}

fn regler(ui: &mut Ui, zeile: Rect, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some((auswahl, foto)) = z.aktiv().zip(z.aktuell()) else {
        return;
    };
    let vorher = z.bearbeitung(auswahl, foto).licht;
    let mut licht = vorher;
    let breite = (zeile.width() - 3.0 * REGLERLUFT) / 4.0;
    for (nr, (teil, name, wert)) in REGLER.into_iter().enumerate() {
        let ab = zeile.left() + nr as f32 * (breite + REGLERLUFT);
        let lage = Rect::from_min_size(pos2(ab, zeile.top()), vec2(breite, zeile.height()));
        let wert = wert(&mut licht);
        let mut zahl = f32::from(*wert);
        let regler = Regler::neu(teil, name, &mut zahl, -50.0..=50.0).art(Reglerart::Leiste);
        ui.put(lage, regler);
        *wert = zahl as i8;
    }
    if licht != vorher {
        blatt.befehl(Befehl::LichtSetzen(licht));
    }
}

fn knoepfe(ui: &mut Ui, zeile: Rect, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some((auswahl, foto)) = z.aktiv().zip(z.aktuell()) else {
        return;
    };
    let einstellungen = &z.einstellungen;
    let licht = z.bearbeitung(auswahl, foto).licht;
    let Aussehen { farben, tasten, .. } = Aussehen::von(ui.ctx());
    let feld = |teil, text| Knopf::neu(teil, text).art(Art::Feld).auf(Untergrund::Feld);

    // Ganz rechts, damit für die anderen feststeht, wie viel Platz bleibt
    let hinweis = match Aktion::Zuruecksetzen.hinweis(einstellungen) {
        Some(taste) => format!("Zurücksetzen ({taste})"),
        None => "Zurücksetzen".to_owned(),
    };
    let ort = Rect::from_min_max(
        pos2(zeile.right() - KNOPF, zeile.center().y - KNOPF / 2.0),
        pos2(zeile.right(), zeile.center().y + KNOPF / 2.0),
    );
    let zurueck = Knopf::rund("zurueck", &hinweis, Symbol::Zuruecksetzen)
        .art(Art::Feld)
        .auf(Untergrund::Feld)
        .innen(11.0);
    let zurueck = ui.put(ort, zurueck);

    let nebeneinander = Layout::left_to_right(Align::Center);
    let rest = zeile.with_max_x(ort.left() - LUFT);
    let mut reihe = ui.new_child(UiBuilder::new().max_rect(rest).layout(nebeneinander));
    let ui = &mut reihe;
    ui.spacing_mut().item_spacing.x = LUFT;

    let teile = [
        Teil::text("Vorher").wert("1"),
        Teil::text("Nachher").wert("0"),
    ];
    let umschaltung = Umschaltung::neu("vn", &teile, usize::from(!z.original))
        .auf(Untergrund::Feld)
        .breite(VORHER_NACHHER)
        .gemeldet_als("seg vn");
    if let Some(neu) = umschaltung.zeige(ui) {
        blatt.befehl(Befehl::VorherZeigen(neu == 0));
    }
    if let Some(wort) = Aktion::Vorher.hinweis(einstellungen).filter(|_| tasten) {
        let ort = pos2(ui.cursor().left(), zeile.center().y);
        let lage = taste(ui, ort, Align2::LEFT_CENTER, &wort, farben.text);
        ui.add_space(lage.width() + 2.0 * LUFT);
    }

    let wort = Aktion::Automatisch.hinweis(einstellungen);
    let knopf = feld("auto", "Automatisch")
        .symbol(Symbol::Zauberstab)
        .an(licht.automatisch);
    let knopf = match &wort {
        Some(wort) => knopf.taste(wort),
        None => knopf,
    };
    if ui.add(knopf).clicked() {
        // Der Knopf zeigt es selbst, die Meldung ist für die Taste gedacht
        blatt.befehl(Befehl::LichtSetzen(Licht {
            automatisch: !licht.automatisch,
            ..licht
        }));
    }
    if z.aehnliche(auswahl, foto).iter().any(|f| f != foto) {
        let knopf = feld("uebern", "Auf ähnliche übertragen").symbol(Symbol::Kopie);
        if ui.add(knopf).clicked() {
            blatt.befehl(Befehl::AufAehnlicheUebertragen);
        }
    }
    let knopf = feld("ordnerl", "Auf ganzen Ordner")
        .symbol(Symbol::OrdnerOffen)
        .hinweis("Licht und Farbe auf alle Fotos in diesem Ordner übertragen");
    if ui.add(knopf).clicked() {
        blatt.befehl(Befehl::LichtAufOrdner);
    }

    if zurueck.clicked() {
        blatt.befehl(Befehl::Zuruecksetzen);
    }
}
