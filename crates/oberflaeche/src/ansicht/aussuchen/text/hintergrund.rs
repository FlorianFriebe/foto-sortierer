//! Spalte „Hintergrund“ (C32).

use egui::{Color32, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};
use kern::{
    auswahl::{Farbe, Hintergrund},
    befehl::Befehl,
};

use super::{LUECKE, REIHE, farbwahl, hier, reihe, stil, ueberschrift};
use crate::{
    Aussehen,
    ansicht::Blatt,
    farben::rund,
    kennung::{Merkmal, melden},
    teile::{Auswahlliste, Einheit, Eintrag, Regler, Reglerart, Stand, fokusring, id, taster_mit},
};

const ARTEN: [(Hintergrund, Eintrag<'static>); 5] = [
    eintrag(Hintergrund::Ohne, "tbg:Ohne", "Ohne", "Nur die Schrift"),
    eintrag(
        Hintergrund::Schatten,
        "tbg:Schatten",
        "Schatten",
        "Weicher Schatten um die Buchstaben",
    ),
    eintrag(
        Hintergrund::Verlauf,
        "tbg:Verlauf",
        "Verlauf",
        "Farbe, die zum Bild hin ausläuft",
    ),
    eintrag(
        Hintergrund::Unschaerfe,
        "tbg:Unschärfe",
        "Unschärfe",
        "Das Foto wird hinter dem Text weich",
    ),
    eintrag(
        Hintergrund::Kasten,
        "tbg:Kasten",
        "Kasten",
        "Farbige Fläche hinter dem Text",
    ),
];

const fn eintrag(
    art: Hintergrund,
    teil: &'static str,
    text: &'static str,
    erklaerung: &'static str,
) -> (Hintergrund, Eintrag<'static>) {
    let eintrag = Eintrag {
        teil,
        text,
        erklaerung: Some(erklaerung),
    };
    (art, eintrag)
}

/// Platz: die dritte Spalte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(gilt) = stil(blatt.z) else {
        return;
    };
    let mut neu = gilt.clone();
    let spalte = ui.max_rect();
    ueberschrift(ui, "Hintergrund");

    let oben = reihe(spalte, 0);
    let liste = oben.with_max_x(oben.right() - REIHE - LUECKE);
    let eintraege = ARTEN.map(|(_, eintrag)| eintrag);
    let jetzt = ARTEN.iter().position(|(art, _)| *art == gilt.hintergrund);
    let gewaehlt = hier(ui, liste, true, |ui| {
        Auswahlliste::neu("pop:tgrund", "Hintergrund", &eintraege, jetzt.unwrap_or(0))
            .offen_dunkler()
            .zeige(ui)
    });
    if let Some(nr) = gewaehlt {
        neu.hintergrund = ARTEN[nr].0;
    }

    let art = gilt.hintergrund;
    let mit_farbe = matches!(art, Hintergrund::Verlauf | Hintergrund::Kasten);
    // In der Vorlage liegt der Knopf zwei Punkte höher als die Liste
    let ecke = oben.right_top() - vec2(REIHE, 2.0);
    let knopf = Rect::from_min_size(ecke, vec2(REIHE, REIHE));
    let antwort = hier(ui, knopf, mit_farbe, |ui| {
        farbknopf(ui, knopf, gilt.hintergrundfarbe)
    });
    if let Some(farbe) = farbwahl(
        ui,
        blatt,
        &antwort,
        spalte,
        "Farbe dahinter",
        gilt.hintergrundfarbe,
    ) {
        neu.hintergrundfarbe = farbe;
    }

    let mit_hoehe = matches!(art, Hintergrund::Verlauf | Hintergrund::Unschaerfe);
    for (nummer, gilt, teil, name, wert, von, ausgang) in [
        (
            1,
            art != Hintergrund::Ohne,
            "tst",
            "Stärke",
            &mut neu.staerke,
            5.0,
            60.0,
        ),
        (2, mit_hoehe, "tho", "Höhe", &mut neu.hoehe, 15.0, 40.0),
    ] {
        hier(ui, reihe(spalte, nummer), gilt, |ui| {
            let mut zahl = f32::from(*wert);
            let regler = Regler::neu(teil, name, &mut zahl, von..=100.0)
                .schritt(5.0)
                .einheit(Einheit::Prozent)
                .ausgang(ausgang)
                .art(Reglerart::Schmal);
            if ui.add(regler).changed() {
                *wert = zahl as u8;
            }
        });
    }
    if neu != *gilt {
        blatt.befehl(Befehl::StilSetzen(neu));
    }
}

/// Zeigt die Farbe hinter dem Text und öffnet die Farbauswahl.
fn farbknopf(ui: &Ui, lage: Rect, farbe: Farbe) -> Response {
    let teil = "pop:farbe_tbf";
    let farben = Aussehen::von(ui.ctx()).farben;
    let name = "Farbe des Hintergrunds wählen";
    let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), name);
    let antwort = taster_mit(ui, id(teil), teil, lage, Sense::click(), info);
    let [r, g, b] = farbe;
    let grund = Color32::from_rgb(r, g, b);
    let rand = if farben.dunkel {
        Color32::from_white_alpha(0x44)
    } else {
        Color32::from_black_alpha(0x33)
    };
    let maler = ui.painter();
    maler.rect_filled(lage, rund(12.0), grund);
    let strich = Stroke::new(1.5, rand);
    maler.rect_stroke(lage, rund(12.0), strich, StrokeKind::Inside);
    melden(ui.ctx(), || {
        Merkmal::neu(teil, lage).grund(grund).ecken(12.0)
    });
    if Stand::von(ui.ctx(), &antwort).tastatur {
        fokusring(ui, lage, 12.0, 2.0);
    }
    antwort.on_hover_text("Eigene Farbe")
}
