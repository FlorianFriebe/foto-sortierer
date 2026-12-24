//! Ordner und Angaben zur Auswahl (B20): links Kacheln und Zeitraum, rechts Karte und Summe.

pub mod ablage;
pub mod auswahl;
pub mod kacheln;
pub mod karte;
pub mod qualitaet;
pub mod rahmen;
pub mod vorlage;
pub mod zeitraum;

use egui::{Align, Rect, ScrollArea, Ui, pos2, vec2};
use kern::{
    auswahl::{Sammeln, ZeitraumArt},
    befehl::Befehl,
};

use crate::{
    Aussehen,
    ansicht::{Blatt, an},
    schrift::Schnitt,
    teile::{Art, Knopf, Schrift},
};

const OBEN: f32 = 76.0;
const LINKS: f32 = 32.0;
const RECHTS: f32 = 20.0;
const LUECKE: f32 = 34.0;
const KARTE: f32 = 392.0;
/// Unter der Karte: Abstand 12, Summe 20,3, Abstand 8, Startknopf 56, Rand 16
const DARUNTER: f32 = 12.0 + 20.3 + 8.0 + 56.0 + 16.0;

/// Platz für die linke Seite und höchstens für die Karte.
fn plaetze(ganz: Rect) -> (Rect, Rect) {
    let oben = ganz.top() + OBEN;
    let karte = Rect::from_min_max(
        pos2(ganz.right() - RECHTS - KARTE, oben),
        pos2(ganz.right() - RECHTS, (ganz.bottom() - DARUNTER).max(oben)),
    );
    let links = Rect::from_min_max(
        ganz.min + vec2(LINKS, 0.0),
        pos2(karte.left() - LUECKE, ganz.bottom()),
    );
    (links, karte)
}

/// Platz: das ganze Fenster. Nur die linke Seite rollt, bis unter die Kopfzeile.
///
/// Die Karte bleibt in ihrem Platz und wird nur so hoch wie ihr Inhalt. Summe und Startknopf
/// liegen unter der Fläche, die `an` für die Karte zurückgibt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let (links, karte) = plaetze(ui.max_rect());
    an(ui, links, blatt, |ui, blatt| {
        // Auch beim automatischen Rollen bis zur neuen Kachel zählt nur der Kachelrand.
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical()
            .id_salt("ordnerliste")
            .show(ui, |ui| {
                ui.add_space(OBEN);
                kacheln::zeichnen(ui, blatt);
                ui.add_space(26.0);
                darunter(ui, blatt, zeitraum::zeichnen);
                ui.add_space(28.0);
            });
    });
    let belegt = an(ui, karte, blatt, karte::zeichnen);
    let fuss = Rect::from_min_size(
        pos2(karte.left(), belegt.bottom() + 12.0),
        vec2(KARTE, DARUNTER - 12.0 - 16.0),
    );
    an(ui, fuss, blatt, summe);
    kacheln::ablegen(ui, blatt);
}

/// Zeichnet einen Teil an die nächste freie Stelle. Seine Höhe zählt beim Rollen mit.
fn darunter(ui: &mut Ui, blatt: &mut Blatt<'_>, teil: impl FnOnce(&mut Ui, &mut Blatt<'_>)) {
    let platz = ui.available_rect_before_wrap();
    let belegt = an(ui, platz, blatt, teil);
    ui.advance_cursor_after_rect(belegt);
}

fn fotozahl(n: usize) -> String {
    if n == 1 {
        "1 Foto".into()
    } else {
        format!("{n} Fotos")
    }
}

fn summe(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(a) = blatt.z.aktiv() else { return };
    let anzahl = a.ordner.iter().filter(|o| o.gewaehlt).count();
    let fotos = blatt.z.fotos(a).len();
    if fotos == 0 && ui.memory(|m| m.focused().is_none()) {
        // Auch das globale Kürzel des Startknopfs ist dann gesperrt.
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    let text = if anzahl == 0 {
        "Noch kein Ordner".into()
    } else if fotos > 0 && a.ablage.ort.is_empty() {
        "Wähl noch einen Zielordner".into()
    } else {
        let zeit = if a.zeitraum.art == ZeitraumArt::Alle {
            ""
        } else {
            " im Zeitraum"
        };
        let lage = match a.sammeln {
            Sammeln::Beides => "",
            Sammeln::Quer => ", nur quer",
            Sammeln::Hochkant => ", nur hochkant",
        };
        format!("{anzahl} Ordner, {}{zeit}{lage}", fotozahl(fotos))
    };
    let f = Aussehen::von(ui.ctx()).farben;
    ui.spacing_mut().item_spacing.y = 8.0;
    let (_, feld) = ui.allocate_space(vec2(KARTE, 20.3));
    Schrift::neu(14.0, Schnitt::Mittel, f.leise).schreiben(
        ui,
        ui.painter(),
        feld,
        Align::Center,
        &text,
    );
    let titel = if blatt.z.entwurf.is_some() {
        "Aussuchen starten"
    } else {
        "Weiter aussuchen"
    };
    let los = Knopf::neu("los", titel)
        .art(Art::Start)
        .breite(KARTE)
        .taste("↵");
    if ui.add_enabled(fotos > 0, los).clicked() {
        blatt.befehl(Befehl::Starten);
    }
}

#[cfg(test)]
mod tests {
    use egui::{Rect, ScrollArea, pos2, vec2};
    use kern::zustand::{Zeit, Zustand};

    use super::{darunter, plaetze};
    use crate::{ansicht::Blatt, bilder::Bilder, flug::Fluege};

    #[test]
    fn was_unter_den_kacheln_steht_laesst_sich_ganz_ins_bild_rollen() {
        let jetzt = Zeit {
            ms: 0,
            uhr: Default::default(),
        };
        let z = Zustand::neu(Default::default(), vec![], jetzt);
        let (bilder, mut fluege) = (Bilder::default(), Fluege::default());
        let mut hoehe = 0.0;
        egui::Context::default()
            .run_ui(Default::default(), |ui| {
                let mut blatt = Blatt::neu(&z, &bilder, &mut fluege);
                let gerollt = ScrollArea::vertical().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(100.0);
                    darunter(ui, &mut blatt, |ui, _| {
                        ui.allocate_space(vec2(50.0, 273.0));
                    });
                    ui.add_space(28.0);
                });
                hoehe = gerollt.content_size.y;
            })
            .textures_delta
            .clear();
        assert_eq!(hoehe, 401.0);
    }

    /// Maße aus docs/design/zustaende. Dort zählt die Titelleiste mit 32 Punkten mit.
    #[test]
    fn unter_der_karte_bleibt_platz_fuer_summe_und_startknopf() {
        for (fenster, links, hoehe) in [
            // ordner-auswahl-klein: Die Karte füllt ihren Platz ganz aus
            (vec2(980.0, 620.0), 568.0, 399.7),
            // ordner-ablage-hell: ebenso, der höchste Reiter
            (vec2(1280.0, 800.0), 868.0, 579.7),
        ] {
            let ganz = Rect::from_min_max(pos2(0.0, 32.0), fenster.to_pos2());
            let (_, karte) = plaetze(ganz);
            assert_eq!(karte.min, pos2(links, 108.0));
            assert_eq!(karte.width(), 392.0);
            assert!((karte.height() - hoehe).abs() < 0.05, "{karte:?}");
        }
    }
}
