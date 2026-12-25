//! Ein Bild auf der Seite mit „Bearbeiten“ und „Nicht mehr behalten“.

use std::time::Duration;

use egui::{
    Color32, Id, Rect, Response, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo, emath::TSTransform,
    pos2, vec2,
};
use kern::{
    auswahl::FotoId,
    befehl::Befehl,
    kontrolle::Grund,
    zustand::{Filter, FotoInfo, Werkzeug},
};

use super::{BEARBEITEN, gross::HALTEN, markieren};
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Uebergang, bewegt},
    farben::{Farben, durchsichtig, schatten},
    kennung::{Merkmal, melden},
    schrift::{KLEIN, Schnitt},
    symbole::Symbol,
    teile::{
        Bild, FertigesBild, Schrift, Stand, fertig, fokusring, gefaerbt, gerundet, taster_mit,
        vergroessert,
    },
};

/// Die beiden Knöpfe auf dem Bild
const KNOPF: f32 = 40.0;
const RAND: f32 = 8.0;
const LUECKE: f32 = 4.0;
const SYMBOL: f32 = 20.0;
/// Ecken beim Überfahren
const RUNDER: f32 = 24.0;
/// Der Hinweis am Bild. Neben ihm bleibt Platz für den Haken eines markierten Bildes.
const WARNUNG: f32 = 16.0;
const HAKEN: f32 = 34.0;

/// Was bei der letzten Kontrolle am Bild steht (N13).
fn warum(blatt: &Blatt<'_>, foto: &FotoId) -> Option<String> {
    let ansehen = &blatt.z.ansehen;
    if ansehen.filter != Filter::MitHinweis {
        return None;
    }
    let gruende = ansehen
        .mit_hinweis
        .get(foto)?
        .iter()
        .map(|grund| match grund {
            Grund::GesichtAngeschnitten => "Gesicht angeschnitten",
            Grund::Unscharf => "Unscharf",
            Grund::ZuKlein => "Zu klein",
            Grund::TextZuLang => "Text zu lang",
            Grund::KeinDatum => "Kein Datum",
        });
    Some(gruende.collect::<Vec<_>>().join(", "))
}

pub(super) fn bild_id(foto: &FotoId) -> Id {
    Id::unique(("ansehen::bild", foto))
}

pub(super) struct Gezeichnet<'a> {
    /// Stelle unter allen Gezeigten
    pub nr: usize,
    pub foto: &'a FotoInfo,
    pub lage: Rect,
    /// Es kommt gerade erst vom Stapel.
    pub fliegt: bool,
    /// Ein Bild ist kurz groß zu sehen.
    pub kurz: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Antwort {
    /// Die Tastatur liegt auf dem Bild oder einem seiner Knöpfe …
    pub fokus: bool,
    /// … und kam eben erst dorthin.
    pub neu: bool,
    pub entfernt: bool,
    /// Die rechte Maustaste ist schon lang genug unten.
    pub gehalten: bool,
}

/// Zeichnet ein Bild, das nach dem Filtern neu dazukommt, wie beim Öffnen der Ansicht.
pub(super) fn erscheinend<R>(
    ui: &mut Ui,
    lage: Rect,
    da: f32,
    inhalt: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut kind = ui.new_child(UiBuilder::new().max_rect(lage));
    if da >= 1.0 {
        return inhalt(&mut kind);
    }
    kind.set_opacity(da.clamp(0.0, 1.0));
    let weg = TSTransform::from_translation(vec2(0.0, 18.0 * (1.0 - da)));
    kind.with_visual_transform(weg, |ui| {
        vergroessert(ui, lage.center(), 0.96 + 0.04 * da, inhalt)
    })
    .inner
}

impl Gezeichnet<'_> {
    pub fn zeichnen(&self, ui: &mut Ui, blatt: &mut Blatt<'_>) -> Antwort {
        let (ctx, lage, foto) = (ui.ctx().clone(), self.lage, &self.foto.id);
        let markiert = blatt.z.ansehen.markiert.contains(foto);
        let warum = warum(blatt, foto);
        let hinweis = warum.as_ref().map(|w| format!(", Hinweis: {w}"));
        let name = format!(
            "{} groß ansehen{}{}",
            self.foto.name,
            if markiert { ", markiert" } else { "" },
            hinweis.unwrap_or_default()
        );
        let knopf = |ui: &Ui, id: Id, teil: &str, lage: Rect, name: &str| {
            let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), name);
            taster_mit(ui, id, teil, lage, Sense::click(), info)
        };
        let id = bild_id(foto);
        let bild = knopf(ui, id, &format!("gross:{}", self.nr), lage, &name);
        let rechts = lage.max - Vec2::splat(RAND);
        let platz = |stelle: f32| {
            let links = rechts.x - KNOPF - stelle * (KNOPF + LUECKE);
            Rect::from_min_size(pos2(links, rechts.y - KNOPF), Vec2::splat(KNOPF))
        };
        let teile = [format!("nach:{}", self.nr), format!("raus:{}", self.nr)];
        let name = format!("{} bearbeiten", self.foto.name);
        let nach = knopf(ui, id.with("nach"), &teile[0], platz(1.0), &name);
        let name = format!("{} nicht mehr behalten", self.foto.name);
        let raus = knopf(ui, id.with("raus"), &teile[1], platz(0.0), &name);

        let alle = [&bild, &nach, &raus];
        let staende = alle.map(|a| Stand::von(&ctx, a));
        let ueber = staende.iter().any(|s| s.ueberfahren);
        let innen = staende.iter().any(|s| s.tastatur);
        if !self.fliegt {
            self.malen(ui, blatt, id, ueber, markiert);
            if let Some(warum) = &warum {
                self.hinweis(ui, warum, markiert);
            }
            let zeigen = ueber || innen;
            let knoepfe = [
                (&nach, staende[1], &teile[0], Symbol::Regler),
                (&raus, staende[2], &teile[1], Symbol::Entfernen),
            ];
            self.knoepfe(ui, id, zeigen, &knoepfe);
        }
        if staende[0].tastatur {
            let abstand = if markiert { 5.0 } else { 2.0 };
            fokusring(ui, lage, self.ecken(blatt, ueber), abstand);
        }

        if bild.clicked() {
            let tasten = ui.input(|i| i.modifiers);
            blatt.befehl(if tasten.command {
                Befehl::Markieren(foto.clone())
            } else if tasten.shift {
                Befehl::MarkierenBis(foto.clone())
            } else {
                Befehl::GrossZeigen(foto.clone())
            });
        }
        if nach.clicked() {
            blatt.fluege.merken(BEARBEITEN, lage);
            blatt.befehl(Befehl::Nachbearbeiten(foto.clone(), Werkzeug::Zuschnitt));
        }
        let entfernt = raus.clicked();
        if entfernt {
            blatt.befehl(Befehl::BildEntfernen(foto.clone()));
        }
        if !self.kurz {
            markieren::menue(ui, blatt, &bild, Some(foto));
        }
        let antwort = Antwort {
            gehalten: !self.kurz && gehalten(ui, &bild),
            fokus: alle.iter().any(|a| a.has_focus()),
            neu: alle.iter().any(|a| a.gained_focus()),
            entfernt,
        };
        nach.on_hover_text("Bearbeiten");
        raus.on_hover_text("Nicht mehr behalten");
        antwort
    }

    /// Einstellung „Ecken der Fotos“, beim Überfahren runder. Gerade Ecken bleiben gerade.
    fn ecken(&self, blatt: &Blatt<'_>, ueber: bool) -> f32 {
        let ecken = fertig::ecken(blatt.z);
        if ueber && ecken > 0.0 {
            ecken.max(RUNDER)
        } else {
            ecken
        }
    }

    fn malen(&self, ui: &Ui, blatt: &Blatt<'_>, id: Id, ueber: bool, markiert: bool) {
        let (ctx, lage, foto) = (ui.ctx(), self.lage, &self.foto.id);
        let farben = Aussehen::von(ctx).farben;
        let ziel = if ueber { 1.0 } else { 0.0 };
        let hoch: f32 = bewegt(ctx, id.with("hoch"), ziel, Uebergang::Druecken);
        let naeher: f32 = bewegt(ctx, id.with("naeher"), ziel, Uebergang::FotoLage);
        let ecken = self.ecken(blatt, ueber);
        let rund = bewegt(ctx, id.with("rund"), ecken, Uebergang::Umschalten);
        let maler = ui.painter();
        let blass = |farbe: Color32, anteil: f32| durchsichtig(farbe, anteil.clamp(0.0, 1.0));
        let schwarz = Color32::from_black_alpha(0x33);
        let ruhe = blass(schwarz, 1.0 - hoch);
        schatten(maler, lage, rund, [0.0, 1.0], 3.0, 0.0, ruhe);
        let weit = blass(farben.schatten_weit, hoch);
        schatten(maler, lage, rund, [0.0, 10.0], 28.0, -6.0, weit);

        let bild = FertigesBild::klein(blatt.z, blatt.bilder, foto);
        match bild {
            Some(bild) => {
                let gross = bild.naeher(1.0 + 0.05 * naeher);
                gross.malen(maler, lage, rund, 0.0, Color32::WHITE);
            }
            None => {
                fertig::flaeche(maler, lage, rund, 0.0, farben.hoch);
                if blatt.bilder.fehler(foto).is_some() {
                    let zeichen = Bild::Symbol(Symbol::Warnung);
                    zeichen.zeichnen(ui, maler, lage.center(), 28.0, farben.leise);
                }
            }
        }
        melden(ctx, || {
            Merkmal::neu(format!("gross:{}", self.nr), lage).ecken(ecken)
        });
        if let Some(bild) = bild {
            melden(ctx, || Merkmal::neu("foto", bild.foto_lage(lage)));
        }
        if markiert {
            markieren::marke(ui, lage, rund, self.nr);
        }
    }

    /// Steht oben links am Bild, auf schmalen in mehreren Zeilen.
    fn hinweis(&self, ui: &Ui, warum: &str, markiert: bool) {
        let farben = Aussehen::von(ui.ctx()).farben;
        let schrift = Schrift::neu(KLEIN, Schnitt::Mittel, farben.text);
        let links = RAND + if markiert { HAKEN } else { 0.0 };
        let (vorn, hinten, hoch) = (8.0 + WARNUNG + 6.0, 10.0, 5.0);
        let platz = self.lage.width() - links - RAND - vorn - hinten;
        let satz = schrift.zeilen(ui, warum, platz, 4);
        let groesse = satz.size() + vec2(vorn + hinten, 2.0 * hoch);
        let feld = Rect::from_min_size(self.lage.min + vec2(links, RAND), groesse);
        let maler = ui.painter();
        let dunkel = Color32::from_black_alpha(0x55);
        schatten(maler, feld, 12.0, [0.0, 2.0], 8.0, 0.0, dunkel);
        maler.rect_filled(feld, crate::farben::rund(12.0), farben.flaeche);
        melden(ui.ctx(), || {
            Merkmal::neu(format!("hinweis:{}", self.nr), feld)
                .grund(farben.flaeche)
                .ecken(12.0)
        });
        let zeile = satz.size().y / satz.rows.len().max(1) as f32;
        let mitte = feld.min + vec2(8.0 + WARNUNG / 2.0, hoch + zeile / 2.0);
        Bild::Voll(Symbol::Warnung).zeichnen(ui, maler, mitte, WARNUNG, farben.warn);
        schrift.setzen(ui, maler, feld.min + vec2(vorn, hoch), satz, warum);
    }

    /// Zu sehen sind sie erst beim Überfahren oder mit der Tastatur.
    fn knoepfe(
        &self,
        ui: &mut Ui,
        id: Id,
        zeigen: bool,
        knoepfe: &[(&Response, Stand, &String, Symbol); 2],
    ) {
        let ctx = ui.ctx().clone();
        let farben = Aussehen::von(&ctx).farben;
        let ziel = if zeigen { 1.0 } else { 0.0 };
        let da: f32 = bewegt(&ctx, id.with("knoepfe"), ziel, Uebergang::FotoZurueck);
        let weg = vec2(0.0, 8.0 * (1.0 - da));
        let feld = knoepfe[0].0.rect.union(knoepfe[1].0.rect).translate(weg);
        let mut kind = ui.new_child(UiBuilder::new().max_rect(feld));
        kind.multiply_opacity(da.clamp(0.0, 1.0));
        vergroessert(&mut kind, feld.center(), 0.9 + 0.1 * da, |ui: &mut Ui| {
            for (antwort, stand, teil, zeichen) in knoepfe {
                let lage = antwort.rect.translate(weg);
                knopf_malen(ui, antwort.id, *stand, teil, *zeichen, lage, &farben);
            }
        });
    }
}

fn gehalten(ui: &Ui, bild: &Response) -> bool {
    if !bild.is_pointer_button_down_on() || !ui.input(|i| i.pointer.secondary_down()) {
        return false;
    }
    let seit = ui.input(|i| i.pointer.press_start_time().map(|t| i.time - t));
    let rest = HALTEN - seit.unwrap_or(0.0);
    if rest > 0.0 {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(rest));
    }
    rest <= 0.0
}

fn knopf_malen(
    ui: &Ui,
    id: Id,
    stand: Stand,
    teil: &str,
    zeichen: Symbol,
    lage: Rect,
    farben: &Farben,
) {
    let grund = if stand.ueberfahren {
        farben.hoch
    } else {
        farben.flaeche
    };
    let ecken = if stand.gedrueckt { 20.0 } else { 12.0 };
    let maler = ui.painter();
    let rund = gerundet(ui.ctx(), id, ecken);
    let dunkel = Color32::from_black_alpha(0x55);
    schatten(maler, lage, rund, [0.0, 2.0], 8.0, 0.0, dunkel);
    let farbe = gefaerbt(ui.ctx(), id, grund);
    maler.rect_filled(lage, crate::farben::rund(rund), farbe);
    melden(ui.ctx(), || {
        Merkmal::neu(teil, lage).grund(grund).ecken(ecken)
    });
    let bild = Bild::Symbol(zeichen);
    bild.zeichnen(ui, maler, lage.center(), SYMBOL, farben.text);
    if stand.tastatur {
        fokusring(ui, lage, ecken, 2.0);
    }
}
