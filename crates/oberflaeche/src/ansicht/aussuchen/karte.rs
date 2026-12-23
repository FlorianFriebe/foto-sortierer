//! Das Foto und das nächste dahinter, wischen, entscheiden (B24).
//!
//! Ein Befehl gilt sofort, die Bewegung läuft hinterher. Was sich bewegt, ergibt sich daraus, wie
//! sich der Zustand seit dem letzten Bild geändert hat. So sieht ein Ja immer gleich aus, ob es
//! von einem Knopf, einer Taste oder einer Geste kommt.

use std::collections::HashMap;
use std::time::Duration;

use egui::{
    Align, Color32, Context, CursorIcon, Id, Mesh, Pos2, Rect, Response, Role, Sense, Ui, Vec2,
    WidgetInfo, emath::Rot2, pos2, vec2,
};
use kern::{
    auswahl::{AuswahlId, Entscheidung, FotoId},
    befehl::Befehl,
    einstellungen::{Farbschein, JaWeg, NaechstesFoto},
    gesten::{Bereich, Eingabe, Geste, Gesten, Umfeld},
    verlauf::Schritt,
    zuschnitt::Zuschnitt,
    zustand::{Werkzeug, Zustand, ist_offen},
};

use super::{Flaechen, zuschnitt_flaeche};
use crate::{
    Aussehen,
    ansicht::{Blatt, an},
    bewegung::{Bewegbar, Bewegung, Kurve, Takt, Uebergang},
    bilder::Fassung,
    eingabe::Leser,
    flug::{Ende, Weg},
    kennung::{Merkmal, kennung, melden},
    schrift::Schnitt,
    symbole::{Symbol, symbol},
    teile::{Art, FertigesBild, Knopf, Schrift, Sicht, fertig},
};

/// Ab hier leuchtet der Farbschein ganz.
const SCHEIN_VOLL: f32 = 170.0;
/// Danach gilt eine Änderung an Zoom oder Lage nicht mehr als Teil derselben Bewegung (Sekunden).
const NACHWIRKEN: f64 = 0.15;

/// Wo das Foto auf der Bühne liegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lage {
    /// das fertige Bild, beim Zuschneiden das ganze Foto
    pub foto: Rect,
    /// der helle Teil beim Zuschneiden, sonst dasselbe
    pub ausschnitt: Rect,
}

/// Lage des Fotos im letzten Bild, ohne den Weg beim Wischen.
pub fn lage(ctx: &Context) -> Option<Lage> {
    ctx.data(|d| d.get_temp::<Oeffentlich>(oeffentlich()))?.lage
}

/// Wie weit gerade für Ja (bis 1) oder Nein (bis −1) gewischt ist. Auch kurz nach einer
/// Entscheidung, solange der Farbschein ausklingt.
pub fn gewischt(ctx: &Context) -> f32 {
    ctx.data(|d| d.get_temp::<Oeffentlich>(oeffentlich()))
        .map_or(0.0, |o| o.gewischt)
}

/// Um so viele Punkte wurde in diesem Bild über der Vorschauleiste gerollt.
pub fn vorschau_gerollt(ctx: &Context) -> f32 {
    ctx.data(|d| d.get_temp::<Oeffentlich>(oeffentlich()))
        .map_or(0.0, |o| o.gerollt)
}

/// Was andere Teile von der Karte wissen dürfen.
#[derive(Clone, Copy, Debug, Default)]
struct Oeffentlich {
    lage: Option<Lage>,
    gewischt: f32,
    gerollt: f32,
}

fn oeffentlich() -> Id {
    Id::unique("aussuchen::karte")
}

fn gemerkt() -> Id {
    Id::unique("aussuchen::karte::merk")
}

/// Etwas, das von 0 bis 1 läuft.
#[derive(Clone, Copy, Debug)]
struct Lauf {
    beginn: f64,
    dauer: f64,
}

impl Lauf {
    /// `ms` wie im Prototyp.
    fn neu(jetzt: f64, ms: f32, takt: &Takt) -> Self {
        Self {
            beginn: jetzt,
            dauer: takt.sekunden(ms),
        }
    }

    fn anteil(&self, jetzt: f64) -> f32 {
        if jetzt >= self.beginn + self.dauer {
            1.0
        } else {
            ((jetzt - self.beginn) / self.dauer).max(0.0) as f32
        }
    }
}

/// Lage, Ausschnitt und Ecken eines Fotos. Alles bewegt sich zusammen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stelle {
    lage: Rect,
    sicht: Sicht,
    feld: Rect,
    ecken: f32,
}

impl Bewegbar for Stelle {
    fn zwischen(von: Self, nach: Self, t: f32) -> Self {
        Self {
            lage: Rect::zwischen(von.lage, nach.lage, t),
            sicht: Sicht::zwischen(von.sicht, nach.sicht, t),
            feld: Rect::zwischen(von.feld, nach.feld, t),
            ecken: f32::zwischen(von.ecken, nach.ecken, t).max(0.0),
        }
    }
}

/// Wie ein Foto nach vorn kommt.
#[derive(Clone, Copy, Debug)]
enum Auftritt {
    /// Es lag schon dahinter, so groß und so weit abgedeckt.
    VonHinten {
        groesse: f32,
        decke: f32,
        wachsen: Lauf,
        aufdecken: Lauf,
    },
    Neu(Lauf),
}

/// Farbschein am Rand: bis `ab` so stark, danach klingt er aus.
#[derive(Clone, Copy, Debug)]
struct Schein {
    wert: f32,
    ausklang: Lauf,
}

impl Schein {
    const AUS: Self = Self {
        wert: 0.0,
        ausklang: Lauf {
            beginn: 0.0,
            dauer: 0.0,
        },
    };

    fn gehalten(wert: f32) -> Self {
        Self {
            wert,
            ausklang: Lauf {
                beginn: f64::INFINITY,
                dauer: 0.0,
            },
        }
    }

    fn jetzt(&self, jetzt: f64) -> f32 {
        self.wert * (1.0 - Kurve::Sanft.wert(self.ausklang.anteil(jetzt)))
    }
}

/// Woran zu erkennen ist, was seit dem letzten Bild geschah.
#[derive(Clone, Debug, PartialEq)]
struct Stand {
    auswahl: AuswahlId,
    foto: Option<FotoId>,
    schritte: usize,
    /// das zuletzt entschiedene Foto
    letztes: Option<(FotoId, Entscheidung)>,
}

impl Stand {
    fn von(z: &Zustand) -> Option<Self> {
        let auswahl = z.aktiv()?;
        let letztes = match auswahl.verlauf.last() {
            Some(Schritt::Entschieden { vorher, .. }) => auswahl
                .entscheidung(&vorher.foto)
                .map(|e| (vorher.foto.clone(), e)),
            _ => None,
        };
        Some(Self {
            auswahl: auswahl.id.clone(),
            foto: auswahl.aktuell.clone(),
            schritte: auswahl.verlauf.len(),
            letztes,
        })
    }
}

/// Was zuletzt vorn zu sehen war und gleich wegfliegen kann.
#[derive(Clone, Copy, Debug)]
struct Gezeigt {
    bild: FertigesBild,
    lage: Rect,
    ecken: f32,
}

/// Alles, was die Karte zwischen zwei Bildern behält.
#[derive(Clone)]
struct Merk {
    gesten: Gesten,
    leser: Leser,
    /// Lage des Ausschnitts beim Greifen
    gegriffen: [f32; 2],
    stand: Option<Stand>,
    fenster: Rect,
    /// so weit ist das Foto zur Seite gezogen
    weg: Bewegung<f32>,
    /// Weg bei der letzten Entscheidung, bevor er wieder bei null beginnt
    abflug: Option<f32>,
    schein: Schein,
    stellen: HashMap<FotoId, Bewegung<Stelle>>,
    gezeigt: Option<Gezeigt>,
    auftritt: Option<Auftritt>,
    dahinter: Option<(FotoId, Lauf)>,
    /// nach Rückgängig: von hier kommt das Foto zurück
    zurueck: Option<(Rect, f32)>,
    /// Lage und Zoom folgen bis dahin sofort
    folgen_bis: f64,
    fluege: u32,
}

impl Default for Merk {
    fn default() -> Self {
        Self {
            gesten: Gesten::default(),
            leser: Leser::default(),
            gegriffen: [0.5; 2],
            stand: None,
            fenster: Rect::NOTHING,
            weg: Bewegung::bei(0.0),
            abflug: None,
            schein: Schein::AUS,
            stellen: HashMap::new(),
            gezeigt: None,
            auftritt: None,
            dahinter: None,
            zurueck: None,
            folgen_bis: 0.0,
            fluege: 0,
        }
    }
}

fn mit_merk(ctx: &Context, tun: impl FnOnce(&mut Merk)) {
    let mut merk: Merk = ctx
        .data_mut(|d| d.remove_temp(gemerkt()))
        .unwrap_or_default();
    tun(&mut merk);
    ctx.data_mut(|d| d.insert_temp(gemerkt(), merk));
}

/// Schickt das alte Foto weg oder holt es zurück. Vor dem Zeichnen, auch wenn keines mehr kommt.
pub(super) fn wechsel(ui: &Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx();
    mit_merk(ctx, |m| m.wechsel(ctx, blatt));
}

/// Platz: die Bühne zwischen Kopfzeile und Leisten.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    if let Some(foto) = blatt.z.aktuell().cloned() {
        mit_merk(&ctx, |m| m.zeichnen(ui, blatt, &foto));
    }
}

fn beschnitten(z: &Zustand) -> bool {
    // „Vorher“ zeigt beim Licht nur andere Farben, sonst das ganze Foto
    z.werkzeug != Some(Werkzeug::Zuschnitt)
        && (!z.original || z.werkzeug == Some(Werkzeug::Anpassen))
}

/// Legt ein Bild dieser Form mittig in die Fläche.
fn eingepasst(flaeche: Rect, verhaeltnis: f32) -> Rect {
    let breite = flaeche.width().min(flaeche.height() * verhaeltnis);
    Rect::from_center_size(flaeche.center(), vec2(breite, breite / verhaeltnis))
}

fn ausschnitt_in(lage: Rect, z: &Zuschnitt) -> Rect {
    Rect::from_min_size(
        lage.min + vec2(z.x, z.y) * lage.size(),
        vec2(z.breite, z.hoehe) * lage.size(),
    )
}

impl Merk {
    fn wechsel(&mut self, ctx: &Context, blatt: &mut Blatt<'_>) {
        let z = blatt.z;
        let neu = Stand::von(z);
        let alt = std::mem::replace(&mut self.stand, neu.clone());
        let (Some(alt), Some(neu)) = (alt, neu) else {
            return;
        };
        if blatt.fluege.neu() || alt.auswahl != neu.auswahl {
            *self = Self {
                stand: Some(neu),
                leser: std::mem::take(&mut self.leser),
                fluege: self.fluege,
                ..Self::default()
            };
            return;
        }
        if alt.foto == neu.foto && alt.schritte == neu.schritte {
            return;
        }
        let takt = Aussehen::von(ctx).takt;
        let jetzt = ctx.input(|i| i.time);
        let mut dahinter = self
            .dahinter
            .take_if(|(foto, _)| alt.foto != neu.foto && Some(&*foto) == neu.foto.as_ref());
        if neu.schritte > alt.schritte {
            let entscheidung = alt.foto.as_ref().and_then(|f| z.aktiv()?.entscheidung(f));
            if let Some(entscheidung) = entscheidung {
                self.abfliegen(ctx, blatt, entscheidung);
            }
        } else if neu.schritte < alt.schritte {
            dahinter = None;
            if let Some((foto, entscheidung)) = alt.letztes
                && Some(&foto) == neu.foto.as_ref()
            {
                self.zurueck = Some(self.herkunft(ctx, blatt, entscheidung));
            }
        }
        self.abflug = None;
        if alt.foto == neu.foto {
            return;
        }
        let gezogen = self.weg.wert(jetzt).abs();
        self.weg = Bewegung::bei(0.0);
        self.auftritt = Some(match dahinter {
            Some(_) => Auftritt::VonHinten {
                groesse: groesse_dahinter(gezogen),
                decke: decke(z, gezogen),
                wachsen: Lauf::neu(jetzt, 500.0, &takt),
                aufdecken: Lauf::neu(jetzt, 300.0, &takt),
            },
            None => Auftritt::Neu(Lauf::neu(jetzt, 320.0, &takt)),
        });
        if self.zurueck.is_some() {
            self.auftritt = None;
        }
    }

    fn abfliegen(&mut self, ctx: &Context, blatt: &mut Blatt<'_>, entscheidung: Entscheidung) {
        let takt = Aussehen::von(ctx).takt;
        let jetzt = ctx.input(|i| i.time);
        let ja = entscheidung == Entscheidung::Ja;
        let seite = if ja { 1.0 } else { -1.0 };
        let halten = if takt.steht() { 0.0 } else { 0.16 };
        self.schein = Schein {
            wert: if takt.steht() { 0.0 } else { seite },
            ausklang: Lauf::neu(jetzt + halten, 420.0, &takt),
        };
        let weg = self.abflug.unwrap_or_else(|| self.weg.wert(jetzt));
        let Some(alt) = self.gezeigt.take() else {
            return;
        };
        let von = alt.lage.translate(vec2(weg, 0.0));
        let beginn = Ende {
            drehung: weg / 80.0,
            deckkraft: 1.0,
            ecken: alt.ecken,
        };
        let zur_auswahl = blatt.z.einstellungen.bedienung.ja_weg == JaWeg::ZurAuswahl;
        let stapel = blatt
            .fluege
            .zuletzt("stapel")
            .filter(|_| ja && zur_auswahl && !blatt.z.vollansicht);
        let (nach, weg) = match stapel {
            Some(stapel) => (
                Rect::from_min_size(
                    stapel.min + vec2(4.0, 3.0),
                    vec2(36.0, 36.0 / alt.lage.aspect_ratio()),
                ),
                Weg {
                    dauer: 480.0,
                    warten: 0.0,
                    kurve: Kurve::Flug,
                    von: beginn,
                    nach: Ende {
                        drehung: 6.0,
                        deckkraft: 1.0,
                        ecken: 4.0,
                    },
                },
            ),
            None => (
                Rect::from_min_size(
                    von.min + vec2(seite * (von.width() * 0.8).max(420.0), 24.0),
                    von.size() * 0.94,
                ),
                Weg {
                    dauer: 340.0,
                    warten: 0.0,
                    kurve: Kurve::Weg,
                    von: beginn,
                    nach: Ende {
                        drehung: seite * 7.0,
                        deckkraft: 0.0,
                        ecken: 12.0,
                    },
                },
            ),
        };
        // Jeder Flug zählt für sich, auch wenn der vorige noch läuft
        self.fluege = self.fluege.wrapping_add(1);
        let name = format!("weg {}", self.fluege);
        blatt.fluege.holen(ctx, &name, alt.bild, von, nach, weg);
    }

    /// Woher ein Foto nach Rückgängig kommt, und wie es dabei geneigt ist.
    fn herkunft(
        &self,
        ctx: &Context,
        blatt: &Blatt<'_>,
        entscheidung: Entscheidung,
    ) -> (Rect, f32) {
        let fenster = ctx.content_rect();
        let ja = entscheidung == Entscheidung::Ja;
        let zur_auswahl = blatt.z.einstellungen.bedienung.ja_weg == JaWeg::ZurAuswahl;
        let stapel = blatt.fluege.zuletzt("stapel");
        let von = match stapel.filter(|_| ja && zur_auswahl && !blatt.z.vollansicht) {
            Some(stapel) => Rect::from_min_size(stapel.min, vec2(36.0, 24.0)),
            None => {
                let x = if ja {
                    fenster.right() + 40.0
                } else {
                    fenster.left() - 340.0
                };
                Rect::from_min_size(pos2(x, fenster.center().y - 70.0), vec2(300.0, 200.0))
            }
        };
        (von, if ja { 6.0 } else { -7.0 })
    }

    /// Wo ein Foto liegen soll. `vorn` ist das, an dem gearbeitet wird.
    fn ziel(z: &Zustand, zuschnitt: &Zuschnitt, flaeche: Rect, vorn: bool) -> Stelle {
        let ecken = fertig::ecken(z);
        let eins = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        if vorn && !beschnitten(z) {
            return Stelle {
                lage: eingepasst(flaeche, zuschnitt.foto),
                sicht: Sicht::ungeschnitten(zuschnitt),
                feld: eins,
                ecken: if z.werkzeug == Some(Werkzeug::Zuschnitt) {
                    ecken.min(4.0)
                } else {
                    ecken
                },
            };
        }
        let feld = if zuschnitt.ganz {
            let [x, y, b, h] = zuschnitt.foto_im_bild();
            Rect::from_min_size(pos2(x, y), vec2(b, h))
        } else {
            eins
        };
        Stelle {
            lage: eingepasst(flaeche, zuschnitt.verhaeltnis),
            sicht: Sicht::von(zuschnitt),
            feld,
            ecken,
        }
    }

    /// Bringt ein Foto auf den Weg an seine Stelle und sagt, wo es gerade ist.
    fn stelle(&mut self, foto: &FotoId, ziel: Stelle, ctx: &Context, sofort: bool) -> Stelle {
        let takt = Aussehen::von(ctx).takt;
        let jetzt = ctx.input(|i| i.time);
        let bewegung = self
            .stellen
            .entry(foto.clone())
            .or_insert_with(|| Bewegung::bei(ziel));
        if sofort && bewegung.ziel() != ziel {
            *bewegung = Bewegung::bei(ziel);
        }
        bewegung.nach(ziel, jetzt, Uebergang::FotoLage, &takt);
        if bewegung.laeuft(jetzt) {
            ctx.request_repaint();
        }
        bewegung.wert(jetzt)
    }

    fn zeichnen(&mut self, ui: &mut Ui, blatt: &mut Blatt<'_>, foto: &FotoId) {
        let ctx = ui.ctx().clone();
        let (z, bilder, flaeche) = (blatt.z, blatt.bilder, ui.max_rect());
        let jetzt = ctx.input(|i| i.time);
        let farben = Aussehen::von(&ctx).farben;
        let textur = if z.original {
            bilder.unbearbeitet(foto)
        } else {
            bilder.bestes(foto)
        };
        let Some(zuschnitt) = fertig::zuschnitt_von(z, foto, textur.map(|t| t.size)) else {
            return;
        };

        // Beim Ziehen am Regler, am Ausschnitt oder am Fenster folgt das Foto sofort
        let fenster = std::mem::replace(&mut self.fenster, ctx.content_rect());
        let sofort = fenster != self.fenster
            || jetzt < self.folgen_bis
            || ctx.input(|i| i.pointer.any_down());
        let ziel = Self::ziel(z, &zuschnitt, flaeche, true);
        let stelle = self.stelle(foto, ziel, &ctx, sofort);

        let weg = self.weg.wert(jetzt);
        let platz = ziel.lage.translate(vec2(weg, 0.0));
        // Die ganze Bühne nimmt an, was kein anderes Teil will. Die Karte selbst wäre nach dem
        // Wegfliegen noch ein Bild lang an der alten Stelle, und ein schneller Griff ginge daneben.
        let buehne = Id::unique("buehne");
        let buehne = ui.interact(flaeche, buehne, Sense::CLICK | Sense::DRAG);
        let antwort = ui.interact(platz, Id::unique("karte"), Sense::hover());
        let name = z.foto(foto).map_or("", |f| f.name.as_str());
        let name = format!("Aktuelles Foto {name}");
        antwort.widget_info(|| WidgetInfo::labeled(Role::Image, true, &name));
        kennung(&ctx, &antwort, "karte", &name);

        let gerollt = self.gesten(ui, blatt, (&buehne, platz), &zuschnitt, flaeche);
        let weg = self.weg.wert(jetzt);
        self.schein_malen(ui, z, jetzt);
        self.dahinter(ui, blatt, foto, flaeche, weg, sofort);

        let ausschnitt = if z.werkzeug == Some(Werkzeug::Zuschnitt) {
            ausschnitt_in(stelle.lage, &zuschnitt)
        } else {
            stelle.lage
        };
        ctx.data_mut(|d| {
            let oeffentlich = Oeffentlich {
                lage: Some(Lage {
                    foto: stelle.lage,
                    ausschnitt,
                }),
                gewischt: self.schein.jetzt(jetzt),
                gerollt,
            };
            d.insert_temp(self::oeffentlich(), oeffentlich);
        });
        blatt.fluege.merken("karte", stelle.lage);
        let fertiges = FertigesBild::von(z, bilder, foto);
        self.gezeigt = fertiges.map(|bild| Gezeigt {
            bild,
            lage: if beschnitten(z) {
                stelle.lage
            } else {
                ausschnitt_in(stelle.lage, &zuschnitt)
            },
            ecken: fertig::ecken(z),
        });
        if let (Some((von, neigung)), Some(bild)) = (self.zurueck.take(), fertiges) {
            let ende = |drehung, ecken| Ende {
                drehung,
                deckkraft: 1.0,
                ecken,
            };
            let weg = Weg {
                dauer: 400.0,
                warten: 0.0,
                kurve: Kurve::Glatt,
                von: ende(neigung, 4.0),
                nach: ende(0.0, 12.0),
            };
            blatt
                .fluege
                .holen(&ctx, "karte", bild, von, stelle.lage, weg);
        }
        if blatt.fluege.unterwegs("karte", stelle.lage) {
            return;
        }

        let Some(textur) = textur else {
            let lage = stelle.lage.translate(vec2(weg, 0.0));
            fertig::flaeche(ui.painter(), lage, stelle.ecken, weg / 80.0, farben.flaeche);
            if let Some(grund) = bilder.fehler(foto) {
                let platz = Rect::from_center_size(lage.center(), vec2(420.0, 150.0));
                an(ui, platz, blatt, |ui, blatt| {
                    unlesbar(ui, blatt, foto, grund)
                });
            }
            return;
        };
        let bild = match fertiges {
            Some(bild) if beschnitten(z) && !z.original => bild,
            Some(bild) => bild.ohne_text(),
            None => FertigesBild::neu(textur, stelle.sicht),
        };
        let bild = bild.textur(textur).zeigen(stelle.sicht, stelle.feld);
        self.vorn(
            ui,
            z,
            bild,
            bilder.holen(foto, Fassung::Dahinter),
            stelle,
            weg,
        );
    }

    /// Das Foto, an dem gearbeitet wird, und wie es dorthin kam.
    fn vorn(
        &mut self,
        ui: &Ui,
        z: &Zustand,
        bild: FertigesBild,
        blass: Option<egui::load::SizedTexture>,
        stelle: Stelle,
        weg: f32,
    ) {
        let ctx = ui.ctx();
        let jetzt = ctx.input(|i| i.time);
        let Aussehen { farben, takt, .. } = Aussehen::von(ctx);
        let feder = Kurve::feder(takt.feder);
        let (mut groesse, mut deckkraft, mut zu) = (1.0, 1.0, 0.0);
        let mut decke = 0.0;
        match self.auftritt {
            Some(Auftritt::VonHinten {
                groesse: von,
                decke: bisher,
                wachsen,
                aufdecken,
            }) => {
                groesse = f32::zwischen(von, 1.0, feder.wert(wachsen.anteil(jetzt)));
                zu = 1.0 - Kurve::Sanft.wert(aufdecken.anteil(jetzt));
                decke = bisher * zu;
                if wachsen.anteil(jetzt) >= 1.0 && zu <= 0.0 {
                    self.auftritt = None;
                }
            }
            Some(Auftritt::Neu(lauf)) => {
                let t = feder.wert(lauf.anteil(jetzt));
                (groesse, deckkraft) = (f32::zwischen(0.97, 1.0, t), t.clamp(0.0, 1.0));
                if lauf.anteil(jetzt) >= 1.0 {
                    self.auftritt = None;
                }
            }
            None => {}
        }
        if self.auftritt.is_some() {
            ctx.request_repaint();
        }
        let lage = Rect::from_center_size(
            stelle.lage.center() + vec2(weg, 0.0),
            stelle.lage.size() * groesse,
        );
        let (ecken, drehung) = (stelle.ecken * groesse, weg / 80.0);
        let maler = ui.painter();
        for (form, dunkel) in [((2.0, 4.0, 0.0), 0x22), ((18.0, 40.0, -12.0), 0x77)] {
            let dunkel = (f32::from(dunkel as u8) * deckkraft) as u8;
            let farbe = Color32::from_black_alpha(dunkel);
            fertig::schatten(maler, lage, ecken, drehung, form, farbe);
        }
        let weiss = |anteil: f32| Color32::WHITE.gamma_multiply(anteil);
        bild.malen(maler, lage, ecken, drehung, weiss(deckkraft));
        if zu > 0.0 {
            if let Some(blass) = blass {
                bild.ohne_text()
                    .textur(blass)
                    .malen(maler, lage, ecken, drehung, weiss(zu));
            }
            let grund = farben.grund.gamma_multiply(decke);
            fertig::flaeche(maler, lage, ecken, drehung, grund);
        }
        let gedreht = |r: Rect| {
            let mitte = lage.center();
            let drehen = Rot2::from_angle(drehung.to_radians());
            let ecken = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ];
            Rect::from_points(&ecken.map(|p| mitte + drehen * (p - mitte)))
        };
        let teil = match () {
            () if z.werkzeug == Some(Werkzeug::Zuschnitt) => "karte auf",
            () if weg != 0.0 => "karte live",
            () => "karte",
        };
        melden(ctx, || {
            Merkmal::neu(teil, gedreht(lage)).ecken(stelle.ecken)
        });
        melden(ctx, || Merkmal::neu("foto", gedreht(bild.foto_lage(lage))));
        if z.werkzeug != Some(Werkzeug::Zuschnitt) {
            melden(ctx, || Merkmal::neu("crop", gedreht(lage)));
        }
    }

    /// Das nächste Foto liegt schon bereit und wird beim Wischen deutlicher.
    fn dahinter(
        &mut self,
        ui: &Ui,
        blatt: &Blatt<'_>,
        vorn: &FotoId,
        flaeche: Rect,
        weg: f32,
        sofort: bool,
    ) {
        let (z, bilder, ctx) = (blatt.z, blatt.bilder, ui.ctx());
        let naechstes = z.aktiv().and_then(|a| {
            let naechstes = z.naechstes(a, Some(vorn))?;
            ist_offen(a, vorn).then_some(naechstes)
        });
        self.stellen
            .retain(|f, _| f == vorn || Some(f) == naechstes.as_ref());
        let Some(foto) = naechstes else {
            self.dahinter = None;
            return;
        };
        let jetzt = ctx.input(|i| i.time);
        let Aussehen { farben, takt, .. } = Aussehen::von(ctx);
        if self.dahinter.as_ref().is_none_or(|(f, _)| *f != foto) {
            // Das allererste ist sofort da
            let ms = if self.gezeigt.is_some() || self.auftritt.is_some() {
                260.0
            } else {
                0.0
            };
            self.dahinter = Some((foto.clone(), Lauf::neu(jetzt, ms, &takt)));
        }
        let Some(bild) = FertigesBild::von(z, bilder, &foto) else {
            return;
        };
        let Some(zuschnitt) = fertig::zuschnitt_von(z, &foto, None) else {
            return;
        };
        let ziel = Self::ziel(z, &zuschnitt, flaeche, false);
        let stelle = self.stelle(&foto, ziel, ctx, sofort);
        let bild = bild.zeigen(stelle.sicht, stelle.feld);
        let lage = Rect::from_center_size(
            stelle.lage.center(),
            stelle.lage.size() * groesse_dahinter(weg.abs()),
        );
        melden(ctx, || Merkmal::neu("foto", bild.foto_lage(lage)));
        melden(ctx, || Merkmal::neu("crop", lage));
        if z.einstellungen.aussehen.naechstes_foto == NaechstesFoto::GarNicht {
            return;
        }
        let eingeblendet = self.dahinter.as_ref().map_or(1.0, |(_, l)| l.anteil(jetzt));
        if eingeblendet < 1.0 {
            ctx.request_repaint();
        }
        let deckkraft = if z.werkzeug == Some(Werkzeug::Zuschnitt) || z.original {
            // Neben dem ganzen Foto wäre es zu sehen und würde stören
            (weg.abs() / 90.0).min(1.0)
        } else {
            eingeblendet
        };
        let bild = match bilder.holen(&foto, Fassung::Dahinter) {
            Some(blass) => bild.textur(blass),
            None => bild,
        };
        let ecken = stelle.ecken * groesse_dahinter(weg.abs());
        let maler = ui.painter();
        let grund = farben.grund.gamma_multiply(deckkraft);
        fertig::flaeche(maler, lage, ecken, 0.0, grund);
        let durch = (1.0 - decke(z, weg.abs())) * deckkraft;
        bild.malen(
            maler,
            lage,
            ecken,
            0.0,
            Color32::WHITE.gamma_multiply(durch),
        );
    }

    /// Roter oder grüner Schein am Rand, hinter dem Foto.
    fn schein_malen(&self, ui: &Ui, z: &Zustand, jetzt: f64) {
        let wert = self.schein.jetzt(jetzt);
        if wert == 0.0 {
            return;
        }
        let ctx = ui.ctx();
        if self.schein.ausklang.beginn.is_finite() {
            ctx.request_repaint();
        }
        let staerke = match z.einstellungen.aussehen.farbschein {
            Farbschein::Aus => return,
            Farbschein::Zart => 0.75,
            Farbschein::Kraeftig => 1.0,
        };
        let (rot, gruen) = if Aussehen::von(ctx).farben.dunkel {
            ([0xe0, 0x48, 0x3d], [0x27, 0xb0, 0x6f])
        } else {
            ([0xe2, 0x48, 0x3c], [0x1f, 0xa5, 0x66])
        };
        let fenster = ctx.content_rect();
        let breite = fenster.width() * 0.42;
        let (name, rand, [r, g, b]) = if wert > 0.0 {
            ("glow r", fenster.right(), gruen)
        } else {
            ("glow l", fenster.left(), rot)
        };
        let farbe = Color32::from_rgb(r, g, b).gamma_multiply(wert.abs().min(1.0) * staerke);
        let halb = vec2(breite, fenster.height() * 0.78) * 0.72;
        let mitte = pos2(rand, fenster.center().y);
        let mut netz = Mesh::default();
        netz.colored_vertex(mitte, farbe);
        const STELLEN: u32 = 64;
        for i in 0..=STELLEN {
            let winkel = std::f32::consts::TAU * i as f32 / STELLEN as f32;
            netz.colored_vertex(mitte + Vec2::angled(winkel) * halb, Color32::TRANSPARENT);
            if i > 0 {
                netz.add_triangle(0, i, i + 1);
            }
        }
        ui.painter().add(netz);
        melden(ctx, || {
            let ab = if wert > 0.0 { rand - breite } else { rand };
            Merkmal::neu(name, fenster.with_min_x(ab).with_max_x(ab + breite))
        });
    }

    /// Führt aus, was Zeiger, Finger und Touchpad seit dem letzten Bild getan haben. Gibt zurück,
    /// wie weit dabei die Vorschauleiste gerollt wurde.
    fn gesten(
        &mut self,
        ui: &Ui,
        blatt: &mut Blatt<'_>,
        (buehne, platz): (&Response, Rect),
        zuschnitt: &Zuschnitt,
        flaeche: Rect,
    ) -> f32 {
        let (z, ctx) = (blatt.z, ui.ctx());
        if z.einstellungen_offen.is_some() || !z.einstellungen.einfuehrung_gesehen {
            self.gesten.verwerfen();
            return 0.0;
        }
        let offen = z.werkzeug == Some(Werkzeug::Zuschnitt);
        // Auch wer den Zuschnitt erst mit dieser Geste öffnet, schiebt im ganzen Foto
        let ganzes = if offen {
            flaeche
        } else {
            let offen = Zustand {
                werkzeug: Some(Werkzeug::Zuschnitt),
                ..Zustand::neu(z.einstellungen.clone(), Vec::new(), z.jetzt)
            };
            Flaechen::neu(&offen, ctx.content_rect()).foto
        };
        let foto = eingepasst(ganzes, zuschnitt.foto);
        let ausschnitt = ausschnitt_in(foto, zuschnitt);
        let bearbeitung = z
            .aktiv()
            .zip(z.aktuell())
            .map(|(a, f)| z.bearbeitung(a, f))
            .unwrap_or_default();
        let als_flaeche = |r: Rect| [r.min.x, r.min.y, r.width(), r.height()];
        let umfeld = Umfeld {
            zuschnitt_offen: offen,
            zoom: bearbeitung.zoom,
            ganz: zuschnitt.ganz,
            foto: als_flaeche(if offen { foto } else { platz }),
            ausschnitt: als_flaeche(ausschnitt),
            wischweg: z.einstellungen.bedienung.wischweg,
            doppeltippen: z.einstellungen.bedienung.doppeltippen,
        };

        let vorschau = Flaechen::neu(z, ctx.content_rect()).vorschau;
        let kopf = if z.vollansicht {
            f32::NEG_INFINITY
        } else {
            64.0
        };
        let ebene = ui.layer_id();
        let bereich = |ort: Pos2| {
            if ctx.layer_id_at(ort).is_some_and(|oben| oben != ebene) {
                Bereich::Sonst
            } else if vorschau.contains(ort) && z.werkzeug.is_none() && !z.vollansicht {
                Bereich::Vorschauleiste
            } else if ort.y > kopf && ort.y < flaeche.bottom() {
                Bereich::Foto
            } else {
                Bereich::Sonst
            }
        };
        let frei = buehne.hovered() || buehne.is_pointer_button_down_on();
        // Dann gehört der Zeiger der Linie für den Horizont
        let zeichnet = z.horizont && offen;
        let ms = ctx.input(|i| i.time) * 1000.0;
        let mut gesten = self.gesten.eingabe(Eingabe::Zeit, ms, &umfeld);
        for ereignis in ctx.input(|i| i.events.clone()) {
            let griff = |ort| offen && zuschnitt_flaeche::griff(ausschnitt, ort);
            let Some(eingabe) = self.leser.lesen(&ereignis, bereich, griff) else {
                continue;
            };
            if let Eingabe::Ab { ort, .. } = eingabe
                && (!frei || zeichnet || !platz.contains(ort.into()))
            {
                continue;
            }
            gesten.extend(self.gesten.eingabe(eingabe, ms, &umfeld));
        }
        if let Some(wann) = self.gesten.wecken() {
            let warten = ((wann - ms) / 1000.0).max(0.0);
            ctx.request_repaint_after(Duration::from_secs_f64(warten));
        }

        let mut gerollt = 0.0;
        for geste in gesten {
            self.ausfuehren(
                ctx,
                geste,
                blatt,
                zuschnitt,
                foto.size(),
                bearbeitung.mitte,
                &mut gerollt,
            );
        }
        let gezogen = buehne.is_pointer_button_down_on();
        if gezogen || buehne.hover_pos().is_some_and(|ort| platz.contains(ort)) {
            ctx.set_cursor_icon(match () {
                () if zeichnet => CursorIcon::Crosshair,
                () if gezogen => CursorIcon::Grabbing,
                () if offen => CursorIcon::Move,
                () => CursorIcon::Grab,
            });
        }
        gerollt
    }

    #[expect(clippy::too_many_arguments, reason = "alles aus einem Bild")]
    fn ausfuehren(
        &mut self,
        ctx: &Context,
        geste: Geste,
        blatt: &mut Blatt<'_>,
        zuschnitt: &Zuschnitt,
        foto: Vec2,
        mitte: [f32; 2],
        gerollt: &mut f32,
    ) {
        let takt = Aussehen::von(ctx).takt;
        let jetzt = ctx.input(|i| i.time);
        match geste {
            Geste::Halten(weg) => {
                self.weg = Bewegung::bei(weg);
                self.schein = Schein::gehalten((weg / SCHEIN_VOLL).clamp(-1.0, 1.0));
            }
            Geste::Zurueck => {
                self.weg.nach(0.0, jetzt, Uebergang::FotoZurueck, &takt);
                self.schein = Schein {
                    wert: self.schein.jetzt(jetzt),
                    ausklang: Lauf::neu(jetzt, 260.0, &takt),
                };
            }
            Geste::Entscheiden(entscheidung) => {
                self.abflug.get_or_insert(self.weg.wert(jetzt));
                blatt.befehl(Befehl::Entscheiden(entscheidung));
            }
            Geste::ZuschnittOeffnen => blatt.befehl(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt)),
            Geste::ZuschnittSchliessen => blatt.befehl(Befehl::WerkzeugSchliessen),
            Geste::VollansichtUmschalten => {
                blatt.befehl(Befehl::Vollansicht(!blatt.z.vollansicht));
            }
            Geste::Greifen => self.gegriffen = mitte,
            Geste::Schieben([x, y]) => {
                self.folgen_bis = jetzt + NACHWIRKEN;
                let um = [x / foto.x, y / foto.y];
                blatt.befehl(Befehl::MitteSetzen(
                    zuschnitt.verschoben(self.gegriffen, um),
                ));
            }
            Geste::ZoomAuf(zoom) => {
                self.folgen_bis = jetzt + NACHWIRKEN;
                blatt.befehl(Befehl::ZoomSetzen(zoom));
            }
            Geste::ZoomMal(faktor) => {
                self.folgen_bis = jetzt + NACHWIRKEN;
                blatt.befehl(Befehl::ZoomMal(faktor));
            }
            Geste::LeisteRollen(weg) => *gerollt += weg,
        }
        if self.weg.laeuft(jetzt) {
            ctx.request_repaint();
        }
    }
}

/// Das nächste Foto wächst beim Wischen ein wenig.
fn groesse_dahinter(gezogen: f32) -> f32 {
    0.95 + (gezogen / 3400.0).min(0.05)
}

/// Wie viel Grundfarbe über dem nächsten Foto liegt.
fn decke(z: &Zustand, gezogen: f32) -> f32 {
    let nah = (gezogen / 220.0).min(1.0);
    match z.einstellungen.aussehen.naechstes_foto {
        NaechstesFoto::GarNicht => 1.0,
        NaechstesFoto::Kaum => 0.9 - 0.5 * nah,
        NaechstesFoto::Deutlicher => 0.68 - 0.4 * nah,
    }
}

/// Statt eines Fotos, das sich nicht öffnen lässt.
fn unlesbar(ui: &mut Ui, blatt: &mut Blatt<'_>, foto: &FotoId, grund: &str) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let platz = ui.max_rect();
    let zeile = |oben: f32, hoch: f32| {
        Rect::from_min_size(platz.min + vec2(0.0, oben), vec2(platz.width(), hoch))
    };
    symbol(
        ui.painter(),
        zeile(0.0, 32.0).center(),
        32.0,
        Symbol::Warnung,
        false,
        0.0,
        farben.leise,
    );
    let titel = "Dieses Foto lässt sich nicht öffnen";
    let ueberschrift = Schrift::neu(17.0, Schnitt::Halbfett, farben.text);
    ueberschrift.schreiben(ui, ui.painter(), zeile(40.0, 24.0), Align::Center, titel);
    let text = Schrift::neu(14.0, Schnitt::Normal, farben.leise);
    text.schreiben(ui, ui.painter(), zeile(66.0, 22.0), Align::Center, grund);
    let sagen = ui.interact(zeile(40.0, 48.0), Id::unique("unlesbar"), Sense::hover());
    sagen.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{titel}. {grund}")));
    // Es bleibt offen und kommt am Ende noch einmal
    let z = blatt.z;
    if let Some(naechstes) = z.aktiv().and_then(|a| z.naechstes(a, Some(foto))) {
        let knopf = Knopf::neu("ueberspringen", "Überspringen");
        let mut ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(zeile(104.0, 44.0))
                .layout(egui::Layout::top_down(Align::Center)),
        );
        if ui.add(knopf.art(Art::Haupt)).clicked() {
            blatt.befehl(Befehl::FotoZeigen(naechstes));
        }
    }
}
