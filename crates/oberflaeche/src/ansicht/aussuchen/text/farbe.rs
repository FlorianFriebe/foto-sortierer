//! Farbauswahl (C34). Schrift und Hintergrund öffnen sie in einem Aufklappfeld am Rand.

use egui::{
    Align, Color32, ColorImage, Context, EventFilter, Id, Key, Pos2, Rect, Response, Role, Sense,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, WidgetInfo, accesskit::Action,
    epaint::RectShape, pos2, vec2,
};
use kern::auswahl::Farbe;

use super::{Gruppe, Pfeile, TITEL, wandern};
use crate::{
    Aussehen,
    ansicht::Blatt,
    aufklapp::Aufklappfeld,
    bewegung::{Uebergang, bewegt},
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::{GRUND, KLEIN, Schnitt},
    teile::{Schrift, Stand, Textfeld, alles_markieren, fokusring, id, taster_mit, vergroessert},
};

/// Durchmesser der Farbpunkte und von einem zum nächsten
const PUNKT: f32 = 28.0;
const SCHRITT: f32 = 35.5;
/// Stehen immer zur Wahl, hinter den zuletzt genutzten.
const STANDARD: [Farbe; 7] = [
    [0xff, 0xff, 0xff],
    [0x14, 0x14, 0x14],
    [0xff, 0xe3, 0xa3],
    [0x18, 0x74, 0x4a],
    [0xb8, 0x33, 0x2b],
    [0x1f, 0x5f, 0xa8],
    [0xe8, 0x77, 0x2e],
];
/// Farben des bunten Knopfs, im Kreis
const BUNT: [Farbe; 6] = [
    [0xd9, 0x53, 0x4a],
    [0xe0, 0xa0, 0x30],
    [0x4d, 0x9f, 0x5e],
    [0x3f, 0x86, 0xc4],
    [0x81, 0x57, 0xb8],
    [0xd9, 0x53, 0x4a],
];

/// Farbton in Grad, Sättigung und Helligkeit von 0 bis 1.
#[derive(Clone, Copy, Debug)]
struct Ton {
    h: f32,
    s: f32,
    v: f32,
}

impl Ton {
    /// Eine Farbe ohne eigenen Farbton behält den von `sonst`.
    fn aus(farbe: Farbe, sonst: f32) -> Self {
        let [r, g, b] = farbe.map(|wert| f32::from(wert) / 255.0);
        let v = r.max(g).max(b);
        let spanne = v - r.min(g).min(b);
        let h = if spanne == 0.0 {
            sonst
        } else if v == r {
            60.0 * ((g - b) / spanne + 6.0)
        } else if v == g {
            60.0 * ((b - r) / spanne + 2.0)
        } else {
            60.0 * ((r - g) / spanne + 4.0)
        };
        let s = if v > 0.0 { spanne / v } else { 0.0 };
        Self { h: h % 360.0, s, v }
    }

    fn farbe(self) -> Farbe {
        let anteil = |n: f32| {
            let q = (n + self.h / 60.0) % 6.0;
            let weg = self.v * self.s * q.min(4.0 - q).clamp(0.0, 1.0);
            (255.0 * (self.v - weg)).round() as u8
        };
        [anteil(5.0), anteil(3.0), anteil(1.0)]
    }

    /// Der reine Farbton
    fn voll(self) -> Self {
        Self {
            s: 1.0,
            v: 1.0,
            ..self
        }
    }
}

fn voll([r, g, b]: Farbe) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn als_text([r, g, b]: Farbe) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Sechs Ziffern, mit oder ohne # davor.
fn aus_text(text: &str) -> Option<Farbe> {
    let ziffern = text.trim().trim_start_matches('#');
    let gueltig = ziffern.len() == 6 && ziffern.bytes().all(|z| z.is_ascii_hexdigit());
    let zahl = u32::from_str_radix(ziffern, 16).ok().filter(|_| gueltig)?;
    let [_, r, g, b] = zahl.to_be_bytes();
    Some([r, g, b])
}

/// Zuletzt genutzte, dann die üblichen, jede nur einmal.
fn zur_wahl(zuletzt: &[Farbe]) -> Vec<Farbe> {
    let mut farben: Vec<Farbe> = Vec::new();
    for farbe in zuletzt.iter().chain(&STANDARD) {
        if !farben.contains(farbe) {
            farben.push(*farbe);
        }
    }
    farben.truncate(STANDARD.len());
    farben
}

/// Inhalt des Aufklappfelds. Zurück kommt die neue Farbe, sobald sie sich ändert.
pub fn waehlen(ui: &mut Ui, blatt: &mut Blatt<'_>, titel: &str, farbe: Farbe) -> Option<Farbe> {
    // Bei Weiß, Grau und Schwarz ist der Farbton nicht zu erkennen, deshalb merkt ihn sich das Feld
    let merker = Id::unique("farbauswahl");
    let gemerkt: Option<(Farbe, Ton)> = ui.data(|d| d.get_temp(merker));
    let mut ton = match gemerkt {
        Some((zu, ton)) if zu == farbe => ton,
        sonst => Ton::aus(farbe, sonst.map_or(0.0, |(_, ton)| ton.h)),
    };
    let z = blatt.z;
    let foto = z.aktuell().and_then(|foto| blatt.bilder.farben(foto));
    let foto = foto.unwrap_or_default();
    let mut neu = None;
    let mut gruppen = Vec::new();

    let text = Aussehen::von(ui.ctx()).farben.text;
    ueberschrift(
        ui,
        titel,
        Schrift::neu(GRUND, Schnitt::Halbfett, text),
        20.3,
    );
    if !foto.is_empty() {
        gruppen.push(punktreihe(ui, "Aus dem Foto", foto, farbe, &mut neu));
    }
    let mitte = flaeche(ui, &mut ton);
    let streifen = farbton(ui, &mut ton);
    if mitte.changed() || streifen.changed() {
        neu = Some(ton.farbe());
    }
    gruppen.extend([mitte, streifen].map(Gruppe::einzeln));
    let zuletzt = zur_wahl(&z.einstellungen.farben_zuletzt);
    gruppen.push(punktreihe(
        ui,
        "Zuletzt und Standard",
        &zuletzt,
        farbe,
        &mut neu,
    ));
    gruppen.push(Gruppe::einzeln(farbwert(ui, farbe, &mut neu)));
    wandern(ui, &gruppen);

    let jetzt = neu.unwrap_or(farbe);
    if ton.farbe() != jetzt {
        ton = Ton::aus(jetzt, ton.h);
    }
    ui.data_mut(|d| d.insert_temp(merker, (jetzt, ton)));
    neu.filter(|n| *n != farbe)
}

fn ueberschrift(ui: &mut Ui, text: &str, schrift: Schrift, hoehe: f32) {
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), hoehe));
    schrift.schreiben(ui, ui.painter(), lage, Align::Min, text);
}

/// Überschrift und eine Reihe Farbpunkte. Die Pfeiltasten gehen von einem zum nächsten.
fn punktreihe(
    ui: &mut Ui,
    name: &str,
    farben: &[Farbe],
    gilt: Farbe,
    neu: &mut Option<Farbe>,
) -> Gruppe {
    let leise = Aussehen::von(ui.ctx()).farben.leise;
    let schrift = Schrift::neu(KLEIN, Schnitt::Halbfett, leise);
    let abstand = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 6.0);
    ueberschrift(ui, name, schrift, TITEL);
    ui.spacing_mut().item_spacing.y = abstand;
    let (_, reihe) = ui.allocate_space(vec2(ui.available_width(), PUNKT));
    let punkt = |(i, farbe): (usize, &Farbe)| {
        let ecke = reihe.min + vec2(i as f32 * SCHRITT, 0.0);
        let lage = Rect::from_min_size(ecke, vec2(PUNKT, PUNKT));
        let wert = als_text(*farbe);
        let teil = format!("fw:{wert}");
        let kennung = Id::unique((name, i));
        let punkt = Farbpunkt {
            teil: &teil,
            name: &format!("Farbe {wert}"),
            farbe: Some(*farbe),
            an: *farbe == gilt,
        };
        punkt.zeichnen(ui, kennung, lage)
    };
    let teile: Vec<Response> = farben.iter().enumerate().map(punkt).collect();
    if let Some(i) = teile.iter().position(Response::clicked) {
        *neu = Some(farben[i]);
    }
    Gruppe {
        teile,
        einstieg: farben.iter().position(|f| *f == gilt).unwrap_or(0),
        pfeile: Pfeile::Quer,
    }
}

/// Runder Knopf in einer Farbe, ohne Farbe bunt.
pub(in crate::ansicht) struct Farbpunkt<'a> {
    pub teil: &'a str,
    pub name: &'a str,
    pub farbe: Option<Farbe>,
    pub an: bool,
}

impl Farbpunkt<'_> {
    pub fn zeichnen(&self, ui: &Ui, kennung: Id, lage: Rect) -> Response {
        let info = WidgetInfo::selected(Role::Button, ui.is_enabled(), self.an, self.name);
        let antwort = taster_mit(ui, kennung, self.teil, lage, Sense::click(), info);
        let stand = Stand::von(ui.ctx(), &antwort);
        let gross = stand.ueberfahren || Aufklappfeld::ist_offen(&antwort);
        let faktor = if gross { 1.1 } else { 1.0 };
        let faktor = bewegt(
            ui.ctx(),
            kennung.with("groesse"),
            faktor,
            Uebergang::Druecken,
        );
        vergroessert(ui, lage.center(), faktor, |ui| self.malen(ui, lage, stand));
        antwort
    }

    fn malen(&self, ui: &Ui, lage: Rect, stand: Stand) {
        const ECKEN: f32 = 15.0;
        let farben = Aussehen::von(ui.ctx()).farben;
        let maler = ui.painter();
        if let Some(farbe) = self.farbe {
            maler.rect_filled(lage, rund(ECKEN), voll(farbe));
        } else {
            let bunt = verlauf(ui.ctx(), "bunt", 0, [60, 60], |x, y| {
                let winkel = (y - 0.5).atan2(x - 0.5) / std::f32::consts::TAU;
                let stelle = winkel.rem_euclid(1.0) * 5.0;
                let nr = (stelle as usize).min(4);
                let mischen = |k: usize| {
                    let (a, b) = (f32::from(BUNT[nr][k]), f32::from(BUNT[nr + 1][k]));
                    (a + (b - a) * (stelle - nr as f32)).round() as u8
                };
                [mischen(0), mischen(1), mischen(2)]
            });
            maler.add(gefuellt(lage, ECKEN, &bunt));
            maler.circle_filled(lage.center(), lage.width() / 2.0 - 7.0, farben.flaeche);
        }
        let rand = if farben.dunkel {
            Color32::from_white_alpha(0x44)
        } else {
            Color32::from_black_alpha(0x33)
        };
        maler.rect_stroke(
            lage,
            rund(ECKEN),
            Stroke::new(1.5, rand),
            StrokeKind::Inside,
        );
        melden(ui.ctx(), || Merkmal {
            grund: self.farbe.map(voll),
            ..Merkmal::neu(self.teil, lage).ecken(ECKEN)
        });
        if self.an {
            let ring = Stroke::new(2.5, farben.akz);
            let aussen = lage.expand(2.0);
            maler.rect_stroke(aussen, rund(ECKEN + 2.0), ring, StrokeKind::Outside);
        }
        if stand.tastatur {
            // Neben dem Ring der gewählten Farbe bleibt er zu erkennen
            fokusring(ui, lage, ECKEN, if self.an { 5.5 } else { 2.0 });
        }
    }
}

/// Fläche mit Verlauf. Sie entsteht nur neu, wenn sich `stand` ändert.
fn verlauf(
    ctx: &Context,
    name: &str,
    stand: u32,
    [breite, hoehe]: [usize; 2],
    farbe: impl Fn(f32, f32) -> Farbe,
) -> TextureHandle {
    let merker = Id::unique(("verlauf", name));
    let da: Option<(u32, TextureHandle)> = ctx.data(|d| d.get_temp(merker));
    if let Some((zu, bild)) = &da
        && *zu == stand
    {
        return bild.clone();
    }
    let anteil = |i: usize, von: usize| (i as f32 + 0.5) / von as f32;
    let punkte = (0..breite * hoehe)
        .map(|i| voll(farbe(anteil(i % breite, breite), anteil(i / breite, hoehe))))
        .collect();
    let bild = ColorImage::new([breite, hoehe], punkte);
    let bild = match da {
        Some((_, mut vorhanden)) => {
            vorhanden.set(bild, TextureOptions::LINEAR);
            vorhanden
        }
        None => ctx.load_texture(name, bild, TextureOptions::LINEAR),
    };
    ctx.data_mut(|d| d.insert_temp(merker, (stand, bild.clone())));
    bild
}

fn gefuellt(lage: Rect, ecken: f32, bild: &TextureHandle) -> RectShape {
    let ganz = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    RectShape::filled(lage, rund(ecken), Color32::WHITE).with_texture(bild.id(), ganz)
}

/// Wohin gezogen wird, als Anteil der Fläche.
fn gezogen(antwort: &Response) -> Option<(f32, f32)> {
    if !antwort.is_pointer_button_down_on() {
        return None;
    }
    // Danach geht es mit den Pfeiltasten genauer
    antwort.request_focus();
    let weg = antwort.interact_pointer_pos()? - antwort.rect.min;
    let anteil = |weg: f32, ganz: f32| (weg / ganz).clamp(0.0, 1.0);
    Some((
        anteil(weg.x, antwort.rect.width()),
        anteil(weg.y, antwort.rect.height()),
    ))
}

/// Schritte mit den Pfeiltasten: nach rechts und nach oben.
fn pfeile(ui: &Ui, antwort: &Response) -> (f32, f32) {
    if !antwort.has_focus() {
        return (0.0, 0.0);
    }
    let eigene = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(antwort.id, eigene));
    ui.input_mut(|i| {
        let mut zaehlen = |taste| i.count_and_consume_key(Default::default(), taste) as f32;
        (
            zaehlen(Key::ArrowRight) - zaehlen(Key::ArrowLeft),
            zaehlen(Key::ArrowUp) - zaehlen(Key::ArrowDown),
        )
    })
}

/// Fläche für Sättigung (nach rechts) und Helligkeit (nach oben).
fn flaeche(ui: &mut Ui, ton: &mut Ton) -> Response {
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 132.0));
    let name = "Sättigung und Helligkeit";
    let mut info = WidgetInfo::labeled(Role::Slider, ui.is_enabled(), name);
    info.current_text_value = Some(format!(
        "Sättigung {:.0} %, Helligkeit {:.0} %",
        ton.s * 100.0,
        ton.v * 100.0
    ));
    let mut antwort = taster_mit(ui, id("fsv"), "fsv", lage, Sense::click_and_drag(), info);
    let vorher = (ton.s, ton.v);
    if let Some((x, y)) = gezogen(&antwort) {
        (ton.s, ton.v) = (x, 1.0 - y);
    }
    let (rechts, hoch) = pfeile(ui, &antwort);
    ton.s = (ton.s + rechts * 0.03).clamp(0.0, 1.0);
    ton.v = (ton.v + hoch * 0.03).clamp(0.0, 1.0);
    if (ton.s, ton.v) != vorher {
        antwort.mark_changed();
    }
    let rein = ton.voll();
    let bild = verlauf(ui.ctx(), "fsv", rein.h.to_bits(), [61, 33], |x, y| {
        // Die äußeren Punkte zeigen genau die Ecken
        let bis_zum_rand =
            |anteil: f32, punkte: f32| ((anteil * punkte - 0.5) / (punkte - 1.0)).clamp(0.0, 1.0);
        let (s, v) = (bis_zum_rand(x, 61.0), 1.0 - bis_zum_rand(y, 33.0));
        Ton { s, v, ..rein }.farbe()
    });
    ui.painter().add(gefuellt(lage, 12.0, &bild));
    melden(ui.ctx(), || Merkmal::neu("fsv", lage).ecken(12.0));
    if Stand::von(ui.ctx(), &antwort).tastatur {
        fokusring(ui, lage, 12.0, 2.0);
    }
    let mitte = lage.min + vec2(ton.s, 1.0 - ton.v) * lage.size();
    let griff = Rect::from_center_size(mitte, vec2(18.0, 18.0));
    griff_malen(ui, griff, 9.0, voll(ton.farbe()));
    antwort
}

/// Streifen mit allen Farbtönen.
fn farbton(ui: &mut Ui, ton: &mut Ton) -> Response {
    /// Ganz rechts stünde sonst wieder derselbe wie links
    const LETZTER: f32 = 359.9;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 16.0));
    let mut info = WidgetInfo::slider(ui.is_enabled(), f64::from(ton.h.round()), "Farbton");
    info.role = Role::Slider;
    let mut antwort = taster_mit(ui, id("fhue"), "fhue", lage, Sense::click_and_drag(), info);
    let vorher = ton.h;
    if let Some((x, _)) = gezogen(&antwort) {
        ton.h = x * LETZTER;
    }
    let (rechts, hoch) = pfeile(ui, &antwort);
    let anfragen = |art| ui.input(|i| i.num_accesskit_action_requests(antwort.id, art)) as f32;
    let vorgelesen = anfragen(Action::Increment) - anfragen(Action::Decrement);
    ton.h = (ton.h + (rechts + hoch + vorgelesen) * 4.0).clamp(0.0, LETZTER);
    ui.ctx().accesskit_node_builder(antwort.id, |knoten| {
        knoten.set_min_numeric_value(0.0);
        knoten.set_max_numeric_value(360.0);
        knoten.set_numeric_value_step(4.0);
        knoten.set_value(format!("{:.0}°", ton.h));
        knoten.add_action(Action::Increment);
        knoten.add_action(Action::Decrement);
    });
    if ton.h != vorher {
        antwort.mark_changed();
    }
    let bild = verlauf(ui.ctx(), "fhue", 0, [180, 1], |x, _| {
        let ton = Ton {
            h: x * 360.0,
            s: 1.0,
            v: 1.0,
        };
        ton.farbe()
    });
    ui.painter().add(gefuellt(lage, 8.0, &bild));
    melden(ui.ctx(), || Merkmal::neu("fhue", lage).ecken(8.0));
    if Stand::von(ui.ctx(), &antwort).tastatur {
        fokusring(ui, lage, 8.0, 2.0);
    }
    let mitte = pos2(lage.left() + ton.h / 360.0 * lage.width(), lage.center().y);
    let griff = Rect::from_center_size(mitte, vec2(10.0, 24.0));
    griff_malen(ui, griff, 5.0, voll(ton.voll().farbe()));
    antwort
}

fn griff_malen(ui: &Ui, lage: Rect, ecken: f32, farbe: Color32) {
    let maler = ui.painter();
    let schatten = Color32::from_black_alpha(0x33);
    maler.rect_filled(
        lage.expand(2.0).translate(vec2(0.0, 1.0)),
        rund(ecken + 2.0),
        schatten,
    );
    let kante = Color32::from_black_alpha(0x66);
    maler.rect_filled(lage.expand(1.0), rund(ecken + 1.0), kante);
    maler.rect_filled(lage, rund(ecken), Color32::WHITE);
    maler.rect_filled(lage.shrink(3.0), rund(ecken - 3.0), farbe);
    melden(ui.ctx(), || {
        Merkmal::neu("form", lage).grund(farbe).ecken(ecken)
    });
}

/// Farbfeld und Farbwert zum Tippen. Sobald sechs Ziffern dastehen, gelten sie.
fn farbwert(ui: &mut Ui, farbe: Farbe, neu: &mut Option<Farbe>) -> Response {
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 38.0));
    let muster = lage.with_max_x(lage.left() + 44.0);
    let farben = Aussehen::von(ui.ctx()).farben;
    let rand = if farben.dunkel {
        Color32::from_white_alpha(0x33)
    } else {
        Color32::from_black_alpha(0x22)
    };
    let maler = ui.painter();
    maler.rect_filled(muster, rund(12.0), voll(farbe));
    maler.rect_stroke(
        muster,
        rund(12.0),
        Stroke::new(1.5, rand),
        StrokeKind::Inside,
    );
    melden(ui.ctx(), || {
        Merkmal::neu("SPAN", muster).grund(voll(farbe)).ecken(12.0)
    });

    let merker = id("fhex").with("getippt");
    let getippt: Option<String> = ui.data(|d| d.get_temp(merker));
    let beginnt = getippt.is_none();
    let mut text = getippt.unwrap_or_else(|| als_text(farbe).to_uppercase());
    let feld = Textfeld::neu("fhex", "Farbwert", &mut text)
        .ohne_beschriftung()
        .hoehe(38.0)
        .hoechstens(7);
    let antwort = ui.put(lage.with_min_x(muster.right() + 8.0), feld);
    if antwort.has_focus() && beginnt {
        alles_markieren(ui, antwort.id, &text);
    }
    if antwort.changed()
        && let Some(farbe) = aus_text(&text)
    {
        *neu = Some(farbe);
    }
    if antwort.has_focus() {
        ui.data_mut(|d| d.insert_temp(merker, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(merker));
    }
    antwort
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farbton_und_zurueck() {
        for farbe in STANDARD
            .into_iter()
            .chain(BUNT)
            .chain([[0; 3], [128; 3], [1, 2, 3]])
        {
            assert_eq!(Ton::aus(farbe, 77.0).farbe(), farbe);
        }
        assert_eq!(Ton::aus([255; 3], 77.0).h, 77.0);
        assert_eq!(Ton::aus([0, 0, 255], 0.0).h, 240.0);
        assert_eq!(
            Ton {
                h: 0.0,
                s: 1.0,
                v: 1.0
            }
            .farbe(),
            [255, 0, 0]
        );
    }

    #[test]
    fn farbwert_mit_und_ohne_raute() {
        for (text, farbe) in [
            ("#18744A", Some([0x18, 0x74, 0x4a])),
            (" 18744a", Some([0x18, 0x74, 0x4a])),
            ("#1874", None),
            ("+18744", None),
            ("grün", None),
            ("", None),
        ] {
            assert_eq!(aus_text(text), farbe, "{text}");
        }
    }

    #[test]
    fn zuletzt_genutzte_vorn_und_keine_doppelt() {
        assert_eq!(zur_wahl(&[]), STANDARD);
        let farben = zur_wahl(&[[1, 2, 3], [0x14; 3]]);
        assert_eq!(farben.len(), 7);
        assert_eq!(farben[..3], [[1, 2, 3], [0x14; 3], [0xff; 3]]);
    }
}
