//! Programmstart: Fenster öffnen und alles zusammensetzen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::Duration;

use ablage::orte::Orte;
use ablage::sperre::{Sperre, Start, sperren};

struct Programm;

impl eframe::App for Programm {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _: &mut eframe::Frame) {
        oberflaeche::zeichnen(ui);
    }
}

/// Läuft das Programm schon, kommt dessen Fenster nach vorn und dieser Start endet.
fn einmal_starten(orte: &Orte) -> Option<Option<Sperre>> {
    // Das erste Programm hat vielleicht noch kein Fenster.
    for _ in 0..30 {
        match sperren(orte) {
            Ok(Start::Frei(sperre)) => return Some(Some(sperre)),
            Ok(Start::Laeuft(Some(nummer))) if system::fenster::nach_vorn(nummer) => return None,
            Ok(Start::Laeuft(_)) => std::thread::sleep(Duration::from_millis(100)),
            // Lässt sich nichts sperren, ist ein Start ohne Sperre besser als keiner.
            Err(_) => return Some(None),
        }
    }
    None
}

fn main() -> eframe::Result {
    system::ohne_laufwerksdialoge();
    let Some(_sperre) = einmal_starten(&Orte::vorgabe()) else {
        return Ok(());
    };
    let fenster = eframe::egui::ViewportBuilder::default()
        .with_title(oberflaeche::NAME)
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([980.0, 620.0]);
    eframe::run_native(
        oberflaeche::NAME,
        eframe::NativeOptions {
            viewport: fenster,
            ..Default::default()
        },
        Box::new(|_| Ok(Box::new(Programm))),
    )
}
