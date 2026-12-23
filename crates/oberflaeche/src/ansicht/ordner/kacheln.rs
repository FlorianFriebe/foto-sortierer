//! Ordner der Auswahl als Kacheln (B20).

use std::{collections::HashMap, time::Duration};

use egui::{
    Align, Id, Key, Modifiers, Popup, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo, pos2, vec2,
};

use kern::{
    auswahl::{FotoId, OrdnerWahl, ZeitraumArt},
    befehl::Befehl,
    zeitraum::Monat,
    zustand::{FotoInfo, Zustand},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    aufklapp::Aufklappfeld,
    bewegung::{Uebergang, bewegt},
    bilder::Fassung,
    farben::{Tiefe, flaeche, rund},
    kennung::{Merkmal, melden},
    schrift::Schnitt,
    symbole::Symbol,
    teile::{self, Art, Bild, Faecher, FertigesBild, Knopf, Schrift, Sicht, Stand},
};

const ABSTAND: f32 = 12.0;
const RAND: f32 = 16.0;
const MINDESTBREITE: f32 = 190.0;
/// So lange die rechte Maustaste halten, bis ein Foto groß erscheint, wie im Vorgänger (Sekunden)
const HALTEN: f64 = 0.22;
/// Erst wenn ein Foto so lange steht, wird es groß geladen. Schnelles Blättern löst nichts aus.
const RUHE: f64 = 0.08;

/// Ordner und einzelne Fotos nehmen denselben Weg wie die Windows-Auswahl.
pub(super) fn ablegen(ui: &Ui, blatt: &mut Blatt<'_>) {
    if blatt.z.einstellungen_offen.is_some() {
        return;
    }
    let pfade: Vec<_> = ui.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|d| d.path().to_path_buf())
            .collect()
    });
    if !pfade.is_empty() {
        blatt.befehl(Befehl::OrdnerHinzufuegen(pfade));
    } else if ui.input(|i| !i.raw.hovered_files.is_empty()) {
        let f = Aussehen::von(ui.ctx()).farben;
        let lage = ui.max_rect().shrink(18.0);
        let maler = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("ablegen"),
        ));
        maler.rect_filled(lage, rund(44.0), f.aw.gamma_multiply(0.94));
        maler.rect_stroke(
            lage,
            rund(44.0),
            Stroke::new(2.0, f.akz),
            StrokeKind::Inside,
        );
        Schrift::neu(22.0, Schnitt::Halbfett, f.aufaw).schreiben(
            ui,
            &maler,
            lage,
            Align::Center,
            "Hier loslassen",
        );
    }
}

/// Platz: links oben, Höhe nach Inhalt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(a) = blatt.z.aktiv() else { return };
    let leer = a.ordner.is_empty();
    let f = Aussehen::von(ui.ctx()).farben;
    let breite = ui.available_width();
    let (_, kopf) = ui.allocate_space(vec2(breite, 40.0));
    let titel = if leer {
        "Woher kommen die Fotos?"
    } else {
        "Deine Ordner"
    };
    Schrift::neu(22.0, Schnitt::Halbfett, f.text)
        .gesperrt(-0.02)
        .schreiben(ui, ui.painter(), kopf, Align::Min, titel);
    ui.add_space(ABSTAND);
    let dazu = if leer {
        ablage(ui, breite)
    } else {
        let lage = Rect::from_min_size(kopf.right_top() - vec2(182.0, 0.0), vec2(182.0, 40.0));
        ui.place(
            lage,
            Knopf::neu("pop:dazu", "Ordner hinzufügen")
                .symbol(Symbol::OrdnerPlus)
                .art(Art::Normal),
        )
    };
    if dazu.clicked() {
        blatt.befehl(Befehl::OrdnerSuchen);
    }

    let id = Id::unique(("zuletzt hinzugefügt", &a.id));
    let (vorher, frisch) = ui.data(|d| d.get_temp::<(usize, bool)>(id)).unwrap_or((
        if blatt.z.entwurf.is_some() {
            0
        } else {
            a.ordner.len()
        },
        false,
    ));
    let neu = a.ordner.len() > vorher;
    let frisch = neu || frisch && a.ordner.len() == vorher && !blatt.fluege.neu();
    ui.data_mut(|d| d.insert_temp(id, (a.ordner.len(), frisch)));
    if leer {
        return;
    }

    // Wie im Prototyp hat derselbe Ordner auch in verschiedenen Auswahlen dieselbe Nummer.
    let mut nummern = HashMap::new();
    for o in blatt
        .z
        .auswahlen
        .iter()
        .flat_map(|a| &a.ordner)
        .chain(&a.ordner)
    {
        let nr = nummern.len();
        nummern.entry(&o.pfad).or_insert(nr);
    }
    let spalten = ((breite + ABSTAND) / (MINDESTBREITE + ABSTAND))
        .floor()
        .max(1.0) as usize;
    let feld = (breite + ABSTAND) / spalten as f32 - ABSTAND;
    let innen = feld - 2.0 * RAND;
    let bild = innen * 0.82;
    let schrift = Schrift::neu(14.0, Schnitt::Normal, f.leise);
    for (nr, reihe) in a.ordner.chunks(spalten).enumerate() {
        if nr > 0 {
            ui.add_space(ABSTAND);
        }
        let daten: Vec<_> = reihe
            .iter()
            .map(|o| {
                let fotos = blatt.z.bestand.get(&o.pfad).map_or(&[][..], Vec::as_slice);
                let text = angaben(blatt.z, fotos);
                let hoehe = schrift.zeilen(ui, &text, innen, usize::MAX).rows.len() as f32 * 20.3;
                (o, fotos, text, hoehe)
            })
            .collect();
        let info = daten.iter().map(|d| d.3).fold(0.0, f32::max);
        let hoehe = 20.0 + bild / 1.5 + 14.0 + 15.0 * 1.45 + 1.0 + 20.3 + 1.0 + info + 14.0;
        let (_, zeile) = ui.allocate_space(vec2(breite, hoehe));
        for (i, (o, fotos, text, _)) in daten.into_iter().enumerate() {
            let ecke = zeile.min + vec2(i as f32 * (feld + ABSTAND), 0.0);
            let lage = Rect::from_min_size(ecke, vec2(feld, hoehe));
            let letzte = a.ordner.last() == Some(o);
            if neu && letzte {
                ui.scroll_to_rect_animation(lage, None, egui::style::ScrollAnimation::none());
            }
            let k = Kachel {
                ordner: o,
                fotos,
                nr: nummern[&o.pfad],
                frisch: frisch && letzte,
                text,
            };
            k.zeichnen(ui, blatt, lage);
        }
    }
}

fn ablage(ui: &mut Ui, breite: f32) -> Response {
    let (_, lage) = ui.allocate_space(vec2(breite, 230.0));
    let f = Aussehen::von(ui.ctx()).farben;
    let titel = "Zieh einen Ordner hierher";
    let zusatz = "oder klick, um einen auszuwählen";
    let name = "Ordner hinzufügen";
    let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), name);
    let antwort = teile::taster_mit(
        ui,
        teile::id("pop:dazu"),
        "pop:dazu",
        lage,
        Sense::click(),
        info,
    );
    let maler = ui.painter();
    let stand = Stand::von(ui.ctx(), &antwort);
    let aktiv =
        stand.ueberfahren || stand.tastatur || ui.input(|i| i.pointer.hover_pos().is_none());
    let (ecken, grund) = if aktiv {
        (44.0, f.aw)
    } else {
        (26.0, crate::farben::mischen(f.grund, f.flaeche, 0.5))
    };
    let radius = bewegt(
        ui.ctx(),
        antwort.id.with("rund"),
        ecken,
        Uebergang::FotoLage,
    );
    maler.rect_filled(
        lage,
        rund(radius),
        teile::gefaerbt(ui.ctx(), antwort.id, grund),
    );
    let mut rand = vec![];
    egui::epaint::tessellator::path::rounded_rectangle(
        &mut rand,
        egui::epaint::RoundedRect::new(lage.shrink(1.0), radius - 1.0),
    );
    rand.push(rand[0]);
    maler.extend(Shape::dashed_line(
        &rand,
        Stroke::new(2.0, f.leise),
        6.0,
        4.0,
    ));
    melden(ui.ctx(), || {
        Merkmal::neu("pop:dazu", lage).ecken(ecken).grund(grund)
    });
    let m = lage.center();
    Bild::Symbol(Symbol::OrdnerPlus).zeichnen(ui, maler, m - vec2(0.0, 29.2), 48.0, f.akz);
    for (text, groesse, schnitt, farbe, y) in [
        (titel, 18.0, Schnitt::Halbfett, f.text, 13.85),
        (zusatz, 14.0, Schnitt::Normal, f.leise, 43.05),
    ] {
        let feld = Rect::from_center_size(m + vec2(0.0, y), vec2(breite, groesse * 1.45));
        Schrift::neu(groesse, schnitt, farbe).schreiben(ui, maler, feld, Align::Center, text);
    }
    if stand.tastatur {
        teile::fokusring(ui, lage, 44.0, 2.0);
    }
    antwort
}

fn angaben(z: &Zustand, fotos: &[FotoInfo]) -> String {
    let mut text = super::fotozahl(fotos.len());
    if let Some(a) = z.aktiv()
        && a.zeitraum.art != ZeitraumArt::Alle
    {
        let n = fotos
            .iter()
            .filter(|f| a.zeitraum.enthaelt(f.zeit.date(), z.jetzt.uhr.date()))
            .count();
        if n < fotos.len() {
            text = format!("{n} von {text} im Zeitraum");
        }
    }
    if let (Some(von), Some(bis)) = (fotos.first(), fotos.last()) {
        let von = Monat::von(von.zeit.date());
        let bis = Monat::von(bis.zeit.date());
        text.push_str(&format!(", {}", von.text()));
        if bis != von {
            text.push_str(&format!(" bis {}", bis.text()));
        }
    }
    text
}

struct Kachel<'a> {
    ordner: &'a OrdnerWahl,
    fotos: &'a [FotoInfo],
    nr: usize,
    frisch: bool,
    text: String,
}

impl Kachel<'_> {
    fn zeichnen(&self, ui: &mut Ui, blatt: &mut Blatt<'_>, lage: Rect) {
        let o = self.ordner;
        let teil = format!("ordner:{}", self.nr);
        let id = Id::unique(("kachel", &o.pfad));
        let name = format!("{}, {}, {}", o.name(), o.pfad, self.text);
        let info = WidgetInfo::selected(Role::Button, ui.is_enabled(), o.gewaehlt, name);
        let antwort = teile::taster_mit(ui, id, &teil, lage, Sense::click(), info);
        let stand = Stand::von(ui.ctx(), &antwort);
        let f = Aussehen::von(ui.ctx()).farben;
        let (art, ecken, grund) = if o.gewaehlt {
            ("or an", 24.0, f.aw)
        } else {
            ("or", 18.0, f.flaeche)
        };
        let farbe = teile::gefaerbt(ui.ctx(), id, grund);
        let radius = bewegt(ui.ctx(), id.with("rund"), ecken, Uebergang::FotoLage);
        flaeche(ui.painter(), lage, radius, farbe, Tiefe::Kante, &f);
        melden(ui.ctx(), || {
            Merkmal::neu(art, lage).ecken(ecken).grund(grund)
        });
        melden(ui.ctx(), || Merkmal::neu(&teil, lage).ecken(ecken));
        if stand.tastatur {
            teile::fokusring(ui, lage, ecken, 2.0);
        }

        let breite = lage.width() - 2.0 * RAND;
        let bild = breite * 0.82;
        let feld = Rect::from_center_size(
            pos2(lage.center().x, lage.top() + 20.0 + bild / 3.0),
            vec2(bild, bild / 1.5),
        );
        if ui.is_rect_visible(lage) {
            let fotos: Vec<_> = self
                .fotos
                .iter()
                .take(3)
                .filter_map(|foto| {
                    let t = blatt.bilder.holen(&foto.id, Fassung::Klein)?;
                    Some(FertigesBild::neu(
                        t,
                        Sicht::neu(t.size, Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0))),
                    ))
                })
                .collect();
            // Je Kachel eine eigene Kennung, sonst ziehen zwei Fächer an derselben Bewegung
            let faecher = Faecher::neu(&o.pfad, &fotos, bild, stand.ueberfahren)
                .ecken(7.0)
                .drehung(if o.gewaehlt { -4.0 } else { 0.0 });
            ui.place(feld, faecher);
        }
        self.beschriften(ui, pos2(lage.left() + RAND, feld.bottom() + 14.0), breite);
        self.haken(ui, lage.min + Vec2::splat(12.0));
        if self.entfernen(ui, lage.right_bottom() - vec2(44.0, 46.0)) {
            blatt.befehl(Befehl::OrdnerEntfernen(o.pfad.clone()));
        } else if antwort.double_clicked() {
            blatt.befehl(Befehl::NurDiesenStarten(o.pfad.clone()));
        } else if antwort.clicked() {
            blatt.befehl(Befehl::OrdnerUmschalten(o.pfad.clone()));
        }
        self.menue(ui, blatt, &antwort);
        antwort.on_hover_text(&o.pfad);
    }

    fn beschriften(&self, ui: &Ui, oben: Pos2, breite: f32) {
        let f = Aussehen::von(ui.ctx()).farben;
        let maler = ui.painter();
        let o = self.ordner;
        let titel = Schrift::neu(15.0, Schnitt::Halbfett, f.text);
        let neu = Schrift::neu(12.0, Schnitt::Halbfett, f.aufakz);
        let schild = neu.breite(ui, "Neu dabei") + 16.0;
        let platz = if self.frisch {
            breite - schild - 8.0
        } else {
            breite
        };
        let satz = titel.zeile(ui, o.name(), platz);
        let ende = satz.size().x;
        titel.setzen(ui, maler, oben, satz, o.name());
        if self.frisch {
            let feld = Rect::from_min_size(oben + vec2(ende + 8.0, 2.0), vec2(schild, 19.4));
            maler.rect_filled(feld, rund(8.0), f.akz);
            let text = neu.zeile(ui, "Neu dabei", schild);
            neu.malen(ui, maler, feld.center() - text.size() / 2.0, text);
            melden(ui.ctx(), || {
                neu.nennen(
                    Merkmal::neu("EM", feld).grund(f.akz).ecken(8.0),
                    "Neu dabei",
                )
            });
        }
        let leise = Schrift::neu(
            14.0,
            Schnitt::Normal,
            if o.gewaehlt { f.aufaw } else { f.leise },
        );
        let pfad = oben + vec2(0.0, 15.0 * 1.45 + 1.0);
        leise.setzen(ui, maler, pfad, leise.zeile(ui, &o.pfad, breite), &o.pfad);
        leise.setzen(
            ui,
            maler,
            pfad + vec2(0.0, 21.3),
            leise.zeilen(ui, &self.text, breite, usize::MAX),
            &self.text,
        );
    }

    fn haken(&self, ui: &Ui, ecke: Pos2) {
        let f = Aussehen::von(ui.ctx()).farben;
        let feld = Rect::from_min_size(ecke, Vec2::splat(28.0));
        if self.ordner.gewaehlt {
            ui.painter().rect_filled(feld, rund(14.0), f.akz);
            melden(ui.ctx(), || {
                Merkmal::neu("hk", feld).grund(f.akz).ecken(14.0)
            });
            Bild::Voll(Symbol::Haken).zeichnen(ui, ui.painter(), feld.center(), 15.0, f.aufakz);
        } else {
            ui.painter().rect_stroke(
                feld,
                rund(9.0),
                Stroke::new(2.0, f.leise),
                StrokeKind::Inside,
            );
            melden(ui.ctx(), || Merkmal::neu("hk", feld).ecken(9.0));
        }
    }

    fn entfernen(&self, ui: &Ui, ecke: Pos2) -> bool {
        let lage = Rect::from_min_size(ecke, Vec2::splat(40.0));
        let teil = format!("oweg:{}", self.nr);
        let name = format!("{} aus der Liste nehmen", self.ordner.name());
        let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), name);
        let antwort = teile::taster_mit(
            ui,
            Id::unique(("weg", &self.ordner.pfad)),
            &teil,
            lage,
            Sense::click(),
            info,
        );
        let f = Aussehen::von(ui.ctx()).farben;
        let stand = Stand::von(ui.ctx(), &antwort);
        let ecken = if stand.gedrueckt { 20.0 } else { 12.0 };
        if stand.ueberfahren {
            ui.painter().rect_filled(lage, rund(ecken), f.rw);
        }
        if stand.tastatur {
            teile::fokusring(ui, lage, ecken, 2.0);
        }
        melden(ui.ctx(), || Merkmal::neu(teil, lage).ecken(ecken));
        Bild::Symbol(Symbol::Minus).zeichnen(
            ui,
            ui.painter(),
            lage.center(),
            15.0,
            if stand.ueberfahren { f.aufrw } else { f.text },
        );
        antwort
            .on_hover_text("Aus der Liste nehmen. Deine Fotos bleiben.")
            .clicked()
    }

    fn menue(&self, ui: &Ui, blatt: &mut Blatt<'_>, knopf: &Response) {
        let id = knopf.id.with("vorschau");
        let mut vorschau = ui.data(|d| d.get_temp::<Vorschau>(id));
        if vorschau.is_none()
            && !self.fotos.is_empty()
            && knopf.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.secondary_down())
            && let Some(dauer) = ui.input(|i| i.pointer.press_start_time().map(|t| i.time - t))
        {
            if dauer >= HALTEN {
                vorschau = Some(Vorschau::neu(true));
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(HALTEN - dauer));
            }
        }
        let oeffnen = knopf.secondary_clicked()
            || knopf.has_focus()
                && ui.input_mut(|i| {
                    i.consume_key(Modifiers::NONE, Key::Menu)
                        || i.consume_key(Modifiers::SHIFT, Key::F10)
                });
        if oeffnen && vorschau.is_none() {
            Popup::open_id(ui.ctx(), Popup::default_response_id(knopf));
        }
        if !knopf.clicked() {
            Aufklappfeld::neu(knopf)
                .innen(12.0)
                .abstand(4.0)
                .zeige(ui, |ui| {
                    let pfad = &self.ordner.pfad;
                    let sehen =
                        Knopf::neu("ordner-fotos", "Fotos ansehen").breite(ui.available_width());
                    let ansehen = ui.add_enabled(!self.fotos.is_empty(), sehen);
                    if oeffnen && !self.fotos.is_empty() {
                        ansehen.request_focus();
                    }
                    if ansehen.clicked() {
                        vorschau = Some(Vorschau::neu(false));
                        ui.close();
                    }
                    for (teil, name, befehl) in [
                        (
                            "nur",
                            "Nur diesen Ordner starten",
                            Befehl::NurDiesenStarten(pfad.clone()),
                        ),
                        (
                            "export",
                            "Behaltene exportieren",
                            Befehl::OrdnerExportieren(pfad.clone()),
                        ),
                        (
                            "neins",
                            "Neins noch einmal zeigen",
                            Befehl::NeinsNochmal(pfad.clone()),
                        ),
                        ("vorn", "Ganz von vorn", Befehl::GanzVonVorn(pfad.clone())),
                        (
                            "entfernen",
                            "Aus der Liste nehmen",
                            Befehl::OrdnerEntfernen(pfad.clone()),
                        ),
                    ] {
                        let knopf = Knopf::neu(teil, name).breite(ui.available_width());
                        let knopf = ui.add(knopf);
                        if oeffnen && teil == "nur" && self.fotos.is_empty() {
                            // „Fotos ansehen“ ist dann gesperrt
                            knopf.request_focus();
                        }
                        if knopf.clicked() {
                            blatt.befehl(befehl);
                            ui.close();
                        }
                    }
                });
        }
        if let Some(mut gross) = vorschau {
            if gross.zeigen(ui, blatt, &self.ordner.pfad, self.fotos) {
                ui.data_mut(|d| d.insert_temp(id, gross));
            } else {
                ui.data_mut(|d| d.remove::<Vorschau>(id));
            }
        }
    }
}

#[derive(Clone)]
struct Vorschau {
    /// `None`, bevor das erste zu sehen war. Eine Nummer reicht nicht: Sobald die Aufnahmezeiten
    /// gelesen sind, ändert sich die Reihenfolge.
    foto: Option<FotoId>,
    seit: f64,
    bestellt: bool,
    gehalten: bool,
}

impl Vorschau {
    fn neu(gehalten: bool) -> Self {
        Self {
            foto: None,
            seit: 0.0,
            bestellt: false,
            gehalten,
        }
    }

    /// Bis das große Foto da ist, steht das Vorschaubild an derselben Stelle.
    fn bestellen(&mut self, ui: &Ui, blatt: &mut Blatt<'_>, ordner: &str, foto: &FotoId) {
        let jetzt = ui.input(|i| i.time);
        if self.foto.as_ref() != Some(foto) {
            self.foto = Some(foto.clone());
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
        blatt.befehl(Befehl::OrdnerFotoZeigen {
            ordner: ordner.to_owned(),
            foto: foto.clone(),
        });
    }

    fn zeigen(&mut self, ui: &Ui, blatt: &mut Blatt<'_>, ordner: &str, fotos: &[FotoInfo]) -> bool {
        if fotos.is_empty() || self.gehalten && !ui.input(|i| i.pointer.secondary_down()) {
            return false;
        }
        let schritt = ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter);
            i.smooth_scroll_delta = Vec2::ZERO;
            let rad = i
                .events
                .iter()
                .find_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => Some(delta.y),
                    _ => None,
                })
                .unwrap_or(0.0);
            if rad < 0.0 || i.consume_key(Modifiers::NONE, Key::ArrowRight) {
                1
            } else if rad > 0.0 || i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                -1
            } else {
                0
            }
        });
        let bisher = self.foto.as_ref();
        let bisher = bisher.and_then(|id| fotos.iter().position(|f| f.id == *id));
        let neben = |nr: usize, um: isize| {
            &fotos[(nr as isize + um).rem_euclid(fotos.len() as isize) as usize]
        };
        let nr = bisher.unwrap_or(0);
        let foto = neben(nr, schritt);
        self.bestellen(ui, blatt, ordner, &foto.id);
        let f = Aussehen::von(ui.ctx()).farben;
        let gross = egui::Modal::new(Id::unique("ordner-vorschau")).show(ui.ctx(), |ui| {
            let platz = ui.ctx().content_rect().size() - vec2(80.0, 120.0);
            let (_, feld) = ui.allocate_space(platz);
            if let Some(t) = blatt.bilder.unbearbeitet(&foto.id) {
                // Vorschaubilder sind gerundet. Mit den Maßen des Fotos springt der Wechsel nicht.
                let form = match (foto.breite, foto.hoehe) {
                    (0, _) | (_, 0) => t.size,
                    (breite, hoehe) => vec2(breite as f32, hoehe as f32),
                };
                let groesse = form * (platz / form).min_elem();
                let lage = Rect::from_center_size(feld.center(), groesse);
                egui::Image::new(t).paint_at(ui, lage);
                melden(ui.ctx(), || Merkmal::neu("foto", lage));
            } else if let Some(fehler) = blatt.bilder.fehler(&foto.id) {
                Schrift::neu(14.0, Schnitt::Normal, f.text).schreiben(
                    ui,
                    ui.painter(),
                    feld,
                    Align::Center,
                    fehler,
                );
            }
            // Zum Blättern stehen auch die Nachbarn schon bereit
            for um in [1, -1] {
                blatt
                    .bilder
                    .holen(&neben(nr, schritt + um).id, Fassung::Klein);
            }
            let antwort = ui.interact(feld, Id::unique("ordner-foto"), Sense::hover());
            antwort.widget_info(|| WidgetInfo::labeled(Role::Image, true, &foto.name));
            crate::kennung::kennung(ui.ctx(), &antwort, "ordner-foto", &foto.name);
            let (_, zeile) = ui.allocate_space(vec2(platz.x, 24.0));
            Schrift::neu(15.0, Schnitt::Mittel, f.text).schreiben(
                ui,
                ui.painter(),
                zeile,
                Align::Center,
                &foto.name,
            );
        });
        !gross.should_close()
    }
}
