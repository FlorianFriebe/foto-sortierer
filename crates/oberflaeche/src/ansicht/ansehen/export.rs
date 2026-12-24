//! Fortschritt beim Exportieren (D38).

use egui::{Align, Id, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, vec2};
use kern::{befehl::Befehl, zustand::Ansicht};

use super::{LEISTE, unten};
use crate::{
    Aussehen,
    ansicht::Blatt,
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{Art, Bild, Fortschritt, Knopf, Schrift},
};

const BALKEN: f32 = 160.0;

/// Platz: unten in der Mitte. Auf der Ordnerseite rückt die Leiste neben die Karte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(export) = &blatt.z.export else {
        return;
    };
    let farben = Aussehen::von(ui.ctx()).farben;
    let gesamt = export.fotos.len();
    let zahlen = |fertig: usize| format!("Exportiere {fertig} von {gesamt}");
    let text = if export.bricht_ab {
        "Hört gleich auf".to_owned()
    } else if export.wartet {
        "Wartet auf Bilder".to_owned()
    } else {
        zahlen(export.fertig)
    };
    let mut mitte = ui.max_rect().center().x;
    if blatt.z.ansicht == Ansicht::Ordner {
        mitte -= 206.0;
    }
    unten(ui, "export", mitte, LEISTE, |ui| {
        let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
        // Immer Platz für die größte Zahl, sonst wackelt die Leiste beim Zählen.
        let breite = schrift.breite(ui, &zahlen(gesamt));
        let (_, lage) = ui.allocate_space(vec2(6.0 + 20.0 + 10.0 + breite + 6.0, 48.0));
        let maler = ui.painter();
        let zeichen = lage.left_center() + vec2(16.0, 0.0);
        Bild::Symbol(Symbol::OrdnerOffen).zeichnen(ui, maler, zeichen, 20.0, farben.text);
        let kasten =
            Rect::from_min_size(lage.left_center() + vec2(36.0, -10.15), vec2(breite, 20.3));
        schrift.schreiben(ui, maler, kasten, Align::Min, &text);
        let antwort = ui.interact(lage, Id::unique("ansehen::exporttext"), Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(Role::Status, true, &text));

        let (_, platz) = ui.allocate_space(vec2(BALKEN, 48.0));
        let balken = Rect::from_center_size(platz.center(), vec2(BALKEN, 6.0));
        let mut kind = ui.new_child(UiBuilder::new().max_rect(balken));
        let anteil = export.fertig as f32 / gesamt.max(1) as f32;
        kind.add(Fortschritt::neu("Fortschritt beim Exportieren", anteil));
        ui.add_space(4.0);
        let abbrechen = Knopf::neu("export-ab", "Abbrechen")
            .art(Art::Normal)
            .hinweis("Was schon kopiert ist, bleibt");
        if ui.add_enabled(!export.bricht_ab, abbrechen).clicked() {
            blatt.befehl(Befehl::ExportAbbrechen);
        }
    });
}
