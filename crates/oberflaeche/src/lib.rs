//! Farben, Bauteile und Ansichten. Liest und schreibt keine Dateien.

pub mod bewegung;
pub mod eingabe;
pub mod farben;
pub mod kennung;
pub mod schrift;
pub mod symbole;

use bewegung::Takt;
use egui::{Context, Id, Stroke, Theme};
use farben::{Akzent, Farben};
use schrift::Schnitt;

/// Name des Programms, wie er in der Titelleiste steht.
pub const NAME: &str = "Foto-Sortierer";

/// Farben und Bewegung, die gerade gelten. Jedes Bauteil holt sie sich mit [`Aussehen::von`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aussehen {
    pub farben: Farben,
    pub takt: Takt,
}

impl Default for Aussehen {
    fn default() -> Self {
        Self {
            farben: Farben::neu(false, Akzent::default()),
            takt: Takt::default(),
        }
    }
}

impl Aussehen {
    pub fn von(ctx: &Context) -> Self {
        ctx.data(|daten| daten.get_temp(Id::NULL))
            .unwrap_or_default()
    }

    /// Gilt ab sofort für alle Bauteile.
    pub fn setzen(self, ctx: &Context) {
        ctx.data_mut(|daten| daten.insert_temp(Id::NULL, self));
        let f = self.farben;
        ctx.set_theme(if f.dunkel { Theme::Dark } else { Theme::Light });
        ctx.global_style_mut(|stil| {
            stil.override_font_id = Some(schrift::schrift(schrift::GRUND, Schnitt::Normal));
            stil.interaction.selectable_labels = false;
            let v = &mut stil.visuals;
            v.dark_mode = f.dunkel;
            v.override_text_color = Some(f.text);
            v.panel_fill = f.grund;
            v.window_fill = f.flaeche;
            v.extreme_bg_color = f.hoch;
            v.selection.bg_fill = f.aw;
            v.selection.stroke = Stroke::new(1.0, f.aufaw);
            v.text_cursor.stroke = Stroke::new(1.5, f.text);
        });
    }
}

/// Lädt die Schriften und setzt das Aussehen. Einmal beim Start.
pub fn einrichten(ctx: &Context, aussehen: Aussehen) {
    ctx.set_fonts(schrift::schriften());
    aussehen.setzen(ctx);
}

/// Zeichnet das Fenster. Die Ansichten kommen mit den Paketen ab A18.
pub fn zeichnen(ui: &mut egui::Ui) {
    ui.centered_and_justified(|ui| ui.label(NAME));
}
