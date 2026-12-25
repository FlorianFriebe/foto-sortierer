//! Ähnliche Fotos vergleichen (D36): die Übersicht und der Weg hinein und hinaus.

mod gross;

pub(crate) use gross::zeichnen as gross;

use std::time::Duration;

use egui::{
    Align, Align2, Color32, Context, CursorIcon, Id, Pos2, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use kern::{
    auswahl::{Entscheidung, FotoId},
    befehl::Befehl,
    einstellungen::JaWeg,
    zustand::{Vergleich, Zustand},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Kurve, Uebergang, bewegt},
    bilder::Bilder,
    farben::{Tiefe, flaeche, rund},
    flug::{Ende, Weg},
    kennung::{Merkmal, melden},
    schrift::{GRUND, NEBEN, Schnitt},
    symbole::Symbol,
    teile::{
        Art, Bild, FertigesBild, Knopf, Leiste, Schrift, Stand, fertig, fokusring, gefaerbt,
        gerundet, taste, taster_mit,
    },
};

/// Abstand des Inhalts vom Fensterrand
const OBEN: f32 = 66.0;
const SEITE: f32 = 28.0;
const UNTEN: f32 = 84.0;
/// Von der Leiste unten bis zum Fensterrand
const FUSS: f32 = 14.0;
/// So breit wird eine Reihe höchstens.
const REIHE: f32 = 1000.0;
const LUECKE: f32 = 20.0;
/// zwischen Überschrift und Fotos
const NACH_KOPF: f32 = 24.0;
/// zwischen Foto und Knopf
const NACH_FOTO: f32 = 12.0;
/// Ab so vielen Fotos sind es zwei Reihen.
const ZWEI_REIHEN: usize = 5;
const ECKEN: f32 = 14.0;
/// Solange die anderen gewählt sind und dieses nicht
const BLASS: f32 = 0.6;
/// So lange drücken, bis das Foto kurz groß erscheint, in Sekunden. Kürzer ist ein Klick.
const HALTEN: f64 = 0.32;
/// So schnell folgt der zweite Klick bei Windows höchstens (Sekunden), und so nah liegt er
const DOPPELKLICK: f64 = 0.5;
const DANEBEN: f32 = 8.0;
/// Bis zu dieser Länge in Bildpunkten reicht das Vorschaubild.
const KLEIN_REICHT: f32 = 400.0;

/// Was zwischen zwei Bildern bleibt, solange verglichen wird.
#[derive(Clone, Default)]
struct Merk {
    /// Bild von egui, in dem die Übersicht zuletzt zu sehen war
    durchlauf: u64,
    /// Hier lag die Karte, bevor der Vergleich aufging.
    karte: Option<Rect>,
    kacheln: Vec<(FotoId, Rect)>,
    /// wird gedrückt gehalten und ist deshalb kurz groß
    gehalten: Option<FotoId>,
    /// Für diesen Druck ist alles getan, auch wenn die Taste noch unten ist.
    verbraucht: bool,
    gross: Option<gross::Gross>,
    /// Dieses Foto bekommt die Tastatur zurück, sobald nichts mehr darüber liegt.
    tastatur: Option<usize>,
}

impl Merk {
    fn holen(ui: &Ui) -> Option<Self> {
        let merk: Self = ui.data_mut(|d| d.remove_temp(platz()))?;
        (merk.durchlauf + 1 >= ui.ctx().cumulative_pass_nr()).then_some(merk)
    }

    fn ablegen(mut self, ui: &Ui) {
        self.durchlauf = ui.ctx().cumulative_pass_nr();
        ui.data_mut(|d| d.insert_temp(platz(), self));
    }
}

fn platz() -> Id {
    Id::unique("aehnliche")
}

fn zu_seit() -> Id {
    platz().with("zu")
}

/// Merkt sich, wo und wann ein Klick den Vergleich geschlossen hat.
fn geschlossen(ctx: &Context) {
    if let Some(klick) = klick(ctx) {
        ctx.data_mut(|d| d.insert_temp(zu_seit(), klick));
    }
}

/// Ist das der zweite Klick eines Doppelklicks, dessen erster den Vergleich geschlossen hat? Unter
/// der Maus liegt dann ein Knopf zu einem Foto, das noch niemand gesehen hat.
pub(super) fn nachklick(ctx: &Context) -> bool {
    let zu = ctx.data(|d| d.get_temp::<(Pos2, f64)>(zu_seit()));
    let gleich = zu.zip(klick(ctx)).map(|((dort, damals), (hier, jetzt))| {
        jetzt - damals < DOPPELKLICK && dort.distance(hier) < DANEBEN
    });
    gleich.unwrap_or(false)
}

/// Wo und wann gerade geklickt wird, mit der Tastatur nirgends.
fn klick(ctx: &Context) -> Option<(Pos2, f64)> {
    ctx.input(|i| {
        let ort = i.pointer.interact_pos().filter(|_| i.pointer.any_click());
        Some((ort?, i.time))
    })
}

fn flugname(nr: usize) -> String {
    format!("aehnliche::{nr}")
}

fn kachel_id(nr: usize) -> Id {
    platz().with(("sbild", nr))
}

const fn ende(drehung: f32, deckkraft: f32, ecken: f32) -> Ende {
    Ende {
        drehung,
        deckkraft,
        ecken,
    }
}

/// Breite durch Höhe des fertigen Bildes.
fn form(z: &Zustand, foto: &FotoId) -> f32 {
    let zuschnitt = fertig::zuschnitt_von(z, foto, None);
    zuschnitt.map_or(1.5, |z| z.verhaeltnis).max(0.01)
}

/// Das fertige Bild ohne Text, für ein Feld dieser Breite.
fn bild_fuer(
    ui: &Ui,
    z: &Zustand,
    bilder: &Bilder,
    foto: &FotoId,
    lage: Rect,
) -> Option<FertigesBild> {
    let laenge = lage.size().max_elem() * ui.pixels_per_point();
    // Das große würde so weit verkleinert flimmern
    let klein = (laenge <= KLEIN_REICHT).then(|| FertigesBild::klein(z, bilder, foto));
    let bild = klein
        .flatten()
        .or_else(|| FertigesBild::von(z, bilder, foto))?;
    Some(bild.ohne_text())
}

/// Die Stelle des Fotos in der Auswahl. Damit heißen die Knöpfe überall gleich.
fn nummer(z: &Zustand, foto: &FotoId) -> usize {
    let fotos = z.aktiv().map(|a| z.fotos(a)).unwrap_or_default();
    fotos.iter().position(|f| f.id == *foto).unwrap_or(0)
}

/// „Am schärfsten“ geht vor „Leicht verwackelt“.
fn urteil(blatt: &Blatt<'_>, foto: &FotoId) -> Option<(&'static str, &'static str, Symbol)> {
    if blatt.bilder.am_schaerfsten(foto) {
        Some(("mk gut", "Am schärfsten", Symbol::Funkeln))
    } else if blatt.z.foto(foto).is_some_and(|f| f.verwackelt) {
        Some(("mk", "Leicht verwackelt", Symbol::Warnung))
    } else {
        None
    }
}

/// Schild mit dem Urteil. `anker` liegt auf `ort`. Reicht `breite` nicht, bleibt nur das Symbol.
fn marke(ui: &Ui, blatt: &Blatt<'_>, foto: &FotoId, ort: egui::Pos2, anker: Align2, breite: f32) {
    let Some((teil, text, zeichen)) = urteil(blatt, foto) else {
        return;
    };
    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(NEBEN, Schnitt::Mittel, farben.text);
    let satz = schrift.breite(ui, text);
    let ganz = 8.0 + 15.0 + 6.0 + satz + 10.0;
    let mit_text = ganz <= breite;
    let groesse = vec2(if mit_text { ganz } else { 31.0 }, 26.8);
    let lage = anker.anchor_size(ort, groesse);
    let maler = ui.painter();
    maler.rect_filled(lage, rund(10.0), farben.flaeche);
    let merkmal = Merkmal::neu(teil, lage).grund(farben.flaeche).ecken(10.0);
    let farbe = if teil == "mk gut" {
        farben.akz
    } else {
        farben.warn
    };
    let mitte = pos2(lage.left() + 15.5, lage.center().y);
    if mit_text {
        melden(ui.ctx(), || schrift.nennen(merkmal, text));
        let zeile = schrift.zeile(ui, text, satz);
        let ecke = pos2(lage.left() + 29.0, lage.center().y - zeile.size().y / 2.0);
        schrift.malen(ui, maler, ecke, zeile);
    } else {
        melden(ui.ctx(), || merkmal);
    }
    Bild::Voll(zeichen).zeichnen(ui, maler, mitte, 15.0, farbe);
}

/// Wie breit ein Tastenhinweis wird.
fn tastenbreite(ui: &Ui, wort: &str) -> f32 {
    let schrift = Schrift::neu(11.0, Schnitt::Halbfett, Color32::BLACK);
    (schrift.breite(ui, wort) + 10.0).max(19.0)
}

/// Maße des Knopfs, der ein Foto behält: unter jedem Foto und in der Leiste, wenn eins groß ist.
struct Wahlknopf<'a> {
    teil: &'a str,
    text: &'a str,
    name: &'a str,
    taste: Option<&'a str>,
    an: bool,
    hoehe: f32,
    innen: f32,
    schrift: f32,
    ecken: f32,
    /// Fläche ausgeschaltet, sonst und beim Überfahren
    grund: [Color32; 2],
    tiefe: Tiefe,
}

impl Wahlknopf<'_> {
    const SYMBOL: f32 = 16.0;
    const LUFT: f32 = 8.0;

    fn breite(&self, ui: &Ui) -> f32 {
        let schrift = Schrift::neu(self.schrift, Schnitt::Halbfett, Color32::BLACK);
        let taste = self.taste.filter(|_| Aussehen::von(ui.ctx()).tasten);
        let taste = taste.map_or(0.0, |t| Self::LUFT + tastenbreite(ui, t));
        2.0 * self.innen + Self::SYMBOL + Self::LUFT + schrift.breite(ui, self.text) + taste
    }

    fn zeigen(&self, ui: &Ui, id: Id, lage: Rect) -> Response {
        let ctx = ui.ctx();
        let Aussehen { farben, tasten, .. } = Aussehen::von(ctx);
        let info = WidgetInfo::selected(Role::Button, ui.is_enabled(), self.an, self.name);
        let antwort = taster_mit(ui, id, self.teil, lage, Sense::click(), info);
        let stand = Stand::von(ctx, &antwort);
        let (grund, vorn) = if self.an {
            (farben.akz, farben.aufakz)
        } else {
            (self.grund[usize::from(stand.ueberfahren)], farben.text)
        };
        let ecken = gerundet(ctx, id, self.ecken);
        let maler = ui.painter();
        flaeche(
            maler,
            lage,
            ecken,
            gefaerbt(ctx, id, grund),
            self.tiefe,
            &farben,
        );
        melden(ctx, || {
            Merkmal::neu(self.teil, lage).grund(grund).ecken(self.ecken)
        });
        let mut x = lage.left() + self.innen;
        let mitte = pos2(x + Self::SYMBOL / 2.0, lage.center().y);
        // Der Haken wächst beim Umschalten kurz aus der Mitte
        let gewachsen = bewegt(
            ctx,
            id.with("haken"),
            if self.an { 1.0 } else { 0.0 },
            Uebergang::Symbol,
        );
        let anteil = if self.an { gewachsen } else { 1.0 - gewachsen };
        let farbe = vorn.gamma_multiply(if self.an { 1.0 } else { 0.3 });
        let groesse = Self::SYMBOL * (0.6 + 0.4 * anteil);
        crate::symbole::symbol(maler, mitte, groesse, Symbol::Haken, true, 0.0, farbe);
        melden(ctx, || {
            let platz = Rect::from_center_size(mitte, egui::Vec2::splat(Self::SYMBOL));
            Merkmal::neu("symbol", platz)
        });
        x += Self::SYMBOL + Self::LUFT;
        let schrift = Schrift::neu(self.schrift, Schnitt::Halbfett, vorn);
        let breite = schrift.breite(ui, self.text);
        let kasten = Rect::from_min_max(pos2(x, lage.top()), pos2(x + breite, lage.bottom()));
        schrift.schreiben(ui, maler, kasten, Align::Min, self.text);
        if let Some(wort) = self.taste.filter(|_| tasten) {
            let ort = pos2(kasten.right() + Self::LUFT, lage.center().y);
            taste(ui, ort, Align2::LEFT_CENTER, wort, vorn);
        }
        if stand.tastatur {
            fokusring(ui, lage, self.ecken, 2.0);
        }
        antwort
    }
}

/// Setzt einen Knopf genau an diese Stelle.
fn knopf_an(ui: &mut Ui, lage: Rect, an: bool, knopf: Knopf<'_>) -> Response {
    let mitte = egui::Layout::left_to_right(Align::Center);
    let mut kind = ui.new_child(UiBuilder::new().max_rect(lage).layout(mitte));
    kind.add_enabled(an, knopf)
}

fn fertig_text(v: &Vergleich) -> String {
    match v.gewaehlt.len() {
        0 => "Noch keins gewählt".to_owned(),
        n => format!("Fertig: {n} Ja, {} Nein", v.fotos.len() - n),
    }
}

/// Wo alles liegt: Oberkante der Überschrift und je Foto sein Platz.
struct Aufbau {
    oben: f32,
    fotos: Vec<Rect>,
}

const TITEL: f32 = 26.4;
const ZEILE: f32 = 20.3;
const KOPF: f32 = TITEL + 4.0 + ZEILE;
const KNOPF: f32 = 44.0;

impl Aufbau {
    /// `formen` ist je Foto Breite durch Höhe. Alles bleibt zwischen Kopfzeile und Leiste.
    fn neu(ganz: Rect, formen: &[f32]) -> Self {
        let raum = Rect::from_min_max(ganz.min + vec2(SEITE, OBEN), ganz.max - vec2(SEITE, UNTEN));
        let anzahl = formen.len().max(1);
        let reihen = if anzahl < ZWEI_REIHEN { 1 } else { 2 };
        let je_reihe = anzahl.div_ceil(reihen);
        let breite = raum.width().min(REIHE);
        let breite = (breite - LUECKE * (je_reihe - 1) as f32) / je_reihe as f32;
        let frei = raum.height() - KOPF - NACH_KOPF - LUECKE * (reihen - 1) as f32;
        let hoechstens = (frei / reihen as f32 - NACH_FOTO - KNOPF).max(1.0);
        let groessen: Vec<_> = formen
            .iter()
            .map(|form| {
                let hoehe = (breite / form).min(hoechstens);
                vec2(hoehe * form, hoehe)
            })
            .collect();
        let hoehen: Vec<f32> = groessen
            .chunks(je_reihe)
            .map(|reihe| reihe.iter().map(|g| g.y).fold(0.0, f32::max))
            .collect();
        let fotos_hoch: f32 = hoehen.iter().map(|h| h + NACH_FOTO + KNOPF).sum();
        let hoehe = KOPF + NACH_KOPF + fotos_hoch + LUECKE * (hoehen.len().max(1) - 1) as f32;
        let oben = raum.center().y - hoehe / 2.0;
        let mut y = oben + KOPF + NACH_KOPF;
        let mut fotos = Vec::with_capacity(formen.len());
        for (reihe, hoch) in groessen.chunks(je_reihe).zip(hoehen) {
            let n = reihe.len() as f32;
            let links = raum.center().x - (n * breite + (n - 1.0) * LUECKE) / 2.0;
            for (i, groesse) in reihe.iter().enumerate() {
                let mitte = links + i as f32 * (breite + LUECKE) + breite / 2.0;
                fotos.push(Rect::from_min_size(
                    pos2(mitte - groesse.x / 2.0, y),
                    *groesse,
                ));
            }
            y += hoch + NACH_FOTO + KNOPF + LUECKE;
        }
        Self { oben, fotos }
    }
}

/// Platz: das ganze Fenster, die Kopfzeile liegt darüber.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(v) = &z.vergleich else {
        return;
    };
    let ganz = ui.max_rect();
    let formen: Vec<_> = v.fotos.iter().map(|f| form(z, f)).collect();
    let aufbau = Aufbau::neu(ganz, &formen);
    let mut merk = Merk::holen(ui).unwrap_or_default();
    if blatt.fluege.neu() {
        merk = Merk {
            karte: blatt.fluege.vorher("karte"),
            ..Merk::default()
        };
        hineinfliegen(ui, blatt, v, &aufbau, merk.karte);
    }
    merk.kacheln = v
        .fotos
        .iter()
        .cloned()
        .zip(aufbau.fotos.iter().copied())
        .collect();
    if let Some(nr) = merk.tastatur.take() {
        ui.memory_mut(|m| m.request_focus(kachel_id(nr)));
    }
    gross::wechseln(ui, blatt, v, &mut merk);

    let kasten = |oben: f32, hoch: f32| {
        Rect::from_min_size(
            pos2(ganz.left() + SEITE, oben),
            vec2(ganz.width() - 2.0 * SEITE, hoch),
        )
    };
    ueberschrift(
        ui,
        kasten(aufbau.oben, TITEL),
        kasten(aufbau.oben + TITEL + 4.0, ZEILE),
    );
    for (nr, lage) in aufbau.fotos.iter().enumerate() {
        kachel(ui, blatt, v, nr, *lage, &mut merk);
    }
    if !ui.input(|i| i.pointer.any_down()) {
        merk.verbraucht = false;
    }
    fuss(ui, blatt, v, ganz);
    merk.ablegen(ui);
}

fn ueberschrift(ui: &Ui, titel: Rect, zeile: Rect) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let gross = Schrift::neu(22.0, Schnitt::Halbfett, farben.text);
    let gross = gross.zeile_hoch(1.2).gesperrt(-0.015);
    let leise = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    for (schrift, kasten, text) in [
        (gross, titel, "Welche willst du behalten?"),
        (
            leise,
            zeile,
            "Antippen öffnet groß, gedrückt halten zeigt kurz groß.",
        ),
    ] {
        schrift.schreiben(ui, ui.painter(), kasten, Align::Center, text);
        let antwort = ui.interact(kasten, platz().with(text), Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    }
}

fn kachel(
    ui: &mut Ui,
    blatt: &mut Blatt<'_>,
    v: &Vergleich,
    nr: usize,
    lage: Rect,
    merk: &mut Merk,
) {
    let ctx = ui.ctx().clone();
    let z = blatt.z;
    let foto = &v.fotos[nr];
    let farben = Aussehen::von(&ctx).farben;
    let an = v.gewaehlt.contains(foto);
    let stelle = nummer(z, foto);
    let name = z.foto(foto).map_or("", |f| f.name.as_str());

    let id = kachel_id(nr);
    let mut ansage = format!("{name} groß ansehen");
    if let Some((_, text, _)) = urteil(blatt, foto) {
        ansage = format!("{ansage}, {text}");
    }
    let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), &ansage);
    let antwort = taster_mit(ui, id, "sbild", lage, Sense::click(), info);
    let antwort = antwort.on_hover_cursor(CursorIcon::ZoomIn);
    druecken(ui, blatt, foto, &antwort, merk);

    let deckt = if an || v.gewaehlt.is_empty() {
        1.0
    } else {
        BLASS
    };
    let deckt = bewegt(&ctx, id.with("deckt"), deckt, Uebergang::Symbol);
    let rahmen = bewegt(
        &ctx,
        id.with("rahmen"),
        if an { 1.0 } else { 0.0 },
        Uebergang::Symbol,
    );
    let bild = bild_fuer(ui, z, blatt.bilder, foto, lage);
    melden(&ctx, || Merkmal::neu("sbild", lage).ecken(ECKEN));
    if let Some(bild) = &bild {
        melden(&ctx, || Merkmal::neu("foto", bild.foto_lage(lage)));
    }
    if !blatt.fluege.unterwegs(&flugname(nr), lage) {
        let maler = ui.painter();
        // Durch ein blasses Foto soll der Grund scheinen, nicht sein Schatten
        let unter = if bild.is_some() {
            farben.grund
        } else {
            farben.flaeche
        };
        flaeche(maler, lage, ECKEN, unter, Tiefe::Schwebend, &farben);
        match bild {
            Some(bild) => bild.malen(
                maler,
                lage,
                ECKEN,
                0.0,
                Color32::WHITE.gamma_multiply(deckt),
            ),
            None => ohne_bild(ui, blatt.bilder, foto, lage),
        }
    }
    if rahmen > 0.0 {
        let strich = Stroke::new(3.0, farben.akz.gamma_multiply(rahmen));
        let kante = lage.expand(3.0);
        ui.painter()
            .rect_stroke(kante, rund(ECKEN + 3.0), strich, StrokeKind::Outside);
    }
    if Stand::von(&ctx, &antwort).tastatur {
        fokusring(ui, lage, ECKEN, if an { 8.0 } else { 2.0 });
    }
    marke(
        ui,
        blatt,
        foto,
        lage.min + vec2(10.0, 10.0),
        Align2::LEFT_TOP,
        lage.width() - 20.0,
    );

    let teil = format!("wahl:{stelle}");
    let ziffer = (nr < 9).then(|| (nr + 1).to_string());
    let text = if an { "Ja" } else { "Behalten?" };
    let ansage = format!("{name} behalten");
    let knopf = Wahlknopf {
        teil: &teil,
        text,
        name: &ansage,
        taste: ziffer.as_deref(),
        an,
        hoehe: KNOPF,
        innen: 14.0,
        schrift: GRUND,
        ecken: ECKEN,
        grund: [farben.flaeche, farben.hoch],
        tiefe: Tiefe::Schwebend,
    };
    let groesse = vec2(knopf.breite(ui), knopf.hoehe);
    let oben = pos2(lage.center().x, lage.bottom() + NACH_FOTO);
    let platz = Align2::CENTER_TOP.anchor_size(oben, groesse);
    if knopf.zeigen(ui, id.with("wahl"), platz).clicked() {
        blatt.befehl(Befehl::VergleichWaehlen(foto.clone()));
    }
}

/// Statt des Fotos, solange es lädt oder wenn es sich nicht lesen lässt.
fn ohne_bild(ui: &Ui, bilder: &Bilder, foto: &FotoId, lage: Rect) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let grund = bilder.fehler(foto).unwrap_or("Das Foto wird geladen.");
    let schrift = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    let breite = (lage.width() - 24.0).max(0.0);
    let hoechstens = ((lage.height() - 16.0) / ZEILE).floor().clamp(1.0, 4.0);
    let satz = schrift.zeilen(ui, grund, breite, hoechstens as usize);
    let ecke = lage.center() - satz.size() / 2.0;
    schrift.setzen(ui, ui.painter(), ecke, satz, grund);
}

/// Kurz drücken öffnet das Foto, halten zeigt es nur, solange die Taste unten ist.
fn druecken(ui: &Ui, blatt: &mut Blatt<'_>, foto: &FotoId, antwort: &Response, merk: &mut Merk) {
    if merk.verbraucht || merk.gehalten.is_some() {
        return;
    }
    if antwort.clicked() {
        blatt.befehl(Befehl::VergleichGross(Some(foto.clone())));
        return;
    }
    let seit = ui.input(|i| {
        let beginn = i
            .pointer
            .press_start_time()
            .filter(|_| i.pointer.primary_down());
        beginn.map(|t| i.time - t)
    });
    let Some(seit) = seit.filter(|_| antwort.is_pointer_button_down_on()) else {
        return;
    };
    if seit >= HALTEN {
        merk.gehalten = Some(foto.clone());
        merk.verbraucht = true;
        ui.ctx().request_repaint();
    } else {
        let rest = Duration::from_secs_f64(HALTEN - seit);
        ui.ctx().request_repaint_after(rest);
    }
}

fn fuss(ui: &mut Ui, blatt: &mut Blatt<'_>, v: &Vergleich, ganz: Rect) {
    const INNEN: f32 = 8.0;
    let text = fertig_text(v);
    let einzeln = Knopf::neu("einzeln", "Einzeln durchgehen")
        .art(Art::Normal)
        .taste("Esc");
    // Dieselbe Kennung hat auch der Knopf, wenn ein Foto groß ist
    let fertig = Knopf::neu("sok", &text)
        .id(platz().with("sok"))
        .art(Art::Gross)
        .taste("↵");
    let breite = einzeln.bedarf(ui) + fertig.bedarf(ui) + 3.0 * INNEN;
    let hoehe = 48.0 + 2.0 * INNEN;
    let unten = pos2(ganz.center().x, ganz.bottom() - FUSS);
    let lage = Align2::CENTER_BOTTOM.anchor_size(unten, vec2(breite + 1.0, hoehe));
    let mut kind = ui.new_child(UiBuilder::new().max_rect(lage));
    let leiste = Leiste::neu("bar unten").innen(INNEN);
    leiste.zeige(&mut kind, |ui| {
        ui.set_min_height(48.0);
        if ui.add(einzeln).clicked() {
            geschlossen(ui.ctx());
            blatt.befehl(Befehl::Schliessen);
        }
        if ui.add_enabled(!v.gewaehlt.is_empty(), fertig).clicked() {
            geschlossen(ui.ctx());
            blatt.befehl(Befehl::VergleichFertig);
        }
    });
}

/// Beim Öffnen fliegt jedes Foto von der Karte an seinen Platz.
fn hineinfliegen(
    ui: &Ui,
    blatt: &mut Blatt<'_>,
    v: &Vergleich,
    aufbau: &Aufbau,
    karte: Option<Rect>,
) {
    let Some(von) = karte else {
        return;
    };
    let weg = Weg {
        dauer: 420.0,
        warten: 0.0,
        kurve: Kurve::Glatt,
        von: ende(0.0, 1.0, 12.0),
        nach: ende(0.0, 1.0, ECKEN),
    };
    for (nr, (foto, nach)) in v.fotos.iter().zip(&aufbau.fotos).enumerate() {
        if let Some(bild) = bild_fuer(ui, blatt.z, blatt.bilder, foto, von) {
            blatt
                .fluege
                .holen(ui.ctx(), &flugname(nr), bild, von, *nach, weg);
        }
    }
}

/// Vor dem ersten Bild nach dem Vergleich: Die Behaltenen fliegen zur Auswahl, die anderen gehen,
/// und die Karte erscheint.
pub(crate) fn hinaus(ui: &Ui, blatt: &mut Blatt<'_>) {
    if !blatt.fluege.neu() {
        return;
    }
    let Some(merk) = Merk::holen(ui) else {
        return;
    };
    let (ctx, z) = (ui.ctx(), blatt.z);
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    let feder = Kurve::feder(Aussehen::von(ctx).takt.feder);
    let stapel = blatt.fluege.vorher("stapel");
    let stapel = stapel.filter(|_| z.einstellungen.bedienung.ja_weg == JaWeg::ZurAuswahl);
    let mut entschieden = false;
    for (nr, (foto, von)) in merk.kacheln.iter().enumerate() {
        let Some(ja) = auswahl.entscheidung(foto).map(|e| e == Entscheidung::Ja) else {
            continue;
        };
        entschieden = true;
        let Some(bild) = bild_fuer(ui, z, blatt.bilder, foto, *von) else {
            continue;
        };
        let (nach, dauer, nach_ende) = match stapel.filter(|_| ja) {
            Some(stapel) => {
                let klein = Rect::from_min_size(stapel.min, vec2(36.0, 24.0));
                (klein, 460.0, ende(6.0, 1.0, 4.0))
            }
            None => {
                let seite = if ja { 1.0 } else { -1.0 };
                let weg = vec2(seite * 120.0, 0.0);
                (von.translate(weg), 300.0, ende(seite * 4.0, 0.0, 12.0))
            }
        };
        let weg = Weg {
            dauer,
            warten: 0.0,
            kurve: feder,
            von: ende(0.0, 1.0, 12.0),
            nach: nach_ende,
        };
        blatt
            .fluege
            .holen(ctx, &flugname(nr), bild, *von, nach, weg);
    }
    // Die Karte wächst an ihren Platz. Wohin genau, sagt sie selbst.
    let Some((karte, foto)) = merk.karte.zip(z.aktuell()) else {
        return;
    };
    let Some(bild) = FertigesBild::von(z, blatt.bilder, foto) else {
        return;
    };
    let nach = Rect::from_center_size(
        karte.center(),
        vec2(karte.height() * form(z, foto), karte.height()),
    );
    let (faktor, dauer) = if entschieden {
        (0.94, 460.0)
    } else {
        (0.95, 420.0)
    };
    let ecken = fertig::ecken(z);
    let weg = Weg {
        dauer,
        warten: 0.0,
        kurve: feder,
        von: ende(0.0, 0.0, ecken),
        nach: ende(0.0, 1.0, ecken),
    };
    let von = Rect::from_center_size(nach.center(), nach.size() * faktor);
    blatt.fluege.holen(ctx, "karte", bild, von, nach, weg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Vec2;

    /// Kein Foto ragt über ein anderes, in die Kopfzeile oder die Leiste, egal wie viele es sind.
    #[test]
    fn zwei_bis_zwoelf_fotos_passen_in_jedes_fenster() {
        for fenster in [
            vec2(1280.0, 768.0),
            vec2(980.0, 588.0),
            vec2(2560.0, 1408.0),
        ] {
            let ganz = Rect::from_min_size(egui::Pos2::ZERO, fenster);
            for anzahl in 2..=12 {
                for form in [16.0 / 9.0, 9.0 / 16.0, 1.0, 3.0] {
                    let a = Aufbau::neu(ganz, &vec![form; anzahl]);
                    let wo = format!("{anzahl} Fotos {form} in {fenster:?}");
                    assert!(a.oben >= OBEN - 0.1, "{wo}: Kopf bei {}", a.oben);
                    let mut reihen: Vec<_> = a.fotos.iter().map(|f| f.top()).collect();
                    reihen.dedup();
                    assert_eq!(reihen.len(), if anzahl < 5 { 1 } else { 2 }, "{wo}");
                    let mit_knopf: Vec<_> = a
                        .fotos
                        .iter()
                        .map(|f| f.with_max_y(f.bottom() + NACH_FOTO + KNOPF))
                        .collect();
                    for (i, f) in mit_knopf.iter().enumerate() {
                        assert!(f.left() >= 0.0 && f.right() <= fenster.x, "{wo}: {f}");
                        assert!(f.bottom() <= fenster.y - UNTEN + 0.1, "{wo}: {f}");
                        assert!((f.width() / (a.fotos[i].height() * form) - 1.0).abs() < 0.01);
                        let ruhe = f.expand2(Vec2::splat(-0.1));
                        assert!(mit_knopf[..i].iter().all(|g| !g.intersects(ruhe)), "{wo}");
                    }
                }
            }
        }
    }
}
