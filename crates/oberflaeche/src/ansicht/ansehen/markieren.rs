//! Markierte Bilder: Haken am Bild, Leiste unten und das Menü mit der rechten Maustaste (D38).

use egui::{Align, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kern::{
    auswahl::FotoId,
    befehl::{Befehl, Welche},
};

use super::{LEISTE, unten};
use crate::{
    Aussehen,
    ansicht::Blatt,
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{Art, Bild, Knopf, Menuepunkt, Schrift, menue as aufklappmenue},
};

/// Platz: unten in der Mitte, statt der Leiste der Ansicht.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let anzahl = blatt.z.ansehen.markiert.len();
    let mitte = ui.max_rect().center().x;
    unten(ui, "markiert", mitte, LEISTE, |ui| {
        let text = format!("{anzahl} markiert");
        let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
        let breite = schrift.breite(ui, &text);
        let (_, lage) = ui.allocate_space(vec2(breite + 18.0, 48.0));
        let kasten = Rect::from_center_size(lage.center(), vec2(breite, 20.3));
        schrift.schreiben(ui, ui.painter(), kasten, Align::Min, &text);
        let antwort = ui.interact(lage, Id::unique("ansehen::anzahl"), Sense::hover());
        antwort.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Status, true, &text));

        let export = Knopf::neu("export", "Exportieren")
            .symbol(Symbol::OrdnerOffen)
            .art(Art::Gross)
            .hinweis("In einen Ordner deiner Wahl kopieren");
        if ui.add(export).clicked() {
            blatt.befehl(Befehl::Exportieren(Welche::Markierte));
        }
        let entfernen = Knopf::neu("raus", "Entfernen")
            .symbol(Symbol::Entfernen)
            .hinweis("Nicht mehr behalten");
        if ui.add(entfernen).clicked() {
            blatt.befehl(Befehl::BilderEntfernen(Welche::Markierte));
        }
        let aufheben = Knopf::neu("markierung-weg", "Aufheben")
            .taste("Esc")
            .vorlesen("Markierung aufheben");
        if ui.add(aufheben).clicked() {
            blatt.befehl(Befehl::MarkierungAufheben);
        }
    });
}

/// Rahmen und Haken auf einem markierten Bild.
pub(super) fn marke(ui: &Ui, lage: Rect, ecken: f32, nr: usize) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let maler = ui.painter();
    let strich = Stroke::new(3.0, farben.akz);
    maler.rect_stroke(lage, rund(ecken), strich, StrokeKind::Outside);
    let kreis = Rect::from_min_size(lage.min + Vec2::splat(10.0), Vec2::splat(26.0));
    maler.circle_filled(kreis.center(), 15.0, farben.flaeche);
    maler.circle_filled(kreis.center(), 13.0, farben.akz);
    let haken = pos2(kreis.center().x, kreis.center().y);
    Bild::Symbol(Symbol::Haken).zeichnen(ui, maler, haken, 16.0, farben.aufakz);
    melden(ui.ctx(), || {
        Merkmal::neu(format!("marke:{nr}"), kreis)
            .grund(farben.akz)
            .ecken(13.0)
    });
}

/// Auch neben den Bildern ruft die rechte Maustaste das Menü. Mit der Tastatur geht es am Bild.
pub(super) fn hintergrund(ui: &Ui, blatt: &mut Blatt<'_>, lage: Rect) {
    let id = Id::unique("ansehen::hintergrund");
    let antwort = ui.interact(lage, id, Sense::CLICK);
    menue(ui, blatt, &antwort, None);
}

/// Menü zu einem Bild oder zur ganzen Seite.
pub(super) fn menue(ui: &Ui, blatt: &mut Blatt<'_>, bauteil: &Response, foto: Option<&FotoId>) {
    let gerufen = aufklappmenue::gerufen(ui, bauteil);
    if gerufen {
        aufklappmenue::oeffnen(ui, bauteil);
    }
    let auf = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(bauteil));
    if !gerufen && !auf {
        return;
    }
    let z = blatt.z;
    let gezeigte = z.aktiv().map_or(0, |a| z.gezeigte(a).len());
    let markierte = z.ansehen.markiert.len();
    let name = match (markierte, gezeigte) {
        (0, 0 | 1) => "Bild".to_owned(),
        (0, n) => format!("Alle {n}"),
        (1, _) => "Markiertes Bild".to_owned(),
        (n, _) => format!("{n} Markierte"),
    };
    // Sagt es unter der Maus plötzlich etwas anderes, geht es zu. Der Klick galt dem alten Text.
    let gesagt = bauteil.id.with("ansehen::welche");
    if gerufen {
        ui.data_mut(|d| d.insert_temp(gesagt, name.clone()));
    } else if ui.data(|d| d.get_temp::<String>(gesagt)).as_ref() != Some(&name) {
        egui::Popup::close_id(ui.ctx(), egui::Popup::default_response_id(bauteil));
        return;
    }
    let (exportieren, entfernen) = (format!("{name} exportieren"), format!("{name} entfernen"));
    let welche = if markierte == 0 {
        Welche::Alle
    } else {
        Welche::Markierte
    };
    let hier = foto.map(|f| z.ansehen.markiert.contains(f));
    let nichts = gezeigte == 0;
    let mut punkte = vec![
        Menuepunkt::neu("alle-markieren", Symbol::Bilder, "Alle markieren")
            .gesperrt(nichts || markierte == gezeigte),
        Menuepunkt::neu("menue-export", Symbol::OrdnerOffen, &exportieren)
            .gesperrt(nichts || z.export.is_some()),
        Menuepunkt::neu("menue-raus", Symbol::Entfernen, &entfernen)
            .erklaerung("Deine Fotos bleiben")
            .gesperrt(nichts),
    ];
    if let Some(markiert) = hier {
        let text = if markiert {
            "Nicht mehr markieren"
        } else {
            "Markieren"
        };
        punkte.insert(0, Menuepunkt::neu("markieren", Symbol::Haken, text));
    }
    let gewaehlt = aufklappmenue::zeigen(ui, bauteil, &punkte);
    let gewaehlt = gewaehlt.map(|nr| if foto.is_some() { nr } else { nr + 1 });
    match (gewaehlt, foto) {
        (Some(0), Some(foto)) => blatt.befehl(Befehl::Markieren(foto.clone())),
        (Some(1), _) => blatt.befehl(Befehl::AlleMarkieren),
        (Some(2), _) => blatt.befehl(Befehl::Exportieren(welche)),
        (Some(3), _) => blatt.befehl(Befehl::BilderEntfernen(welche)),
        _ => {}
    }
}
