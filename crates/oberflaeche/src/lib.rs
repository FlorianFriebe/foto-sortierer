//! Farben, Bauteile und Ansichten. Liest und schreibt keine Dateien.

pub mod eingabe;

/// Name des Programms, wie er in der Titelleiste steht.
pub const NAME: &str = "Foto-Sortierer";

/// Zeichnet das Fenster. Die Ansichten kommen mit den Paketen ab A15.
pub fn zeichnen(ui: &mut egui::Ui) {
    ui.centered_and_justified(|ui| ui.label(NAME));
}
