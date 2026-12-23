//! Die drei Schritte oben in der Mitte: Ordner, Aussuchen, Ansehen.

use egui::{Color32, Context, Id, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use kern::{
    befehl::Befehl,
    zustand::{Ansicht, Zustand},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Uebergang, bewegt},
    farben::{Tiefe, flaeche, rund},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{Bild, Schrift, Stand, fokusring, gefaerbt, taster_mit},
};

const SCHRITTE: [(Ansicht, &str, &str, Symbol); 3] = [
    (Ansicht::Ordner, "go:ordner", "Ordner", Symbol::Ordner),
    (
        Ansicht::Aussuchen,
        "go:aussuchen",
        "Aussuchen",
        Symbol::Bild,
    ),
    (Ansicht::Ansehen, "go:ansehen", "Ansehen", Symbol::Bilder),
];

const HOEHE: f32 = 44.0;
const RAND: f32 = 4.0;
const LUECKE: f32 = 4.0;
const SYMBOL: f32 = 20.0;
const LUFT: f32 = 7.0;

/// Der Haken erscheint nur, wenn ein Schritt wirklich fertig ist.
pub fn erledigt(z: &Zustand, schritt: Ansicht) -> bool {
    let Some(auswahl) = z.aktiv().filter(|_| z.entwurf.is_none()) else {
        return false;
    };
    match schritt {
        Ansicht::Ordner => true,
        Ansicht::Aussuchen => {
            let zahlen = z.zahlen(auswahl);
            zahlen.gesamt > 0 && zahlen.offen == 0
        }
        Ansicht::Start | Ansicht::Ansehen => false,
    }
}

fn frei(z: &Zustand, schritt: Ansicht) -> bool {
    schritt == z.ansicht || (z.entwurf.is_none() && z.aktiv().is_some())
}

fn marke() -> Id {
    Id::unique("schritte::marke")
}

/// Vergisst, wo die Marke stand. Von der Startseite aus gleitet sie nicht.
pub(crate) fn vergessen(ctx: &Context) {
    ctx.data_mut(|d| {
        d.remove::<crate::bewegung::Bewegung<Rect>>(marke());
    });
}

/// Zeichnet die Schritte um `mitte`.
pub fn zeigen(ui: &mut Ui, mitte: egui::Pos2, blatt: &mut Blatt<'_>) -> Rect {
    let z = blatt.z;
    let farben = Aussehen::von(ui.ctx()).farben;
    let innen = if ui.ctx().content_rect().width() < crate::rahmen::ENG {
        10.0
    } else {
        13.0
    };
    let schrift = |hier: bool, farbe| {
        let schnitt = if hier {
            Schnitt::Halbfett
        } else {
            Schnitt::Mittel
        };
        Schrift::neu(GRUND, schnitt, farbe)
    };
    let breiten = SCHRITTE.map(|(ansicht, _, text, _)| {
        let text = schrift(ansicht == z.ansicht, farben.text).breite(ui, text);
        2.0 * innen + SYMBOL + LUFT + text
    });
    let breite = breiten.iter().sum::<f32>() + 2.0 * (RAND + LUECKE);
    let lage = Rect::from_center_size(mitte, vec2(breite, HOEHE));
    let maler = ui.painter().clone();
    flaeche(
        &maler,
        lage,
        18.0,
        farben.flaeche,
        Tiefe::Schwebend,
        &farben,
    );
    melden(ui.ctx(), || {
        Merkmal::neu("bar nav", lage)
            .grund(farben.flaeche)
            .ecken(18.0)
    });

    let mut x = lage.left() + RAND;
    let knoepfe = breiten.map(|breite| {
        let knopf = Rect::from_min_size(pos2(x, lage.top() + RAND), vec2(breite, 36.0));
        x += breite + LUECKE;
        knopf
    });
    if let Some(hier) = SCHRITTE.iter().position(|s| s.0 == z.ansicht) {
        let ziel = knoepfe[hier].translate(-lage.min.to_vec2());
        let ort = bewegt(ui.ctx(), marke(), ziel, Uebergang::Umschalten);
        let ort = ort.translate(lage.min.to_vec2());
        maler.rect_filled(ort, rund(14.0), farben.aw);
        melden(ui.ctx(), || {
            Merkmal::neu("m", ort).grund(farben.aw).ecken(14.0)
        });
    }
    for ((ansicht, teil, text, symbol), knopf) in SCHRITTE.into_iter().zip(knoepfe) {
        let hier = ansicht == z.ansicht;
        let fertig = erledigt(z, ansicht);
        ui.add_enabled_ui(frei(z, ansicht), |ui| {
            let info = WidgetInfo::selected(Role::Tab, ui.is_enabled(), hier, text);
            let id = Id::unique(("schritt", teil));
            let antwort = taster_mit(ui, id, teil, knopf, Sense::click(), info);
            let stand = Stand::von(ui.ctx(), &antwort);
            let ziel = match (hier, stand.ueberfahren) {
                (true, _) => farben.aufaw,
                (false, true) => farben.text,
                (false, false) => farben.leise,
            };
            let farbe: Color32 = gefaerbt(ui.ctx(), id, ziel);
            let schrift = schrift(hier, farbe);
            melden(ui.ctx(), || {
                let merkmal = Merkmal::neu(teil, knopf).ecken(14.0);
                schrift.nennen(merkmal, text)
            });
            let bild = match (fertig && !hier, hier || fertig) {
                (true, _) => Bild::Voll(Symbol::Haken),
                (false, true) => Bild::Voll(symbol),
                (false, false) => Bild::Symbol(symbol),
            };
            let maler = ui.painter();
            let ort = pos2(knopf.left() + innen + SYMBOL / 2.0, knopf.center().y);
            bild.zeichnen(ui, maler, ort, SYMBOL, farbe);
            let satz = schrift.zeile(ui, text, f32::INFINITY);
            let ecke = pos2(ort.x + SYMBOL / 2.0 + LUFT, ort.y - satz.size().y / 2.0);
            schrift.malen(ui, maler, ecke, satz);
            if stand.tastatur {
                fokusring(ui, knopf, 14.0, 2.0);
            }
            if antwort.clicked() && !hier {
                blatt.befehl(Befehl::AnsichtOeffnen(ansicht));
            }
        });
    }
    lage
}
