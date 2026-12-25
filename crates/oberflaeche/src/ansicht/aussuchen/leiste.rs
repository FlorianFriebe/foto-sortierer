//! Untere Leiste mit dem offenen Werkzeug (B25).
//!
//! Die Knöpfe bleiben immer an ihrem Platz. Darüber wächst das Feld für das Werkzeug nach oben.
//! Der Inhalt liegt sofort an seiner endgültigen Stelle und wird aufgedeckt.

use egui::{Align, Context, Id, Layout, Rect, Ui, UiBuilder, epaint::ClippedShape, pos2, vec2};
use kern::{
    auswahl::{Entscheidung, Lage},
    befehl::Befehl,
    zustand::Werkzeug,
};

use super::{anpassen, karte, text, zuschnitt};
use crate::{
    Aussehen,
    ansicht::{Blatt, aehnliche::nachklick, an},
    bewegung::{Bewegbar, Kurve, Uebergang, bewegt},
    farben::{Tiefe, flaeche},
    kennung::{Merkmal, melden},
    symbole::Symbol,
    tasten::{Aktion, eben},
    teile::{Entscheidungsknopf, Werkzeugknopf},
};

/// Höchstens so breit, auch im großen Fenster
pub const BREITE: f32 = 904.0;
/// Reihe mit den Knöpfen samt Rand, zugleich die Höhe ohne Werkzeug
const KNOEPFE: f32 = 70.0;
const RAND: f32 = 8.0;
/// Zwischen den Knöpfen einer Gruppe
const LUFT: f32 = 6.0;
/// Ja und Nein samt Abstand dazwischen
const PAAR: f32 = 262.0;
/// Im schmalen Fenster sind sie breiter, so steht es im Prototyp
const PAAR_ENG: f32 = 288.0;
const ENG: f32 = 1120.0;
const PAAR_LUFT: f32 = 10.0;
/// So weit gewischt, leuchtet der Knopf auf, zu dem es führt
const DEUTLICH: f32 = 0.25;

/// Höhe mit dem offenen Werkzeug.
pub const fn hoehe(werkzeug: Option<Werkzeug>) -> f32 {
    match werkzeug {
        None => KNOEPFE,
        Some(Werkzeug::Zuschnitt | Werkzeug::Anpassen) => 196.0,
        Some(Werkzeug::Text) => 254.0,
    }
}

/// Platz: unten, höchstens 904 breit. Ein Werkzeug öffnet sich darin über den Knöpfen.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let (ziel, z) = (ui.max_rect(), blatt.z);
    let hoehe = bewegt(
        &ctx,
        Id::unique("leiste::hoehe"),
        ziel.height(),
        Uebergang::WerkzeugOeffnen,
    );
    // In der Vollansicht fährt sie nach unten hinaus. Nur Anpassen und Text brauchen sie dort
    let versteckt =
        z.vollansicht && !matches!(z.werkzeug, Some(Werkzeug::Anpassen | Werkzeug::Text));
    let weg = bewegt(
        &ctx,
        Id::unique("leiste::weg"),
        if versteckt { 1.0 } else { 0.0 },
        Uebergang::WerkzeugOeffnen,
    );
    let mut merk: Merk = ctx
        .data_mut(|d| d.remove_temp(gemerkt()))
        .unwrap_or_else(|| Merk::neu(z.werkzeug));
    merk.wechsel(z.werkzeug, ctx.input(|i| i.time));
    if weg >= 1.0 {
        merk.formen.clear();
    } else {
        let hinunter = vec2(0.0, ziel.height() * 1.3 * weg);
        ui.scope(|ui| {
            ui.multiply_opacity(1.0 - weg);
            if versteckt {
                ui.disable();
            }
            let jetzt = ziel.with_min_y(ziel.bottom() - hoehe).translate(hinunter);
            grund(ui, jetzt, blatt);
            let oben = jetzt.with_max_y(jetzt.bottom() - KNOEPFE);
            let feld = oben.shrink2(vec2(RAND, 0.0)).with_min_y(oben.top() + RAND);
            if feld.is_positive() {
                let platz = feld.with_min_y(ziel.top() + hinunter.y + RAND);
                merk.feld(ui, feld, platz, blatt);
            }
            let reihe = jetzt.with_min_y(oben.bottom()).shrink(RAND);
            if nachklick(&ctx) {
                // Zu sehen wie immer, aber dieser Klick galt noch dem Vergleich
                knoepfe(ui, reihe, &mut Blatt::neu(z, blatt.bilder, blatt.fluege));
            } else {
                knoepfe(ui, reihe, blatt);
            }
        });
    }
    ctx.data_mut(|d| d.insert_temp(gemerkt(), merk));
}

fn grund(ui: &Ui, lage: Rect, blatt: &Blatt<'_>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    // Die Ecken werden mit der Höhe runder
    let offen = (lage.height() - KNOEPFE) / (hoehe(Some(Werkzeug::Zuschnitt)) - KNOEPFE);
    let ecken = f32::zwischen(18.0, 24.0, offen.clamp(0.0, 1.0));
    let maler = ui.painter();
    flaeche(
        maler,
        lage,
        ecken,
        farben.flaeche,
        Tiefe::Schwebend,
        &farben,
    );
    let teil = if blatt.z.werkzeug.is_some() {
        "bar unten dock hoch"
    } else {
        "bar unten dock"
    };
    melden(ui.ctx(), || {
        Merkmal::neu(teil, lage).grund(farben.flaeche).ecken(ecken)
    });
}

fn gemerkt() -> Id {
    Id::unique("leiste::merk")
}

/// Was die Leiste zwischen zwei Bildern behält.
#[derive(Clone, Default)]
struct Merk {
    werkzeug: Option<Werkzeug>,
    /// seit wann es offen ist
    seit: f64,
    /// Das Feld war beim Öffnen schon da, nur der Inhalt wechselt
    gewechselt: bool,
    /// Inhalt des Werkzeugs, wie er zuletzt gezeichnet wurde
    formen: Vec<ClippedShape>,
    /// Inhalt des vorigen Werkzeugs. Er blendet aus, lässt sich aber nicht mehr bedienen
    vorher: Vec<ClippedShape>,
}

impl Merk {
    fn neu(werkzeug: Option<Werkzeug>) -> Self {
        Self {
            werkzeug,
            seit: f64::NEG_INFINITY,
            gewechselt: false,
            formen: Vec::new(),
            vorher: Vec::new(),
        }
    }

    fn wechsel(&mut self, werkzeug: Option<Werkzeug>, jetzt: f64) {
        if self.werkzeug != werkzeug {
            self.gewechselt = self.werkzeug.is_some();
            self.werkzeug = werkzeug;
            self.seit = jetzt;
            self.vorher = std::mem::take(&mut self.formen);
        }
    }

    /// `feld` ist der Teil, der gerade offen ist, `platz` das ganze Feld am Ende der Bewegung.
    fn feld(&mut self, ui: &mut Ui, feld: Rect, platz: Rect, blatt: &mut Blatt<'_>) {
        let ctx = ui.ctx().clone();
        let Aussehen { farben, takt, .. } = Aussehen::von(&ctx);
        let vergangen = ctx.input(|i| i.time) - self.seit;
        let anteil = |ab: f32, dauer: f32| {
            let dauer = takt.sekunden(dauer);
            let ab = takt.sekunden(ab);
            if vergangen >= ab + dauer {
                1.0
            } else {
                ((vergangen - ab) / dauer).max(0.0) as f32
            }
        };
        let da = Kurve::Glatt.wert(anteil(60.0, 300.0));
        let fort = anteil(0.0, 140.0);
        if da < 1.0 || fort < 1.0 {
            ctx.request_repaint();
        }

        let deckkraft = if self.gewechselt { 1.0 } else { da };
        let grund = farben.hoch.gamma_multiply(deckkraft);
        let maler = ui.painter().with_clip_rect(feld);
        maler.rect_filled(feld, crate::farben::rund(16.0), grund);
        if fort < 1.0 {
            for ClippedShape {
                clip_rect, shape, ..
            } in &self.vorher
            {
                let mut maler = maler.with_clip_rect(clip_rect.intersect(feld));
                maler.multiply_opacity(1.0 - fort);
                maler.add(shape.clone());
            }
        } else {
            self.vorher.clear();
        }
        let Some(werkzeug) = self.werkzeug else {
            return;
        };
        let (teil, inhalt): (_, fn(&mut Ui, &mut Blatt<'_>)) = match werkzeug {
            Werkzeug::Zuschnitt => ("zus z-crop", zuschnitt::zeichnen),
            Werkzeug::Anpassen => ("zus z-licht", anpassen::zeichnen),
            Werkzeug::Text => ("zus z-text", text::zeichnen),
        };
        melden(&ctx, || {
            Merkmal::neu(teil, feld).grund(farben.hoch).ecken(16.0)
        });
        let ebene = ui.layer_id();
        let zahl =
            |ctx: &Context| ctx.graphics(|g| g.get(ebene).map_or(0, |l| l.all_entries().len()));
        let ab = zahl(&ctx);
        ui.scope(|ui| {
            ui.shrink_clip_rect(feld);
            ui.multiply_opacity(da);
            let platz = platz.translate(vec2(0.0, 10.0 * (1.0 - da)));
            an(ui, platz, blatt, inhalt);
        });
        self.formen = ctx.graphics(|g| {
            let liste = g.get(ebene).into_iter();
            liste
                .flat_map(|l| l.all_entries().skip(ab).cloned())
                .collect()
        });
    }
}

/// Links, was sofort wirkt, in der Mitte Nein und Ja, rechts die Werkzeuge.
fn knoepfe(ui: &mut Ui, reihe: Rect, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let z = blatt.z;
    let Some((auswahl, foto)) = z.aktiv().zip(z.aktuell()) else {
        return;
    };
    let einstellungen = &z.einstellungen;
    let ohne_namen = !einstellungen.aussehen.namen;
    let gruppe = |ui: &mut Ui, lage: Rect| {
        let nebeneinander = Layout::left_to_right(Align::Center);
        let mut gruppe = ui.new_child(UiBuilder::new().max_rect(lage).layout(nebeneinander));
        gruppe.spacing_mut().item_spacing.x = LUFT;
        gruppe
    };
    let werkzeug = |teil, name, symbol, aktion: Aktion| {
        let knopf = Werkzeugknopf::neu(teil, name, symbol);
        knopf.ohne_namen(ohne_namen).gedrueckt(eben(&ctx, aktion))
    };

    let mut links = gruppe(ui, reihe);
    let taste = Aktion::Rueckgaengig.hinweis(einstellungen);
    let knopf = werkzeug(
        "undo",
        "Rückgängig",
        Symbol::Rueckgaengig,
        Aktion::Rueckgaengig,
    );
    let knopf = knopf.taste(taste.as_deref());
    let geht = !auswahl.verlauf.is_empty();
    if links.add_enabled(geht, knopf).clicked() {
        blatt.befehl(Befehl::Rueckgaengig);
    }
    let taste = Aktion::DrehenRechts.hinweis(einstellungen);
    let knopf = werkzeug("rot:1", "Drehen", Symbol::Drehen, Aktion::DrehenRechts);
    let gedrueckt = eben(&ctx, Aktion::DrehenRechts) || eben(&ctx, Aktion::DrehenLinks);
    let knopf = knopf.gedrueckt(gedrueckt).taste(taste.as_deref());
    if links.add(knopf).clicked() {
        blatt.befehl(Befehl::Drehen(1));
    }
    let (name, winkel, groesse) = match z.bearbeitung(auswahl, foto).lage {
        Lage::Quer => ("Quer", 0.0, 1.0),
        Lage::Hochkant => ("Hochkant", std::f32::consts::FRAC_PI_2, 1.0),
        Lage::Ganz => ("Ganz", 0.0, 1.15),
    };
    let form = bewegt(
        &ctx,
        Id::unique("leiste::format"),
        vec2(winkel, groesse),
        Uebergang::FotoLage,
    );
    let taste = Aktion::Lage.hinweis(einstellungen);
    let knopf = werkzeug("format", name, Symbol::Format, Aktion::Lage);
    let knopf = knopf.form(form.x, form.y).taste(taste.as_deref());
    if links.add(knopf).clicked() {
        blatt.befehl(Befehl::LageWechseln);
    }
    let ende_links = links.min_rect().right();

    let werkzeuge = [
        ("crop", "Zuschnitt", Symbol::Zuschnitt, Werkzeug::Zuschnitt),
        ("licht", "Anpassen", Symbol::Licht, Werkzeug::Anpassen),
        ("text", "Text", Symbol::Text, Werkzeug::Text),
    ]
    .map(|(teil, name, symbol, welches)| {
        let aktion = match welches {
            Werkzeug::Zuschnitt => Aktion::Zuschnitt,
            Werkzeug::Anpassen => Aktion::Anpassen,
            Werkzeug::Text => Aktion::Text,
        };
        let knopf = werkzeug(teil, name, symbol, aktion);
        let knopf = knopf.an(z.werkzeug == Some(welches));
        (knopf, aktion.hinweis(einstellungen), welches)
    });
    let breite: f32 = werkzeuge.iter().map(|(k, ..)| k.breite(ui)).sum();
    let anfang_rechts = reihe.right() - breite - 2.0 * LUFT;

    // Links und rechts vom Paar ist gleich viel Luft
    let eng = ctx.content_rect().width() < ENG;
    let breite = if eng { PAAR_ENG } else { PAAR };
    let anfang = (ende_links + anfang_rechts - breite) / 2.0;
    let paar = Rect::from_min_size(pos2(anfang, reihe.top()), vec2(breite, reihe.height()));
    let mut mitte = gruppe(ui, paar);
    mitte.spacing_mut().item_spacing.x = PAAR_LUFT;
    let gewischt = karte::gewischt(&ctx);
    for (was, aktion, hierher) in [
        (Entscheidung::Nein, Aktion::Nein, -gewischt),
        (Entscheidung::Ja, Aktion::Ja, gewischt),
    ] {
        let taste = aktion.hinweis(einstellungen);
        let knopf = Entscheidungsknopf::neu(was, (breite - PAAR_LUFT) / 2.0)
            .taste(taste.as_deref())
            .gewaehlt(hierher > DEUTLICH)
            .gedrueckt(eben(&ctx, aktion))
            .ohne_namen(ohne_namen);
        if mitte.add(knopf).clicked() {
            blatt.befehl(Befehl::Entscheiden(was));
        }
    }

    let mut rechts = gruppe(ui, reihe.with_min_x(anfang_rechts));
    for (knopf, taste, welches) in werkzeuge {
        if rechts.add(knopf.taste(taste.as_deref())).clicked() {
            blatt.befehl(Befehl::WerkzeugUmschalten(welches));
        }
    }
}
