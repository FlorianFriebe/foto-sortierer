//! Alles entschieden (D37). Bis dahin eine einfache Fassung: was geschafft ist, Rückgängig und der
//! Weg zu den fertigen Bildern.

use egui::{Align, Align2, Rect, Ui, UiBuilder, epaint::RectShape, vec2};
use kern::{auswahl::Auswahl, befehl::Befehl, zustand::Zustand};

use crate::{
    Aussehen,
    ansicht::Blatt,
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::{Symbol, symbol},
    tasten::Aktion,
    teile::{Art, Knopf, Leiste, Schrift},
};

/// Kachel mit dem großen Zeichen, etwas schräg
const KACHEL: f32 = 92.0;
const SCHRAEG: f32 = -6.0;
const LUFT: f32 = 12.0;
const RAND: f32 = 14.0;

/// Platz: alles unter der Kopfzeile.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    if let Some(warum) = noch_nicht(z, auswahl) {
        let farben = Aussehen::von(ui.ctx()).farben;
        let leise = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
        let platz = ui.max_rect();
        leise.schreiben(ui, ui.painter(), platz, Align::Center, &warum);
        return;
    }
    let zahlen = z.zahlen(auswahl);
    let satz = format!(
        "{} Ja, {} Nein. Deine Originale sind unverändert.",
        zahlen.ja, zahlen.nein
    );
    mitte(
        ui,
        ui.max_rect(),
        Symbol::Haken,
        "Alles entschieden",
        &[&satz],
    );
    let taste = Aktion::Rueckgaengig.hinweis(&z.einstellungen);
    fuss(ui, |ui| {
        let mut knopf = Knopf::neu("undo", "Rückgängig")
            .symbol(Symbol::Rueckgaengig)
            .hoehe(48.0);
        if let Some(taste) = &taste {
            knopf = knopf.taste(taste);
        }
        if ui.add_enabled(!auswahl.verlauf.is_empty(), knopf).clicked() {
            blatt.befehl(Befehl::Rueckgaengig);
        }
        if zahlen.ja > 0 {
            ordner_oeffnen(ui, blatt);
        }
    });
}

/// Warum gerade kein Foto da ist, obwohl nicht alles entschieden ist.
fn noch_nicht(z: &Zustand, auswahl: &Auswahl) -> Option<String> {
    let mut ungelesen = auswahl
        .ordner
        .iter()
        .filter(|o| o.gewaehlt && !z.bestand.contains_key(&o.pfad))
        .peekable();
    if ungelesen.peek().is_some() {
        let fehlt = ungelesen.find(|o| z.nicht_erreichbar.contains_key(&o.pfad));
        return Some(match fehlt {
            Some(o) => format!("„{}“ ist gerade nicht erreichbar.", o.name()),
            None => "Deine Fotos werden gelesen …".into(),
        });
    }
    let zahlen = z.zahlen(auswahl);
    (zahlen.gesamt == 0)
        .then(|| "Hier sind keine Fotos. Unter „Ordner“ wählst du andere.".to_owned())
}

/// Zeichen, Überschrift und Sätze in der Mitte von `platz`.
pub(in crate::ansicht) fn mitte(
    ui: &Ui,
    platz: Rect,
    zeichen: Symbol,
    titel: &str,
    saetze: &[&str],
) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let maler = ui.painter();
    let gross = Schrift::neu(32.0, Schnitt::Halbfett, farben.text)
        .zeile_hoch(1.2)
        .gesperrt(-0.02);
    let leise = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    let breite = platz.width() - 4.0 * RAND;
    let titel_satz = gross.zeile(ui, titel, breite);
    let zeilen: Vec<_> = saetze.iter().map(|s| leise.zeile(ui, s, breite)).collect();
    let text: f32 = zeilen.iter().map(|z| z.size().y).sum();
    let hoehe = KACHEL + LUFT + titel_satz.size().y + LUFT + text;

    let kachel = Rect::from_center_size(platz.center(), vec2(KACHEL, KACHEL));
    let kachel = kachel.translate(vec2(0.0, (KACHEL - hoehe) / 2.0));
    let winkel = SCHRAEG.to_radians();
    maler.add(RectShape::filled(kachel, rund(32.0), farben.aw).with_angle(winkel));
    symbol(
        maler,
        kachel.center(),
        46.0,
        zeichen,
        true,
        winkel,
        farben.akz,
    );
    melden(ui.ctx(), || {
        Merkmal::neu("gross-ok", kachel)
            .grund(farben.aw)
            .ecken(32.0)
    });
    let ab = |y: f32, breite: f32| egui::pos2(platz.center().x - breite / 2.0, y);
    let mut y = kachel.bottom() + LUFT;
    let groesse = titel_satz.size();
    gross.setzen(ui, maler, ab(y, groesse.x), titel_satz, titel);
    y += groesse.y + LUFT;
    for (satz, wortlaut) in zeilen.into_iter().zip(saetze) {
        let groesse = satz.size();
        leise.setzen(ui, maler, ab(y, groesse.x), satz, wortlaut);
        y += groesse.y;
    }
}

/// Untere Leiste, so breit wie ihre Knöpfe.
pub(in crate::ansicht) fn fuss(ui: &mut Ui, knoepfe: impl FnOnce(&mut Ui)) {
    let ctx = ui.ctx().clone();
    let merken = egui::Id::unique("abschluss::breite");
    let ganz = ui.max_rect();
    // Wie breit sie wird, steht erst nach dem ersten Bild fest
    let breite: Option<f32> = ctx.data(|d| d.get_temp(merken));
    let platz = Align2::CENTER_BOTTOM.align_size_within_rect(
        vec2(breite.unwrap_or(ganz.width()), 64.0),
        ganz.shrink(RAND),
    );
    let mut kind = ui.new_child(UiBuilder::new().max_rect(platz));
    if breite.is_none() {
        kind.set_invisible();
    }
    let leiste = Leiste::neu("bar unten").innen(8.0).abstand(6.0);
    let lage = leiste.zeige(&mut kind, knoepfe).response.rect;
    if breite != Some(lage.width()) {
        ctx.data_mut(|d| d.insert_temp(merken, lage.width()));
        ctx.request_repaint();
    }
}

pub(in crate::ansicht) fn ordner_oeffnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let knopf = Knopf::neu("ziel:auf", "Ordner öffnen")
        .symbol(Symbol::OrdnerOffen)
        .art(Art::Gross)
        .hinweis("Zeigt die fertigen Bilder im Explorer");
    if ui.add(knopf).clicked() {
        blatt.befehl(Befehl::ZielordnerOeffnen);
    }
}
