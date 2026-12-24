//! Aufträge, die weder `kern` noch die Arbeiter erledigen: Dialoge, Explorer, Vollbild, Updates.
//!
//! Jede Datei ist für einen Bereich zuständig. Was dauert, läuft mit [`Rueckweg::im_hintergrund`]
//! und meldet sich mit einem [`Befehl`] zurück.

pub mod export;
pub mod farben;
pub mod foto;
pub mod gleiches;
pub mod kontrolle;
pub mod ordner;
pub mod programm;
pub mod start;
pub mod stil;
pub mod text;
pub mod toene;
pub mod uebergabe;
pub mod uebernahme;

use std::sync::mpsc::Sender;

use ablage::uebernahme::Quelle;
use eframe::egui::{Context, ViewportCommand};
use kern::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use kern::zustand::Zustand;
use oberflaeche::bilder::Bilder;

use crate::arbeiter::Arbeiter;

/// Bringt Befehle aus anderen Fäden zurück und weckt die Oberfläche.
#[derive(Clone)]
pub struct Rueckweg {
    sender: Sender<Befehl>,
    ctx: Context,
}

impl Rueckweg {
    pub fn neu(sender: Sender<Befehl>, ctx: Context) -> Self {
        Self { sender, ctx }
    }

    pub fn befehl(&self, befehl: Befehl) {
        // Ohne Empfänger ist das Programm schon am Ende.
        if self.sender.send(befehl).is_ok() {
            self.ctx.request_repaint();
        }
    }

    pub fn fehler(&self, text: impl Into<String>) {
        self.befehl(Befehl::Gemeldet(Meldung::Fehler(text.into())));
    }

    /// Für Dialoge, Netz und alles andere, was das Fenster nicht aufhalten darf.
    pub fn im_hintergrund(&self, arbeit: impl FnOnce(&Self) + Send + 'static) {
        let weg = self.clone();
        let faden = std::thread::Builder::new().spawn(move || arbeit(&weg));
        if let Err(fehler) = faden {
            self.fehler(format!("Das ging gerade nicht: {fehler}"));
        }
    }
}

/// Womit ein Auftrag arbeitet.
pub struct Werkzeug<'a> {
    pub ctx: &'a Context,
    pub z: &'a Zustand,
    pub arbeiter: &'a mut Arbeiter,
    pub bilder: &'a mut Bilder,
    pub rueckweg: &'a Rueckweg,
    pub hinweise: &'a mut Vec<Hinweis>,
    /// Wo der Bilderrahmen-Swiper speichert. Fehlt, wo es ihn nicht gibt.
    pub vorgaenger: Option<&'a Quelle>,
}

impl Werkzeug<'_> {
    pub(crate) fn fehlt(&mut self, was: &'static str) {
        self.hinweise.push(Hinweis::NochNichtGebaut(was));
    }
}

/// Erledigt, was [`Arbeiter`] zurückgibt.
pub fn ausfuehren(auftrag: Auftrag, w: &mut Werkzeug<'_>) {
    match auftrag {
        Auftrag::Hinweis(hinweis) => w.hinweise.push(hinweis),
        Auftrag::Vollbild(an) => w.ctx.send_viewport_cmd(ViewportCommand::Fullscreen(an)),
        Auftrag::OrdnerSuchen => ordner::suchen(w),
        Auftrag::OrdnerErsetzenSuchen { auswahl, alt } => start::ersatz_suchen(auswahl, alt, w),
        Auftrag::ZielordnerSuchen => ordner::ziel_suchen(w),
        Auftrag::ZielPruefen { auswahl, ort } => ordner::ziel_pruefen(auswahl, ort, w),
        Auftrag::OrdnerOeffnen(pfad) => ordner::oeffnen(&pfad, w),
        Auftrag::Exportieren(fotos) => export::exportieren(fotos, w),
        Auftrag::ExportSchreiben {
            auswahl,
            fotos,
            ort,
            bereit,
        } => export::schreiben(&auswahl, &fotos, ort, bereit, w),
        Auftrag::ExportAbbrechen => w.arbeiter.export_abbrechen(),
        Auftrag::Aussen(befehl) => aussen(*befehl, w),
        // Was sich am Bild ändert, merkt `foto::Anzeige` vor dem nächsten Zeichnen selbst
        Auftrag::Vorschau(_) => {}
        // Das erledigen die Arbeiter selbst und geben es nie zurück
        Auftrag::Laden(_)
        | Auftrag::Abgleichen(_)
        | Auftrag::Nummerieren(_)
        | Auftrag::NochEinmalAblegen
        | Auftrag::StandSichern(_)
        | Auftrag::StandSofortSichern(_)
        | Auftrag::StandAblegen(_)
        | Auftrag::EinstellungenSichern
        | Auftrag::OrdnerKlaeren(_)
        | Auftrag::OrdnerLesen { .. }
        | Auftrag::OrdnerErsetzenLesen { .. }
        | Auftrag::Auswerten(_)
        | Auftrag::HorizontSuchen(_) => {}
    }
}

fn aussen(befehl: Befehl, w: &mut Werkzeug<'_>) {
    match befehl {
        Befehl::StilAusgeben(_) | Befehl::StilEinlesen => stil::ausfuehren(befehl, w),
        Befehl::VorgaengerUebernehmen => uebernahme::ausfuehren(w),
        Befehl::AnCollageGeben => uebergabe::ausfuehren(w),
        befehl => programm::ausfuehren(befehl, w),
    }
}
