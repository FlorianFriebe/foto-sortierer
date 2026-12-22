//! Programmstart: Fenster öffnen und alles zusammensetzen.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

struct Programm;

impl eframe::App for Programm {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _: &mut eframe::Frame) {
        oberflaeche::zeichnen(ui);
    }
}

fn main() -> eframe::Result {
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
