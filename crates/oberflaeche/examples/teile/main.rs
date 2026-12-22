//! Musterseite: alle Bauteile in allen Zuständen, jedes lässt sich bedienen.
//!
//! `cargo run -p oberflaeche --example teile`, für das dunkle Aussehen mit `-- dunkel` am Ende.

mod muster;

use eframe::egui::{self, ScrollArea, ViewportBuilder};
use muster::{GROESSE, Muster};
use oberflaeche::{Aussehen, einrichten, farben::Farben};

struct Seite(Muster);

impl eframe::App for Seite {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let grund = Aussehen::von(ui.ctx()).farben.grund;
        ui.painter().rect_filled(ui.clip_rect(), 0.0, grund);
        ScrollArea::both().show(ui, |ui| {
            let ecke = ui.cursor().min;
            self.0.zeichnen(ui, ecke);
        });
    }
}

fn main() -> eframe::Result {
    let dunkel = std::env::args().any(|a| a == "dunkel");
    let optionen = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size([GROESSE.x + 12.0, 820.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Musterseite",
        optionen,
        Box::new(move |cc| {
            let aussehen = Aussehen {
                farben: Farben::neu(dunkel, Default::default()),
                ..Default::default()
            };
            einrichten(&cc.egui_ctx, aussehen);
            Ok(Box::new(Seite(Muster::neu(&cc.egui_ctx))))
        }),
    )
}
