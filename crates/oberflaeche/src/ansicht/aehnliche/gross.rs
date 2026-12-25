//! Ein Foto der Gruppe groß: blättern und vergrößern, die Stelle bleibt. Beim Halten nur kurz.

use egui::{
    Align2, Area, Color32, CursorIcon, Event, Key, Modifiers, MouseWheelUnit, Order, Rect, Role,
    Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use kern::{auswahl::FotoId, befehl::Befehl, gesten::PUNKTE_JE_ZEILE, zustand::Vergleich};

use super::{
    FUSS, Merk, Wahlknopf, bild_fuer, ende, fertig_text, flugname, form, geschlossen, kachel_id,
    knopf_an, marke, nummer, ohne_bild, platz, urteil,
};
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Kurve, Uebergang, bewegt},
    farben::{Tiefe, flaeche, rund},
    flug::Weg,
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    tasten::{Aktion, Kuerzel},
    teile::{Art, Bild, FertigesBild, Knopf, Schrift, Stand, fokusring, taster_mit},
};

/// Unter diesem Namen fliegt das Foto von seinem Platz hierher.
const FLUG: &str = "aehnliche::gross";
const ECKEN: f32 = 12.0;
/// Luft um das Foto: seitlich, oben und unten. Beim Halten überall wie oben.
const SEITE: f32 = 76.0;
const OBEN: f32 = 16.0;
const UNTEN: f32 = 96.0;
const HOECHSTENS: f32 = 8.0;
/// Ab hier gilt es als vergrößert.
const VERGROESSERT: f32 = 1.01;
/// Je Druck auf + oder −, und so weit rückt es mit Umschalt und Pfeil.
const JE_DRUCK: f32 = 1.15;
const SCHRITT: f32 = 60.0;
/// Millisekunden wie im Prototyp
const AUF: f32 = 360.0;
const ZU: f32 = 320.0;
const GRUND_EIN: f32 = 240.0;
const BLAETTERN: f32 = 280.0;
const UEBERBLENDEN: f32 = 140.0;

/// Wie weit vergrößert, und um wie viel aus der Mitte geschoben. Gilt für alle Fotos der Gruppe.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stelle {
    zoom: f32,
    weg: Vec2,
}

impl Stelle {
    const GANZ: Self = Self {
        zoom: 1.0,
        weg: Vec2::ZERO,
    };

    fn vergroessert(self) -> bool {
        self.zoom > VERGROESSERT
    }

    /// Was unter `maus` liegt, gemessen von der Mitte, bleibt dort.
    fn mal(self, faktor: f32, maus: Vec2) -> Self {
        let zoom = (self.zoom * faktor).clamp(1.0, HOECHSTENS);
        if zoom <= 1.0 {
            return Self::GANZ;
        }
        let weg = maus - (maus - self.weg) * (zoom / self.zoom);
        Self { zoom, weg }
    }

    /// In der Mitte ist immer etwas vom Foto zu sehen.
    fn gehalten(self, foto: Vec2) -> Self {
        let grenze = foto * (self.zoom / 2.0);
        Self {
            weg: self.weg.clamp(-grenze, grenze),
            ..self
        }
    }

    fn lage(self, foto: Rect) -> Rect {
        Rect::from_center_size(foto.center() + self.weg, foto.size() * self.zoom)
    }
}

/// Das Foto davor, solange das neue erscheint.
#[derive(Clone)]
struct Davor {
    foto: FotoId,
    beginn: f64,
    richtung: f32,
}

#[derive(Clone)]
pub(super) struct Gross {
    foto: FotoId,
    /// verschwindet mit dem Loslassen
    kurz: bool,
    stelle: Stelle,
    beginn: f64,
    davor: Option<Davor>,
    /// wohin zuletzt geblättert wurde
    richtung: Option<f32>,
    /// Die Tastatur war auf dem Foto und kommt dorthin zurück.
    tastatur: bool,
}

/// Platz, in den das Foto eingepasst wird.
fn feld(ganz: Rect, kurz: bool) -> Rect {
    let (seite, unten) = if kurz { (OBEN, OBEN) } else { (SEITE, UNTEN) };
    Rect::from_min_max(ganz.min + vec2(seite, OBEN), ganz.max - vec2(seite, unten))
}

fn eingepasst(feld: Rect, form: f32) -> Rect {
    let form = vec2(form, 1.0);
    Rect::from_center_size(feld.center(), form * (feld.size() / form).min_elem())
}

/// Vor der Übersicht: Geht ein Foto auf, zu oder weiter, beginnt hier die Bewegung.
pub(super) fn wechseln(ui: &Ui, blatt: &mut Blatt<'_>, v: &Vergleich, merk: &mut Merk) {
    let ctx = ui.ctx();
    if merk.gehalten.is_some() {
        halten(ui, blatt, merk);
    }
    let jetzt = ctx.input(|i| i.time);
    let ganz = ctx.content_rect();
    let fest = v.gross.clone().map(|f| (f, false));
    let soll = fest.or_else(|| merk.gehalten.clone().map(|f| (f, true)));
    let stelle_von = |foto: &FotoId| v.fotos.iter().position(|f| f == foto);
    match (merk.gross.take(), soll) {
        (None, Some((foto, kurz))) => {
            let nr = stelle_von(&foto);
            let nach = eingepasst(feld(ganz, kurz), form(blatt.z, &foto));
            let von = nr
                .and_then(|nr| merk.kacheln.get(nr))
                .map(|(_, lage)| *lage);
            fliegen(ui, blatt, &foto, FLUG, von.unwrap_or(nach), nach, AUF);
            // Sonst drückten Leertaste und Enter weiter das Foto in der Übersicht
            let gewaehlt = ctx.memory(|m| m.focused());
            let tastatur = gewaehlt.is_some() && gewaehlt == nr.map(kachel_id);
            if let Some(id) = gewaehlt {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
            merk.gross = Some(Gross {
                foto,
                kurz,
                stelle: Stelle::GANZ,
                beginn: jetzt,
                davor: None,
                richtung: None,
                tastatur,
            });
        }
        (Some(g), None) => {
            let Some(nr) = stelle_von(&g.foto) else {
                return;
            };
            let von = eingepasst(feld(ganz, g.kurz), form(blatt.z, &g.foto));
            let nach = merk.kacheln[nr].1;
            fliegen(
                ui,
                blatt,
                &g.foto,
                &flugname(nr),
                g.stelle.lage(von),
                nach,
                ZU,
            );
            if g.tastatur {
                merk.tastatur = Some(nr);
                ctx.request_repaint();
            }
        }
        (Some(mut g), Some((foto, kurz))) => {
            if g.foto != foto {
                let (alt, neu) = (stelle_von(&g.foto), stelle_von(&foto));
                let richtung = g.richtung.take();
                let richtung = richtung.unwrap_or(if neu < alt { -1.0 } else { 1.0 });
                g.davor = Some(Davor {
                    foto: std::mem::replace(&mut g.foto, foto),
                    beginn: jetzt,
                    richtung,
                });
            }
            g.kurz = kurz;
            merk.gross = Some(g);
        }
        (None, None) => {}
    }
}

/// Solange die Taste unten ist, wirkt keine Taste der Tastatur. Esc beendet nur das Halten.
fn halten(ui: &Ui, blatt: &Blatt<'_>, merk: &mut Merk) {
    if blatt.z.einstellungen_offen.is_some() {
        merk.gehalten = None;
        return;
    }
    let weiter = ui.input_mut(|i| {
        let esc = i.consume_key(Modifiers::NONE, Key::Escape);
        i.events
            .retain(|e| !matches!(e, Event::Key { pressed: true, .. } | Event::Text(_)));
        !esc && i.pointer.primary_down()
    });
    if !weiter {
        merk.gehalten = None;
    }
}

fn fliegen(
    ui: &Ui,
    blatt: &mut Blatt<'_>,
    foto: &FotoId,
    ziel: &str,
    von: Rect,
    nach: Rect,
    dauer: f32,
) {
    let groesser = if von.area() > nach.area() { von } else { nach };
    let Some(bild) = bild_fuer(ui, blatt.z, blatt.bilder, foto, groesser) else {
        return;
    };
    let weg = Weg {
        dauer,
        warten: 0.0,
        kurve: Kurve::Glatt,
        von: ende(0.0, 1.0, ECKEN),
        nach: ende(0.0, 1.0, ECKEN),
    };
    blatt.fluege.holen(ui.ctx(), ziel, bild, von, nach, weg);
}

/// Platz: das ganze Fenster, über der Kopfzeile. Zeichnet nichts, solange keins groß ist.
pub(crate) fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(v) = &blatt.z.vergleich else {
        return;
    };
    let Some(mut merk) = Merk::holen(ui) else {
        return;
    };
    if let Some(g) = &mut merk.gross {
        let ctx = ui.ctx().clone();
        let ganz = ctx.content_rect();
        let ebene = Area::new(platz().with("ebene"))
            .order(Order::Middle)
            .fixed_pos(ganz.min)
            .constrain(false)
            .fade_in(false)
            .show(&ctx, |ui| {
                ui.set_clip_rect(ganz);
                g.zeigen(ui, blatt, v, ganz);
            });
        // Dahinter reagiert nichts, auch nicht auf Tab
        ctx.memory_mut(|m| m.set_modal_layer(ebene.response.layer_id));
    }
    merk.ablegen(ui);
}

impl Gross {
    fn zeigen(&mut self, ui: &mut Ui, blatt: &mut Blatt<'_>, v: &Vergleich, ganz: Rect) {
        let ctx = ui.ctx().clone();
        let Aussehen { farben, takt, .. } = Aussehen::von(&ctx);
        let jetzt = ctx.input(|i| i.time);
        let anteil = |beginn: f64, dauer: f32| {
            let dauer = takt.sekunden(dauer);
            let t = if dauer > 0.0 {
                ((jetzt - beginn) / dauer).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            if t < 1.0 {
                ctx.request_repaint();
            }
            t
        };
        let grund = farben.grund.gamma_multiply(anteil(self.beginn, GRUND_EIN));
        ui.painter().rect_filled(ganz, 0.0, grund);
        melden(&ctx, || Merkmal::neu("sgr", ganz).grund(farben.grund));

        let feld = feld(ganz, self.kurz);
        let ruhig = eingepasst(feld, form(blatt.z, &self.foto));
        if !self.kurz {
            self.bewegen(ui, blatt, ganz, ruhig);
        }
        let lage = self.stelle.lage(ruhig);
        let bild = self.bild(ui, blatt, &self.foto, lage);
        melden(&ctx, || Merkmal::neu("mini", lage).ecken(ECKEN));
        if let Some(bild) = &bild {
            melden(&ctx, || Merkmal::neu("foto", bild.foto_lage(lage)));
        }
        if !blatt.fluege.unterwegs(FLUG, lage) {
            self.malen(ui, blatt, bild, feld, lage, &anteil);
        }
        if self.kurz {
            return;
        }
        let oben = pos2(ganz.center().x, ganz.top() + 26.0);
        marke(
            ui,
            blatt,
            &self.foto,
            oben,
            Align2::CENTER_TOP,
            f32::INFINITY,
        );
        self.zoomschild(ui, ganz);
        for (teil, name, zeichen, seite) in [
            ("sblatt:-1", "Vorheriges", Symbol::Zurueck, Align2::LEFT_TOP),
            ("sblatt:1", "Nächstes", Symbol::Weiter, Align2::RIGHT_TOP),
        ] {
            let vor = seite == Align2::RIGHT_TOP;
            let x = if vor {
                ganz.right() - OBEN
            } else {
                ganz.left() + OBEN
            };
            let ort = pos2(x, ganz.center().y - 60.0);
            let lage = seite.anchor_size(ort, Vec2::splat(44.0));
            if knopf_an(ui, lage, true, Knopf::rund(teil, name, zeichen)).clicked() {
                self.richtung = Some(if vor { 1.0 } else { -1.0 });
                blatt.befehl(Befehl::VergleichBlaettern(if vor { 1 } else { -1 }));
            }
        }
        self.leiste(ui, blatt, v, ganz);
    }

    fn bild(&self, ui: &Ui, blatt: &Blatt<'_>, foto: &FotoId, lage: Rect) -> Option<FertigesBild> {
        bild_fuer(ui, blatt.z, blatt.bilder, foto, lage)
    }

    fn malen(
        &mut self,
        ui: &Ui,
        blatt: &Blatt<'_>,
        bild: Option<FertigesBild>,
        feld: Rect,
        lage: Rect,
        anteil: &impl Fn(f64, f32) -> f32,
    ) {
        let farben = Aussehen::von(ui.ctx()).farben;
        let maler = ui.painter();
        let vergroessert = self.stelle.vergroessert();
        let (mut deckt, mut versatz) = (1.0, 0.0);
        if let Some(davor) = &self.davor {
            let t = anteil(davor.beginn, BLAETTERN);
            if t < 1.0 {
                let lage = self
                    .stelle
                    .lage(eingepasst(feld, form(blatt.z, &davor.foto)));
                if let Some(alt) = self.bild(ui, blatt, &davor.foto, lage) {
                    flaeche(maler, lage, ECKEN, farben.grund, Tiefe::Schwebend, &farben);
                    alt.malen(maler, lage, ECKEN, 0.0, Color32::WHITE);
                }
                if vergroessert {
                    deckt = anteil(davor.beginn, UEBERBLENDEN);
                } else {
                    deckt = Kurve::Glatt.wert(t);
                    versatz = davor.richtung * 60.0 * (1.0 - deckt);
                }
            } else {
                self.davor = None;
            }
        }
        let lage = lage.translate(vec2(versatz, 0.0));
        if deckt >= 1.0 {
            let unter = if bild.is_some() {
                farben.grund
            } else {
                farben.flaeche
            };
            flaeche(maler, lage, ECKEN, unter, Tiefe::Schwebend, &farben);
        }
        match bild {
            Some(bild) => {
                let farbe = Color32::WHITE.gamma_multiply(deckt);
                bild.malen(maler, lage, ECKEN, 0.0, farbe);
            }
            None => ohne_bild(ui, blatt.bilder, &self.foto, lage),
        }
    }

    /// Rad, Ziehen und Tasten verändern die Stelle.
    fn bewegen(&mut self, ui: &Ui, blatt: &Blatt<'_>, ganz: Rect, foto: Rect) {
        let id = platz().with("flaeche");
        let antwort = ui.interact(ganz, id, Sense::CLICK | Sense::DRAG);
        let name = blatt.z.foto(&self.foto).map_or("", |f| f.name.as_str());
        let mut ansage = name.to_owned();
        if let Some((_, text, _)) = urteil(blatt, &self.foto) {
            ansage = format!("{ansage}, {text}");
        }
        antwort.widget_info(|| WidgetInfo::labeled(Role::Image, true, &ansage));

        let mut neu = self.stelle;
        if neu.vergroessert() {
            if antwort.dragged_by(egui::PointerButton::Primary) {
                neu.weg += antwort.drag_delta();
            }
            let zeiger = if antwort.dragged() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            antwort.on_hover_and_drag_cursor(zeiger);
        }
        let maus = ui.input(|i| i.pointer.hover_pos());
        let maus = maus.map_or(Vec2::ZERO, |m| m - foto.center());
        let einstellungen = &blatt.z.einstellungen;
        let zu = blatt.z.einstellungen_offen.is_some();
        ui.input(|i| {
            for ereignis in i.events.iter().filter(|_| !zu) {
                match ereignis {
                    Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                        ..
                    } => {
                        let je = match unit {
                            MouseWheelUnit::Point => 1.0,
                            MouseWheelUnit::Line => PUNKTE_JE_ZEILE,
                            MouseWheelUnit::Page => 8.0 * PUNKTE_JE_ZEILE,
                        };
                        let um = (delta.y * je).clamp(-60.0, 60.0);
                        // Mit Strg meldet sich auch das Auseinanderziehen auf dem Touchpad
                        let staerke = if modifiers.ctrl { 0.01 } else { 0.004 };
                        neu = neu.mal((um * staerke).exp(), maus);
                    }
                    Event::Zoom(faktor) => neu = neu.mal(*faktor, maus),
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        let Some(kuerzel) = Kuerzel::gedrueckt(*key, *modifiers) else {
                            continue;
                        };
                        match Aktion::zu(kuerzel, einstellungen) {
                            Some(Aktion::Groesser) => neu = neu.mal(JE_DRUCK, Vec2::ZERO),
                            Some(Aktion::Kleiner) => neu = neu.mal(1.0 / JE_DRUCK, Vec2::ZERO),
                            _ => {}
                        }
                        match key {
                            Key::ArrowLeft | Key::ArrowRight if !modifiers.any() => {
                                let vor = *key == Key::ArrowRight;
                                self.richtung = Some(if vor { 1.0 } else { -1.0 });
                            }
                            _ if modifiers.shift && neu.vergroessert() => {
                                // Der Ausschnitt rückt in Richtung des Pfeils
                                neu.weg -= SCHRITT
                                    * match key {
                                        Key::ArrowLeft => vec2(-1.0, 0.0),
                                        Key::ArrowRight => vec2(1.0, 0.0),
                                        Key::ArrowUp => vec2(0.0, -1.0),
                                        Key::ArrowDown => vec2(0.0, 1.0),
                                        _ => Vec2::ZERO,
                                    };
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        });
        if neu != self.stelle {
            // Nur beim Bewegen, damit Blättern die Stelle nie verändert
            self.stelle = neu.gehalten(foto.size());
            ui.ctx().request_repaint();
        }
    }

    /// „3,0×, bleibt beim Blättern“
    fn zoomschild(&self, ui: &Ui, ganz: Rect) {
        if !self.stelle.vergroessert() {
            return;
        }
        let farben = Aussehen::von(ui.ctx()).farben;
        let zahl = format!("{:.1}", self.stelle.zoom).replace('.', ",");
        let text = format!("{zahl}×, bleibt beim Blättern");
        let schrift = Schrift::neu(12.0, Schnitt::Mittel, farben.text).zeile_hoch(1.2);
        let satz = schrift.zeile(ui, &text, f32::INFINITY);
        let unten = pos2(ganz.center().x, ganz.bottom() - 104.0);
        let groesse = satz.size() + vec2(24.0, 10.0);
        let lage = Align2::CENTER_BOTTOM.anchor_size(unten, groesse);
        ui.painter().rect_filled(lage, rund(10.0), farben.flaeche);
        melden(ui.ctx(), || {
            let merkmal = Merkmal::neu("szoom", lage)
                .grund(farben.flaeche)
                .ecken(10.0);
            schrift.nennen(merkmal, &text)
        });
        schrift.malen(ui, ui.painter(), lage.min + vec2(12.0, 5.0), satz);
        let antwort = ui.interact(lage, platz().with("szoom"), Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    }

    /// Kleine Bilder, Wahl, Übersicht und Fertig.
    fn leiste(&self, ui: &mut Ui, blatt: &mut Blatt<'_>, v: &Vergleich, ganz: Rect) {
        const INNEN: f32 = 8.0;
        const LUFT: f32 = 8.0;
        const SPALTE: f32 = 16.0;
        let ctx = ui.ctx().clone();
        let farben = Aussehen::von(&ctx).farben;
        let hier = v.fotos.iter().position(|f| *f == self.foto).unwrap_or(0);
        let gewaehlt = v.gewaehlt.contains(&self.foto);

        let wahl = Wahlknopf {
            teil: "swahl",
            text: if gewaehlt { "Behalten" } else { "Behalten?" },
            name: "Behalten",
            taste: Some("Leertaste"),
            an: gewaehlt,
            hoehe: 54.0,
            innen: 24.0,
            schrift: 15.0,
            ecken: if gewaehlt { 14.0 } else { 18.0 },
            grund: [farben.hoch, farben.druck],
            tiefe: Tiefe::Flach,
        };
        let text = fertig_text(v);
        let zurueck = Knopf::neu("szu", "Übersicht").art(Art::Normal);
        let fertig = Knopf::neu("sok", &text).art(Art::Gross).taste("↵");
        let breiten = [zurueck.bedarf(ui), fertig.bedarf(ui)];
        let rechts = breiten[0] + LUFT + breiten[1];

        let zahl = format!("{} von {}", hier + 1, v.fotos.len());
        let leise = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
        let zahl_breit = 2.0 * LUFT + leise.breite(ui, &zahl);
        let fest = 2.0 * (INNEN + SPALTE) + wahl.breite(ui) + rechts;
        let hoechstens = ganz.width() - 2.0 * FUSS;
        let streifen = Streifen::neu(v.fotos.len(), hier, hoechstens - fest - 4.0 - zahl_breit);
        let links = 4.0 + streifen.breite() + zahl_breit;
        // Zwei gleiche Spalten um die Wahl. Braucht links mehr, wächst nur diese
        let frei = 904.0 - 2.0 * (INNEN + SPALTE) - wahl.breite(ui);
        let linke = links.max(frei / 2.0);
        let neben = 2.0 * (INNEN + SPALTE) + wahl.breite(ui);
        let rechte = rechts.max((frei / 2.0).min(hoechstens - neben - linke));
        let breite = linke + neben + rechte;
        let unten = pos2(ganz.center().x, ganz.bottom() - FUSS);
        let lage = Align2::CENTER_BOTTOM.anchor_size(unten, vec2(breite, 54.0 + 2.0 * INNEN));
        flaeche(
            ui.painter(),
            lage,
            18.0,
            farben.flaeche,
            Tiefe::Schwebend,
            &farben,
        );
        melden(&ctx, || {
            let teil = Merkmal::neu("bar unten dock sdock", lage);
            teil.grund(farben.flaeche).ecken(18.0)
        });
        // Zwischen den Knöpfen gibt es nichts zu ziehen
        ui.interact(lage, platz().with("sdock"), Sense::CLICK | Sense::DRAG);

        let mitte = lage.center().y;
        let mut x = lage.left() + INNEN + 4.0;
        for nr in streifen.von..streifen.von + streifen.zahl {
            let platz = Rect::from_min_size(pos2(x, lage.top()), vec2(streifen.je, lage.height()));
            self.kleines(ui, blatt, v, nr, platz);
            x += streifen.je + LUFT;
        }
        let kasten = Rect::from_min_size(pos2(x, mitte - 10.15), vec2(zahl_breit - LUFT, 20.3));
        let satz = leise.zeile(ui, &zahl, kasten.width());
        leise.malen(ui, ui.painter(), kasten.min + vec2(LUFT, 0.0), satz);
        melden(&ctx, || leise.nennen(Merkmal::neu("text", kasten), &zahl));
        let antwort = ui.interact(kasten, platz().with("szahl"), Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, &zahl));

        let ende = lage.right() - INNEN;
        let x = ende - rechte - SPALTE - wahl.breite(ui);
        let ort = Rect::from_min_size(pos2(x, mitte - 27.0), vec2(wahl.breite(ui), wahl.hoehe));
        if wahl.zeigen(ui, platz().with("swahl"), ort).clicked() {
            blatt.befehl(Befehl::VergleichWaehlen(self.foto.clone()));
        }
        let ort = |rechts: f32, breite: f32, hoehe: f32| {
            Align2::RIGHT_CENTER.anchor_size(pos2(rechts, mitte), vec2(breite, hoehe))
        };
        let zu = ort(ende - breiten[1] - LUFT, breiten[0], 40.0);
        if knopf_an(ui, zu, true, zurueck).clicked() {
            blatt.befehl(Befehl::VergleichGross(None));
        }
        let ok = ort(ende, breiten[1], 48.0);
        if knopf_an(ui, ok, !v.gewaehlt.is_empty(), fertig).clicked() {
            geschlossen(ui.ctx());
            blatt.befehl(Befehl::VergleichFertig);
        }
    }

    fn kleines(&self, ui: &Ui, blatt: &mut Blatt<'_>, v: &Vergleich, nr: usize, platz: Rect) {
        const ECKEN: f32 = 8.0;
        let ctx = ui.ctx();
        let farben = Aussehen::von(ctx).farben;
        let foto = &v.fotos[nr];
        let hier = *foto == self.foto;
        let an = v.gewaehlt.contains(foto);
        let raum = Rect::from_center_size(platz.center(), vec2(platz.width(), 54.0));
        let lage = eingepasst(raum, form(blatt.z, foto));
        let name = blatt.z.foto(foto).map_or("", |f| f.name.as_str());
        let name = if an {
            format!("{name}, behalten")
        } else {
            name.to_owned()
        };
        let teil = format!("szeig:{}", nummer(blatt.z, foto));
        let id = super::platz().with(("szeig", nr));
        let info = WidgetInfo::selected(Role::Button, true, hier, &name);
        let antwort = taster_mit(ui, id, &teil, lage, Sense::click(), info);
        if antwort.clicked() && !hier {
            blatt.befehl(Befehl::VergleichGross(Some(foto.clone())));
        }
        let deckt = if hier { 1.0 } else { 0.65 };
        let deckt = bewegt(ctx, id.with("deckt"), deckt, Uebergang::Faerben);
        let maler = ui.painter();
        melden(ctx, || Merkmal::neu(teil.clone(), lage).ecken(ECKEN));
        match bild_fuer(ui, blatt.z, blatt.bilder, foto, lage) {
            Some(bild) => {
                let farbe = Color32::WHITE.gamma_multiply(deckt);
                bild.malen(maler, lage, ECKEN, 0.0, farbe);
                melden(ctx, || Merkmal::neu("foto", bild.foto_lage(lage)));
            }
            None => {
                maler.rect_filled(lage, rund(ECKEN), farben.hoch);
            }
        }
        if hier {
            let strich = Stroke::new(2.5, farben.akz);
            let kante = lage.expand(1.0);
            maler.rect_stroke(kante, rund(ECKEN + 1.0), strich, StrokeKind::Outside);
        }
        if an {
            let mitte = lage.max - Vec2::splat(5.0);
            maler.circle_filled(mitte, 9.0, farben.akz);
            Bild::Voll(Symbol::Haken).zeichnen(ui, maler, mitte, 10.0, farben.aufakz);
        }
        if Stand::von(ctx, &antwort).tastatur {
            fokusring(ui, lage, ECKEN, 5.0);
        }
    }
}

/// Welche kleinen Bilder in die Leiste passen: erst schmaler, dann nur die um das große herum.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Streifen {
    von: usize,
    zahl: usize,
    je: f32,
}

impl Streifen {
    const BREIT: f32 = 62.0;
    const SCHMAL: f32 = 40.0;
    const LUFT: f32 = 8.0;

    fn neu(anzahl: usize, hier: usize, platz: f32) -> Self {
        let passen = ((platz + Self::LUFT) / (Self::SCHMAL + Self::LUFT)).floor();
        let zahl = (passen.max(1.0) as usize).min(anzahl).max(1);
        let von = hier.saturating_sub(zahl / 2).min(anzahl.max(zahl) - zahl);
        let je = (platz + Self::LUFT) / zahl as f32 - Self::LUFT;
        let je = je.clamp(Self::SCHMAL, Self::BREIT);
        Self { von, zahl, je }
    }

    fn breite(self) -> f32 {
        self.zahl as f32 * (self.je + Self::LUFT) - Self::LUFT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unter_der_maus_bleibt_dieselbe_stelle() {
        let maus = vec2(200.0, -90.0);
        let foto = Rect::from_center_size(pos2(640.0, 344.0), vec2(1128.0, 634.5));
        let anteil = |s: Stelle| {
            let lage = s.lage(foto);
            (foto.center() + maus - lage.min) / lage.size()
        };
        let vorher = anteil(Stelle::GANZ);
        let mut s = Stelle::GANZ;
        for faktor in [1.2, 1.5, 1.7, 0.9] {
            s = s.mal(faktor, maus);
            assert!((anteil(s) - vorher).length() < 1e-4, "{s:?}");
        }
        assert_eq!(s.mal(100.0, maus).zoom, HOECHSTENS);
        assert_eq!(s.mal(0.01, maus), Stelle::GANZ);
    }

    #[test]
    fn das_foto_laesst_sich_nicht_ganz_wegschieben() {
        let s = Stelle {
            zoom: 3.0,
            weg: vec2(9000.0, -9000.0),
        };
        let foto = Rect::from_center_size(pos2(640.0, 344.0), vec2(1000.0, 500.0));
        assert!(
            s.gehalten(foto.size())
                .lage(foto)
                .expand(0.1)
                .contains(foto.center())
        );
    }

    #[test]
    fn der_streifen_zeigt_immer_das_grosse() {
        assert_eq!(
            Streifen::neu(3, 0, 400.0),
            Streifen {
                von: 0,
                zahl: 3,
                je: 62.0
            }
        );
        for anzahl in 2..=12 {
            for hier in 0..anzahl {
                for platz in [60.0, 200.0, 313.0, 613.0] {
                    let s = Streifen::neu(anzahl, hier, platz);
                    assert!(s.von <= hier && hier < s.von + s.zahl, "{s:?} {hier}");
                    assert!(
                        s.von + s.zahl <= anzahl && s.breite() <= platz + 0.1,
                        "{s:?}"
                    );
                }
            }
        }
    }
}
