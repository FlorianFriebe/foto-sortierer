//! Ein fertiges Bild groß, mit Blättern und denselben Werkzeugen, und das kurze Zeigen beim Halten
//! der rechten Maustaste (D39).

use std::time::Duration;

use egui::{
    Align, Color32, Context, Event, Id, Key, Modifiers, Rect, Role, Sense, Ui, Vec2, WidgetInfo,
    vec2,
};
use kern::{
    auswahl::{Bearbeitung, FotoId, Lage},
    befehl::Befehl,
    einstellungen::DiaUebergang,
    zustand::{FotoInfo, Werkzeug, Zustand},
};

use super::{BEARBEITEN, flugname, unten};
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Kurve, Uebergang, bewegt},
    bilder::Fassung,
    farben::{durchsichtig, schatten},
    flug::{Ende, Weg},
    kennung::{Merkmal, melden},
    schrift::Schnitt,
    symbole::Symbol,
    tasten::{Aktion, eben},
    teile::{Bild, FertigesBild, Knopf, Schrift, Werkzeugknopf, fertig},
};

/// Unter diesem Namen fliegt das große Bild, und hier lag es zuletzt.
pub(super) const GROSS: &str = "ansehen::gross";
/// Luft um das Bild, unten liegt die Leiste
const RAND: f32 = 24.0;
const UNTEN: f32 = 96.0;
const ECKEN: f32 = 14.0;
/// Millisekunden wie im Prototyp
const WECHSEL: f32 = 700.0;
const AUF: f32 = 520.0;
/// Höhe der Leiste mit Werkzeugen
pub(super) const LEISTE: f32 = 70.0;

/// Platz: das ganze Fenster, über der Kopfzeile.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let Some(foto) = blatt.z.ansehen.gross.clone() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let ganz = ui.max_rect();
    let farben = Aussehen::von(&ctx).farben;
    let mut buehne = Buehne::holen(&ctx);
    if buehne.leer() {
        ohne_wahl(&ctx);
    }
    darunter_sperren(ui, ganz);
    melden(&ctx, || Merkmal::neu("gross", ganz).grund(farben.grund));
    let art = Art::neu(&ctx, blatt.z, ganz);
    let lage = buehne.zeigen(ui, blatt, &foto, &art);
    buehne.ablegen(&ctx);
    // Von hier fliegt es auf die Bühne, auch wenn eine Taste das Werkzeug öffnet
    blatt.fluege.merken(BEARBEITEN, lage);

    let fotos = blatt.z.aktiv().map_or(Vec::new(), |a| blatt.z.gezeigte(a));
    let nr = fotos.iter().position(|f| *f == foto);
    vorlesen(ui, blatt.z, &foto, lage, nr.map(|nr| (nr, fotos.len())));
    let anzahl = fotos.len() + usize::from(nr.is_none());
    unten(ui, "gross", ganz.center().x, LEISTE, |ui| {
        leiste(ui, blatt, &foto, nr.unwrap_or(0), anzahl);
    });
}

/// Was die Tastatur in der Übersicht gewählt hatte, bekommt hier keine Tasten mehr.
pub(super) fn ohne_wahl(ctx: &Context) {
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
}

/// Klicks und Ziehen kommen nicht bis zur Übersicht.
pub(super) fn darunter_sperren(ui: &Ui, ganz: Rect) {
    let id = Id::unique("ansehen::gross::darunter");
    ui.interact(ganz, id, Sense::CLICK | Sense::DRAG);
}

pub(super) fn vorlesen(
    ui: &Ui,
    z: &Zustand,
    foto: &FotoId,
    lage: Rect,
    stelle: Option<(usize, usize)>,
) {
    let name = z.foto(foto).map_or("", |f| &f.name);
    let name = match stelle {
        Some((nr, anzahl)) => format!("{name}, Bild {} von {anzahl}", nr + 1),
        None => name.to_owned(),
    };
    let id = Id::unique("ansehen::gross::bild");
    let antwort = ui.interact(lage, id, Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Image, true, &name));
}

pub(super) fn trennstrich(ui: &mut Ui) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, lage) = ui.allocate_space(vec2(9.0, 32.0));
    let strich = Rect::from_center_size(lage.center(), vec2(1.0, 32.0));
    ui.painter().rect_filled(strich, 0.0, farben.druck);
    melden(ui.ctx(), || {
        Merkmal::neu("tren", strich).grund(farben.druck)
    });
}

pub(super) fn blaettern(ui: &mut Ui, blatt: &mut Blatt<'_>, vor: bool, geht: bool) {
    let (teil, text, zeichen, taste, schritt) = if vor {
        ("gblatt:1", "Nächstes", Symbol::Weiter, "→", 1)
    } else {
        ("gblatt:-1", "Vorheriges", Symbol::Zurueck, "←", -1)
    };
    let knopf = Werkzeugknopf::neu(teil, text, zeichen)
        .taste(Some(taste))
        .ohne_namen(!blatt.z.einstellungen.aussehen.namen);
    if ui.add_enabled(geht, knopf).clicked() {
        blatt.befehl(Befehl::GrossBlaettern(schritt));
    }
}

fn leiste(ui: &mut Ui, blatt: &mut Blatt<'_>, foto: &FotoId, nr: usize, anzahl: usize) {
    let ctx = ui.ctx().clone();
    if ui.add(Knopf::neu("zu", "Zurück").taste("Esc")).clicked() {
        blatt.befehl(Befehl::Schliessen);
    }
    trennstrich(ui);
    blaettern(ui, blatt, false, anzahl > 1);
    blaettern(ui, blatt, true, anzahl > 1);

    let z = blatt.z;
    let einstellungen = &z.einstellungen;
    let werkzeug = |ui: &mut Ui, teil: &str, name, zeichen, aktion: Aktion, form: Vec2| {
        let taste = aktion.hinweis(einstellungen);
        let gedrueckt =
            eben(&ctx, aktion) || aktion == Aktion::DrehenRechts && eben(&ctx, Aktion::DrehenLinks);
        let knopf = Werkzeugknopf::neu(teil, name, zeichen)
            .taste(taste.as_deref())
            .gedrueckt(gedrueckt)
            .form(form.x, form.y)
            .ohne_namen(!einstellungen.aussehen.namen);
        ui.add(knopf).clicked()
    };
    let gerade = vec2(0.0, 1.0);
    if werkzeug(
        ui,
        "gw:rot",
        "Drehen",
        Symbol::Drehen,
        Aktion::DrehenRechts,
        gerade,
    ) {
        blatt.befehl(Befehl::Drehen(1));
    }
    let lage = z.aktiv().map(|a| z.bearbeitung(a, foto).lage);
    let (name, form) = match lage.unwrap_or(Lage::Quer) {
        Lage::Quer => ("Quer", gerade),
        Lage::Hochkant => ("Hochkant", vec2(std::f32::consts::FRAC_PI_2, 1.0)),
        Lage::Ganz => ("Ganz", vec2(0.0, 1.15)),
    };
    let id = Id::unique("ansehen::gross::format");
    let form = bewegt(&ctx, id, form, Uebergang::FotoLage);
    if werkzeug(ui, "gw:format", name, Symbol::Format, Aktion::Lage, form) {
        blatt.befehl(Befehl::LageWechseln);
    }
    for (teil, name, zeichen, aktion, welches) in [
        (
            "crop",
            "Zuschnitt",
            Symbol::Zuschnitt,
            Aktion::Zuschnitt,
            Werkzeug::Zuschnitt,
        ),
        (
            "licht",
            "Anpassen",
            Symbol::Licht,
            Aktion::Anpassen,
            Werkzeug::Anpassen,
        ),
        ("text", "Text", Symbol::Text, Aktion::Text, Werkzeug::Text),
    ] {
        let teil = format!("nach:{nr}/{teil}");
        if werkzeug(ui, &teil, name, zeichen, aktion, gerade) {
            blatt.befehl(Befehl::Nachbearbeiten(foto.clone(), welches));
        }
    }
}

/// Wie die große Ansicht und die Diashow ein Bild zeigen.
pub(super) struct Art {
    pub feld: Rect,
    pub grund: Color32,
    pub schrift: Color32,
    pub ecken: f32,
    pub schatten: bool,
    pub uebergang: DiaUebergang,
    /// Beim Schieben kommt das neue Bild von rechts.
    pub vorwaerts: bool,
}

impl Art {
    /// Wie im Prototyp, auch in der Diashow: auf dem normalen Grund, mit Rand und Schatten.
    pub fn neu(ctx: &Context, z: &Zustand, ganz: Rect) -> Self {
        let farben = Aussehen::von(ctx).farben;
        let rund = fertig::ecken(z) > 0.0;
        Self {
            feld: Rect::from_min_max(ganz.min + Vec2::splat(RAND), ganz.max - vec2(RAND, UNTEN)),
            grund: farben.grund,
            schrift: farben.text,
            ecken: if rund { ECKEN } else { 0.0 },
            schatten: true,
            uebergang: DiaUebergang::Ueberblenden,
            vorwaerts: true,
        }
    }
}

#[derive(Clone)]
struct Gezeigt {
    foto: FotoId,
    bearbeitung: Option<Bearbeitung>,
    bild: Option<FertigesBild>,
    /// Breite durch Höhe
    form: f32,
    grund: Color32,
}

impl Gezeigt {
    fn lage(&self, feld: Rect) -> Rect {
        let form = vec2(self.form, 1.0);
        Rect::from_center_size(feld.center(), form * (feld.size() / form).min_elem())
    }
}

/// Das große Bild und das davor, solange es noch ausblendet.
#[derive(Clone, Default)]
pub(super) struct Buehne {
    jetzt: Option<Gezeigt>,
    davor: Option<Gezeigt>,
    beginn: f64,
    /// Bild von egui, in dem sie zuletzt zu sehen war
    durchlauf: u64,
}

fn gemerkt() -> Id {
    Id::unique("ansehen::gross::buehne")
}

impl Buehne {
    pub fn holen(ctx: &Context) -> Self {
        let buehne: Self = ctx
            .data_mut(|d| d.remove_temp(gemerkt()))
            .unwrap_or_default();
        // Dazwischen war die große Ansicht zu
        if buehne.durchlauf + 1 < ctx.cumulative_pass_nr() {
            return Self::default();
        }
        buehne
    }

    pub fn ablegen(mut self, ctx: &Context) {
        self.durchlauf = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(gemerkt(), self));
    }

    /// Sie geht gerade erst auf.
    pub const fn leer(&self) -> bool {
        self.jetzt.is_none()
    }

    /// Wie weit der Wechsel zum jetzigen Bild ist, von 0 bis 1.
    pub fn anteil(&self, ctx: &Context, uebergang: DiaUebergang) -> f32 {
        let dauer = Aussehen::von(ctx).takt.sekunden(WECHSEL);
        if uebergang == DiaUebergang::Ohne || dauer <= 0.0 {
            return 1.0;
        }
        let seit = ctx.input(|i| i.time) - self.beginn;
        (seit / dauer).clamp(0.0, 1.0) as f32
    }

    /// Zeigt das Bild mitten im Feld und gibt zurück, wo es liegt.
    pub fn zeigen(&mut self, ui: &Ui, blatt: &mut Blatt<'_>, foto: &FotoId, art: &Art) -> Rect {
        let ctx = ui.ctx().clone();
        let z = blatt.z;
        let bild = FertigesBild::von(z, blatt.bilder, foto);
        let zuschnitt = fertig::zuschnitt_von(z, foto, None);
        let rahmen = || z.aktiv().map_or(1.5, |a| a.rahmen.verhaeltnis());
        let neu = Gezeigt {
            foto: foto.clone(),
            bearbeitung: z.aktiv().map(|a| z.bearbeitung(a, foto)),
            bild,
            form: zuschnitt.map_or_else(rahmen, |z| z.verhaeltnis),
            grund: art.grund,
        };
        let lage = neu.lage(art.feld);
        let geht_auf = self.leer();
        let anders = self.jetzt.as_ref().is_none_or(|j| {
            j.foto != neu.foto || j.bearbeitung != neu.bearbeitung || j.grund != neu.grund
        });
        if anders {
            self.davor = self.jetzt.take();
            self.beginn = ctx.input(|i| i.time);
        }
        if geht_auf {
            self.hinein(&ctx, blatt, &neu, lage, art.ecken);
        }
        let fliegt = blatt.fluege.unterwegs(GROSS, lage);
        let t = self.anteil(&ctx, art.uebergang);
        if t < 1.0 {
            ctx.request_repaint();
        } else {
            self.davor = None;
        }
        self.malen(ui, blatt, &neu, art, t, fliegt);
        melden(&ctx, || Merkmal::neu("mini", lage).ecken(art.ecken));
        if let Some(bild) = &neu.bild {
            melden(&ctx, || Merkmal::neu("foto", bild.foto_lage(lage)));
        }
        blatt.fluege.merken(GROSS, lage);
        self.jetzt = Some(neu);
        lage
    }

    /// Das Bild kommt aus der Übersicht oder vom Bearbeiten zurück.
    fn hinein(
        &mut self,
        ctx: &Context,
        blatt: &mut Blatt<'_>,
        neu: &Gezeigt,
        lage: Rect,
        ecken: f32,
    ) {
        let fluege = &mut *blatt.fluege;
        let von = fluege.vorher("karte");
        let Some(von) = von.or_else(|| fluege.zuletzt(&flugname(&neu.foto))) else {
            return;
        };
        self.beginn = f64::NEG_INFINITY;
        let Some(bild) = neu.bild else {
            return;
        };
        let ende = |ecken| Ende {
            drehung: 0.0,
            deckkraft: 1.0,
            ecken,
        };
        let weg = Weg {
            dauer: AUF,
            warten: 0.0,
            kurve: Kurve::feder(Aussehen::von(ctx).takt.feder),
            von: ende(fertig::ecken(blatt.z)),
            nach: ende(ecken),
        };
        fluege.holen(ctx, GROSS, bild, von, lage, weg);
    }

    fn malen(&self, ui: &Ui, blatt: &Blatt<'_>, neu: &Gezeigt, art: &Art, t: f32, fliegt: bool) {
        let ganz = ui.max_rect();
        let lage = neu.lage(art.feld);
        let maler = ui.painter();
        let grund = match &self.davor {
            Some(davor) => davor.grund.lerp_to_gamma(art.grund, t),
            // Ohne Flug blendet sie über die Übersicht
            None => durchsichtig(art.grund, t),
        };
        maler.rect_filled(ganz, 0.0, grund);
        let zeigen = |was: &Gezeigt, lage: Rect, deckkraft: f32| {
            let weiss = Color32::WHITE.gamma_multiply(deckkraft);
            let Some(bild) = &was.bild else {
                return ohne_bild(ui, blatt, was, lage, art, deckkraft);
            };
            if art.schatten {
                let farben = Aussehen::von(ui.ctx()).farben;
                let blass = |farbe| durchsichtig(farbe, deckkraft);
                let nah = blass(farben.schatten_nah);
                schatten(maler, lage, art.ecken, [0.0, 1.0], 2.0, 0.0, nah);
                let weit = blass(farben.schatten_weit);
                schatten(maler, lage, art.ecken, [0.0, 10.0], 28.0, -6.0, weit);
            }
            bild.malen(maler, lage, art.ecken, 0.0, weiss);
        };
        match &self.davor {
            Some(davor) if art.uebergang == DiaUebergang::Schieben => {
                let weit = if art.vorwaerts {
                    ganz.width()
                } else {
                    -ganz.width()
                };
                let da = Kurve::Glatt.wert(t);
                let alt = davor.lage(art.feld);
                zeigen(davor, alt.translate(vec2(-weit * da, 0.0)), 1.0);
                zeigen(neu, lage.translate(vec2(weit * (1.0 - da), 0.0)), 1.0);
            }
            Some(davor) => {
                zeigen(davor, davor.lage(art.feld), 1.0);
                // Neben dem neuen Bild verschwindet das alte im Grund, darunter im neuen Bild
                for streifen in rundherum(ganz, lage) {
                    maler.rect_filled(streifen, 0.0, durchsichtig(art.grund, t));
                }
                zeigen(neu, lage, t);
            }
            None if fliegt => {}
            None => zeigen(neu, lage, t),
        }
    }
}

/// Alles neben `innen`, ohne Überlappung.
fn rundherum(ganz: Rect, innen: Rect) -> [Rect; 4] {
    let mitte = ganz.with_min_y(innen.top()).with_max_y(innen.bottom());
    [
        ganz.with_max_y(innen.top()),
        ganz.with_min_y(innen.bottom()),
        mitte.with_max_x(innen.left()),
        mitte.with_min_x(innen.right()),
    ]
}

/// Es lädt noch oder lässt sich nicht lesen.
fn ohne_bild(ui: &Ui, blatt: &Blatt<'_>, was: &Gezeigt, lage: Rect, art: &Art, deckkraft: f32) {
    let maler = ui.painter();
    let farbe = durchsichtig(art.schrift, deckkraft);
    let Some(grund) = blatt.bilder.fehler(&was.foto) else {
        let flaeche = durchsichtig(art.schrift, 0.06 * deckkraft);
        return fertig::flaeche(maler, lage, art.ecken, 0.0, flaeche);
    };
    let mitte = lage.center();
    let zeichen = Bild::Symbol(Symbol::Warnung);
    zeichen.zeichnen(ui, maler, mitte - vec2(0.0, 26.0), 36.0, farbe);
    let zeile = Rect::from_center_size(mitte + vec2(0.0, 16.0), vec2(art.feld.width(), 20.3));
    let text = format!("Das Bild lässt sich nicht zeigen: {grund}");
    let schrift = Schrift::neu(14.0, Schnitt::Normal, farbe);
    schrift.schreiben(ui, maler, zeile, Align::Center, &text);
}

/// So lange muss die rechte Maustaste gehalten werden (Sekunden). Kürzer öffnet sie das Menü.
pub(super) const HALTEN: f64 = 0.22;
/// Beim schnellen Blättern wird nichts geladen, was gleich wieder weg ist.
const RUHE: f64 = 0.08;

/// Kurz groß, solange die rechte Maustaste unten ist (S49). Das Mausrad blättert.
#[derive(Clone)]
pub(super) struct Kurz {
    foto: FotoId,
    seit: f64,
    bestellt: bool,
}

impl Kurz {
    pub fn neu(ctx: &Context, foto: &FotoId) -> Self {
        Self {
            foto: foto.clone(),
            seit: ctx.input(|i| i.time),
            bestellt: false,
        }
    }

    /// `false`, sobald die Taste los ist.
    pub fn zeigen(&mut self, ui: &Ui, blatt: &mut Blatt<'_>, fotos: &[&FotoInfo]) -> bool {
        let ctx = ui.ctx().clone();
        if fotos.is_empty() || !ctx.input(|i| i.pointer.secondary_down()) {
            return false;
        }
        let Some(schritt) = geblaettert(&ctx) else {
            return false;
        };
        let nr = fotos.iter().position(|f| f.id == self.foto).unwrap_or(0);
        let neben = |um: isize| {
            let nr = (nr as isize + schritt + um).rem_euclid(fotos.len() as isize);
            fotos[nr as usize]
        };
        let foto = neben(0);
        self.bestellen(&ctx, blatt, &foto.id);
        for um in [1, -1] {
            // Zum Blättern stehen auch die Nachbarn schon bereit
            blatt.bilder.holen(&neben(um).id, Fassung::Klein);
        }
        let farben = Aussehen::von(&ctx).farben;
        egui::Modal::new(Id::unique("ansehen::kurz")).show(&ctx, |ui| {
            let platz = ctx.content_rect().size() - vec2(80.0, 120.0);
            let (_, feld) = ui.allocate_space(platz);
            if let Some(bild) = FertigesBild::von(blatt.z, blatt.bilder, &foto.id) {
                let zuschnitt = fertig::zuschnitt_von(blatt.z, &foto.id, None);
                let form = vec2(zuschnitt.map_or(1.5, |z| z.verhaeltnis), 1.0);
                let groesse = form * (platz / form).min_elem();
                let lage = Rect::from_center_size(feld.center(), groesse);
                let ecken = fertig::ecken(blatt.z);
                bild.malen(ui.painter(), lage, ecken, 0.0, Color32::WHITE);
                melden(&ctx, || Merkmal::neu("foto", lage));
            } else if let Some(grund) = blatt.bilder.fehler(&foto.id) {
                let schrift = Schrift::neu(14.0, Schnitt::Normal, farben.text);
                schrift.schreiben(ui, ui.painter(), feld, Align::Center, grund);
            }
            let antwort = ui.interact(feld, Id::unique("ansehen::kurz::bild"), Sense::hover());
            antwort.widget_info(|| WidgetInfo::labeled(Role::Image, true, &foto.name));
            melden(&ctx, || Merkmal::neu("kurz-gross", feld));
            let (_, zeile) = ui.allocate_space(vec2(platz.x, 24.0));
            let schrift = Schrift::neu(15.0, Schnitt::Mittel, farben.text);
            schrift.schreiben(ui, ui.painter(), zeile, Align::Center, &foto.name);
        });
        true
    }

    fn bestellen(&mut self, ctx: &Context, blatt: &mut Blatt<'_>, foto: &FotoId) {
        let jetzt = ctx.input(|i| i.time);
        if self.foto != *foto {
            *self = Self::neu(ctx, foto);
        }
        let rest = self.seit + RUHE - jetzt;
        if self.bestellt {
        } else if rest > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(rest));
        } else {
            self.bestellt = true;
            blatt.befehl(Befehl::VorschauFotoZeigen(Some(foto.clone())));
        }
    }
}

/// Mausrad und Pfeile. `None` bei Esc. Alle anderen Tasten gälten der Übersicht dahinter.
fn geblaettert(ctx: &Context) -> Option<isize> {
    ctx.input_mut(|i| {
        let zu = i.consume_key(Modifiers::NONE, Key::Escape);
        let vor = i.consume_key(Modifiers::NONE, Key::ArrowRight);
        let zurueck = i.consume_key(Modifiers::NONE, Key::ArrowLeft);
        i.smooth_scroll_delta = Vec2::ZERO;
        let rad = i.events.iter().find_map(|e| match e {
            Event::MouseWheel { delta, .. } if delta.y != 0.0 => Some(delta.y),
            _ => None,
        });
        let rad = rad.unwrap_or(0.0);
        i.events
            .retain(|e| !matches!(e, Event::Key { pressed: true, .. }));
        let schritt = if rad < 0.0 || vor {
            1
        } else if rad > 0.0 || zurueck {
            -1
        } else {
            0
        };
        (!zu).then_some(schritt)
    })
}
