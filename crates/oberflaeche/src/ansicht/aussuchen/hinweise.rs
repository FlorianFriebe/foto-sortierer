//! Hinweise oben auf dem Foto (B27): die zwei wichtigsten, in einer Leiste.

use std::time::Duration;

use egui::{
    Align, Color32, Event, Id, Key, Margin, Modal, Rect, Response, Role, Sense, Ui, UiBuilder,
    WidgetInfo,
    emath::TSTransform,
    layers::{PaintList, ShapeIdx},
    pos2, vec2,
};
use kern::{
    auswahl::{Entscheidung, FotoId, Rahmen},
    befehl::Befehl,
    zustand::{FotoInfo, Zustand},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Bewegung, Uebergang},
    kennung::{self, kennung, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    tasten::Aktion,
    teile::{Art, Bild, FertigesBild, Knopf, Leiste, Schrift, fertig, vergroessert},
};

/// Höchstens so viele stehen zugleich da.
const HOECHSTENS: usize = 2;
/// Oberkante der Leiste über der Bühne
const DARUEBER: f32 = 10.0;
const HOEHE: f32 = 40.0;
/// So lange drücken, bis das andere Foto erscheint. Kürzer ist ein Klick, dann bleibt es stehen.
const HALTEN: f64 = 0.22;

/// Was es zum Foto zu sagen gibt, das Wichtigste zuerst.
#[derive(Clone, Debug, PartialEq)]
enum Hinweis {
    /// so viele fast gleiche sind noch offen
    Aehnlich(usize),
    Verwackelt,
    SchonBehalten(FotoId),
    ZuKlein {
        foto: [u32; 2],
        rahmen: [u32; 2],
    },
    /// statt der Aufnahmezeit gilt dieser Tag
    KeinDatum(String),
}

impl Hinweis {
    /// Lässt sich drücken. Diese stehen rechts.
    fn mit_knopf(&self) -> bool {
        matches!(self, Self::Aehnlich(_) | Self::SchonBehalten(_))
    }
}

/// Alle Hinweise zum Foto, das gerade dran ist, nach Rang.
fn alle(blatt: &Blatt<'_>) -> Vec<Hinweis> {
    let z = blatt.z;
    if z.werkzeug.is_some() {
        return Vec::new();
    }
    let Some((auswahl, foto)) = z.aktiv().zip(z.aktuell().and_then(|id| z.foto(id))) else {
        return Vec::new();
    };
    let entscheidung = auswahl.entscheidung(&foto.id);
    let mut hinweise = Vec::new();
    if entscheidung.is_none() && foto.aehnlich.is_some() {
        let aehnliche = z.aehnliche(auswahl, &foto.id).into_iter();
        let offen = aehnliche.filter(|f| auswahl.entscheidung(f).is_none());
        let offen = offen.count();
        if offen > 1 {
            hinweise.push(Hinweis::Aehnlich(offen));
        }
    }
    if foto.verwackelt {
        hinweise.push(Hinweis::Verwackelt);
    }
    if entscheidung != Some(Entscheidung::Ja)
        && let Some(anderes) = blatt.bilder.schon_behalten(&foto.id)
        && auswahl.entscheidung(anderes) == Some(Entscheidung::Ja)
        && z.foto(anderes).is_some()
    {
        hinweise.push(Hinweis::SchonBehalten(anderes.clone()));
    }
    // Vorher ist das Foto noch nicht gelesen
    if foto.lage().is_some() {
        if zu_klein(foto, &auswahl.rahmen) {
            hinweise.push(Hinweis::ZuKlein {
                foto: [foto.breite, foto.hoehe],
                rahmen: [auswahl.rahmen.breite, auswahl.rahmen.hoehe],
            });
        }
        if !foto.aufnahme_bekannt {
            let tag = foto.zeit.format("%d.%m.%Y").to_string();
            hinweise.push(Hinweis::KeinDatum(tag));
        }
    }
    hinweise
}

/// Hat das Foto an einer Seite weniger als drei Viertel der Pixel des Rahmens? Wie im Vorgänger
/// zählen die lange und die kurze Seite, egal wie es liegt.
fn zu_klein(foto: &FotoInfo, rahmen: &Rahmen) -> bool {
    let knapp = |hat: u32, soll: u32| u64::from(hat) * 4 < u64::from(soll) * 3;
    knapp(foto.breite.max(foto.hoehe), rahmen.breite.max(rahmen.hoehe))
        || knapp(foto.breite.min(foto.hoehe), rahmen.breite.min(rahmen.hoehe))
}

#[derive(Clone)]
struct Merk {
    /// Bild, in dem zuletzt etwas dastand
    bild: u64,
    auftritt: Bewegung<f32>,
    lage: Rect,
    gross: Option<Gross>,
}

fn platz() -> Id {
    Id::unique("aussuchen::hinweise")
}

/// Platz: die Bühne.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let mut hinweise = alle(blatt);
    hinweise.truncate(HOECHSTENS);
    if hinweise.is_empty() {
        return;
    }
    hinweise.sort_by_key(Hinweis::mit_knopf);

    let ctx = ui.ctx().clone();
    let takt = Aussehen::von(&ctx).takt;
    let jetzt = ctx.input(|i| i.time);
    let bild = ctx.cumulative_pass_nr();
    let oben = pos2(ui.max_rect().center().x, ui.max_rect().top() - DARUEBER);
    let alt = ctx.data(|d| d.get_temp::<Merk>(platz()));
    let mut merk = alt.filter(|m| m.bild + 1 >= bild).unwrap_or_else(|| {
        let mut auftritt = Bewegung::bei(0.0);
        auftritt.nach(1.0, jetzt, Uebergang::NaechstesFoto, &takt);
        Merk {
            bild,
            auftritt,
            lage: Rect::from_center_size(oben, vec2(300.0, 0.0)),
            gross: None,
        }
    });
    merk.bild = bild;
    if merk.auftritt.laeuft(jetzt) {
        ctx.request_repaint();
    }
    let da = merk.auftritt.wert(jetzt);

    // Hier endet das Foto: Wer die Leiste drückt, wischt nicht
    let nichts_darunter = Sense::CLICK | Sense::DRAG;
    ui.interact(merk.lage, platz().with("leiste"), nichts_darunter);

    // Wie breit die Leiste wird, steht erst danach fest. Ist sie anders als eben, rückt sie noch
    // in diesem Bild in die Mitte.
    let links = oben.x - merk.lage.width() / 2.0;
    let raum = Rect::from_min_size(
        pos2(links, oben.y),
        vec2(ui.ctx().content_rect().width(), HOEHE + 16.0),
    );
    let ebene = ui.layer_id();
    let ab = ctx.graphics(|g| g.get(ebene).map_or(ShapeIdx(0), PaintList::next_idx));
    let ab_kennung = kennung::stelle(&ctx);
    let mut innen = ui.new_child(UiBuilder::new().max_rect(raum));
    innen.set_opacity(da.clamp(0.0, 1.0));
    let mitte = pos2(oben.x, oben.y + raum.height() / 2.0);
    let mut knopf = None;
    let lage = vergroessert(&mut innen, mitte, 0.96 + 0.04 * da, |ui: &mut Ui| {
        let rand = Margin {
            left: rand_links(&hinweise[0]),
            right: 8,
            top: 8,
            bottom: 8,
        };
        let leiste = Leiste::neu("bar unten").innen(rand).abstand(10.0);
        leiste
            .zeige(ui, |ui| {
                for hinweis in &hinweise {
                    if let Some(k) = zeigen(ui, blatt, hinweis) {
                        knopf = Some(k);
                    }
                }
            })
            .response
            .rect
    });
    let versatz = vec2(oben.x - lage.center().x, 18.0 * (1.0 - da));
    if versatz.length() > 0.01 {
        let form = TSTransform::from_translation(versatz);
        ctx.graphics_mut(|g| {
            let liste = g.entry(ebene);
            liste.transform_range(ab, liste.next_idx(), form);
        });
        kennung::verwandeln(&ctx, ab_kennung, form);
    }
    let gemessen = Rect::from_min_size(pos2(oben.x - lage.width() / 2.0, oben.y), lage.size());
    if (gemessen.width() - merk.lage.width()).abs() > 0.01 {
        // Erst im nächsten Bild liegen auch die Knöpfe richtig
        ctx.request_repaint();
    }
    merk.lage = gemessen;

    match knopf {
        Some((antwort, foto)) => halten(ui, blatt, &antwort, &foto, &mut merk.gross),
        None => merk.gross = None,
    }
    ctx.data_mut(|d| d.insert_temp(platz(), merk));
}

/// Vor Text und Symbol steht mehr Rand als vor einem Knopf.
fn rand_links(erster: &Hinweis) -> i8 {
    match erster {
        Hinweis::SchonBehalten(_) => 8,
        _ => 14,
    }
}

/// Zeichnet einen Hinweis. Zurück kommt der Knopf, den man halten kann, und das Foto dazu.
fn zeigen(ui: &mut Ui, blatt: &mut Blatt<'_>, hinweis: &Hinweis) -> Option<(Response, FotoId)> {
    let farben = Aussehen::von(ui.ctx()).farben;
    match hinweis {
        Hinweis::Aehnlich(anzahl) => {
            let text = format!("{anzahl} fast gleiche Fotos");
            let bild = Bild::Symbol(Symbol::Serie);
            satz(ui, "hinweis-aehnlich", bild, farben.text, 10.0, &text);
            let taste = Aktion::Aehnliche.hinweis(&blatt.z.einstellungen);
            let mut knopf = Knopf::neu("serie", "Vergleichen").art(Art::Normal);
            if let Some(taste) = &taste {
                knopf = knopf.taste(taste);
            }
            if ui.add(knopf).clicked() {
                blatt.befehl(Befehl::VergleichOeffnen);
            }
            None
        }
        Hinweis::Verwackelt => {
            let bild = Bild::Voll(Symbol::Warnung);
            let text = "Leicht verwackelt";
            satz(ui, "hinweis-verwackelt", bild, farben.warn, 6.0, text);
            ui.add_space(8.0);
            None
        }
        Hinweis::SchonBehalten(anderes) => {
            let hilfe = format!(
                "Halten zeigt das andere Foto: {}",
                herkunft(blatt.z, anderes)
            );
            let knopf = Knopf::neu("schon-behalten", "Schon behalten")
                .symbol(Symbol::Kopie)
                .art(Art::Normal)
                .hinweis(&hilfe);
            Some((ui.add(knopf), anderes.clone()))
        }
        Hinweis::ZuKlein {
            foto: [b, h],
            rahmen: [rb, rh],
        } => {
            let text = format!("Zu klein: {b} × {h} für {rb} × {rh}");
            let bild = Bild::Voll(Symbol::Warnung);
            satz(ui, "hinweis-klein", bild, farben.warn, 6.0, &text);
            ui.add_space(8.0);
            None
        }
        Hinweis::KeinDatum(tag) => {
            let text = format!("Kein Aufnahmedatum, nehme {tag}");
            let bild = Bild::Symbol(Symbol::Datum);
            satz(ui, "hinweis-datum", bild, farben.text, 6.0, &text);
            ui.add_space(8.0);
            None
        }
    }
}

/// Symbol und Text. Vorleseprogramme lesen den Text.
fn satz(ui: &mut Ui, teil: &str, bild: Bild, farbe: Color32, luecke: f32, text: &str) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
    let breite = schrift.breite(ui, text);
    let groesse = vec2(20.0 + luecke + breite, HOEHE);
    let (_, lage) = ui.allocate_space(groesse);
    let antwort = ui.interact(lage, platz().with(teil), Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    kennung(ui.ctx(), &antwort, teil, text);
    let maler = ui.painter();
    let mitte = pos2(lage.left() + 10.0, lage.center().y);
    bild.zeichnen(ui, maler, mitte, 20.0, farbe);
    let kasten = lage.with_min_x(lage.left() + 20.0 + luecke);
    schrift.schreiben(ui, maler, kasten, Align::Min, text);
}

/// Zum Beispiel „IMG_2034 aus „Berge““.
fn herkunft(z: &Zustand, foto: &FotoId) -> String {
    let name = z.foto(foto).map_or("", |f| f.name.as_str());
    let ordner = z.ordner_von(foto).and_then(|pfad| {
        let mut ordner = z.aktiv()?.ordner.iter();
        ordner.find(|o| o.pfad == pfad)
    });
    match ordner {
        Some(ordner) => format!("{name} aus „{}“", ordner.name()),
        None => name.to_owned(),
    }
}

/// Das andere Foto, groß über dem Fenster.
#[derive(Clone)]
struct Gross {
    foto: FotoId,
    /// verschwindet mit dem Loslassen
    gehalten: bool,
    /// Die Taste, die es geöffnet hat, soll es nicht gleich wieder schließen.
    neu: bool,
    /// Die Tastatur war auf dem Knopf und kommt dorthin zurück.
    tastatur: bool,
}

fn halten(
    ui: &Ui,
    blatt: &mut Blatt<'_>,
    knopf: &Response,
    foto: &FotoId,
    gross: &mut Option<Gross>,
) {
    if gross.as_ref().is_some_and(|g| g.foto != *foto) {
        *gross = None;
    }
    if gross.is_none() {
        let neu = |gehalten| Gross {
            foto: foto.clone(),
            gehalten,
            neu: true,
            tastatur: knopf.has_focus(),
        };
        let seit = ui.input(|i| i.pointer.press_start_time().map(|t| i.time - t));
        if knopf.clicked() {
            *gross = Some(neu(false));
        } else if knopf.is_pointer_button_down_on()
            && let Some(seit) = seit
        {
            if seit >= HALTEN {
                *gross = Some(neu(true));
            } else {
                let rest = Duration::from_secs_f64(HALTEN - seit);
                ui.ctx().request_repaint_after(rest);
            }
        }
        if gross.is_none() {
            return;
        }
        let ordner = blatt.z.ordner_von(foto).map(str::to_owned);
        if let Some(ordner) = ordner {
            blatt.befehl(Befehl::OrdnerFotoZeigen {
                ordner,
                foto: foto.clone(),
            });
        }
    }
    let Some(offen) = gross else {
        return;
    };
    if !offen.zeigen(ui, blatt) {
        if offen.tastatur {
            knopf.request_focus();
        }
        *gross = None;
        ui.ctx().request_repaint();
    }
}

impl Gross {
    /// `false`, sobald es zu ist.
    fn zeigen(&mut self, ui: &Ui, blatt: &Blatt<'_>) -> bool {
        if self.gehalten && !ui.input(|i| i.pointer.any_down()) {
            return false;
        }
        // Solange es offen ist, entscheidet keine Taste über das Foto dahinter
        let schliessen = ui.input_mut(|i| {
            let schliesst = |e: &Event| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Escape | Key::Enter | Key::Space,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            };
            let schliessen = i.events.iter().any(schliesst);
            i.events
                .retain(|e| !matches!(e, Event::Key { pressed: true, .. } | Event::Text(_)));
            schliessen
        });
        if schliessen && !std::mem::take(&mut self.neu) {
            return false;
        }
        self.neu = false;

        let z = blatt.z;
        let farben = Aussehen::von(ui.ctx()).farben;
        let name = herkunft(z, &self.foto);
        let fenster = Modal::new(platz().with("gross")).show(ui.ctx(), |ui| {
            let platz_gross = ui.ctx().content_rect().size() - vec2(80.0, 120.0);
            let (_, feld) = ui.allocate_space(platz_gross);
            let schrift = Schrift::neu(15.0, Schnitt::Mittel, farben.text);
            let bild = FertigesBild::von(z, blatt.bilder, &self.foto);
            let zuschnitt = fertig::zuschnitt_von(z, &self.foto, None);
            if let Some((bild, zuschnitt)) = bild.zip(zuschnitt) {
                // So, wie es behalten ist
                let form = vec2(zuschnitt.verhaeltnis, 1.0);
                let groesse = form * (platz_gross / form).min_elem();
                let lage = Rect::from_center_size(feld.center(), groesse);
                bild.malen(ui.painter(), lage, fertig::ecken(z), 0.0, Color32::WHITE);
                melden(ui.ctx(), || kennung::Merkmal::neu("anderes-foto", lage));
            } else {
                let grund = blatt.bilder.fehler(&self.foto);
                let grund = grund.unwrap_or("Das Foto wird geladen.");
                schrift.schreiben(ui, ui.painter(), feld, Align::Center, grund);
            }
            let antwort = ui.interact(feld, platz().with("anderes"), Sense::CLICK);
            antwort.widget_info(|| WidgetInfo::labeled(Role::Image, true, &name));
            kennung(ui.ctx(), &antwort, "anderes-foto", &name);
            let (_, zeile) = ui.allocate_space(vec2(platz_gross.x, 24.0));
            schrift.schreiben(ui, ui.painter(), zeile, Align::Center, &name);
            antwort.clicked()
        });
        self.gehalten || !(fenster.inner || fenster.should_close())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zu_klein_unter_drei_vierteln_einer_seite() {
        let rahmen = Rahmen::neu("Test", 1920, 1080);
        let foto = |breite, hoehe| FotoInfo {
            id: FotoId::neu("a", 1, 0),
            pfad: "a".into(),
            name: "a".into(),
            breite,
            hoehe,
            zeit: Default::default(),
            geaendert: 0,
            aufnahme_bekannt: true,
            aehnlich: None,
            verwackelt: false,
            vorschlag: None,
        };
        for (breite, hoehe, klein) in [
            (1440, 810, false),
            (1439, 810, true),
            (1440, 809, true),
            // hochkant zählt genauso
            (810, 1440, false),
            (809, 1440, true),
            (4000, 700, true),
        ] {
            let ist = zu_klein(&foto(breite, hoehe), &rahmen);
            assert_eq!(ist, klein, "{breite} × {hoehe}");
        }
    }
}
