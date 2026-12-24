//! Leiste für den Zuschnitt: Format, Zoom oder Rand, Winkel, Hilfslinien (C29).

use egui::{
    Align, Frame, Id, Margin, Rect, Response, Role, ScrollArea, Sense, Ui, UiBuilder, WidgetInfo,
    pos2, scroll_area::ScrollBarVisibility, style::ScrollAnimation, vec2,
};
use kern::{
    auswahl::{Bearbeitung, FotoId, Hilfslinie, Lage, LinienArt, Rand, Schriftart},
    befehl::Befehl,
    einstellungen::{Einstellungen, FORMATE},
    rahmen::verhaeltnis_text,
    zuschnitt::form_lesen,
};

use super::karte;
use crate::{
    Aussehen,
    ansicht::Blatt,
    aufklapp::Aufklappfeld,
    farben::{durchsichtig, rund},
    schrift::{GRUND, Schnitt},
    symbole::{Symbol, symbol},
    tasten::Aktion,
    teile::{
        self, Art, Bild, Einheit, Eintrag, Knopf, Menuepunkt, Regler, Reglerart, Schrift, Stand,
        Teil, Textfeld, Umschaltung, Untergrund, feld::alles_markieren, fokusring, liste, menue,
        taster_mit,
    },
};

/// Rand um den Inhalt
const RAND: [f32; 2] = [12.0, 10.0];
/// Höhe einer Zeile, darin stehen die Knöpfe mittig
const ZEILE: f32 = 44.0;
const KNOPF: f32 = 40.0;
/// Zwischen den Zeilen und zwischen den Spalten der zweiten
const LUFT: f32 = 10.0;
/// Zwischen den Gruppen der ersten Zeile
const GRUPPE: f32 = 8.0;
/// Zwischen den Formaten und um den Doppelpunkt
const ENG: f32 = 6.0;
/// Feld für eine Zahl
const ZAHL: f32 = 52.0;
/// Schmaler passt „Begradigen“ nicht mehr neben seinen Wert.
const REGLER: f32 = 136.0;
/// Womit „Eigenes“ beginnt
const EIGENES: [f32; 2] = [7.0, 5.0];
/// So nah an 0° rastet „Begradigen“ beim Ziehen ein.
const EINRASTEN: f32 = 0.4;

/// Platz: im Werkzeugfeld der unteren Leiste.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some((auswahl, foto)) = z.aktiv().zip(z.aktuell()) else {
        return;
    };
    let b = z.bearbeitung(auswahl, foto);
    let innen = ui.max_rect().shrink2(RAND.into());
    let zeile = |nr: f32| {
        let oben = innen.top() + nr * (ZEILE + LUFT);
        Rect::from_min_size(pos2(innen.left(), oben), vec2(innen.width(), ZEILE))
    };
    let rahmen = &auswahl.rahmen;
    let rahmen = verhaeltnis_text(rahmen.breite, rahmen.hoehe);
    formate(ui, zeile(0.0), blatt, foto, &b, &rahmen);
    werte(ui, zeile(1.0), blatt, &b);
}

/// Ein eigener Bereich für ein Bauteil, senkrecht in der Mitte der Zeile.
fn bei(ui: &mut Ui, zeile: Rect, links: f32, breite: f32, hoehe: f32) -> Ui {
    let ecke = pos2(links, zeile.center().y - hoehe / 2.0);
    let lage = Rect::from_min_size(ecke, vec2(breite, hoehe));
    ui.new_child(UiBuilder::new().max_rect(lage))
}

// ---------- Formate ----------

/// Was die Zeile mit den Formaten zwischen zwei Bildern behält.
#[derive(Clone, Default)]
struct Merk {
    /// Zuletzt gezeichnet, danach war das Werkzeug zu
    durchlauf: u64,
    /// Felder für ein eigenes Format, bei diesem Foto aufgeklappt
    offen: Option<FotoId>,
    /// seit diesem Bild
    seit: u64,
    /// Breite und Höhe, wie sie getippt sind
    texte: [String; 2],
    /// Wozu die Texte gehören. Ändert es sich anderswo, folgen sie
    zu: Option<(FotoId, [f32; 2], bool)>,
    tippt: bool,
    /// Gerade aufgeklappt, das erste Feld ist noch nicht markiert
    neu: bool,
    /// Dieses Format ist zuletzt ins Bild gerollt
    gezeigt: Option<String>,
}

fn gemerkt() -> Id {
    Id::unique("zuschnitt::formate")
}

/// Längere Seite zuerst. Welche es wird, entscheidet Quer oder Hoch.
fn quer([b, h]: [f32; 2]) -> [f32; 2] {
    [b.max(h), b.min(h)]
}

/// Dreht ein Format so, wie es gerade gilt.
fn gedreht(form: [f32; 2], hoch: bool) -> [f32; 2] {
    let [lang, kurz] = quer(form);
    if hoch { [kurz, lang] } else { [lang, kurz] }
}

fn zahl(wert: f32) -> String {
    wert.to_string().replace('.', ",")
}

fn ist_bekannt(form: [f32; 2], einstellungen: &Einstellungen) -> bool {
    let mut alle = FORMATE.iter().chain(&einstellungen.formate);
    alle.any(|f| quer(*f) == quer(form))
}

/// Quer oder Hoch, die Formate zum Rollen und rechts „Eigenes“.
fn formate(
    ui: &mut Ui,
    zeile: Rect,
    blatt: &mut Blatt<'_>,
    foto: &FotoId,
    b: &Bearbeitung,
    rahmen: &str,
) {
    let ctx = ui.ctx().clone();
    let einstellungen = &blatt.z.einstellungen;
    let mut merk: Merk = ctx
        .data_mut(|d| d.remove_temp(gemerkt()))
        .unwrap_or_default();
    let durchlauf = ctx.cumulative_pass_nr();
    if merk.durchlauf + 1 < durchlauf {
        merk = Merk::default();
    }
    let erstes = merk.durchlauf == 0;
    merk.durchlauf = durchlauf;
    // Der Befehl zum Öffnen wirkt erst im nächsten Bild
    let weg = b.form.is_none() && merk.seit < ctx.cumulative_frame_nr();
    if weg || merk.offen.as_ref() != Some(foto) {
        merk.offen = None;
    }

    let teile = [
        Teil::text("Quer").mit_bild(Bild::KleineForm(16.0, 10.0, 17.0)),
        Teil::text("Hoch")
            .wert("Hochkant")
            .mit_bild(Bild::KleineForm(10.0, 16.0, 17.0)),
    ];
    let gewaehlt = match b.lage {
        Lage::Quer => 0,
        Lage::Hochkant => 1,
        // Dann ist keins von beiden gewählt
        Lage::Ganz => usize::MAX,
    };
    let richtung = Umschaltung::neu("richt", &teile, gewaehlt)
        .auf(Untergrund::Feld)
        .innen(12.0)
        .gemeldet_als("seg richt");
    let breite = richtung.bedarf(ui);
    let neu = richtung.zeige(&mut bei(ui, zeile, zeile.left(), breite, KNOPF));
    if let Some(nr) = neu {
        blatt.befehl(Befehl::LageSetzen([Lage::Quer, Lage::Hochkant][nr]));
    }

    let fremd = b.form.is_some_and(|f| !ist_bekannt(f, einstellungen));
    let felder = fremd || merk.offen.is_some();
    let neues = Knopf::neu("efneu", "Eigenes")
        .art(Art::Feld)
        .auf(Untergrund::Feld)
        .symbol(Symbol::Plus)
        .vorlesen("Eigenes Format");
    let merken = Knopf::neu("efmerk", "Merken")
        .art(Art::Normal)
        .auf(Untergrund::Feld)
        .vorlesen("Format merken");
    let punkte = Schrift::neu(GRUND, Schnitt::Halbfett, Aussehen::von(&ctx).farben.text);
    let rechts = if felder {
        2.0 * ZAHL + punkte.breite(ui, ":") + 3.0 * ENG + merken.bedarf(ui)
    } else {
        neues.bedarf(ui)
    };
    let rechts = zeile.right() - rechts;
    let reihe = Rect::from_x_y_ranges(
        zeile.left() + breite + GRUPPE..=rechts - GRUPPE,
        zeile.y_range(),
    );
    if reihe.width() > 0.0 && reihe_zum_rollen(ui, reihe, blatt, b, rahmen, &mut merk, erstes) {
        merk.offen = None;
    }

    if felder {
        eigenes(
            ui,
            zeile,
            rechts,
            blatt,
            (foto, b),
            &mut merk,
            punkte,
            merken,
        );
    } else {
        merk.tippt = false;
        let breite = zeile.right() - rechts;
        let knopf = bei(ui, zeile, rechts, breite, KNOPF).add(neues);
        if knopf.clicked() {
            let form = gedreht(EIGENES, b.lage == Lage::Hochkant);
            merk.texte = form.map(zahl);
            merk.zu = Some((foto.clone(), form, b.lage == Lage::Hochkant));
            merk.offen = Some(foto.clone());
            merk.seit = ctx.cumulative_frame_nr();
            merk.neu = true;
            blatt.befehl(Befehl::FormSetzen(Some(form)));
            ctx.memory_mut(|m| m.request_focus(teile::id("efb")));
        }
    }
    ctx.data_mut(|d| d.insert_temp(gemerkt(), merk));
}

/// Rahmen, Ganz, die festen und die eigenen Formate. Sagt, ob eins gewählt wurde.
fn reihe_zum_rollen(
    ui: &mut Ui,
    lage: Rect,
    blatt: &mut Blatt<'_>,
    b: &Bearbeitung,
    rahmen: &str,
    merk: &mut Merk,
    erstes: bool,
) -> bool {
    let z = blatt.z;
    let eigene = &z.einstellungen.formate;
    let hoch = b.lage == Lage::Hochkant;
    let ganz = b.lage == Lage::Ganz;
    let mut befehle = Vec::new();
    let mut kind = bei(ui, lage, lage.left(), lage.width(), KNOPF);
    // Das Mausrad rollt die Reihe auch ohne Umschalttaste
    kind.style_mut().always_scroll_the_only_direction = true;
    // In der Vorlage ist sie am Rand gerade abgeschnitten
    kind.spacing_mut().scroll.fade.strength = 0.0;
    ScrollArea::horizontal()
        .id_salt("formate")
        .auto_shrink(false)
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
        .show(&mut kind, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = ENG;
                let mut knopf = |ui: &mut Ui, teil: &str, text: &str, bild, an, hinweis| {
                    let name = format!("Format {text}");
                    let knopf = Knopf::neu(teil, text)
                        .art(Art::Feld)
                        .auf(Untergrund::Feld)
                        .innen(9.0)
                        .bild(bild)
                        .an(an)
                        .schmale_ziffern()
                        .vorlesen(&name);
                    let knopf = match hinweis {
                        Some(hinweis) => knopf.hinweis(hinweis),
                        None => knopf,
                    };
                    // Der Platz ist nicht begrenzt, die Reihe rollt
                    let breite = knopf.bedarf(ui);
                    let antwort = ui.add(knopf.breite(breite));
                    if an && merk.gezeigt.as_deref() != Some(teil) {
                        merk.gezeigt = Some(teil.to_owned());
                        if erstes {
                            antwort.scroll_to_me_animation(None, ScrollAnimation::none());
                        } else {
                            antwort.scroll_to_me(None);
                        }
                    }
                    antwort
                };
                let text = format!("Rahmen {rahmen}");
                let hinweis = Some("Passt genau auf deinen Bilderrahmen");
                let an = !ganz && b.form.is_none();
                let bild = Bild::Symbol(Symbol::Rahmen);
                if knopf(ui, "form:rahmen", &text, bild, an, hinweis).clicked() {
                    befehle.push(Befehl::FormSetzen(None));
                }
                let hinweis = Some("Nichts abschneiden");
                let bild = Bild::Symbol(Symbol::Bild);
                if knopf(ui, "form:ganz", "Ganz", bild, ganz, hinweis).clicked() {
                    befehle.push(Befehl::LageSetzen(Lage::Ganz));
                }
                for (nr, form) in FORMATE.iter().chain(eigene).enumerate() {
                    let [breite, hoehe] = gedreht(*form, hoch);
                    let text = format!("{}:{}", zahl(breite), zahl(hoehe));
                    let teil = format!("form:{}:{}", form[0], form[1]);
                    let bild = Bild::KleineForm(breite, hoehe, 18.0);
                    let an = !ganz && b.form.is_some_and(|f| quer(f) == quer(*form));
                    let nr = nr.checked_sub(FORMATE.len());
                    let hinweis = nr.map(|_| "Mit Rechtsklick entfernst du es.");
                    let antwort = knopf(ui, &teil, &text, bild, an, hinweis);
                    if antwort.clicked() {
                        befehle.push(Befehl::FormSetzen(Some(*form)));
                    }
                    if let Some(nr) = nr {
                        if menue::gerufen(ui, &antwort) {
                            menue::oeffnen(ui, &antwort);
                        }
                        let weg = Menuepunkt::neu("form-weg", Symbol::Minus, "Entfernen");
                        if menue::zeigen(ui, &antwort, &[weg]).is_some() {
                            befehle.push(Befehl::FormEntfernen(nr));
                        }
                    }
                }
            });
        });
    let gewaehlt = befehle
        .iter()
        .any(|b| !matches!(b, Befehl::FormEntfernen(_)));
    for befehl in befehle {
        blatt.befehl(befehl);
    }
    gewaehlt
}

/// Zwei Felder und „Merken“. Was nicht geht, bleibt im Feld stehen und ändert nichts.
#[expect(clippy::too_many_arguments, reason = "alles aus einer Zeile")]
fn eigenes(
    ui: &mut Ui,
    zeile: Rect,
    mut x: f32,
    blatt: &mut Blatt<'_>,
    (foto, b): (&FotoId, &Bearbeitung),
    merk: &mut Merk,
    punkte: Schrift,
    merken: Knopf<'_>,
) {
    let hoch = b.lage == Lage::Hochkant;
    if let Some(form) = b.form.filter(|_| !merk.tippt) {
        let zu = Some((foto.clone(), form, hoch));
        if merk.zu != zu {
            merk.texte = gedreht(form, hoch).map(zahl);
            merk.zu = zu;
        }
    }
    let mut geaendert = false;
    for (nr, (teil, name)) in [("efb", "Breite"), ("efh", "Höhe")].into_iter().enumerate() {
        if nr == 1 {
            let breite = punkte.breite(ui, ":");
            let kasten = Rect::from_x_y_ranges(x..=x + breite, zeile.y_range());
            punkte.schreiben(ui, ui.painter(), kasten, Align::Min, ":");
            x += breite + ENG;
        }
        let text = &mut merk.texte[nr];
        let feld = Textfeld::neu(teil, name, text)
            .ohne_beschriftung()
            .auf(Untergrund::Feld)
            .hoehe(KNOPF)
            .innen(6.0)
            .mittig()
            .hoechstens(5);
        let antwort = bei(ui, zeile, x, ZAHL, KNOPF).add(feld);
        // Beim Aufklappen ist es schon gewählt, bevor es zum ersten Mal da ist
        let aufgeklappt = nr == 0 && std::mem::take(&mut merk.neu);
        if antwort.gained_focus() || aufgeklappt {
            alles_markieren(ui, antwort.id, text);
        }
        geaendert |= antwort.changed();
        x += ZAHL + ENG;
    }
    let [breite, hoehe] = &merk.texte;
    let form = form_lesen(&format!("{breite}:{hoehe}"));
    if let Some(form) = form.filter(|_| geaendert) {
        // Solange getippt wird, bleiben die Felder da, auch wenn es das Format schon gibt
        merk.offen = Some(foto.clone());
        merk.seit = ui.ctx().cumulative_frame_nr();
        merk.zu = Some((foto.clone(), form, hoch));
        blatt.befehl(Befehl::FormSetzen(Some(form)));
    }

    let gedrueckt = bei(ui, zeile, x, zeile.right() - x, KNOPF).add(merken);
    // Ein Format mit den Seiten 0 lehnt kern ab und sagt, was geht
    let abgelehnt = [0.0; 2];
    let tippt = ui.memory(|m| ["efb", "efh"].iter().any(|t| m.has_focus(teile::id(t))));
    if gedrueckt.clicked() {
        if let Some(form) = form {
            merk.offen = None;
            blatt.befehl(Befehl::FormSetzen(Some(form)));
        }
        blatt.befehl(Befehl::FormMerken(quer(form.unwrap_or(abgelehnt))));
    } else if merk.tippt && !tippt && form.is_none() && !gedrueckt.is_pointer_button_down_on() {
        blatt.befehl(Befehl::FormSetzen(Some(abgelehnt)));
    }
    merk.tippt = tippt;
}

// ---------- Zoom, Rand, Winkel, Hilfslinien ----------

fn werte(ui: &mut Ui, zeile: Rect, blatt: &mut Blatt<'_>, b: &Bearbeitung) {
    let ctx = ui.ctx().clone();
    let z = blatt.z;
    let hinweis = |aktion: Aktion, text: &str| match aktion.hinweis(&z.einstellungen) {
        Some(taste) => format!("{text} ({taste})"),
        None => text.to_owned(),
    };

    let mehr: LinienArt = match b.hilfslinie.art {
        LinienArt::Aus | LinienArt::Drittel => ctx
            .data(|d| d.get_temp(weitere()))
            .unwrap_or(LinienArt::Raster),
        art => art,
    };
    ctx.data_mut(|d| d.insert_temp(weitere(), mehr));
    let linien = [LinienArt::Aus, LinienArt::Drittel, mehr];
    let teile = linien.map(|art| Teil::text(linienname(art)));
    let [aus, drittel, weitere] = teile;
    let teile = [aus, drittel, weitere.rechts_frei(PFEIL)];
    let gewaehlt = linien.iter().position(|a| *a == b.hilfslinie.art);
    let umschaltung = Umschaltung::neu("linie", &teile, gewaehlt.unwrap_or_default());
    let umschaltung = umschaltung.auf(Untergrund::Feld);
    let linien_breite = umschaltung.bedarf(ui);

    // Wird es eng, fehlt am Horizont zuerst die Taste, dann der Text
    let horizont_hinweis = hinweis(
        Aktion::HorizontZeichnen,
        "Zieh eine Linie entlang des Horizonts",
    );
    let taste = Aktion::HorizontZeichnen.hinweis(&z.einstellungen);
    let text = "Horizont zeichnen";
    let regler = |knopf: f32| {
        let rest = zeile.width() - 5.0 * LUFT - 2.0 * KNOPF - linien_breite - knopf;
        (rest / 2.0).max(0.0)
    };
    let horizont = |text, taste| {
        let knopf = horizontknopf(&horizont_hinweis, z.horizont, text, taste);
        let breite = knopf.bedarf(ui);
        (knopf, breite)
    };
    let moeglich = [(text, taste.as_deref()), (text, None), ("", None)];
    let passend = moeglich
        .into_iter()
        .find(|(text, taste)| regler(horizont(text, *taste).1) >= REGLER);
    let (text, taste) = passend.unwrap_or(("", None));
    let (horizont, horizont_breite) = horizont(text, taste);
    let regler = regler(horizont_breite);

    let mut x = zeile.left();
    if b.lage == Lage::Ganz {
        rand(
            ui,
            Rect::from_x_y_ranges(x..=x + regler, zeile.y_range()),
            blatt,
            b,
        );
    } else {
        let mut zoom = b.zoom;
        let r = Regler::neu("z", "Zoom", &mut zoom, 1.0..=8.0)
            .schritt(0.1)
            .einheit(Einheit::Mal)
            .ausgang(1.0)
            .art(Reglerart::Leiste);
        if bei(ui, zeile, x, regler, ZEILE).add(r).changed() {
            karte::folgen(&ctx);
            blatt.befehl(Befehl::ZoomSetzen(zoom));
        }
    }
    x += regler + LUFT;
    let mut grad = b.begradigen;
    let r = Regler::neu("fein", "Begradigen", &mut grad, -45.0..=45.0)
        .schritt(0.1)
        .einheit(Einheit::Grad)
        .einrasten(EINRASTEN)
        .art(Reglerart::Leiste);
    if bei(ui, zeile, x, regler, ZEILE).add(r).changed() {
        karte::folgen(&ctx);
        blatt.befehl(Befehl::BegradigenSetzen(grad));
    }
    x += regler + LUFT;
    let knopf = bei(ui, zeile, x, horizont_breite, KNOPF).add(horizont);
    if knopf.clicked() {
        blatt.befehl(Befehl::HorizontZeichnen(!z.horizont));
    }
    x += horizont_breite + LUFT;

    let nur_symbol = |ui: &mut Ui, x, teil, zeichen, name: &str| {
        let knopf = Knopf::neu(teil, "")
            .art(Art::Feld)
            .auf(Untergrund::Feld)
            .symbol(zeichen)
            .hinweis(name)
            .vorlesen(name);
        bei(ui, zeile, x, KNOPF, KNOPF).add(knopf)
    };
    let name = hinweis(Aktion::HorizontFinden, "Horizont von allein ausrichten");
    if nur_symbol(ui, x, "autoh", Symbol::Zauberstab, &name).clicked() {
        blatt.befehl(Befehl::HorizontFinden);
    }
    x += KNOPF + LUFT;

    let lage = Rect::from_x_y_ranges(x..=x + linien_breite, zeile.y_range());
    let neu = umschaltung.zeige(&mut bei(ui, zeile, x, linien_breite, KNOPF));
    if let Some(nr) = neu {
        linie_setzen(blatt, b, linien[nr]);
    }
    weitere_linien(ui, lage, blatt, b, mehr);
    x += linien_breite + LUFT;

    let name = hinweis(Aktion::Zuruecksetzen, "Zurücksetzen");
    if nur_symbol(ui, x, "zurueck", Symbol::Zuruecksetzen, &name).clicked() {
        blatt.befehl(Befehl::Zuruecksetzen);
    }
}

fn horizontknopf<'a>(
    hinweis: &'a str,
    an: bool,
    text: &'a str,
    taste: Option<&'a str>,
) -> Knopf<'a> {
    let knopf = Knopf::neu("horiz", text)
        .art(Art::Feld)
        .auf(Untergrund::Feld)
        .symbol(Symbol::Linie)
        .an(an)
        .hinweis(hinweis)
        .vorlesen("Horizont zeichnen");
    match taste {
        Some(taste) => knopf.taste(taste),
        None => knopf,
    }
}

/// So weit rückt der Name für den kleinen Pfeil nach links.
const PFEIL: f32 = 8.0;

/// Die Art, die zuletzt im letzten Feld der Umschaltung stand.
fn weitere() -> Id {
    Id::unique("zuschnitt::weitere")
}

fn linienname(art: LinienArt) -> &'static str {
    match art {
        LinienArt::Aus => "Aus",
        LinienArt::Drittel => "Drittel",
        LinienArt::Raster => "Raster",
        LinienArt::GoldenerSchnitt => "Goldener Schnitt",
        LinienArt::Diagonale => "Diagonale",
        LinienArt::Dreieck => "Dreieck",
        LinienArt::Spirale => "Spirale",
    }
}

fn linie_setzen(blatt: &mut Blatt<'_>, b: &Bearbeitung, art: LinienArt) {
    let drehung = b.hilfslinie.drehung;
    blatt.befehl(Befehl::HilfslinieSetzen(Hilfslinie { art, drehung }));
}

/// Oberkante der Leiste. Darüber öffnet sich, was hier aufklappt.
fn oberkante(ui: &Ui) -> f32 {
    ui.max_rect().top() - 8.0
}

/// Der kleine Pfeil am letzten Feld und die Liste, die er öffnet. Sie bleibt nach einer Wahl
/// offen, damit sich die Linien vergleichen und drehen lassen.
fn weitere_linien(
    ui: &mut Ui,
    umschaltung: Rect,
    blatt: &mut Blatt<'_>,
    b: &Bearbeitung,
    mehr: LinienArt,
) {
    let ctx = ui.ctx().clone();
    let farben = Aussehen::von(&ctx).farben;
    let mitte = umschaltung.center().y;
    let lage = Rect::from_x_y_ranges(
        umschaltung.right() - 21.0..=umschaltung.right() - 3.0,
        mitte - 17.0..=mitte + 17.0,
    );
    let teil = "linie-mehr";
    let mut info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Weitere Hilfslinien");
    info.current_text_value = Some(linienname(mehr).to_owned());
    let pfeil = taster_mit(ui, teile::id(teil), teil, lage, Sense::click(), info)
        .on_hover_text("Weitere Hilfslinien");
    let stand = Stand::von(&ctx, &pfeil);
    let maler = ui.painter();
    if stand.ueberfahren || Aufklappfeld::ist_offen(&pfeil) {
        let ueber = durchsichtig(farben.text, 0.08);
        maler.rect_filled(lage.shrink2(vec2(1.0, 6.0)), rund(6.0), ueber);
    }
    // Die Vorlage kennt den Pfeil noch nicht, deshalb wird er nicht gemeldet
    let ort = pos2(lage.right() - 7.0, mitte);
    symbol(maler, ort, 9.0, Symbol::Aufklappen, false, 0.0, farben.text);
    if stand.tastatur {
        fokusring(ui, lage, 9.0, 0.0);
    }

    const ARTEN: [(LinienArt, &str); 5] = [
        (LinienArt::Raster, "linie-art:Raster"),
        (LinienArt::GoldenerSchnitt, "linie-art:Goldener Schnitt"),
        (LinienArt::Diagonale, "linie-art:Diagonale"),
        (LinienArt::Dreieck, "linie-art:Dreieck"),
        (LinienArt::Spirale, "linie-art:Spirale"),
    ];
    let taste = Aktion::HilfslinienDrehen.hinweis(&blatt.z.einstellungen);
    let dreht = matches!(b.hilfslinie.art, LinienArt::Dreieck | LinienArt::Spirale);
    let erklaerung = match taste {
        _ if !dreht => "Nur bei Dreieck und Spirale".to_owned(),
        Some(taste) => format!("Andere Lage, auch mit {taste}"),
        None => "Andere Lage".to_owned(),
    };
    Aufklappfeld::neu(&pfeil)
        .breite(230.0)
        .innen(8.0)
        .abstand(2.0)
        .am_rand(false, oberkante(ui))
        .zeige(ui, |ui| {
            let mut zeilen = Vec::new();
            for (art, teil) in ARTEN {
                let eintrag = Eintrag {
                    teil,
                    text: linienname(art),
                    erklaerung: None,
                };
                let zeile = liste::zeile(ui, &eintrag, art == b.hilfslinie.art, Schriftart::Klar);
                if zeile.clicked() && art != b.hilfslinie.art {
                    linie_setzen(blatt, b, art);
                }
                zeilen.push(zeile);
            }
            let drehen = Menuepunkt::neu("linie-drehen", Symbol::Drehen, "Drehen")
                .erklaerung(&erklaerung)
                .gesperrt(!dreht);
            let zeile = ui
                .add_enabled_ui(dreht, |ui| menue::zeile(ui, pfeil.id, &drehen))
                .inner;
            if zeile.clicked() {
                blatt.befehl(Befehl::HilfslinieDrehen);
            }
            if dreht {
                zeilen.push(zeile);
            }
            let beginn = ARTEN.iter().position(|(art, _)| *art == mehr);
            menue::zeilentasten(ui, &zeilen, beginn.unwrap_or_default());
        });
}

/// Was bei „Ganz“ um das Foto liegt. Steht dort, wo sonst der Zoom ist.
fn rand(ui: &mut Ui, lage: Rect, blatt: &mut Blatt<'_>, b: &Bearbeitung) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
    let name = schrift.breite(ui, "Rand");
    schrift.schreiben(ui, ui.painter(), lage, Align::Min, "Rand");

    let vorgabe = blatt.z.einstellungen.rand;
    let staerke = match (b.rand, vorgabe) {
        (Rand::Unscharf(staerke), _) | (_, Rand::Unscharf(staerke)) => staerke,
        _ => match Rand::default() {
            Rand::Unscharf(staerke) => staerke,
            _ => 0,
        },
    };
    let arten = [
        (Rand::Unscharf(staerke), "rand:unscharf", "Unscharf"),
        (Rand::Fotofarbe, "rand:fotofarbe", "Fotofarbe"),
        (Rand::Schwarz, "rand:schwarz", "Schwarz"),
        (Rand::Weiss, "rand:weiss", "Weiß"),
    ];
    let gewaehlt = arten.iter().position(|(art, ..)| *art == b.rand);
    let gewaehlt = gewaehlt.unwrap_or_default();
    let links = lage.left() + name + LUFT;
    let mut platz = bei(ui, lage, links, lage.right() - links, 36.0);
    let feld = liste::feld(
        &mut platz,
        "rand",
        "Rand",
        arten[gewaehlt].2,
        false,
        false,
        Schriftart::Klar,
    );
    Aufklappfeld::neu(&feld)
        .breite(250.0)
        .innen(8.0)
        .abstand(2.0)
        .am_rand(true, oberkante(ui))
        .zeige(ui, |ui| {
            let mut zeilen: Vec<Response> = Vec::new();
            for (nr, (art, teil, text)) in arten.into_iter().enumerate() {
                let eintrag = Eintrag {
                    teil,
                    text,
                    erklaerung: None,
                };
                let zeile = liste::zeile(ui, &eintrag, nr == gewaehlt, Schriftart::Klar);
                if zeile.clicked() && nr != gewaehlt {
                    blatt.befehl(Befehl::RandSetzen(art));
                }
                zeilen.push(zeile);
            }
            if let Rand::Unscharf(staerke) = b.rand {
                let mut wert = f32::from(staerke);
                let regler = Regler::neu("randst", "Stärke", &mut wert, 0.0..=100.0)
                    .einheit(Einheit::Prozent)
                    .ausgang(40.0);
                let rahmen = Frame::NONE.inner_margin(Margin::symmetric(12, 4));
                let regler = rahmen.show(ui, |ui| ui.add(regler)).inner;
                if regler.changed() {
                    blatt.befehl(Befehl::RandSetzen(Rand::Unscharf(wert as u8)));
                }
                zeilen.push(regler);
            }
            let gilt = vorgabe == b.rand;
            let knopf = Knopf::neu("randneu", "Für alle neuen nehmen")
                .art(Art::Normal)
                .breite(ui.available_width());
            let knopf = ui.add_enabled(!gilt, knopf);
            if knopf.clicked() {
                blatt.befehl(Befehl::RandFuerNeue(b.rand));
            }
            if !gilt {
                zeilen.push(knopf);
            }
            // Wer die Stärke eintippt, bleibt im Feld
            if !ui.memory(|m| m.has_focus(teile::id("randst:wert"))) {
                menue::zeilentasten(ui, &zeilen, gewaehlt);
            }
        });
}
