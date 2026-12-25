//! Diashow: Die fertigen Bilder laufen von allein, wie auf dem Bilderrahmen (D39).
//!
//! Dauer, Übergang, Reihenfolge, Bilder, Datum und Vollbild stehen in den Einstellungen.

use std::time::Duration;

use egui::{
    Align, Color32, Context, CursorIcon, Event, Id, Key, Rect, Role, Sense, Ui, Vec2, WidgetInfo,
    vec2,
};
use kern::{auswahl::FotoId, befehl::Befehl};

use super::{
    gross::{Art, Buehne, LEISTE, blaettern, darunter_sperren, ohne_wahl, trennstrich, vorlesen},
    unten,
};
use crate::{
    Aussehen,
    ansicht::{Blatt, einfuehrung},
    bewegung::{Uebergang, bewegt},
    bilder::Fassung,
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{Knopf, Schrift, Werkzeugknopf},
};

/// Worauf die Bilder laufen, umzustellen nur hier. `false`: wie im Prototyp auf dem normalen Grund
/// mit Rand, genau wie ein großes Bild. `true`: das ganze Fenster auf Schwarz.
const AUF_SCHWARZ: bool = false;
/// So lange bleibt die Leiste, nachdem sich die Maus zuletzt bewegt hat (Sekunden).
const LEISTE_BLEIBT: f64 = 2.5;
/// Das Datum liegt so weit im Bild.
const DATUM_RAND: f32 = 24.0;

#[derive(Clone, Default)]
struct Merk {
    /// Bild, das zu sehen ist. Das nächste kommt erst, wenn es geladen ist.
    foto: Option<FotoId>,
    /// seit wann
    seit: f64,
    vorwaerts: bool,
    angehalten: bool,
    /// Maus oder Tastatur zuletzt
    bewegt: f64,
    /// Zeit im vorigen Bild
    zuletzt: f64,
    durchlauf: u64,
}

fn gemerkt() -> Id {
    Id::unique("ansehen::diashow")
}

/// Platz: das ganze Fenster, über der Kopfzeile.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(ziel) = z.ansehen.gross.clone() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let (ganz, jetzt) = (ui.max_rect(), ctx.input(|i| i.time));
    let dia = &z.einstellungen.bedienung.diashow;
    let merk = ctx.data_mut(|d| d.remove_temp::<Merk>(gemerkt()));
    let durchlauf = ctx.cumulative_pass_nr();
    let merk = merk.filter(|m| m.durchlauf + 1 >= durchlauf);
    let mut merk = merk.unwrap_or_else(|| {
        ohne_wahl(&ctx);
        Merk {
            bewegt: jetzt,
            zuletzt: jetzt,
            ..Merk::default()
        }
    });
    merk.durchlauf = durchlauf;
    // Hinter Einstellungen und Einführung bleibt für sie die Zeit stehen
    let ruht = z.einstellungen_offen.is_some() || einfuehrung::offen(&ctx, z);
    if ruht {
        merk.seit += jetzt - merk.zuletzt;
        merk.bewegt += jetzt - merk.zuletzt;
    }
    merk.zuletzt = jetzt;
    merk.weiter(&ctx, blatt, &ziel, ruht);
    darunter_sperren(ui, ganz);

    let foto = merk.foto.clone().unwrap_or(ziel);
    let mut art = Art {
        uebergang: dia.uebergang,
        vorwaerts: merk.vorwaerts,
        ..Art::neu(&ctx, z, ganz)
    };
    if AUF_SCHWARZ {
        art = Art {
            feld: ganz,
            grund: Color32::BLACK,
            schrift: Color32::from_white_alpha(200),
            ecken: 0.0,
            schatten: false,
            ..art
        };
    }
    melden(&ctx, || Merkmal::neu("diashow", ganz).grund(art.grund));
    let mut buehne = Buehne::holen(&ctx);
    let lage = buehne.zeigen(ui, blatt, &foto, &art);
    if dia.datum {
        datum(ui, blatt, &foto, lage, buehne.anteil(&ctx, dia.uebergang));
    }
    buehne.ablegen(&ctx);

    let reihe = &z.ansehen.reihe;
    let nr = reihe.iter().position(|f| *f == foto).unwrap_or(0);
    vorlesen(ui, z, &foto, lage, Some((nr, reihe.len())));
    merk.leiste(ui, blatt, nr, ruht);
    ctx.data_mut(|d| d.insert_temp(gemerkt(), merk));
}

impl Merk {
    /// Nimmt das nächste Bild, sobald es da ist, und verlangt nach der eingestellten Zeit eines.
    fn weiter(&mut self, ctx: &Context, blatt: &mut Blatt<'_>, ziel: &FotoId, ruht: bool) {
        let z = blatt.z;
        let jetzt = ctx.input(|i| i.time);
        let bilder = blatt.bilder;
        // Ein unlesbares Bild sagt es und hält den Rest nicht auf
        let bereit = bilder.da(ziel, Fassung::Original)
            || bilder.da(ziel, Fassung::Bearbeitet)
            || bilder.fehler(ziel).is_some()
            || z.foto(ziel).is_none();
        if self.foto.as_ref() != Some(ziel) && (bereit || self.foto.is_none()) {
            let reihe = &z.ansehen.reihe;
            let ort = |f: &FotoId| reihe.iter().position(|r| r == f);
            let alt = self.foto.as_ref().and_then(ort);
            let neu = ort(ziel);
            self.vorwaerts = alt.map(|alt| (alt + 1) % reihe.len().max(1)) == neu;
            self.foto = Some(ziel.clone());
            self.seit = jetzt;
        }
        if self.angehalten != z.ansehen.angehalten {
            self.angehalten = z.ansehen.angehalten;
            self.seit = jetzt;
        }
        let laeuft = !ruht && !self.angehalten && z.ansehen.reihe.len() > 1;
        if !laeuft || !bereit || self.foto.as_ref() != Some(ziel) {
            // Ist es geladen, zeichnet das Programm von allein neu
            return;
        }
        let dauer = f64::from(z.einstellungen.bedienung.diashow.dauer);
        let rest = self.seit + dauer - jetzt;
        if rest > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(rest));
        } else {
            self.seit = jetzt;
            blatt.befehl(Befehl::GrossBlaettern(1));
        }
    }

    fn leiste(&mut self, ui: &mut Ui, blatt: &mut Blatt<'_>, nr: usize, ruht: bool) {
        let ctx = ui.ctx().clone();
        let (jetzt, geregt) = ctx.input(|i| {
            let maus = i.pointer.delta() != Vec2::ZERO || i.pointer.any_down();
            let taste = i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Tab | Key::Space | Key::Enter,
                        pressed: true,
                        ..
                    }
                )
            });
            (i.time, maus || taste)
        });
        if geregt && !ruht {
            self.bewegt = jetzt;
        }
        let rest = self.bewegt + LEISTE_BLEIBT - jetzt;
        let sichtbar = rest > 0.0;
        if ruht {
            // Zeiger und Tastatur gehören dem, was darüber liegt
        } else if sichtbar {
            ctx.request_repaint_after(Duration::from_secs_f64(rest));
        } else {
            ctx.set_cursor_icon(CursorIcon::None);
            // Sonst drückte die Leertaste einen Knopf, den niemand sieht
            ohne_wahl(&ctx);
        }
        let ziel = if sichtbar { 1.0 } else { 0.0 };
        let id = Id::unique("ansehen::diashow::leiste");
        let da: f32 = bewegt(&ctx, id, ziel, Uebergang::Symbol);
        if da <= 0.01 {
            return;
        }
        ui.scope(|ui| {
            ui.multiply_opacity(da.min(1.0));
            if !sichtbar {
                ui.visuals_mut().disabled_alpha = 1.0;
                ui.disable();
            }
            let mitte = ui.max_rect().center().x;
            unten(ui, "diashow", mitte, LEISTE, |ui| knoepfe(ui, blatt, nr));
        });
    }
}

fn knoepfe(ui: &mut Ui, blatt: &mut Blatt<'_>, nr: usize) {
    let z = blatt.z;
    let anzahl = z.ansehen.reihe.len();
    if ui
        .add(Knopf::neu("zu", "Diashow beenden").taste("Esc"))
        .clicked()
    {
        blatt.befehl(Befehl::Diashow(false));
    }
    trennstrich(ui);
    blaettern(ui, blatt, false, anzahl > 1);
    let haelt = z.ansehen.angehalten;
    let (text, zeichen) = if haelt {
        ("Fortsetzen", Symbol::Abspielen)
    } else {
        ("Anhalten", Symbol::Pause)
    };
    let knopf = Werkzeugknopf::neu("dia:halt", text, zeichen)
        .taste(Some("Leertaste"))
        .ohne_namen(!z.einstellungen.aussehen.namen);
    let antwort = ui.add(knopf);
    if antwort.clicked() {
        blatt.befehl(Befehl::DiashowAnhalten(!haelt));
    }
    antwort.on_hover_text(format!("{text} (Leertaste)"));
    blaettern(ui, blatt, true, anzahl > 1);

    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.leise);
    // Die Leiste bleibt gleich breit, egal wie weit gezählt ist
    let breite = schrift.breite(ui, &format!("{anzahl} / {anzahl}"));
    let (_, lage) = ui.allocate_space(vec2(breite + 20.0, 48.0));
    let zeile = Rect::from_center_size(lage.center(), vec2(breite, 20.3));
    let text = format!("{} / {anzahl}", nr + 1);
    schrift.schreiben(ui, ui.painter(), zeile, Align::Center, &text);
    let id = Id::unique("ansehen::diashow::stelle");
    let antwort = ui.interact(lage, id, Sense::hover());
    let text = format!("Bild {} von {anzahl}", nr + 1);
    antwort.widget_info(|| WidgetInfo::labeled(Role::Status, true, &text));
    melden(ui.ctx(), || Merkmal::neu("dia:stelle", lage));
}

/// Aufnahmedatum unten rechts im Bild. Ohne Aufnahmezeit im Foto steht dort nichts.
fn datum(ui: &Ui, blatt: &Blatt<'_>, foto: &FotoId, lage: Rect, da: f32) {
    let info = blatt.z.foto(foto).filter(|f| f.aufnahme_bekannt);
    let Some(info) = info else {
        return;
    };
    let text = info.zeit.format("%d.%m.%Y").to_string();
    let lage = lage.intersect(ui.max_rect()).shrink(DATUM_RAND);
    let zeile = lage.with_min_y(lage.bottom() - 28.0);
    for (weg, farbe) in [
        (1.0, Color32::from_black_alpha(140)),
        (0.0, Color32::from_white_alpha(235)),
    ] {
        let schrift = Schrift::neu(22.0, Schnitt::Halbfett, farbe.gamma_multiply(da));
        let zeile = zeile.translate(Vec2::splat(weg));
        schrift.schreiben(ui, ui.painter(), zeile, Align::Max, &text);
    }
    let id = Id::unique("ansehen::diashow::datum");
    let antwort = ui.interact(zeile, id, Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("Aufgenommen {text}")));
    melden(ui.ctx(), || Merkmal::neu("dia:datum", zeile));
}
