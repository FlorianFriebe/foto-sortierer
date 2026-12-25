//! Fertige Bilder ansehen (D38): Zeilen je Ordner, darunter die Leiste.
//!
//! Die Seite rollt. Angeordnet wird immer alles, gezeichnet und angefordert nur, was zu sehen ist,
//! und eine Zeile darüber und darunter. So findet Tab auch das nächste Bild.

mod bild;
pub mod diashow;
pub mod export;
pub mod gross;
pub mod markieren;
mod seite;

use std::collections::{HashMap, HashSet};

use egui::{
    Align, Context, Id, Key, Layout, Modifiers, Rect, Role, ScrollArea, Sense, Ui, UiBuilder, Vec2,
    WidgetInfo, layers::PaintList, layers::ShapeIdx, pos2, scroll_area::ScrollBarVisibility, vec2,
};
use kern::{
    auswahl::{Auswahl, AuswahlId, FotoId},
    befehl::Befehl,
    kontrolle::mit_hinweis,
    zustand::{Ansicht, Filter},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Bewegbar, Kurve},
    flug::{Ende, Weg},
    kennung,
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{
        Art, Bild, FertigesBild, Fortschritt, Knopf, Leiste, Schrift, Teil, Umschaltung, fertig,
    },
};
use bild::{Gezeichnet, bild_id};
use gross::{GROSS, Kurz};
use seite::Seite;

/// `.inhalt { padding: 76px 32px 104px }`
const OBEN: f32 = 76.0;
const SEITE: f32 = 32.0;
const UNTEN: f32 = 104.0;
/// Überschrift mit Zahl, Balken und Filter
const KOPF: f32 = 46.7;
const KOPF_LUECKE: f32 = 28.0;
const BALKEN_MINDESTENS: f32 = 60.0;
/// So viel wird über den Rand hinaus gezeichnet, mehr als eine Zeile.
const VORAUS: f32 = 270.0;
/// So weit bleibt ein mit der Tastatur gewähltes Bild von Kopfzeile und Leiste weg.
const LUFT: f32 = 12.0;
/// So viele Bilder fliegen beim Öffnen aus dem Stapel an ihren Platz.
const AUS_DEM_STAPEL: usize = 14;
/// Höhe der Leiste unten, in der großen Ansicht ist sie höher.
const LEISTE: f32 = 64.0;
/// Kleine Bilder im Stapel
const STAPELBILD: Vec2 = vec2(36.0, 24.0);
/// Von hier fliegt ein Bild beim Nachbearbeiten auf die Bühne.
pub(super) const BEARBEITEN: &str = "ansehen::bearbeiten";

const FILTER: [(Filter, &str); 3] = [
    (Filter::Alle, "Alle"),
    (Filter::Quer, "Quer"),
    (Filter::Hochkant, "Hochkant"),
];

/// Platz: das ganze Fenster.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let merk = ctx.data_mut(|d| d.remove_temp::<Merk>(gemerkt()));
    let mut merk = merk.unwrap_or_default();
    let seite = Seite::neu(z, auswahl, ui.max_rect().width() - 2.0 * SEITE);
    merk.zeichnen(ui, blatt, auswahl, &seite);
    ctx.data_mut(|d| d.insert_temp(gemerkt(), merk));

    if z.export.is_some() {
        export::zeichnen(ui, blatt);
    } else if z.ansehen.markiert.is_empty() {
        leiste(ui, blatt, seite.bilder.is_empty());
    } else {
        markieren::zeichnen(ui, blatt);
    }
}

fn gemerkt() -> Id {
    Id::unique("ansehen::merk")
}

/// Übrige Bilder gleiten von ihrer alten Stelle an die neue.
#[derive(Clone)]
struct Gleiten {
    alt: HashMap<FotoId, Rect>,
    beginn: f64,
}

/// Was sich die Seite von einem Bild zum nächsten merkt. Lagen zählen ab dem Anfang der Seite.
#[derive(Clone, Default)]
struct Merk {
    auswahl: Option<AuswahlId>,
    filter: Filter,
    breite: f32,
    fotos: Vec<FotoId>,
    lagen: Vec<Rect>,
    gleiten: Option<Gleiten>,
    /// Bild, auf dem die Tastatur liegt. Es wird auch gezeichnet, wenn es weggerollt ist.
    wahl: Option<FotoId>,
    /// Bild, das gleich ganz zu sehen sein soll
    rollen: Option<FotoId>,
    aus_dem_stapel: bool,
    /// Bild, das eben noch groß zu sehen war
    gross: Option<FotoId>,
    kurz: Option<Kurz>,
}

/// Wie ein Bild gerade liegt und erscheint.
#[derive(Clone, Copy)]
struct Stelle {
    lage: Rect,
    /// 1, sobald es ganz da ist
    da: f32,
}

impl Merk {
    fn zeichnen(
        &mut self,
        ui: &mut Ui,
        blatt: &mut Blatt<'_>,
        auswahl: &Auswahl,
        seite: &Seite<'_>,
    ) {
        let ganz = ui.max_rect();
        ScrollArea::vertical()
            .id_salt(("ansehen::inhalt", &auswahl.id))
            .auto_shrink(false)
            .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
            .show_viewport(ui, |ui, _| {
                let ursprung = ui.max_rect().min;
                let unten = seite.hoehe.max(seite::ANFANG) + UNTEN;
                ui.allocate_space(vec2(ganz.width(), unten));
                let links = ursprung + vec2(SEITE, 0.0);
                let breite = ganz.width() - 2.0 * SEITE;

                self.wechsel(ui.ctx(), blatt, auswahl, seite, links.to_vec2(), ganz);
                markieren::hintergrund(ui, blatt, ganz);
                let platz = Rect::from_min_size(links + vec2(0.0, OBEN), vec2(breite, KOPF));
                let mut oben = ui.new_child(UiBuilder::new().max_rect(platz));
                let fluege = std::mem::take(blatt.fluege);
                fluege.erscheinen(&mut oben, 0, |ui| kopf(ui, blatt, auswahl, platz));
                *blatt.fluege = fluege;
                if seite.bilder.is_empty() {
                    leer(ui, platz, blatt.z.ansehen.filter);
                }
                for zeile in &seite.ordner {
                    let ort = Rect::from_min_size(
                        links + vec2(0.0, zeile.oben),
                        vec2(breite, seite::UEBERSCHRIFT),
                    );
                    if ort.intersects(ganz) {
                        zeile.zeichnen(ui, ort);
                    }
                }
                self.bilder(ui, blatt, seite, links.to_vec2(), ganz);
            });
    }

    /// Merkt, wenn andere Bilder zu sehen sind als eben, und bringt sie auf den Weg.
    fn wechsel(
        &mut self,
        ctx: &Context,
        blatt: &mut Blatt<'_>,
        auswahl: &Auswahl,
        seite: &Seite<'_>,
        ursprung: Vec2,
        fenster: Rect,
    ) {
        let jetzt = ctx.input(|i| i.time);
        let filter = blatt.z.ansehen.filter;
        let gleiche = self.fotos.len() == seite.bilder.len()
            && self
                .fotos
                .iter()
                .eq(seite.bilder.iter().map(|b| &b.foto.id));
        if blatt.fluege.neu() || self.auswahl.as_ref() != Some(&auswahl.id) {
            self.gleiten = None;
            (self.wahl, self.rollen) = (None, None);
            let zu_sehen = blatt.z.ansehen.gross.is_none();
            self.aus_dem_stapel =
                zu_sehen && blatt.fluege.neu() && self.fliegen(ctx, blatt, seite, ursprung);
        } else if !gleiche {
            let da: HashSet<_> = seite.bilder.iter().map(|b| &b.foto.id).collect();
            let alt: HashMap<_, _> = (0..self.fotos.len())
                .map(|nr| {
                    let foto = &self.fotos[nr];
                    let lage = self.stelle(ctx, foto, self.lagen[nr], jetzt).lage;
                    let zu_sehen = blatt.z.ansehen.gross.is_none();
                    if zu_sehen && filter == self.filter && !da.contains(foto) {
                        entfernt(ctx, blatt, foto, lage.translate(ursprung), fenster);
                    }
                    (foto.clone(), lage)
                })
                .collect();
            self.gleiten = Some(Gleiten { alt, beginn: jetzt });
        } else if self.breite != seite.breite {
            self.gleiten = None;
        }
        if !gleiche {
            self.fotos = seite.bilder.iter().map(|b| b.foto.id.clone()).collect();
        }
        self.lagen.clear();
        self.lagen.extend(seite.bilder.iter().map(|b| b.lage));
        self.auswahl = Some(auswahl.id.clone());
        (self.filter, self.breite) = (filter, seite.breite);
        let gross = blatt.z.ansehen.gross.clone();
        let vorher = std::mem::replace(&mut self.gross, gross);
        if let Some(foto) = vorher.filter(|_| self.gross.is_none()) {
            self.zurueck(ctx, blatt, seite, ursprung, foto);
        }
    }

    /// Das große Bild fliegt an seinen Platz. Dorthin rollt die Seite, und dort liegt die Tastatur.
    fn zurueck(
        &mut self,
        ctx: &Context,
        blatt: &mut Blatt<'_>,
        seite: &Seite<'_>,
        ursprung: Vec2,
        foto: FotoId,
    ) {
        let Some(platz) = seite.bilder.iter().find(|b| b.foto.id == foto) else {
            return;
        };
        let von = blatt.fluege.zuletzt(GROSS);
        if let (Some(von), Some(bild)) = (von, FertigesBild::von(blatt.z, blatt.bilder, &foto)) {
            let ende = |ecken| Ende {
                drehung: 0.0,
                deckkraft: 1.0,
                ecken,
            };
            let weg = Weg {
                dauer: 460.0,
                warten: 0.0,
                kurve: Kurve::feder(Aussehen::von(ctx).takt.feder),
                von: ende(14.0),
                nach: ende(fertig::ecken(blatt.z)),
            };
            let nach = platz.lage.translate(ursprung);
            let fluege = &mut *blatt.fluege;
            fluege.holen(ctx, &flugname(&foto), bild, von, nach, weg);
        }
        ctx.memory_mut(|m| m.request_focus(bild_id(&foto)));
        self.wahl = Some(foto.clone());
        self.rollen = Some(foto);
    }

    /// Schickt die ersten Bilder vom Stapel los. `false` ohne Stapel in der Ansicht davor.
    fn fliegen(
        &self,
        ctx: &Context,
        blatt: &mut Blatt<'_>,
        seite: &Seite<'_>,
        ursprung: Vec2,
    ) -> bool {
        let Some(stapel) = blatt.fluege.vorher("stapel") else {
            return false;
        };
        let kurve = Kurve::feder(Aussehen::von(ctx).takt.feder);
        let von = Rect::from_center_size(stapel.center(), STAPELBILD);
        let ende = |drehung, ecken| Ende {
            drehung,
            deckkraft: 1.0,
            ecken,
        };
        for (nr, bild) in seite.bilder.iter().take(AUS_DEM_STAPEL).enumerate() {
            let foto = &bild.foto.id;
            let Some(fertiges) = FertigesBild::klein(blatt.z, blatt.bilder, foto) else {
                continue;
            };
            let weg = Weg {
                dauer: 520.0,
                warten: nr as f32 * 34.0,
                kurve,
                von: ende(8.0, 4.0),
                nach: ende(0.0, fertig::ecken(blatt.z)),
            };
            let nach = bild.lage.translate(ursprung);
            let fluege = &mut *blatt.fluege;
            fluege.holen(ctx, &flugname(foto), fertiges, von, nach, weg);
        }
        true
    }

    fn stelle(&self, ctx: &Context, foto: &FotoId, ziel: Rect, jetzt: f64) -> Stelle {
        let fest = Stelle {
            lage: ziel,
            da: 1.0,
        };
        let Some(gleiten) = &self.gleiten else {
            return fest;
        };
        let takt = Aussehen::von(ctx).takt;
        let anteil = |ms| {
            let dauer = takt.sekunden(ms);
            let t = if dauer > 0.0 {
                ((jetzt - gleiten.beginn) / dauer).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            Kurve::feder(takt.feder).wert(t)
        };
        match gleiten.alt.get(foto) {
            Some(von) => Stelle {
                lage: Rect::zwischen(*von, ziel, anteil(520.0)),
                da: 1.0,
            },
            None => Stelle {
                da: anteil(480.0),
                ..fest
            },
        }
    }

    fn bilder(
        &mut self,
        ui: &mut Ui,
        blatt: &mut Blatt<'_>,
        seite: &Seite<'_>,
        ursprung: Vec2,
        fenster: Rect,
    ) {
        let ctx = ui.ctx().clone();
        let jetzt = ctx.input(|i| i.time);
        if let Some(gleiten) = &self.gleiten {
            let takt = Aussehen::von(&ctx).takt;
            if jetzt < gleiten.beginn + takt.sekunden(520.0) {
                ctx.request_repaint();
            } else {
                self.gleiten = None;
            }
        }
        let sicht = fenster.expand2(vec2(0.0, VORAUS));
        let mut wahl = None;
        let rollen = self.rollen.take();
        let mut dorthin = None;
        let mut stelle_nr = 0;
        for (nr, bild) in seite.bilder.iter().enumerate() {
            let foto = &bild.foto.id;
            let stelle = self.stelle(&ctx, foto, bild.lage, jetzt);
            let lage = stelle.lage.translate(ursprung);
            if !lage.intersects(sicht) && self.wahl.as_ref() != Some(foto) {
                continue;
            }
            let hier = lage.intersects(fenster);
            if hier {
                // Von hier fliegt es in die große Ansicht
                blatt.fluege.merken(&flugname(foto), lage);
            }
            let fliegt = blatt.fluege.unterwegs(&flugname(foto), lage);
            let gezeichnet = Gezeichnet {
                nr,
                foto: bild.foto,
                lage,
                fliegt,
                kurz: self.kurz.is_some(),
            };
            let gewaehlt = if self.aus_dem_stapel || !hier || stelle.da < 1.0 {
                bild::erscheinend(ui, lage, stelle.da, |ui| gezeichnet.zeichnen(ui, blatt))
            } else {
                stelle_nr += 1;
                let mut kind = ui.new_child(UiBuilder::new().max_rect(lage));
                let fluege = std::mem::take(blatt.fluege);
                let gewaehlt = fluege.erscheinen(&mut kind, stelle_nr, |ui| {
                    // Der Flug zum Bearbeiten merkt sich seine Stelle erst danach
                    gezeichnet.zeichnen(ui, blatt)
                });
                let dazu = std::mem::replace(blatt.fluege, fluege);
                blatt.fluege.dazu(dazu);
                gewaehlt
            };
            if gewaehlt.fokus {
                wahl = Some(nr);
            }
            if gewaehlt.gehalten {
                self.kurz = Some(Kurz::neu(&ctx, foto));
            }
            if gewaehlt.neu || rollen.as_ref() == Some(foto) {
                let lage = bild.lage.translate(ursprung);
                let platz = Rect::from_min_max(
                    pos2(lage.left(), lage.top() - OBEN - LUFT),
                    pos2(lage.right(), lage.bottom() + UNTEN),
                );
                ui.scroll_to_rect(platz, None);
            }
            if gewaehlt.entfernt && gewaehlt.fokus {
                // Die Tastatur bleibt an dieser Stelle.
                let danach = if nr + 1 < seite.bilder.len() {
                    Some(nr + 1)
                } else {
                    nr.checked_sub(1)
                };
                dorthin = danach;
                wahl = danach;
            }
        }
        if let Some(nr) = wahl
            && let Some(ziel) = pfeile(ui, seite, nr, fenster.height())
        {
            dorthin = Some(ziel);
        }
        if let Some(ziel) = dorthin {
            // egui meldet eine Wahl, die es erst nach dem Zeichnen erfährt, nicht als neu.
            let foto = &seite.bilder[ziel].foto.id;
            ctx.memory_mut(|m| m.request_focus(bild_id(foto)));
            ctx.request_repaint();
            self.rollen = Some(foto.clone());
            wahl = Some(ziel);
        }
        self.wahl = wahl.map(|nr| seite.bilder[nr].foto.id.clone());
        if let Some(mut kurz) = self.kurz.take() {
            let fotos: Vec<_> = seite.bilder.iter().map(|b| b.foto).collect();
            self.kurz = kurz.zeigen(ui, blatt, &fotos).then_some(kurz);
        }
    }
}

/// Mit Pfeilen, Pos1, Ende und Bild auf und ab geht es von Bild zu Bild.
fn pfeile(ui: &Ui, seite: &Seite<'_>, nr: usize, hoehe: f32) -> Option<usize> {
    if egui::Popup::is_any_open(ui.ctx()) {
        return None;
    }
    let gedrueckt = |taste| ui.input_mut(|i| i.consume_key(Modifiers::NONE, taste));
    let letztes = seite.bilder.len() - 1;
    let ziel = if gedrueckt(Key::ArrowRight) {
        (nr + 1).min(letztes)
    } else if gedrueckt(Key::ArrowLeft) {
        nr.saturating_sub(1)
    } else if gedrueckt(Key::ArrowDown) {
        seite.darunter(nr, 0.0)
    } else if gedrueckt(Key::ArrowUp) {
        seite.darueber(nr, 0.0)
    } else if gedrueckt(Key::PageDown) {
        seite.darunter(nr, hoehe - OBEN - UNTEN)
    } else if gedrueckt(Key::PageUp) {
        seite.darueber(nr, hoehe - OBEN - UNTEN)
    } else if gedrueckt(Key::Home) {
        0
    } else if gedrueckt(Key::End) {
        letztes
    } else {
        return None;
    };
    (ziel != nr).then_some(ziel)
}

fn flugname(foto: &FotoId) -> String {
    format!("ansehen {}", foto.als_text())
}

/// Ein Bild, das nicht mehr behalten ist, fällt nach unten weg.
fn entfernt(ctx: &Context, blatt: &mut Blatt<'_>, foto: &FotoId, lage: Rect, fenster: Rect) {
    if !lage.intersects(fenster) {
        return;
    }
    let Some(bild) = FertigesBild::klein(blatt.z, blatt.bilder, foto) else {
        return;
    };
    let ecken = fertig::ecken(blatt.z);
    let weg = Weg {
        dauer: 360.0,
        warten: 0.0,
        kurve: Kurve::Glatt,
        von: Ende {
            drehung: 0.0,
            deckkraft: 1.0,
            ecken,
        },
        nach: Ende {
            drehung: -8.0,
            deckkraft: 0.0,
            ecken,
        },
    };
    let nach = lage.translate(vec2(0.0, 90.0));
    let name = format!("entfernt {}", foto.als_text());
    blatt.fluege.holen(ctx, &name, bild, lage, nach, weg);
}

/// Wie viele es sind, wie weit es noch ist und was davon zu sehen sein soll.
fn kopf(ui: &mut Ui, blatt: &mut Blatt<'_>, auswahl: &Auswahl, platz: Rect) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let mut rechts = ui.new_child(
        UiBuilder::new()
            .max_rect(platz)
            .layout(Layout::right_to_left(Align::Center)),
    );
    let teile = FILTER.map(|(_, name)| Teil::text(name));
    let gewaehlt = FILTER
        .iter()
        .position(|(f, _)| *f == blatt.z.ansehen.filter);
    let filter = Umschaltung::neu("filter", &teile, gewaehlt.unwrap_or(FILTER.len()));
    if let Some(neu) = filter.zeige(&mut rechts) {
        blatt.befehl(Befehl::FilterSetzen(FILTER[neu].0));
    }
    let bis = rechts.min_rect().left() - KOPF_LUECKE;

    let anzahl = blatt.z.zahlen(auswahl).ja;
    let kontrolle = blatt.z.ansehen.filter == Filter::MitHinweis;
    let ziel = auswahl.ziel.filter(|_| !kontrolle);
    let (titel, dazu) = match ziel {
        _ if kontrolle => {
            let titel = match mit_hinweis(blatt.z, auswahl) {
                1 => "1 Bild mit Hinweis".to_owned(),
                n => format!("{n} Bilder mit Hinweis"),
            };
            (titel, "Der Grund steht am Bild".to_owned())
        }
        Some(ziel) => {
            let fehlen = (ziel as usize).saturating_sub(anzahl);
            let dazu = if fehlen > 0 {
                format!("Noch {fehlen} bis zu deinem Ziel")
            } else {
                "Ziel erreicht".to_owned()
            };
            (format!("{anzahl} von {ziel} Bildern"), dazu)
        }
        None if anzahl == 1 => ("1 fertiges Bild".to_owned(), auswahl.name.clone()),
        None => (format!("{anzahl} fertige Bilder"), auswahl.name.clone()),
    };
    let gross = Schrift::neu(22.0, Schnitt::Halbfett, farben.text).gesperrt(-0.015);
    let klein = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    let breite = gross.breite(ui, &titel).max(klein.breite(ui, &dazu));
    let breite = breite.min(bis - platz.left() - KOPF_LUECKE - BALKEN_MINDESTENS);
    let zeile = |oben, hoehe| {
        Rect::from_min_size(platz.min + vec2(0.0, oben), vec2(breite.max(0.0), hoehe))
    };
    let maler = ui.painter().clone();
    gross.schreiben(ui, &maler, zeile(0.0, 26.4), Align::Min, &titel);
    let gekuerzt = klein.schreiben(ui, &maler, zeile(27.4, 17.0), Align::Min, &dazu);
    let id = Id::unique("ansehen::ueberschrift");
    let antwort = ui.interact(zeile(0.0, KOPF), id, Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Heading, true, format!("{titel}, {dazu}")));
    crate::teile::mit_hinweis(antwort, gekuerzt, &dazu, None);

    if let Some(ziel) = ziel {
        let balken = Rect::from_min_max(
            pos2(platz.left() + breite + KOPF_LUECKE, platz.center().y - 6.0),
            pos2(bis, platz.center().y + 6.0),
        );
        let anteil = anzahl as f32 / ziel.max(1) as f32;
        let mut kind = ui.new_child(UiBuilder::new().max_rect(balken));
        kind.add(Fortschritt::neu("Fortschritt zum Ziel", anteil).gross());
    }
}

fn leer(ui: &Ui, kopf: Rect, filter: Filter) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let maler = ui.painter();
    let mut y = kopf.bottom() + 18.0 + 90.0;
    let mitte = pos2(kopf.center().x, y + 28.0);
    Bild::Symbol(Symbol::Bilder).zeichnen(ui, maler, mitte, 56.0, farben.leise);
    y += 56.0 + 8.0;
    let (titel, satz) = match filter {
        Filter::MitHinweis => (
            "Alles in Ordnung",
            "Kein Bild hat mehr einen Hinweis. „Alle“ zeigt wieder alle.",
        ),
        _ => (
            "Hier ist noch nichts",
            "Behalte beim Aussuchen ein Foto, dann erscheint es hier.",
        ),
    };
    let zeilen = [
        (titel, Schnitt::Halbfett, farben.text),
        (satz, Schnitt::Normal, farben.leise),
    ];
    for (text, schnitt, farbe) in zeilen {
        let kasten = Rect::from_min_size(pos2(kopf.left(), y), vec2(kopf.width(), 20.3));
        Schrift::neu(GRUND, schnitt, farbe).schreiben(ui, maler, kasten, Align::Center, text);
        y += 28.3;
    }
    let lage = Rect::from_min_max(mitte - vec2(200.0, 28.0), pos2(mitte.x + 200.0, y));
    let antwort = ui.interact(lage, Id::unique("ansehen::leer"), Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{titel}. {satz}")));
}

/// Weiter aussuchen, Diashow, Ordner öffnen.
fn leiste(ui: &mut Ui, blatt: &mut Blatt<'_>, nichts_zu_sehen: bool) {
    let fertige = blatt.z.aktiv().map_or(0, |a| blatt.z.zahlen(a).ja);
    let mitte = ui.max_rect().center().x;
    unten(ui, "leiste", mitte, LEISTE, |ui| {
        // Dieselbe Kennung hat auch der Schritt „Aussuchen“
        let weiter = Knopf::neu("go:aussuchen", "Weiter aussuchen");
        if ui.add(weiter.id(Id::unique("ansehen::weiter"))).clicked() {
            blatt.befehl(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
        }
        let diashow = Knopf::neu("dia", "Diashow").symbol(Symbol::Abspielen);
        if ui.add_enabled(!nichts_zu_sehen, diashow).clicked() {
            blatt.befehl(Befehl::Diashow(true));
        }
        let oeffnen = Knopf::neu("zielordner", "Ordner öffnen")
            .symbol(Symbol::OrdnerOffen)
            .art(Art::Gross);
        if ui.add_enabled(fertige > 0, oeffnen).clicked() {
            blatt.befehl(Befehl::ZielordnerOeffnen);
        }
    });
}

/// Eine Leiste unten, `mitte` ist ihre Mitte. Wie breit sie wird, steht erst nach dem Zeichnen
/// fest. War sie eben anders, rückt sie noch in diesem Bild zurecht.
fn unten(ui: &mut Ui, name: &str, mitte: f32, hoehe: f32, inhalt: impl FnOnce(&mut Ui)) {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("ansehen::unten", name));
    let fenster = ctx.content_rect();
    let oben = fenster.bottom() - 14.0 - hoehe;
    let zuletzt = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(460.0);
    let lage =
        |breite: f32| Rect::from_min_size(pos2(mitte - breite / 2.0, oben), vec2(breite, hoehe));
    // Was darunter liegt, bekommt keine Klicks ab.
    let darunter = Sense::CLICK | Sense::DRAG;
    ui.interact(lage(zuletzt), id, darunter);

    let ebene = ui.layer_id();
    let ab = ctx.graphics(|g| g.get(ebene).map_or(ShapeIdx(0), PaintList::next_idx));
    let ab_kennung = kennung::stelle(&ctx);
    let raum = lage(zuletzt).with_max_x(fenster.right() + fenster.width());
    let mut kind = ui.new_child(UiBuilder::new().max_rect(raum));
    // Alles in der Leiste steht auf halber Höhe des größten Knopfs.
    kind.spacing_mut().interact_size.y = hoehe - 16.0;
    let leiste = Leiste::neu("bar unten").innen(8.0).abstand(8.0);
    let breite = leiste.zeige(&mut kind, inhalt).response.rect.width();
    if (breite - zuletzt).abs() > 0.01 {
        let form = egui::emath::TSTransform::from_translation(vec2((zuletzt - breite) / 2.0, 0.0));
        ctx.graphics_mut(|g| {
            let liste = g.entry(ebene);
            liste.transform_range(ab, liste.next_idx(), form);
        });
        kennung::verwandeln(&ctx, ab_kennung, form);
        ctx.data_mut(|d| d.insert_temp(id, breite));
        // Erst im nächsten Bild liegen auch die Knöpfe richtig.
        ctx.request_repaint();
    }
}
