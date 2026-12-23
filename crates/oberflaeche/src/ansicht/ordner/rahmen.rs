//! Reiter „Rahmen“ (B22): Quer oder hoch, Bilderrahmen, eigene Maße, volle Auflösung.

use egui::{
    Align, Color32, Context, Id, Rect, Response, Role, Sense, TextEdit, Ui, UiBuilder, WidgetInfo,
    pos2,
    style::ScrollAnimation,
    text::{CCursor, CCursorRange},
    vec2,
};
use kern::{
    auswahl::{Auswahl, RAHMEN, Rahmen, Sammeln},
    befehl::Befehl,
    rahmen::verhaeltnis_text,
};

use super::karte::{
    GRUPPE, LUECKE, auf_karte, feld_vergessen, klapp, ueberschrift, verlauf_beginnen,
};
use crate::{
    Aussehen,
    ansicht::Blatt,
    farben::rund,
    kennung::{Merkmal, kennung, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{
        self, Art, Auswahlkarte, Bild, Knopf, Schalter, Schrift, Stand, Textfeld, fokusring,
        gefaerbt, mit_hinweis, taster_mit,
    },
};

/// Kleinste und größte Seite eines Rahmens in Pixeln
const KLEINSTE: u32 = 100;
const GROESSTE: u32 = 20_000;
/// Höhe eines Rahmens in der Liste
const HOEHE: f32 = 56.0;

/// Platz: im Innern der Karte.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    vorgemerktes_waehlen(ui, auswahl);
    ueberschrift(ui, "Welche Fotos willst du sammeln?");
    sammeln(ui, auswahl.sammeln, blatt);
    ui.add_space(GRUPPE);

    ueberschrift(ui, "Bilderrahmen");
    let eigener = rahmenliste(ui, auswahl, blatt);
    let offen = klapp(ui, "rahmen", eigener, |ui| eigene_masse(ui, auswahl, blatt));
    heranrollen(ui, offen);
    ui.add_space(GRUPPE);

    let mut voll = auswahl.volle_aufloesung;
    if ui
        .add(Schalter::neu(
            "pvoll",
            "Volle Auflösung behalten",
            &mut voll,
        ))
        .changed()
    {
        blatt.befehl(Befehl::VolleAufloesung(voll));
    }
}

/// Teilt den Platz in Spalten mit Lücken dazwischen.
fn spalten<const N: usize>(ui: &mut Ui, hoehe: f32) -> [Rect; N] {
    let (_, reihe) = ui.allocate_space(vec2(ui.available_width(), hoehe));
    let breite = (reihe.width() - LUECKE * (N as f32 - 1.0)) / N as f32;
    std::array::from_fn(|i| {
        let links = reihe.left() + i as f32 * (breite + LUECKE);
        Rect::from_min_size(pos2(links, reihe.top()), vec2(breite, hoehe))
    })
}

fn an(ui: &mut Ui, lage: Rect, teil: impl egui::Widget) -> Response {
    ui.new_child(UiBuilder::new().max_rect(lage)).add(teil)
}

fn sammeln(ui: &mut Ui, jetzt: Sammeln, blatt: &mut Blatt<'_>) {
    let arten = [
        (Sammeln::Beides, "psamm:beides", "Beide", None),
        (Sammeln::Quer, "psamm:quer", "Nur quer", Some((3.0, 2.0))),
        (
            Sammeln::Hochkant,
            "psamm:hoch",
            "Nur hochkant",
            Some((2.0, 3.0)),
        ),
    ];
    let farben = Aussehen::von(ui.ctx()).farben;
    for (lage, (art, teil, text, form)) in spalten::<3>(ui, 78.0).into_iter().zip(arten) {
        let gewaehlt = art == jetzt;
        let mut karte = Auswahlkarte::neu(teil, text).an(gewaehlt).hochkant();
        if form.is_none() {
            karte = karte.bild(Bild::BeideFormen(22.0));
        }
        let antwort = an(ui, lage, karte);
        if let Some((b, h)) = form {
            // Eine einzelne Form steht mittig über dem Namen. Die Karte setzt ihr Bild nach unten.
            let farbe = if gewaehlt { farben.aufaw } else { farben.text };
            let unten = lage.bottom() - 10.0 - 18.2 - 8.0;
            let mitte = pos2(lage.center().x, (lage.top() + 12.0 + unten) / 2.0);
            auf_karte(ui, &antwort, |ui| {
                Bild::Form(b, h, 26.0).zeichnen(ui, ui.painter(), mitte, 0.0, farbe);
            });
        }
        if antwort.clicked() && !gewaehlt {
            blatt.befehl(Befehl::SammelnSetzen(art));
        }
    }
}

/// Beendet die Eingabe eigener Maße und verwirft alles, was dazu getippt wurde, samt Strg+Z.
/// Danach gehören die Felder zu einem anderen Rahmen oder einer anderen Auswahl.
pub(super) fn vergessen(ctx: &Context) {
    for teil in ["rbr", "rho", "rna"] {
        feld_vergessen(ctx, teil);
    }
    ctx.data_mut(|d| {
        d.remove::<bool>(eingabe());
        d.remove::<String>(neuer_name());
        d.remove::<bool>(rollt());
        d.remove::<(u64, &'static str)>(vorgemerkt());
    });
}

/// Ob gerade eigene Maße eingegeben werden. Dann bleiben die Felder offen, auch wenn die Maße
/// zwischendurch zu einem Rahmen aus der Liste passen.
fn eingabe() -> Id {
    Id::unique("ordner::rahmen::eigene")
}

fn wird_eingegeben(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp(eingabe())).unwrap_or(false)
}

fn eingabe_beginnen(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(eingabe(), true));
}

fn neuer_name() -> Id {
    Id::unique("ordner::rahmen::name")
}

/// Die fünf festen Rahmen, die gemerkten und „Eigener“. Sagt, ob „Eigener“ gewählt ist.
fn rahmenliste(ui: &mut Ui, auswahl: &Auswahl, blatt: &mut Blatt<'_>) -> bool {
    let gemerkte = &blatt.z.einstellungen.rahmen;
    let feste = RAHMEN.map(|(name, b, h)| Rahmen::neu(name, b, h));
    let alle: Vec<&Rahmen> = feste.iter().chain(gemerkte).collect();
    let jetzt = &auswahl.rahmen;
    let gewaehlt = if wird_eingegeben(ui) {
        None
    } else {
        let passt = |r: &&Rahmen| (r.breite, r.hoehe) == (jetzt.breite, jetzt.hoehe);
        alle.iter().position(passt)
    };
    let mut eigener = gewaehlt.is_none();

    let reihen = (alle.len() + 1).div_ceil(2);
    let mut plaetze = Vec::with_capacity(2 * reihen);
    for reihe in 0..reihen {
        if reihe > 0 {
            ui.add_space(LUECKE);
        }
        plaetze.extend(spalten::<2>(ui, HOEHE));
    }
    for (nr, (rahmen, lage)) in alle.iter().zip(&plaetze).enumerate() {
        let hier = gewaehlt == Some(nr);
        let gemerkt = nr.checked_sub(feste.len());
        if rahmenkarte(ui, *lage, nr, rahmen, hier, gemerkt.is_some()).clicked() {
            vergessen(ui.ctx());
            eigener = false;
            if !hier {
                blatt.befehl(Befehl::RahmenSetzen((*rahmen).clone()));
            }
        }
        if let Some(stelle) = gemerkt {
            let antwort = entfernen(ui, *lage, nr, &rahmen.name);
            if antwort.clicked() {
                if antwort.has_focus() {
                    danach_waehlen(ui, "rfneu");
                }
                blatt.befehl(Befehl::RahmenEntfernen(stelle));
            }
        }
    }
    if let Some(lage) = plaetze.get(alle.len()) {
        let karte = Auswahlkarte::neu("rfneu", "Eigener")
            .erklaerung("Maße eingeben")
            .bild(Bild::Symbol(Symbol::Plus))
            .an(eigener);
        if an(ui, *lage, karte).clicked() {
            eingabe_beginnen(ui);
            eigener = true;
            danach_waehlen(ui, "rbr");
            ui.data_mut(|d| d.insert_temp(rollt(), true));
        }
    }
    eigener
}

fn rahmenkarte(
    ui: &mut Ui,
    lage: Rect,
    nr: usize,
    rahmen: &Rahmen,
    gewaehlt: bool,
    gemerkt: bool,
) -> Response {
    let teil = format!("prf:{nr}");
    let masse = format!("{} × {}", rahmen.breite, rahmen.hoehe);
    // Neben dem Kreuz zum Entfernen bleibt weniger Platz für den Namen
    let kurz = if gemerkt {
        gekuerzt(ui, &rahmen.name, lage.width() - 52.0 - 32.0)
    } else {
        rahmen.name.clone()
    };
    let form = Bild::Form(rahmen.breite as f32, rahmen.hoehe as f32, 28.0);
    let karte = Auswahlkarte::neu(&teil, &kurz)
        .erklaerung(&masse)
        .bild(form)
        .bildplatz(28.0)
        .an(gewaehlt);
    let antwort = an(ui, lage, karte);
    if kurz == rahmen.name {
        return antwort;
    }
    kennung(ui.ctx(), &antwort, &teil, &rahmen.name);
    mit_hinweis(antwort, true, &rahmen.name, None)
}

/// So viel vom Namen, wie in `breite` passt.
fn gekuerzt(ui: &Ui, name: &str, breite: f32) -> String {
    let schrift = Schrift::neu(GRUND, Schnitt::Halbfett, Color32::BLACK);
    let mut kurz = name.to_owned();
    let mut rest = name.to_owned();
    while schrift.breite(ui, &kurz) > breite && rest.pop().is_some() {
        kurz = format!("{}…", rest.trim_end());
    }
    kurz
}

/// Kreuz oben rechts auf einem gemerkten Rahmen.
fn entfernen(ui: &Ui, karte: Rect, nr: usize, name: &str) -> Response {
    let farben = Aussehen::von(ui.ctx()).farben;
    let ecke = pos2(karte.right() - 4.0 - 28.0, karte.top() + 4.0);
    let lage = Rect::from_min_size(ecke, vec2(28.0, 28.0));
    let teil = format!("rfweg:{nr}");
    let name = format!("{name} entfernen");
    let info = WidgetInfo::labeled(Role::Button, ui.is_enabled(), &name);
    let antwort = taster_mit(ui, teile::id(&teil), &teil, lage, Sense::click(), info);
    melden(ui.ctx(), || Merkmal::neu(&teil, lage).ecken(9.0));
    let stand = Stand::von(ui.ctx(), &antwort);
    let (grund, farbe) = if stand.ueberfahren {
        (farben.rw, farben.aufrw)
    } else {
        (Color32::TRANSPARENT, farben.text)
    };
    let maler = ui.painter();
    maler.rect_filled(lage, rund(9.0), gefaerbt(ui.ctx(), antwort.id, grund));
    Bild::Symbol(Symbol::Kreuz).zeichnen(ui, maler, lage.center(), 12.0, farbe);
    if stand.tastatur {
        fokusring(ui, lage, 9.0, 0.0);
    }
    mit_hinweis(antwort, false, "", Some(&name))
}

fn vorgemerkt() -> Id {
    Id::unique("ordner::rahmen::fokus")
}

/// Wählt ein Bauteil im nächsten Bild. Sofort ginge es schief: Der Klick gälte für das neue als
/// Klick daneben, und Enter drückte es gleich mit.
fn danach_waehlen(ui: &Ui, teil: &'static str) {
    let jetzt = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(vorgemerkt(), (jetzt, teil)));
    ui.ctx().request_repaint();
}

fn vorgemerktes_waehlen(ui: &Ui, auswahl: &Auswahl) {
    let wunsch: Option<(u64, &'static str)> = ui.data(|d| d.get_temp(vorgemerkt()));
    let Some((bild, teil)) = wunsch else {
        return;
    };
    if bild == ui.ctx().cumulative_pass_nr() {
        return;
    }
    ui.data_mut(|d| d.remove::<(u64, &'static str)>(vorgemerkt()));
    let ziel = teile::id(teil);
    ui.memory_mut(|m| m.request_focus(ziel));
    if teil == "rbr" {
        alles_markieren(ui, ziel, &auswahl.rahmen.breite.to_string());
    }
}

fn alles_markieren(ui: &Ui, feld: Id, text: &str) {
    let mut stand = TextEdit::load_state(ui.ctx(), feld).unwrap_or_default();
    let alles = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
    stand.cursor.set_char_range(Some(alles));
    TextEdit::store_state(ui.ctx(), feld, stand);
}

fn rollt() -> Id {
    Id::unique("ordner::rahmen::rollt")
}

/// Holt die Felder für eigene Maße ganz ins Bild, sobald sie offen sind.
///
/// Das Ziel muss als letztes gesetzt sein: Ein Feld, das den Fokus bekommt, holt nur sich selbst
/// ins Bild, und ein Mausrad, das noch nachläuft, verwirft jedes Ziel.
fn heranrollen(ui: &Ui, offen: Option<Rect>) {
    let gewuenscht = ui.data(|d| d.get_temp(rollt())).unwrap_or(false);
    if let (true, Some(lage)) = (gewuenscht, offen) {
        let fokus_folgt = ui.data(|d| d.get_temp::<(u64, &'static str)>(vorgemerkt()).is_some());
        if fokus_folgt || ui.input(|i| i.smooth_scroll_delta().y != 0.0) {
            ui.ctx().request_repaint();
            return;
        }
        ui.data_mut(|d| d.remove::<bool>(rollt()));
        let weg = if Aussehen::von(ui.ctx()).takt.steht() {
            ScrollAnimation::none()
        } else {
            ui.style().scroll_animation
        };
        ui.scroll_to_rect_animation(lage, None, weg);
    }
}

/// Breite, Höhe und Name eines eigenen Rahmens.
fn eigene_masse(ui: &mut Ui, auswahl: &Auswahl, blatt: &mut Blatt<'_>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let Rahmen { breite, hoehe, .. } = auswahl.rahmen;
    let mal = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    let mal_breit = mal.breite(ui, "×");
    let feld = (ui.available_width() - 62.0 - mal_breit - 3.0 * LUECKE) / 2.0;
    let (_, zeile) = ui.allocate_space(vec2(ui.available_width(), 67.3));
    let ab = |x: f32, breite: f32| {
        let links = zeile.left() + x;
        zeile.with_min_x(links).with_max_x(links + breite)
    };
    let unten = |lage: Rect| lage.with_min_y(lage.bottom() - 42.0);

    let neue_breite = seite(ui, ab(0.0, feld), "rbr", "Breite", breite);
    let x = feld + LUECKE;
    mal.schreiben(
        ui,
        ui.painter(),
        unten(ab(x, mal_breit)),
        Align::Center,
        "×",
    );
    let x = x + mal_breit + LUECKE;
    let neue_hoehe = seite(ui, ab(x, feld), "rho", "Höhe", hoehe);
    let x = x + feld + LUECKE;
    Schrift::neu(GRUND, Schnitt::Halbfett, farben.text).schreiben(
        ui,
        ui.painter(),
        unten(ab(x, 62.0)),
        Align::Center,
        &verhaeltnis_text(breite, hoehe),
    );
    let tippt = ui.memory(|m| m.has_focus(teile::id("rbr")) || m.has_focus(teile::id("rho")));
    if tippt {
        eingabe_beginnen(ui);
    }
    if neue_breite.is_some() || neue_hoehe.is_some() {
        let neu = (neue_breite.unwrap_or(breite), neue_hoehe.unwrap_or(hoehe));
        if neu != (breite, hoehe) {
            blatt.befehl(Befehl::RahmenSetzen(Rahmen::neu("", neu.0, neu.1)));
        }
    }

    ui.add_space(12.0);
    let (_, zeile) = ui.allocate_space(vec2(ui.available_width(), 67.3));
    let knopf = Schrift::neu(GRUND, Schnitt::Mittel, farben.text).breite(ui, "Merken") + 28.0;
    let links = zeile.with_max_x(zeile.right() - knopf - LUECKE);
    let rechts = unten(zeile.with_min_x(zeile.right() - knopf));
    verlauf_beginnen(ui.ctx(), "rna");
    let mut name: String = ui.data(|d| d.get_temp(neuer_name())).unwrap_or_default();
    let textfeld = Textfeld::neu("rna", "Name", &mut name)
        .hoechstens(24)
        .leer("Zum Beispiel: Rahmen von Oma");
    if an(ui, links, textfeld).changed() {
        ui.data_mut(|d| d.insert_temp(neuer_name(), name.clone()));
    }
    let merken = Knopf::neu("rfsp", "Merken").art(Art::Normal).hoehe(42.0);
    let antwort = an(ui, rechts, merken.breite(knopf));
    if antwort.clicked() {
        vergessen(ui.ctx());
        if antwort.has_focus() {
            // Der Knopf verschwindet gleich
            danach_waehlen(ui, "rfneu");
        }
        let name = name.trim();
        blatt.befehl(Befehl::RahmenMerken(Rahmen::neu(name, breite, hoehe)));
    }
}

/// Feld für eine Seite in Pixeln. Was gilt, wirkt sofort. Solange getippt wird, bleibt stehen, was
/// im Feld steht, auch „19“ oder nichts. Beim Verlassen steht dort wieder der gültige Wert.
fn seite(ui: &mut Ui, lage: Rect, teil: &str, name: &str, wert: u32) -> Option<u32> {
    verlauf_beginnen(ui.ctx(), teil);
    let feld = teile::id(teil);
    let merker = feld.with("getippt");
    // Nur wer tippt, sieht seinen Zwischenstand
    let getippt = ui
        .memory(|m| m.has_focus(feld))
        .then(|| ui.data(|d| d.get_temp::<String>(merker)))
        .flatten();
    let gilt = wert.to_string();
    let mut text = getippt.unwrap_or_else(|| gilt.clone());
    let antwort = an(ui, lage, Textfeld::neu(teil, name, &mut text).hoechstens(5));
    let neu = antwort.changed().then(|| pixel(&text)).flatten();
    // Außerhalb fragen: Beides greift auf denselben Speicher zu
    let tippt = antwort.has_focus();
    if !tippt && text != gilt {
        // Gerade verlassen: Das nächste Bild zeigt, was gilt
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| {
        if tippt {
            d.insert_temp(merker, text);
        } else {
            d.remove::<String>(merker);
        }
    });
    neu
}

/// Eine Seite aus dem Getippten, wenn sie groß genug ist.
fn pixel(text: &str) -> Option<u32> {
    let zahl: u32 = text.trim().parse().ok()?;
    (zahl >= KLEINSTE).then_some(zahl.min(GROESSTE))
}

#[cfg(test)]
mod tests {
    use super::pixel;

    #[test]
    fn nur_brauchbare_seiten_gelten() {
        for (text, seite) in [
            ("1920", Some(1920)),
            (" 800 ", Some(800)),
            ("100", Some(100)),
            ("99", None),
            ("19", None),
            ("", None),
            ("breit", None),
            ("-500", None),
            ("20000", Some(20_000)),
            ("99999", Some(20_000)),
        ] {
            assert_eq!(pixel(text), seite, "{text:?}");
        }
    }
}
