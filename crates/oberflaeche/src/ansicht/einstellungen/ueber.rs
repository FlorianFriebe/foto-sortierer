//! Bereich „Über das Programm“ (E44).

use egui::{Ui, Vec2};
use kern::{befehl::Befehl, version::Version, zustand::Update};

use super::{tasten::SPALTE, zeilen::eigene};
use crate::{
    ansicht::{Blatt, einfuehrung},
    teile::{Art, Knopf},
};

// Kennungen wie im Prototyp, dort hießen die Knöpfe nach ihrem Hinweis.
const UPDATES: &str = "toast:Updates: kommt im fertigen Programm.";
const EINFUEHRUNG: &str = "toast:Einführung: kommt im fertigen Programm.";
const VERKNUEPFUNG: &str = "toast:Verknüpfung: kommt im fertigen Programm.";
const MELDEN: &str = "toast:Problem melden: kommt im fertigen Programm.";

/// Platz: rechts neben der Navigation, rollt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let (wort, befehl) = match blatt.z.rundum.update {
        Update::Nichts => ("Jetzt suchen".to_owned(), Some(Befehl::UpdateSuchen)),
        Update::Sucht => ("Sucht …".to_owned(), None),
        Update::Gefunden(neu) => (format!("Version {neu} laden"), Some(Befehl::UpdateLaden)),
        Update::Laedt(_, prozent) => (format!("Lädt … {prozent} %"), None),
        Update::Bereit(_) => ("Neu starten".to_owned(), Some(Befehl::NeuStarten)),
    };
    let klein = "Nur dafür geht das Programm ins Internet.";
    let hier = format!("Du hast Version {}.", Version::laufende());
    eigene(ui, "Updates", klein, |ui| {
        let knopf = knopf(UPDATES, &wort).hinweis(&hier);
        if ui.add_enabled(befehl.is_some(), knopf).clicked()
            && let Some(befehl) = befehl
        {
            blatt.befehl(befehl);
        }
    });
    let klein = "Zeigt die wichtigsten Handgriffe.";
    eigene(ui, "Einführung", klein, |ui| {
        if ui.add(knopf(EINFUEHRUNG, "Noch einmal zeigen")).clicked() {
            einfuehrung::noch_einmal(ui.ctx(), blatt);
        }
    });
    eigene(ui, "Verknüpfung", "Symbol auf dem Desktop.", |ui| {
        let anlegen = knopf(VERKNUEPFUNG, "Anlegen").vorlesen("Verknüpfung anlegen");
        if ui.add(anlegen).clicked() {
            blatt.befehl(Befehl::VerknuepfungAnlegen);
        }
    });
    let klein = "Öffnet eine vorbereitete Nachricht.";
    eigene(ui, "Problem melden", klein, |ui| {
        let melden = knopf(MELDEN, "Melden").vorlesen("Problem melden");
        if ui.add(melden).clicked() {
            blatt.befehl(Befehl::ProblemMelden);
        }
    });
}

fn knopf<'a>(teil: &'a str, wort: &'a str) -> Knopf<'a> {
    Knopf::neu(teil, wort).art(Art::Normal).breite(SPALTE)
}
