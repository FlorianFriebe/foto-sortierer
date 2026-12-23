//! Vorschauleiste mit Griff (B26).
//!
//! Schwebt ohne Kasten über der unteren Leiste, rollt unabhängig vom Foto, zeigt Marken für Ja
//! und Nein (Neins grau) und Trennstriche je Ordner. Der Griff in der Mitte klappt ein und aus
//! oder ändert durch Ziehen die Höhe (30 bis 130, unter 18 klappt zu). Rechte Maustaste halten
//! zeigt das Foto groß und blättert mit dem Mausrad.

use std::time::Duration;

use egui::{
    Align, Color32, Context, CursorIcon, Event, Id, Key, Modifiers, Painter, Pos2, Rect, Role,
    Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, load::SizedTexture, pos2, vec2,
};
use kern::{
    auswahl::{AuswahlId, Entscheidung, FotoId},
    befehl::Befehl,
    zustand::{FotoInfo, Zustand},
};

use super::karte;
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Bewegung, Uebergang, bewegt},
    bilder::Fassung,
    farben::{Farben, Tiefe, durchsichtig, flaeche, mischen, rund},
    kennung::{Merkmal, kennung, melden},
    schrift::Schnitt,
    symbole::{Symbol, symbol},
    tasten::Aktion,
    teile::{self, FertigesBild, Schrift, Sicht, Stand, fertig},
};

/// Höchstens so breit wie die untere Leiste.
const BREITE_MAX: f32 = 904.0;
const BAND_SEITE: f32 = 14.0;
/// `.band { padding: 0 6px }`
const BAND_INNEN: f32 = 6.0;
/// `.inn { padding: 7px 14px }`
const ROLL_RAND_X: f32 = 14.0;
const ROLL_RAND_Y: f32 = 7.0;
/// Abstand von `.roll` zur unteren Leiste (`92 - 84`)
const ROLL_UNTEN: f32 = 8.0;
/// Seitenverhältnis eines Vorschaubildes (`bh * 1.4`)
const VERHAELTNIS: f32 = 1.4;
const LUECKE: f32 = 6.0;
/// Zusätzlicher Abstand vor einem neuen Ordner (`.neuo { margin-left: 20px }`)
const ORDNER_LUECKE: f32 = 20.0;
const TRENNER_LINKS: f32 = 14.0;
const TRENNER_BREITE: f32 = 3.0;
const TRENNER_OBEN: f32 = 8.0;
/// Am linken und rechten Rand läuft die Leiste weich aus (`mask`).
const VERLAUF_BREITE: f32 = 14.0;
const VERLAUF_STUFEN: u8 = 7;
/// So weit bleibt ein mit der Tastatur gewähltes Bild vom Rand weg. Dann ist auch das nächste
/// schon zu sehen, selbst hinter einem Trennstrich, und Tab findet es.
const WAHL_RAND: f32 = ROLL_RAND_X + ORDNER_LUECKE + LUECKE;

const HOEHE_MIN: f32 = 30.0;
const HOEHE_MAX: f32 = 130.0;
const HOEHE_ZU: f32 = 18.0;
const HOEHE_SCHRITT: f32 = 10.0;

const GRIFF_BREITE: f32 = 96.0;
const GRIFF_HOEHE: f32 = 20.0;
const GRIFF_STRICH_RUHE: f32 = 44.0;
const GRIFF_STRICH_AKTIV: f32 = 64.0;
const GRIFF_STRICH_HOEHE: f32 = 5.0;
const GRIFF_ABSTAND_OFFEN: f32 = 24.0;
const GRIFF_ABSTAND_ZU: f32 = 4.0;

const ZUM_LINKS: f32 = 58.0;
const ZUM_ABSTAND: f32 = 21.0;
const ZUM_HOEHE: f32 = 26.0;
/// So weit rutscht der Knopf beim Erscheinen von links herein.
const ZUM_WEG: f32 = 8.0;

const MARKE_GROESSE: f32 = 18.0;
const MARKE_UEBERSTAND: f32 = 2.0;
const MARKE_SYMBOL: f32 = 11.0;

const ZIEH_SCHWELLE_GRIFF: f32 = 3.0;
const ZIEH_SCHWELLE_BAND: f32 = 5.0;
/// Erst wenn ein Foto in der großen Vorschau kurz steht, wird es in voller Größe geladen.
const RUHE: f64 = 0.08;
/// Bis zu dieser Anzahl werden auch weggerollte Bilder an die Referenzprüfung gemeldet.
const ALLE_MELDEN_BIS: usize = 64;

const EINS: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 { x: 1.0, y: 1.0 },
};

#[derive(Clone, Copy)]
struct GriffZug {
    start_y: f32,
    start_h: f32,
    alt_h: f32,
    zog: bool,
}

#[derive(Clone, Copy)]
struct BandZug {
    start_x: f32,
    start_roll: f32,
    zog: bool,
}

#[derive(Clone)]
struct GrossVorschau {
    foto: FotoId,
    seit: f64,
    bestellt: bool,
    /// mit der rechten Maustaste. Sonst kam es mit der Tastatur von diesem Bild.
    gehalten: bool,
    von: Id,
}

impl GrossVorschau {
    fn neu(foto: FotoId, gehalten: bool) -> Self {
        Self {
            von: foto_id(&foto),
            foto,
            seit: f64::NEG_INFINITY,
            bestellt: false,
            gehalten,
        }
    }
}

#[derive(Clone)]
struct Merk {
    auswahl: Option<AuswahlId>,
    aktuell: Option<FotoId>,
    aktuell_x: Option<f32>,
    war_im_blick: bool,
    roll: Bewegung<f32>,
    griff_zug: Option<GriffZug>,
    griff_war_zeiger: bool,
    band_zug: Option<BandZug>,
    war_band_zug: bool,
    gross: Option<GrossVorschau>,
}

impl Default for Merk {
    fn default() -> Self {
        Self {
            auswahl: None,
            aktuell: None,
            aktuell_x: None,
            war_im_blick: true,
            roll: Bewegung::bei(0.0),
            griff_zug: None,
            griff_war_zeiger: false,
            band_zug: None,
            war_band_zug: false,
            gross: None,
        }
    }
}

fn gemerkt() -> Id {
    Id::unique("aussuchen::vorschau::merk")
}

/// Platz: über der unteren Leiste, ganze Breite.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let mut merk: Merk = ctx
        .data_mut(|d| d.remove_temp(gemerkt()))
        .unwrap_or_default();
    merk.zeichnen(ui, blatt);
    ctx.data_mut(|d| d.insert_temp(gemerkt(), merk));
}

/// Einmalige Lage aller Fotos im Streifen, samt Kennzeichnung neuer Ordner.
struct Reihe {
    x: Vec<f32>,
    neuo: Vec<bool>,
    gesamt: f32,
    bild_breite: f32,
}

impl Reihe {
    fn neu(z: &Zustand, fotos: &[&FotoInfo], bild_breite: f32) -> Self {
        let mut x = Vec::with_capacity(fotos.len());
        let mut neuo = Vec::with_capacity(fotos.len());
        let Some(auswahl) = z.aktiv() else {
            return Self {
                x,
                neuo,
                gesamt: 2.0 * ROLL_RAND_X,
                bild_breite,
            };
        };
        // Zwei-Zeiger-Lauf in O(N), weil `z.fotos(auswahl)` die Ordnerreihenfolge beibehält
        let mut strom = auswahl
            .ordner
            .iter()
            .filter(|o| o.gewaehlt)
            .enumerate()
            .flat_map(|(nr, o)| {
                z.bestand
                    .get(&o.pfad)
                    .into_iter()
                    .flatten()
                    .map(move |f| (nr, &f.id))
            });
        let mut voriger_ordner: Option<usize> = None;
        let mut cursor = ROLL_RAND_X;
        for (j, foto) in fotos.iter().enumerate() {
            let mut ordner = voriger_ordner;
            for (nr, id) in strom.by_ref() {
                if *id == foto.id {
                    ordner = Some(nr);
                    break;
                }
            }
            let neuer_ordner = j > 0 && ordner != voriger_ordner;
            if j > 0 {
                cursor += LUECKE;
                if neuer_ordner {
                    cursor += ORDNER_LUECKE;
                }
            }
            x.push(cursor);
            neuo.push(neuer_ordner);
            cursor += bild_breite;
            voriger_ordner = ordner;
        }
        let gesamt = if fotos.is_empty() {
            2.0 * ROLL_RAND_X
        } else {
            cursor + ROLL_RAND_X
        };
        Self {
            x,
            neuo,
            gesamt,
            bild_breite,
        }
    }

    fn ziel_fuer(&self, stelle: usize, roll_breite: f32) -> f32 {
        let max_roll = (self.gesamt - roll_breite).max(0.0);
        let mitte = self.x[stelle] + self.bild_breite / 2.0;
        (mitte - roll_breite / 2.0).clamp(0.0, max_roll)
    }

    /// So weit gerollt, dass das Bild ganz zu sehen ist. Ist es das schon, bleibt der Stand.
    fn in_sicht(&self, stelle: usize, roll: f32, roll_breite: f32) -> f32 {
        let max_roll = (self.gesamt - roll_breite).max(0.0);
        let hoechstens = self.x[stelle] - WAHL_RAND;
        let mindestens = self.x[stelle] + self.bild_breite + WAHL_RAND - roll_breite;
        // Passt es samt Rändern nicht hinein, zählt der linke Rand
        roll.max(mindestens).min(hoechstens).clamp(0.0, max_roll)
    }
}

impl Merk {
    fn zeichnen(&mut self, ui: &mut Ui, blatt: &mut Blatt<'_>) {
        let ctx = ui.ctx().clone();
        let z = blatt.z;
        let Some(auswahl) = z.aktiv() else {
            self.gross = None;
            return;
        };
        let fotos = z.fotos(auswahl);
        let platz = ui.max_rect();
        let aussehen = &z.einstellungen.aussehen;
        let offen = aussehen.vorschauleiste;
        let bh = aussehen.vorschau_hoehe.clamp(HOEHE_MIN, HOEHE_MAX);
        let bild_breite = bh * VERHAELTNIS;

        let band_breite = BREITE_MAX.min(platz.width() - 2.0 * BAND_SEITE).max(0.0);
        let band_links = platz.center().x - band_breite / 2.0;
        let roll_unten = platz.bottom() - ROLL_UNTEN;
        let roll_rect = Rect::from_min_max(
            pos2(
                band_links + BAND_INNEN,
                roll_unten - (bh + 2.0 * ROLL_RAND_Y),
            ),
            pos2(band_links + band_breite - BAND_INNEN, roll_unten),
        );
        let roll_breite = roll_rect.width().max(1.0);
        let reihe = Reihe::neu(z, &fotos, bild_breite);
        let max_roll = (reihe.gesamt - roll_breite).max(0.0);
        let extra = (roll_breite - reihe.gesamt).max(0.0) / 2.0;

        let aktuell_nr = z
            .aktuell()
            .and_then(|id| fotos.iter().position(|f| f.id == *id));

        let jetzt = ctx.input(|i| i.time);
        let takt = Aussehen::von(&ctx).takt;

        // Auswahl- oder Fotowechsel bringt das aktuelle Foto in die Mitte
        let neue_auswahl = self.auswahl.as_ref() != Some(&auswahl.id);
        let neues_foto = self.aktuell.as_ref() != z.aktuell();
        let jetzt_x = aktuell_nr.map(|nr| reihe.x[nr]);
        let lage_verschoben = self.aktuell_x != jetzt_x;
        if neue_auswahl {
            self.auswahl = Some(auswahl.id.clone());
            self.aktuell = z.aktuell().cloned();
            self.aktuell_x = jetzt_x;
            self.war_im_blick = true;
            self.gross = None;
            self.band_zug = None;
            self.griff_zug = None;
            let ziel = aktuell_nr.map_or(0.0, |nr| reihe.ziel_fuer(nr, roll_breite));
            self.roll = Bewegung::bei(ziel);
        } else if neues_foto {
            self.aktuell = z.aktuell().cloned();
            self.aktuell_x = jetzt_x;
            if let Some(nr) = aktuell_nr {
                let ziel = reihe.ziel_fuer(nr, roll_breite);
                self.roll
                    .nach(ziel, jetzt, Uebergang::WerkzeugOeffnen, &takt);
            }
        } else if lage_verschoben {
            self.aktuell_x = jetzt_x;
            if self.war_im_blick
                && let Some(nr) = aktuell_nr
            {
                self.roll = Bewegung::bei(reihe.ziel_fuer(nr, roll_breite));
            }
        }

        // Griff zeichnen und Ziehen verarbeiten (Ziehen kann Höhe ändern)
        let griff_ziel_unten = if offen {
            platz.bottom() - (bh + GRIFF_ABSTAND_OFFEN)
        } else {
            platz.bottom() - GRIFF_ABSTAND_ZU
        };
        let griff_unten = if self.griff_zug.is_some() {
            // Während des Ziehens folgt der Griff sofort ohne Verzögerung
            ctx.data_mut(|d| {
                d.insert_temp(
                    Id::unique("vorschau::griff_unten"),
                    Bewegung::bei(griff_ziel_unten),
                );
            });
            griff_ziel_unten
        } else {
            bewegt(
                &ctx,
                Id::unique("vorschau::griff_unten"),
                griff_ziel_unten,
                Uebergang::WerkzeugOeffnen,
            )
        };
        let griff_rect = Rect::from_min_max(
            pos2(
                platz.center().x - GRIFF_BREITE / 2.0,
                griff_unten - GRIFF_HOEHE,
            ),
            pos2(platz.center().x + GRIFF_BREITE / 2.0, griff_unten),
        );
        let hoehe_geaendert = self.griff(ui, blatt, griff_rect, offen, bh);
        if hoehe_geaendert && let Some(nr) = aktuell_nr {
            self.roll = Bewegung::bei(reihe.ziel_fuer(nr, roll_breite));
        }

        // Ein- und Ausblendung der Vorschauleiste
        let sichtbar = if self.griff_zug.is_some() {
            let ziel = if offen { 1.0_f32 } else { 0.0 };
            ctx.data_mut(|d| {
                d.insert_temp(Id::unique("vorschau::sichtbar"), Bewegung::bei(ziel));
            });
            ziel
        } else {
            bewegt(
                &ctx,
                Id::unique("vorschau::sichtbar"),
                if offen { 1.0_f32 } else { 0.0 },
                Uebergang::WerkzeugOeffnen,
            )
        };

        // Rollen durch Rad / Touchpad aus der Karte übernehmen (nur wenn offen und keine große Vorschau)
        let rad = ctx.input(|i| {
            let mut ereignisse = i.events.iter();
            ereignisse.any(|e| matches!(e, Event::MouseWheel { .. }))
        });
        if offen && rad && self.gross.is_none() {
            let gerollt = karte::vorschau_gerollt(&ctx);
            if gerollt != 0.0 {
                let neu = (self.roll.wert(jetzt) - gerollt).clamp(0.0, max_roll);
                self.roll = Bewegung::bei(neu);
            }
        }

        // Rollstand innerhalb gültiger Grenzen halten
        let mut roll_jetzt = self.roll.wert(jetzt);
        if roll_jetzt > max_roll || roll_jetzt < 0.0 {
            roll_jetzt = roll_jetzt.clamp(0.0, max_roll);
            self.roll = Bewegung::bei(roll_jetzt);
        }

        // „Zum aktuellen Foto“, sobald das aktuelle Foto aus dem Blick gerollt ist. Es zählt, wohin
        // die Leiste rollt, sonst blitzt der Knopf beim Springen auf.
        let akt_weg = offen
            && aktuell_nr.is_some_and(|nr| {
                let ziel = self.roll.ziel().clamp(0.0, max_roll);
                let links = reihe.x[nr] + extra;
                let rechts = links + bild_breite;
                rechts < ziel + 10.0 || links > ziel + roll_breite - 10.0
            });
        self.war_im_blick = !akt_weg;
        let zum_rect = Self::zum_aktuellen_lage(ui, platz, bh);
        if Self::zum_aktuellen_knopf(ui, zum_rect, akt_weg)
            && let Some(nr) = aktuell_nr
        {
            let ziel = reihe.ziel_fuer(nr, roll_breite);
            self.roll
                .nach(ziel, jetzt, Uebergang::WerkzeugOeffnen, &takt);
        }

        // Ziehen mit der Maus in der Vorschauleiste
        let ueber_anderem =
            |ort: Pos2| griff_rect.contains(ort) || (akt_weg && zum_rect.contains(ort));
        let ebene = ui.layer_id();
        let frei_bei = |ort: Pos2| {
            !ueber_anderem(ort) && ctx.layer_id_at(ort).is_none_or(|oben| oben == ebene)
        };
        if offen && self.gross.is_none() && self.griff_zug.is_none() {
            self.band_ziehen(&ctx, roll_rect, max_roll, frei_bei, &mut roll_jetzt);
        } else {
            self.band_zug = None;
            self.war_band_zug = false;
        }

        if self.roll.laeuft(jetzt) {
            ctx.request_repaint();
        }

        if sichtbar > 0.01 {
            let versatz_y = (1.0 - sichtbar) * 16.0;
            self.band_malen(
                ui, blatt, &fotos, &reihe, roll_rect, extra, roll_jetzt, bh, sichtbar, versatz_y,
                aktuell_nr, offen,
            );
        }

        // Große Vorschau bei gehaltener rechter Maustaste oder Umschalt+F10 (S20)
        if let Some(mut gross) = self.gross.take() {
            if gross.zeigen(ui, blatt, &fotos) {
                self.gross = Some(gross);
            } else {
                if !gross.gehalten {
                    // Mit Esc nimmt egui die Wahl weg
                    ctx.memory_mut(|m| m.request_focus(gross.von));
                }
                blatt.befehl(Befehl::VorschauFotoZeigen(None));
            }
        }
    }

    fn griff(
        &mut self,
        ui: &mut Ui,
        blatt: &mut Blatt<'_>,
        griff_rect: Rect,
        offen: bool,
        bh: f32,
    ) -> bool {
        let ctx = ui.ctx().clone();
        let z = blatt.z;
        let taste = Aktion::Vorschauleiste
            .hinweis(&z.einstellungen)
            .unwrap_or_else(|| "B".into());
        let name =
            format!("Vorschauleiste ein- oder ausklappen, ziehen ändert die Größe ({taste})");
        let hinweis = format!("Klick klappt ein oder aus, ziehen ändert die Größe ({taste})");
        let info = WidgetInfo::selected(Role::Button, true, offen, name);
        let antwort = teile::taster_mit(
            ui,
            Id::unique("vorschau::griff"),
            "griff",
            griff_rect,
            Sense::click_and_drag(),
            info,
        );
        let mut hoehe_geaendert = false;
        let ebene = ui.layer_id();

        self.griff_war_zeiger = false;
        if let Some(mut zug) = self.griff_zug {
            if ctx.input(|i| i.pointer.primary_down()) {
                if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
                    let d = zug.start_y - pos.y;
                    if d.abs() > ZIEH_SCHWELLE_GRIFF {
                        zug.zog = true;
                    }
                    if zug.zog {
                        let h = zug.start_h + d;
                        let zu = h < HOEHE_ZU;
                        let neu_offen = !zu;
                        let neu_h = if zu {
                            zug.alt_h
                        } else {
                            h.clamp(HOEHE_MIN, HOEHE_MAX).round()
                        };
                        if offen != neu_offen || (bh - neu_h).abs() >= 0.5 {
                            let mut einst = z.einstellungen.clone();
                            einst.aussehen.vorschauleiste = neu_offen;
                            einst.aussehen.vorschau_hoehe = neu_h;
                            blatt.befehl(Befehl::EinstellungenSetzen(Box::new(einst)));
                            hoehe_geaendert = true;
                        }
                    }
                }
                self.griff_zug = Some(zug);
            } else {
                self.griff_zug = None;
                self.griff_war_zeiger = true;
                if !zug.zog {
                    blatt.befehl(Befehl::VorschauleisteUmschalten);
                } else if !offen && (bh - zug.alt_h).abs() >= 0.5 {
                    let mut einst = z.einstellungen.clone();
                    einst.aussehen.vorschau_hoehe = zug.alt_h;
                    blatt.befehl(Befehl::EinstellungenSetzen(Box::new(einst)));
                }
            }
        } else if ctx.input(|i| i.pointer.primary_pressed())
            && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
            && griff_rect.contains(pos)
            && ctx.layer_id_at(pos).is_none_or(|oben| oben == ebene)
        {
            self.griff_zug = Some(GriffZug {
                start_y: pos.y,
                start_h: if offen { bh } else { 0.0 },
                alt_h: bh,
                zog: false,
            });
        }

        // Tastatur auf dem Griff: Enter/Leertaste klappt um, Pfeil hoch/runter ändert die Höhe
        if antwort.clicked() && !self.griff_war_zeiger && self.griff_zug.is_none() {
            blatt.befehl(Befehl::VorschauleisteUmschalten);
        }
        if antwort.has_focus() {
            let hoch = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
            let runter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
            if hoch {
                let mut einst = z.einstellungen.clone();
                if !offen {
                    einst.aussehen.vorschauleiste = true;
                } else {
                    einst.aussehen.vorschau_hoehe = (bh + HOEHE_SCHRITT).min(HOEHE_MAX);
                }
                blatt.befehl(Befehl::EinstellungenSetzen(Box::new(einst)));
                hoehe_geaendert = true;
            } else if runter && offen {
                let mut einst = z.einstellungen.clone();
                if bh <= HOEHE_MIN {
                    einst.aussehen.vorschauleiste = false;
                } else {
                    einst.aussehen.vorschau_hoehe = (bh - HOEHE_SCHRITT).max(HOEHE_MIN);
                }
                blatt.befehl(Befehl::EinstellungenSetzen(Box::new(einst)));
                hoehe_geaendert = true;
            }
        }

        let stand = Stand::von(&ctx, &antwort);
        let aktiv = stand.ueberfahren || self.griff_zug.is_some();
        if self.griff_zug.is_some() {
            ctx.set_cursor_icon(CursorIcon::ResizeVertical);
        } else if stand.ueberfahren {
            ctx.set_cursor_icon(if offen {
                CursorIcon::ResizeVertical
            } else {
                CursorIcon::PointingHand
            });
        }

        let farben = Aussehen::von(&ctx).farben;
        let strich_ziel = if aktiv {
            GRIFF_STRICH_AKTIV
        } else {
            GRIFF_STRICH_RUHE
        };
        let strich_breite = bewegt(
            &ctx,
            Id::unique("vorschau::griff_breite"),
            strich_ziel,
            Uebergang::WerkzeugOeffnen,
        );
        let (ziel_farbe, merkmal_farbe) = if aktiv {
            (farben.akz, farben.akz)
        } else {
            (durchsichtig(farben.leise, 0.55), farben.leise)
        };
        let gemalt = teile::gefaerbt(&ctx, Id::unique("vorschau::griff_farbe"), ziel_farbe);
        let strich_rect =
            Rect::from_center_size(griff_rect.center(), vec2(strich_breite, GRIFF_STRICH_HOEHE));
        ui.painter().rect_filled(strich_rect, rund(3.0), gemalt);
        if stand.tastatur {
            teile::fokusring(ui, griff_rect, 8.0, 2.0);
        }
        melden(&ctx, || Merkmal::neu("griff", griff_rect));
        melden(&ctx, || {
            Merkmal::neu("form", strich_rect)
                .grund(merkmal_farbe)
                .ecken(3.0)
        });
        if self.griff_zug.is_none() {
            antwort.on_hover_text(hinweis);
        }
        hoehe_geaendert
    }

    fn zum_aktuellen_lage(ui: &Ui, platz: Rect, bh: f32) -> Rect {
        let farben = Aussehen::von(ui.ctx()).farben;
        let schrift = Schrift::neu(12.0, Schnitt::Mittel, farben.text);
        let text_breite = schrift.breite(ui, "Zum aktuellen Foto");
        let breite = 9.0 + 14.0 + 6.0 + text_breite + 12.0;
        let unten = platz.bottom() - (bh + ZUM_ABSTAND);
        let links = (platz.center().x + ZUM_LINKS).min(platz.right() - BAND_SEITE - breite);
        Rect::from_min_max(pos2(links, unten - ZUM_HOEHE), pos2(links + breite, unten))
    }

    /// Blendet den Knopf ein oder aus. `true`, wenn er gedrückt wurde.
    fn zum_aktuellen_knopf(ui: &mut Ui, lage: Rect, da: bool) -> bool {
        let anteil = bewegt(
            ui.ctx(),
            Id::unique("vorschau::zumakt_da"),
            if da { 1.0_f32 } else { 0.0 },
            Uebergang::Symbol,
        );
        if anteil <= 0.01 {
            return false;
        }
        let lage = lage.translate(vec2(-ZUM_WEG * (1.0 - anteil), 0.0));
        ui.scope(|ui| {
            ui.multiply_opacity(anteil);
            Self::zum_knopf_malen(ui, lage, da)
        })
        .inner
    }

    fn zum_knopf_malen(ui: &Ui, lage: Rect, da: bool) -> bool {
        let ctx = ui.ctx();
        let farben = Aussehen::von(ctx).farben;
        // Beim Ausblenden gibt es ihn schon nicht mehr
        let antwort = da.then(|| {
            teile::taster_mit(
                ui,
                Id::unique("vorschau::zumakt"),
                "zumakt",
                lage,
                Sense::click(),
                WidgetInfo::labeled(Role::Button, true, "Zum aktuellen Foto"),
            )
        });
        let stand = antwort
            .as_ref()
            .map(|a| Stand::von(ctx, a))
            .unwrap_or_default();
        if stand.ueberfahren {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        let grund = if stand.ueberfahren {
            farben.hoch
        } else {
            farben.flaeche
        };
        let gemalt = teile::gefaerbt(ctx, Id::unique("vorschau::zumakt"), grund);
        let ecken = ZUM_HOEHE / 2.0;
        flaeche(ui.painter(), lage, ecken, gemalt, Tiefe::Schwebend, &farben);
        let icon_mitte = pos2(lage.left() + 9.0 + 7.0, lage.center().y);
        symbol(
            ui.painter(),
            icon_mitte,
            14.0,
            Symbol::Ziel,
            false,
            0.0,
            farben.akz,
        );
        let text_feld = Rect::from_min_max(
            pos2(lage.left() + 9.0 + 14.0 + 6.0, lage.top()),
            pos2(lage.right() - 12.0, lage.bottom()),
        );
        Schrift::neu(12.0, Schnitt::Mittel, farben.text).schreiben(
            ui,
            ui.painter(),
            text_feld,
            Align::Min,
            "Zum aktuellen Foto",
        );
        if stand.tastatur {
            teile::fokusring(ui, lage, ecken, 2.0);
        }
        if da {
            melden(ctx, || {
                Merkmal::neu("zumakt", lage).grund(grund).ecken(ecken)
            });
            melden(ctx, || {
                Merkmal::neu(
                    "symbol",
                    Rect::from_center_size(icon_mitte, Vec2::splat(14.0)),
                )
            });
        }
        antwort.is_some_and(|a| a.clicked())
    }

    fn band_ziehen(
        &mut self,
        ctx: &Context,
        roll_rect: Rect,
        max_roll: f32,
        frei_bei: impl Fn(Pos2) -> bool,
        roll_jetzt: &mut f32,
    ) {
        self.war_band_zug = false;
        if let Some(mut zug) = self.band_zug {
            if ctx.input(|i| i.pointer.primary_down()) {
                if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
                    let dx = pos.x - zug.start_x;
                    if dx.abs() > ZIEH_SCHWELLE_BAND {
                        zug.zog = true;
                    }
                    if zug.zog {
                        let neu = (zug.start_roll - dx).clamp(0.0, max_roll);
                        self.roll = Bewegung::bei(neu);
                        *roll_jetzt = neu;
                        ctx.set_cursor_icon(CursorIcon::Grabbing);
                    }
                }
                self.band_zug = Some(zug);
            } else {
                self.war_band_zug = zug.zog;
                self.band_zug = None;
            }
        } else if ctx.input(|i| i.pointer.primary_pressed())
            && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
            && roll_rect.contains(pos)
            && frei_bei(pos)
        {
            self.band_zug = Some(BandZug {
                start_x: pos.x,
                start_roll: *roll_jetzt,
                zog: false,
            });
        }
    }

    #[expect(clippy::too_many_arguments, reason = "alle Maße aus einem Bild")]
    fn band_malen(
        &mut self,
        ui: &mut Ui,
        blatt: &mut Blatt<'_>,
        fotos: &[&FotoInfo],
        reihe: &Reihe,
        roll_rect: Rect,
        extra: f32,
        roll_jetzt: f32,
        bh: f32,
        sichtbar: f32,
        versatz_y: f32,
        aktuell_nr: Option<usize>,
        interaktiv: bool,
    ) {
        let ctx = ui.ctx().clone();
        let z = blatt.z;
        let Some(auswahl) = z.aktiv() else { return };
        let farben = Aussehen::von(&ctx).farben;
        let oben = roll_rect.top() + ROLL_RAND_Y + versatz_y;
        let basis_x = roll_rect.left() + extra - roll_jetzt;

        // Nur die wirklich sichtbaren Vorschaubilder zeichnen und anfordern (O(log N))
        let sicht_links = roll_jetzt - extra - reihe.bild_breite - TRENNER_LINKS - 4.0;
        let sicht_rechts = roll_jetzt - extra + roll_rect.width() + 4.0;
        let ab = reihe.x.partition_point(|&x| x < sicht_links);
        let bis = reihe.x.partition_point(|&x| x <= sicht_rechts);

        // Für die Referenzprüfung bei kleinen Sammlungen auch weggerollte Bilder melden
        if fotos.len() <= ALLE_MELDEN_BIS {
            for j in 0..ab {
                let lage = Rect::from_min_size(
                    pos2(basis_x + reihe.x[j], oben),
                    vec2(reihe.bild_breite, bh),
                );
                let ist_aktuell = aktuell_nr == Some(j);
                let entscheidung = auswahl.entscheidung(&fotos[j].id);
                foto_melden(&ctx, j, lage, ist_aktuell, entscheidung, &farben);
            }
        }

        let mut maler = ui.painter().with_clip_rect(roll_rect);
        maler.multiply_opacity(sichtbar);
        let ebene = ui.layer_id();
        let mut wahl = None;

        for j in ab..bis {
            let foto = fotos[j];
            let lage = Rect::from_min_size(
                pos2(basis_x + reihe.x[j], oben),
                vec2(reihe.bild_breite, bh),
            );
            let ist_aktuell = aktuell_nr == Some(j);
            let entscheidung = auswahl.entscheidung(&foto.id);

            let teil = format!("foto:{j}");
            let status = match (ist_aktuell, entscheidung) {
                (true, Some(Entscheidung::Ja)) => ", aktuelles Foto, behalten",
                (true, Some(Entscheidung::Nein)) => ", aktuelles Foto, nicht behalten",
                (true, None) => ", aktuelles Foto",
                (false, Some(Entscheidung::Ja)) => ", behalten",
                (false, Some(Entscheidung::Nein)) => ", nicht behalten",
                (false, None) => "",
            };
            let name = format!("{}{status}", foto.name);
            let sichtbare_lage = lage.intersect(roll_rect);
            let sinn = if interaktiv && sichtbare_lage.is_positive() {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            };
            let info = WidgetInfo::selected(Role::Button, interaktiv, ist_aktuell, &name);
            let antwort = teile::taster_mit(
                ui,
                foto_id(&foto.id),
                &teil,
                if sichtbare_lage.is_positive() {
                    sichtbare_lage
                } else {
                    lage
                },
                sinn,
                info,
            );
            let stand = Stand::von(&ctx, &antwort);

            // Mit der Tastatur gewählt: in den Blick holen und weiter weg springen
            if antwort.gained_focus() {
                self.roll = Bewegung::bei(reihe.in_sicht(j, roll_jetzt, roll_rect.width()));
            }
            if interaktiv && self.gross.is_none() && antwort.has_focus() {
                let gedrueckt = |m, taste| ui.input_mut(|i| i.consume_key(m, taste));
                if gedrueckt(Modifiers::SHIFT, Key::F10) || gedrueckt(Modifiers::NONE, Key::Menu) {
                    self.gross = Some(GrossVorschau::neu(foto.id.clone(), false));
                }
                let seite = (roll_rect.width() * 0.8 / (reihe.bild_breite + LUECKE)).max(1.0);
                let seite = seite as usize;
                let letztes = fotos.len() - 1;
                if gedrueckt(Modifiers::NONE, Key::PageDown) {
                    wahl = Some((j + seite).min(letztes));
                } else if gedrueckt(Modifiers::NONE, Key::PageUp) {
                    wahl = Some(j.saturating_sub(seite));
                } else if gedrueckt(Modifiers::NONE, Key::Home) {
                    wahl = Some(0);
                } else if gedrueckt(Modifiers::NONE, Key::End) {
                    wahl = Some(letztes);
                }
            }

            if interaktiv
                && stand.ueberfahren
                && self.band_zug.is_none()
                && self.griff_zug.is_none()
            {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }

            // Klick springt zum Foto (S18, S19)
            if interaktiv && antwort.clicked() && !self.war_band_zug && self.griff_zug.is_none() {
                blatt.befehl(Befehl::FotoZeigen(foto.id.clone()));
            }

            // Rechte Maustaste halten zeigt groß (S20)
            if interaktiv
                && self.gross.is_none()
                && ctx.input(|i| i.pointer.secondary_pressed())
                && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
                && sichtbare_lage.contains(pos)
                && ctx.layer_id_at(pos).is_none_or(|oben| oben == ebene)
            {
                self.gross = Some(GrossVorschau::neu(foto.id.clone(), true));
            }

            // Neins grau
            let klein = blatt.bilder.holen(&foto.id, Fassung::Klein);
            let fassung = match entscheidung {
                Some(Entscheidung::Nein) => Fassung::KleinGrau,
                _ => Fassung::KleinBearbeitet,
            };
            let bild = Bild {
                lage,
                textur: blatt.bilder.holen(&foto.id, fassung).or(klein),
                entscheidung,
                aktuell: ist_aktuell,
                kraeftig: ist_aktuell || stand.ueberfahren,
                gewaehlt: stand.tastatur,
                neuer_ordner: reihe.neuo[j],
            };
            weich_am_rand(&maler, roll_rect, bild.umriss(), |maler| {
                bild.malen(maler, &farben);
            });

            foto_melden(&ctx, j, lage, ist_aktuell, entscheidung, &farben);
        }

        if fotos.len() <= ALLE_MELDEN_BIS {
            for j in bis..fotos.len() {
                let lage = Rect::from_min_size(
                    pos2(basis_x + reihe.x[j], oben),
                    vec2(reihe.bild_breite, bh),
                );
                let ist_aktuell = aktuell_nr == Some(j);
                let entscheidung = auswahl.entscheidung(&fotos[j].id);
                foto_melden(&ctx, j, lage, ist_aktuell, entscheidung, &farben);
            }
        }

        if let Some(nr) = wahl {
            self.roll = Bewegung::bei(reihe.in_sicht(nr, roll_jetzt, roll_rect.width()));
            let ziel = foto_id(&fotos[nr].id);
            ctx.memory_mut(|m| m.request_focus(ziel));
            ctx.request_repaint();
        }
    }
}

fn foto_id(foto: &FotoId) -> Id {
    Id::unique(("vorschau::foto", foto))
}

/// Ein Vorschaubild mit allem, was dazugehört.
struct Bild {
    lage: Rect,
    textur: Option<SizedTexture>,
    entscheidung: Option<Entscheidung>,
    aktuell: bool,
    /// aktuell oder überfahren, sonst scheint der Grund durch
    kraeftig: bool,
    /// mit der Tastatur
    gewaehlt: bool,
    neuer_ordner: bool,
}

impl Bild {
    /// Alles, was gemalt wird, samt Trennstrich, Rahmen und Marke.
    fn umriss(&self) -> Rect {
        let mut umriss = self.lage.expand(4.0);
        umriss.min.x -= if self.neuer_ordner {
            TRENNER_LINKS
        } else {
            0.0
        };
        umriss
    }

    fn malen(&self, maler: &Painter, farben: &Farben) {
        let lage = self.lage;
        let deckkraft = if self.kraeftig { 1.0 } else { 0.7 };
        // Bild und Marke scheinen im Ganzen durch, sonst wäre das Bild in der Marke zu sehen
        let auf_grund = |farbe| mischen(farben.grund, farbe, deckkraft);

        if self.neuer_ordner {
            let links = lage.left() - TRENNER_LINKS;
            let strich = Rect::from_min_max(
                pos2(links, lage.top() + TRENNER_OBEN),
                pos2(links + TRENNER_BREITE, lage.bottom() - TRENNER_OBEN),
            );
            maler.rect_filled(
                strich,
                rund(2.0),
                durchsichtig(farben.leise, 0.6 * deckkraft),
            );
        }

        let ecken = if self.aktuell { 10.0 } else { 8.0 };
        if let Some(textur) = self.textur {
            FertigesBild::neu(textur, Sicht::neu(textur.size, EINS))
                .fuellend(lage.size())
                .malen(
                    maler,
                    lage,
                    ecken,
                    0.0,
                    Color32::WHITE.gamma_multiply(deckkraft),
                );
        } else {
            maler.rect_filled(lage, rund(ecken), farben.hoch.gamma_multiply(deckkraft));
        }

        if self.aktuell {
            let rahmen = Stroke::new(3.0, farben.akz);
            maler.rect_stroke(lage, rund(ecken), rahmen, StrokeKind::Outside);
        }
        if self.gewaehlt {
            let ring = Stroke::new(2.0, farben.akz);
            maler.rect_stroke(
                lage.expand(2.0),
                rund(ecken + 2.0),
                ring,
                StrokeKind::Outside,
            );
        }

        if let Some(entscheidung) = self.entscheidung {
            let marke = marke_rect(lage);
            let (kreis, zeichen_farbe, zeichen) = match entscheidung {
                Entscheidung::Ja => (farben.ja, farben.aufja, Symbol::Herz),
                Entscheidung::Nein => (farben.rot, farben.aufrot, Symbol::Kreuz),
            };
            maler.rect_filled(marke, rund(MARKE_GROESSE / 2.0), auf_grund(kreis));
            symbol(
                maler,
                marke.center(),
                MARKE_SYMBOL,
                zeichen,
                false,
                0.0,
                auf_grund(zeichen_farbe),
            );
        }
    }
}

/// Malt so, dass es an beiden Rändern des Feldes weich ausläuft. Eine Fläche in der Farbe des
/// Grundes darüber ginge nicht: Beim Wischen liegt dort der Farbschein.
fn weich_am_rand(maler: &Painter, feld: Rect, umriss: Rect, malen: impl Fn(&Painter)) {
    let teil = |von: f32, bis: f32, deckkraft: f32| {
        if umriss.right() <= von || umriss.left() >= bis {
            return;
        }
        let streifen = Rect::from_x_y_ranges(von..=bis, feld.y_range());
        let mut maler = maler.with_clip_rect(streifen.intersect(maler.clip_rect()));
        maler.multiply_opacity(deckkraft);
        malen(&maler);
    };
    let stufe = VERLAUF_BREITE / f32::from(VERLAUF_STUFEN);
    for nr in 0..VERLAUF_STUFEN {
        let ab = f32::from(nr) * stufe;
        let deckkraft = (ab + stufe / 2.0) / VERLAUF_BREITE;
        teil(feld.left() + ab, feld.left() + ab + stufe, deckkraft);
        teil(feld.right() - ab - stufe, feld.right() - ab, deckkraft);
    }
    teil(
        feld.left() + VERLAUF_BREITE,
        feld.right() - VERLAUF_BREITE,
        1.0,
    );
}

fn marke_rect(lage: Rect) -> Rect {
    Rect::from_min_size(
        pos2(
            lage.right() + MARKE_UEBERSTAND - MARKE_GROESSE,
            lage.bottom() + MARKE_UEBERSTAND - MARKE_GROESSE,
        ),
        Vec2::splat(MARKE_GROESSE),
    )
}

fn foto_melden(
    ctx: &Context,
    nr: usize,
    lage: Rect,
    ist_aktuell: bool,
    entscheidung: Option<Entscheidung>,
    farben: &Farben,
) {
    let ecken = if ist_aktuell { 10.0 } else { 8.0 };
    melden(ctx, || {
        Merkmal::neu(format!("foto:{nr}"), lage).ecken(ecken)
    });
    melden(ctx, || Merkmal::neu("foto", lage).ecken(ecken));
    if let Some(entscheidung) = entscheidung {
        let marke = marke_rect(lage);
        let grund = match entscheidung {
            Entscheidung::Ja => farben.ja,
            Entscheidung::Nein => farben.rot,
        };
        melden(ctx, || {
            Merkmal::neu("form", marke)
                .grund(grund)
                .ecken(MARKE_GROESSE / 2.0)
        });
        melden(ctx, || {
            Merkmal::neu(
                "symbol",
                Rect::from_center_size(marke.center(), Vec2::splat(MARKE_SYMBOL)),
            )
        });
    }
}

impl GrossVorschau {
    fn bestellen(&mut self, ui: &Ui, blatt: &mut Blatt<'_>, foto: &FotoId) {
        let jetzt = ui.input(|i| i.time);
        if self.foto != *foto {
            self.foto = foto.clone();
            self.seit = jetzt;
            self.bestellt = false;
        }
        if self.bestellt {
            return;
        }
        let rest = self.seit + RUHE - jetzt;
        if rest > 0.0 {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(rest));
            return;
        }
        self.bestellt = true;
        blatt.befehl(Befehl::VorschauFotoZeigen(Some(foto.clone())));
    }

    fn zeigen(&mut self, ui: &Ui, blatt: &mut Blatt<'_>, fotos: &[&FotoInfo]) -> bool {
        if fotos.is_empty() || (self.gehalten && !ui.input(|i| i.pointer.secondary_down())) {
            return false;
        }
        let (schritt, zu) = ui.input_mut(|i| {
            let zu = i.consume_key(Modifiers::NONE, Key::Escape);
            i.smooth_scroll_delta = Vec2::ZERO;
            let rad = i
                .events
                .iter()
                .find_map(|e| match e {
                    Event::MouseWheel { delta, .. } if delta.y != 0.0 || delta.x != 0.0 => {
                        Some(if delta.x.abs() > delta.y.abs() {
                            delta.x
                        } else {
                            delta.y
                        })
                    }
                    _ => None,
                })
                .unwrap_or(0.0);
            let vor = i.consume_key(Modifiers::NONE, Key::ArrowRight);
            let zurueck = i.consume_key(Modifiers::NONE, Key::ArrowLeft);
            // Alle anderen Tasten gälten dem Foto dahinter, zum Beispiel Ja oder Nein
            i.events
                .retain(|e| !matches!(e, Event::Key { pressed: true, .. }));
            let schritt = if rad < 0.0 || vor {
                1_isize
            } else if rad > 0.0 || zurueck {
                -1
            } else {
                0
            };
            (schritt, zu)
        });
        if zu {
            return false;
        }
        let bisher = fotos.iter().position(|f| f.id == self.foto).unwrap_or(0);
        let neben = |nr: usize, um: isize| {
            fotos[(nr as isize + um).rem_euclid(fotos.len() as isize) as usize]
        };
        let foto = neben(bisher, schritt);
        self.bestellen(ui, blatt, &foto.id);
        let farben = Aussehen::von(ui.ctx()).farben;
        let entscheidung = blatt.z.aktiv().and_then(|a| a.entscheidung(&foto.id));
        let titel = match entscheidung {
            Some(Entscheidung::Ja) => format!("{} · Behalten", foto.name),
            Some(Entscheidung::Nein) => format!("{} · Nicht behalten", foto.name),
            None => foto.name.clone(),
        };
        let gross = egui::Modal::new(Id::unique("vorschau-gross")).show(ui.ctx(), |ui| {
            let platz = ui.ctx().content_rect().size() - vec2(80.0, 120.0);
            let (_, feld) = ui.allocate_space(platz);
            if let Some(bild) = FertigesBild::von(blatt.z, blatt.bilder, &foto.id) {
                let verhaeltnis = fertig::zuschnitt_von(blatt.z, &foto.id, None)
                    .map(|z| z.verhaeltnis)
                    .unwrap_or_else(|| {
                        if foto.breite > 0 && foto.hoehe > 0 {
                            foto.breite as f32 / foto.hoehe as f32
                        } else {
                            1.5
                        }
                    });
                let form = vec2(verhaeltnis, 1.0);
                let groesse = form * (platz / form).min_elem();
                let lage = Rect::from_center_size(feld.center(), groesse);
                bild.malen(
                    ui.painter(),
                    lage,
                    fertig::ecken(blatt.z),
                    0.0,
                    Color32::WHITE,
                );
                melden(ui.ctx(), || Merkmal::neu("foto", lage));
            } else if let Some(fehler) = blatt.bilder.fehler(&foto.id) {
                Schrift::neu(14.0, Schnitt::Normal, farben.text).schreiben(
                    ui,
                    ui.painter(),
                    feld,
                    Align::Center,
                    fehler,
                );
            }
            for um in [1, -1] {
                blatt
                    .bilder
                    .holen(&neben(bisher, schritt + um).id, Fassung::Klein);
            }
            let antwort = ui.interact(feld, Id::unique("vorschau-gross-bild"), Sense::hover());
            antwort.widget_info(|| WidgetInfo::labeled(Role::Image, true, &titel));
            kennung(ui.ctx(), &antwort, "vorschau-gross", &titel);
            melden(ui.ctx(), || Merkmal::neu("vorschau-gross", feld));
            let (_, zeile) = ui.allocate_space(vec2(platz.x, 24.0));
            Schrift::neu(15.0, Schnitt::Mittel, farben.text).schreiben(
                ui,
                ui.painter(),
                zeile,
                Align::Center,
                &titel,
            );
        });
        !gross.should_close()
    }
}
