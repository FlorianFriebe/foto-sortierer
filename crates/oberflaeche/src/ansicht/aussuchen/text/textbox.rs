//! Spalte „Textbox“ (C33): Ausrichtung, Breite, Umbruch.

use egui::Ui;
use kern::{
    auswahl::{Ausrichtung, TextStil, Umbruch},
    befehl::Befehl,
};

use super::{hier, reihe, stil, textplatz, ueberschrift};
use crate::{
    ansicht::Blatt,
    symbole::Zeilen,
    teile::{
        Auswahlliste, Bild, Einheit, Eintrag, Regler, Reglerart, Teil, Umschaltung, Untergrund,
    },
};

const SEITEN: [(Ausrichtung, &str, &str, Zeilen); 4] = [
    (Ausrichtung::Links, "Links", "Linksbündig", Zeilen::Links),
    (Ausrichtung::Mitte, "Mitte", "Zentriert", Zeilen::Mitte),
    (
        Ausrichtung::Rechts,
        "Rechts",
        "Rechtsbündig",
        Zeilen::Rechts,
    ),
    (Ausrichtung::Block, "Block", "Blocksatz", Zeilen::Block),
];

const ARTEN: [(Umbruch, Eintrag<'static>); 3] = [
    eintrag(
        Umbruch::AnWoertern,
        "tum:An Wörtern",
        "An Wörtern",
        "Neue Zeile zwischen zwei Wörtern",
    ),
    eintrag(
        Umbruch::MitSilbentrennung,
        "tum:Mit Silbentrennung",
        "Mit Silbentrennung",
        "Lange Wörter werden getrennt, gut für Blocksatz",
    ),
    eintrag(
        Umbruch::NurBeiEnter,
        "tum:Nur bei Enter",
        "Nur bei Enter",
        "Du bestimmst jede Zeile. Zu lange Zeilen werden kleiner.",
    ),
];

const fn eintrag(
    art: Umbruch,
    teil: &'static str,
    text: &'static str,
    erklaerung: &'static str,
) -> (Umbruch, Eintrag<'static>) {
    let eintrag = Eintrag {
        teil,
        text,
        erklaerung: Some(erklaerung),
    };
    (art, eintrag)
}

/// Platz: die vierte Spalte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some((gilt, [x, _])) = stil(blatt.z).zip(textplatz(blatt.z)) else {
        return;
    };
    let mut neu: TextStil = gilt.clone();
    let spalte = ui.max_rect();
    ueberschrift(ui, "Textbox");

    let teile = SEITEN.map(|(_, wert, name, bild)| Teil::bild(wert, name, Bild::Zeilen(bild)));
    let jetzt = gilt.ausrichtung_bei(x);
    let jetzt = SEITEN.iter().position(|(seite, ..)| *seite == jetzt);
    let gewaehlt = hier(ui, reihe(spalte, 0), true, |ui| {
        Umschaltung::neu("tal", &teile, jetzt.unwrap_or(0))
            .auf(Untergrund::Feld)
            .gemeldet_als("seg ico al")
            .breite(spalte.width())
            .hoehe(36.0)
            .symbolgroesse(17.0)
            .gleich_breit()
            .zeige(ui)
    });
    if let Some(nr) = gewaehlt {
        neu.ausrichtung = Some(SEITEN[nr].0);
    }

    let mit_breite = gilt.umbruch != Umbruch::NurBeiEnter;
    hier(ui, reihe(spalte, 1), mit_breite, |ui| {
        let mut zahl = f32::from(gilt.breite);
        let regler = Regler::neu("tbr", "Breite", &mut zahl, 15.0..=100.0)
            .einheit(Einheit::Prozent)
            .ausgang(100.0)
            .art(Reglerart::Schmal);
        if ui.add(regler).changed() {
            neu.breite = zahl as u8;
        }
    });

    let eintraege = ARTEN.map(|(_, eintrag)| eintrag);
    let jetzt = ARTEN.iter().position(|(art, _)| *art == gilt.umbruch);
    let gewaehlt = hier(ui, reihe(spalte, 2), true, |ui| {
        Auswahlliste::neu("pop:tumbr", "Umbruch", &eintraege, jetzt.unwrap_or(0))
            .offen_dunkler()
            .zeige(ui)
    });
    if let Some(nr) = gewaehlt {
        neu.umbruch = ARTEN[nr].0;
    }
    if neu != *gilt {
        blatt.befehl(Befehl::StilSetzen(neu));
    }
}
