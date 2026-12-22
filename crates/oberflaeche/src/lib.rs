//! Farben, Bauteile und Ansichten. Liest und schreibt keine Dateien.

pub mod bewegung;
pub mod eingabe;
pub mod farben;
pub mod kennung;
pub mod schrift;
pub mod symbole;
pub mod teile;

use bewegung::Takt;
use egui::{Context, Id, Stroke, Theme, epaint::FontColorTransferFunction};
use farben::{Akzent, Farben};
use schrift::Schnitt;

/// Name des Programms, wie er in der Titelleiste steht.
pub const NAME: &str = "Foto-Sortierer";

/// Farben und Bewegung, die gerade gelten. Jedes Bauteil holt sie sich mit [`Aussehen::von`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aussehen {
    pub farben: Farben,
    pub takt: Takt,
    /// Einstellung „Tasten zeigen“: Tastenhinweise an den Knöpfen
    pub tasten: bool,
}

impl Default for Aussehen {
    fn default() -> Self {
        Self {
            farben: Farben::neu(false, Akzent::default()),
            takt: Takt::default(),
            tasten: true,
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
        // Beide Stile, denn der Wechsel von hell zu dunkel gilt erst ab dem nächsten Bild
        ctx.all_styles_mut(|stil| {
            stil.override_font_id = Some(schrift::schrift(schrift::GRUND, Schnitt::Normal));
            stil.interaction.selectable_labels = false;
            let v = &mut stil.visuals;
            v.dark_mode = f.dunkel;
            v.text_options.color_transfer_function = FontColorTransferFunction::Off;
            v.override_text_color = Some(f.text);
            v.panel_fill = f.grund;
            v.window_fill = f.flaeche;
            v.extreme_bg_color = f.hoch;
            v.selection.bg_fill = f.aw;
            v.selection.stroke = Stroke::new(1.0, f.aufaw);
            v.disabled_alpha = teile::GESPERRT;
            // Hinweise beim Überfahren
            v.menu_corner_radius = farben::rund(12.0);
            v.window_stroke = Stroke::new(1.0, f.druck);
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
