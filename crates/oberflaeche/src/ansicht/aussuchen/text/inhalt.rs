//! Spalte „Inhalt“: Datum, Ort, Notiz (C32).
//!
//! Oben steht, was auf dem Foto zu sehen ist. Darunter liegt immer genau ein Feld: zum Datum, zum
//! Ort oder zur Notiz.

use egui::{Color32, Context, Event, Id, Key, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use kern::{
    auswahl::{Datumsformat, FotoId, TextTeil},
    befehl::Befehl,
};

use super::{LUECKE, hier, ordner};
use crate::{
    Aussehen,
    ansicht::{
        Blatt,
        ordner::karte::{feld_vergessen, verlauf_beginnen},
    },
    farben::{Tiefe, flaeche, rund},
    kennung::{Merkmal, melden},
    schrift::{GRUND, KLEIN, Schnitt},
    tasten::Aktion,
    teile::{
        Art, Knopf, Leiste, Schrift, Stand, Textfeld, Untergrund, fokusring, gefaerbt, id,
        mit_hinweis, taster_mit,
    },
};

const ORT: &str = "text-ort";
const NOTIZ: &str = "text-notiz";
/// Längere Orte passen nicht auf ein Bild, wie in der Ordnerliste.
const ORT_LAENGE: usize = 60;
const NOTIZ_LAENGE: usize = 400;

/// Reihe mit den drei Wörtern
const WOERTER: f32 = 34.0;
const FELD: f32 = 108.0;

const TEILE: [(TextTeil, &str, &str, Aktion); 3] = [
    (TextTeil::Datum, "chip:datum", "Datum", Aktion::Datum),
    (TextTeil::Ort, "chip:ort", "Ort", Aktion::Ort),
    (TextTeil::Notiz, "chip:notiz", "Notiz", Aktion::Notiz),
];

const FORMATE: [(Datumsformat, &str); 4] = [
    (Datumsformat::Lang, "tdf:0"),
    (Datumsformat::Kurz, "tdf:1"),
    (Datumsformat::Monat, "tdf:2"),
    (Datumsformat::Jahr, "tdf:3"),
];

/// Platz: die erste Spalte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some((auswahl, foto)) = z.aktiv().zip(z.aktuell()) else {
        return;
    };
    let (text, gezeigt) = (&auswahl.text, z.textfeld);
    let spalte = ui.max_rect();
    let oben = spalte.with_max_y(spalte.top() + WOERTER);
    hier(ui, oben, true, |ui| {
        Leiste::fach("tab3").zeige(ui, |ui| {
            for (teil, kennung, name, aktion) in TEILE {
                let taste = aktion.hinweis(&z.einstellungen);
                let hinweis = taste.map(|taste| format!("Taste {taste}"));
                let mut knopf = Knopf::neu(kennung, name)
                    .art(Art::Haken)
                    .breite(74.0)
                    .an(text.an && text.hat(teil))
                    .gezeigt(gezeigt == teil);
                if let Some(hinweis) = &hinweis {
                    knopf = knopf.hinweis(hinweis);
                }
                if ui.add(knopf).clicked() {
                    blatt.befehl(Befehl::TextTeilTippen(teil));
                }
            }
        });
    });

    let feld = Rect::from_min_size(
        pos2(spalte.left(), oben.bottom() + LUECKE),
        vec2(spalte.width(), FELD),
    );
    for feld in [NOTIZ, ORT] {
        gehoert_zum_foto(ui.ctx(), feld, foto);
    }
    gleich_tippen(ui.ctx(), foto, gezeigt, text.an && text.hat(gezeigt));
    gehaltene_schlucken(ui.ctx());
    hier(ui, feld, true, |ui| match gezeigt {
        TextTeil::Datum => datum(ui, blatt, foto),
        TextTeil::Ort => ort(ui, blatt, foto),
        TextTeil::Notiz => notiz(ui, blatt, foto),
    });
}

/// Beim nächsten Foto gibt das Feld die Tastatur ab, sonst entschieden → und ← dort nichts. Und
/// Strg+Z soll nicht zurückholen, was zu einem anderen Foto oder Ordner gehört.
fn gehoert_zum_foto(ctx: &Context, feld: &str, foto: &FotoId) {
    let merker = id(feld).with("foto");
    let zuletzt: Option<FotoId> = ctx.data(|d| d.get_temp(merker));
    if zuletzt.as_ref() != Some(foto) {
        feld_vergessen(ctx, feld);
        ctx.data_mut(|d| d.insert_temp(merker, foto.clone()));
    }
}

/// Was beim letzten Zeichnen zu sehen war.
#[derive(Clone, PartialEq)]
struct Gezeigt {
    foto: FotoId,
    teil: TextTeil,
    an: bool,
}

/// Wer Ort oder Notiz einschaltet oder anzeigt, kann sofort tippen. Das gilt für den Klick und für
/// die Taste, aber nicht, wenn nur die Leiste aufgeht oder das nächste Foto kommt.
fn gleich_tippen(ctx: &Context, foto: &FotoId, teil: TextTeil, an: bool) {
    let platz = Id::unique("text::gezeigt");
    let bild = ctx.cumulative_pass_nr();
    let jetzt = Gezeigt {
        foto: foto.clone(),
        teil,
        an,
    };
    let vorher: Option<(u64, Gezeigt)> = ctx.data(|d| d.get_temp(platz));
    ctx.data_mut(|d| d.insert_temp(platz, (bild, jetzt.clone())));
    let Some((zuletzt, vorher)) = vorher else {
        return;
    };
    let hier_getippt = zuletzt + 1 >= bild && vorher.foto == jetzt.foto && vorher != jetzt;
    // In der Ordnerliste lässt sich der Ort auch ändern, dort bleibt die Tastatur dann
    if !hier_getippt || !an || ctx.text_edit_focused() {
        return;
    }
    let feld = match teil {
        TextTeil::Datum => return,
        TextTeil::Ort => ORT,
        TextTeil::Notiz => NOTIZ,
    };
    ctx.memory_mut(|m| m.request_focus(id(feld)));
    let gehalten: Vec<Key> = ctx.input(|i| i.keys_down.iter().copied().collect());
    ctx.data_mut(|d| d.insert_temp(gehaltene(), gehalten));
}

fn gehaltene() -> Id {
    Id::unique("text::gehalten")
}

/// Wer die Taste, die das Feld geöffnet hat, noch gedrückt hält, schreibt damit nichts hinein.
fn gehaltene_schlucken(ctx: &Context) {
    let Some(mut gehalten) = ctx.data(|d| d.get_temp::<Vec<Key>>(gehaltene())) else {
        return;
    };
    ctx.input_mut(|i| {
        gehalten.retain(|taste| i.keys_down.contains(taste));
        let mut davor = false;
        i.events.retain(|ereignis| {
            let wiederholt = matches!(ereignis, Event::Key { key, pressed: true, .. }
                if gehalten.contains(key));
            // Das Zeichen folgt direkt auf seine Taste
            let weg = wiederholt || (davor && matches!(ereignis, Event::Text(_)));
            davor = wiederholt;
            !weg
        });
    });
    ctx.data_mut(|d| {
        if gehalten.is_empty() {
            d.remove_temp::<Vec<Key>>(gehaltene());
        } else {
            d.insert_temp(gehaltene(), gehalten);
        }
    });
}

/// Fläche, auf der das Feld liegt.
fn grund(ui: &Ui, teil: &str) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let lage = ui.max_rect();
    let maler = ui.painter();
    flaeche(maler, lage, 12.0, farben.flaeche, Tiefe::Flach, &farben);
    melden(ui.ctx(), || {
        Merkmal::neu(teil, lage).grund(farben.flaeche).ecken(12.0)
    });
}

/// Vier Schreibweisen, jede mit dem Tag dieses Fotos.
fn datum(ui: &mut Ui, blatt: &mut Blatt<'_>, foto: &FotoId) {
    let Some((auswahl, info)) = blatt.z.aktiv().zip(blatt.z.foto(foto)) else {
        return;
    };
    grund(ui, "tfe dfs");
    let innen = ui.max_rect().shrink(4.0);
    let groesse = (innen.size() - vec2(4.0, 4.0)) / 2.0;
    for (i, (format, teil)) in FORMATE.into_iter().enumerate() {
        let stelle = vec2((i % 2) as f32, (i / 2) as f32) * (groesse + vec2(4.0, 4.0));
        let lage = Rect::from_min_size(innen.min + stelle, groesse);
        let text = bild::text::datum(info.zeit.date(), format);
        let an = auswahl.text.datumsformat == format;
        if schreibweise(ui, teil, lage, &text, an) {
            blatt.befehl(Befehl::DatumsformatSetzen(format));
        }
    }
}

/// Eine Schreibweise zum Anklicken. `true`, wenn sie gerade neu gewählt wurde.
fn schreibweise(ui: &Ui, teil: &str, lage: Rect, text: &str, an: bool) -> bool {
    let farben = Aussehen::von(ui.ctx()).farben;
    let info = WidgetInfo::selected(Role::Button, ui.is_enabled(), an, text);
    let antwort = taster_mit(ui, id(teil), teil, lage, Sense::click(), info);
    let stand = Stand::von(ui.ctx(), &antwort);
    let (grund, schnitt, vorn) = if an {
        (Some(farben.aw), Schnitt::Halbfett, farben.aufaw)
    } else {
        let grund = stand.ueberfahren.then_some(farben.hoch);
        (grund, Schnitt::Mittel, farben.text)
    };
    let maler = ui.painter();
    let jetzt = gefaerbt(ui.ctx(), antwort.id, grund.unwrap_or(Color32::TRANSPARENT));
    maler.rect_filled(lage, rund(9.0), jetzt);
    let schrift = Schrift::neu(KLEIN, schnitt, vorn);
    let platz = lage.width();
    // „26. September 2025“ ist fett zu lang, dann steht das Jahr darunter
    let zeilen = match text.rsplit_once(' ') {
        Some((tag, jahr)) if schrift.breite(ui, text) > platz + 0.5 => vec![tag, jahr],
        _ => vec![text],
    };
    let saetze: Vec<_> = zeilen
        .into_iter()
        .map(|zeile| schrift.zeile(ui, zeile, platz))
        .collect();
    let hoehe: f32 = saetze.iter().map(|satz| satz.size().y).sum();
    let mut oben = lage.center().y - hoehe / 2.0;
    for satz in saetze {
        let ecke = pos2(lage.center().x - satz.size().x / 2.0, oben);
        oben += satz.size().y;
        schrift.malen(ui, maler, ecke, satz);
    }
    melden(ui.ctx(), || {
        let merkmal = Merkmal {
            grund,
            ..Merkmal::neu(teil, lage).ecken(9.0)
        };
        schrift.nennen(merkmal, text)
    });
    if stand.tastatur {
        fokusring(ui, lage, 9.0, 0.0);
    }
    antwort.clicked() && !an
}

/// Der Ort gilt für alle Fotos im selben Ordner.
fn ort(ui: &mut Ui, blatt: &mut Blatt<'_>, foto: &FotoId) {
    let Some(ordner) = ordner(blatt.z, foto) else {
        return;
    };
    grund(ui, "tfe ofe");
    let innen = ui.max_rect().shrink(8.0);
    let zeile = innen.with_max_y(innen.top() + 38.0);
    verlauf_beginnen(ui.ctx(), ORT);
    let mut text = ordner.ort.clone();
    let feld = Textfeld::neu(ORT, "Ort", &mut text)
        .ohne_beschriftung()
        .leer("Zum Beispiel: Ostsee")
        .hoehe(38.0)
        .innen(10.0)
        .hoechstens(ORT_LAENGE);
    if hier(ui, zeile, true, |ui| ui.add(feld)).changed() {
        blatt.befehl(Befehl::OrtSetzen {
            ordner: ordner.pfad.clone(),
            ort: text,
        });
    }

    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(GRUND / 1.2, Schnitt::Normal, farben.leise);
    let satz = format!("Gilt für alle Fotos im Ordner „{}“.", ordner.name());
    let unten = Rect::from_min_max(
        pos2(innen.left() + 4.0, zeile.bottom() + LUECKE),
        pos2(innen.right() - 4.0, ui.max_rect().bottom()),
    );
    let zeilen = schrift.zeilen(ui, &satz, unten.width(), 2);
    let gekuerzt = zeilen.elided;
    let kasten = Rect::from_min_size(unten.min, zeilen.size()).with_max_x(unten.right());
    schrift.malen(ui, ui.painter(), unten.min, zeilen);
    melden(ui.ctx(), || {
        // Die Vorlage zählt den Rand links und rechts mit
        schrift.nennen(Merkmal::neu("text", kasten.expand2(vec2(4.0, 0.0))), &satz)
    });
    let lesen = ui.interact(unten, id(ORT).with("satz"), Sense::hover());
    lesen.widget_info(|| WidgetInfo::labeled(Role::Label, true, &satz));
    mit_hinweis(lesen, gekuerzt, &satz, None);
}

/// Die Notiz gehört nur zu diesem Foto.
fn notiz(ui: &mut Ui, blatt: &mut Blatt<'_>, foto: &FotoId) {
    let Some(auswahl) = blatt.z.aktiv() else {
        return;
    };
    verlauf_beginnen(ui.ctx(), NOTIZ);
    let mut text = blatt.z.bearbeitung(auswahl, foto).notiz;
    let feld = Textfeld::mehrzeilig(NOTIZ, "Notiz zu diesem Foto", &mut text)
        .auf(Untergrund::Feld)
        .hoehe(FELD)
        .leer("Notiz nur zu diesem Foto. Enter macht eine neue Zeile.")
        .hoechstens(NOTIZ_LAENGE);
    if ui.add(feld).changed() {
        blatt.befehl(Befehl::NotizSetzen(text));
    }
}
