//! Bereich „Tasten“ (E41): die Übersicht und, nach „Tasten ändern“, zwei Plätze je Handlung.

use egui::{
    Align, Align2, Context, Event, EventFilter, Id, Key, Layout, PointerButton, Rect, Response,
    Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo, accesskit::Live, pos2, vec2,
};
use kern::{befehl::Befehl, einstellungen::Einstellungen};

use crate::{
    Aussehen,
    ansicht::Blatt,
    kennung::kennung,
    schrift::{GRUND, NEBEN, Schnitt},
    symbole::Symbol,
    tasten::{Aktion, Kuerzel},
    teile::{self, Art, Knopf, Menuepunkt, Schrift, Tastengroesse, menue, taste_in, tastenbreite},
};

/// Spalte der Bedienteile und Abstand zum Text davor
pub(in crate::ansicht) const SPALTE: f32 = 296.0;
const LUFT: f32 = 24.0;
/// Zwischen den beiden Plätzen einer Handlung
const ZWISCHEN: f32 = 8.0;

/// Die Übersicht wie in der Vorlage. Der Rest steht unter „Tasten ändern“.
const UEBERSICHT: [(&str, &[Aktion]); 19] = {
    use Aktion as A;
    [
        ("Ja", &[A::Ja]),
        ("Nein", &[A::Nein]),
        ("Rückgängig", &[A::Rueckgaengig]),
        ("Vollansicht", &[A::Vollansicht]),
        ("Drehen", &[A::DrehenRechts]),
        ("Nach links drehen", &[A::DrehenLinks]),
        ("Quer oder Hochkant", &[A::Lage]),
        ("Ganzes Foto", &[A::Ganz]),
        ("Zuschnitt", &[A::Zuschnitt]),
        ("Horizont zeichnen", &[A::HorizontZeichnen]),
        ("Anpassen", &[A::Anpassen]),
        ("Vorher oder Nachher", &[A::Vorher]),
        ("Text", &[A::Text]),
        ("Datum, Ort, Notiz", &[A::Datum, A::Ort, A::Notiz]),
        ("Automatisch verbessern", &[A::Automatisch]),
        ("Zurücksetzen", &[A::Zuruecksetzen]),
        ("Vorschauleiste", &[A::Vorschauleiste]),
        ("Ähnliche vergleichen", &[A::Aehnliche]),
        ("Auswahl ansehen", &[A::Ansehen]),
    ]
};

/// Alle Handlungen zum Ändern, nach Themen.
const GRUPPEN: [(&str, &[Aktion]); 5] = {
    use Aktion as A;
    [
        (
            "Aussuchen",
            &[
                A::Ja,
                A::Nein,
                A::Rueckgaengig,
                A::Vollansicht,
                A::DrehenRechts,
                A::DrehenLinks,
                A::Lage,
                A::Ganz,
                A::Vorschauleiste,
                A::Aehnliche,
                A::Ansehen,
            ],
        ),
        (
            "Zuschneiden",
            &[
                A::Zuschnitt,
                A::HorizontZeichnen,
                A::HorizontFinden,
                A::Groesser,
                A::Kleiner,
                A::Hilfslinien,
                A::HilfslinienDrehen,
            ],
        ),
        (
            "Anpassen",
            &[A::Anpassen, A::Vorher, A::Automatisch, A::Zuruecksetzen],
        ),
        ("Text", &[A::Text, A::Datum, A::Ort, A::Notiz]),
        (
            "Programm",
            &[
                A::Tasten,
                A::Einstellungen,
                A::Vollbild,
                A::SchriftGroesser,
                A::SchriftKleiner,
                A::SchriftNormal,
            ],
        ),
    ]
};

/// Was sich die Seite merkt, solange sie zu sehen ist.
#[derive(Clone, Debug, Default)]
struct Stand {
    /// Wann sie zuletzt gezeichnet wurde. War sie weg, beginnt sie wieder mit der Übersicht.
    bild: u64,
    /// Sie verblasst gerade, weil die Einstellungen zugehen.
    zu: bool,
    aendern: bool,
    /// eben erst umgeschaltet
    frisch: bool,
    /// Dieser Platz wartet auf eine Taste.
    wartet: Option<(Aktion, usize)>,
    /// Was es zu einer Handlung zu sagen gibt.
    sagt: Option<(Aktion, String)>,
}

impl Stand {
    fn platz() -> Id {
        Id::unique("einstellungen::tasten")
    }

    fn holen(ui: &Ui) -> Self {
        let bild = ui.ctx().cumulative_pass_nr();
        let stand: Self = ui.data(|d| d.get_temp(Self::platz())).unwrap_or_default();
        let zu = !ui.is_enabled();
        // Wer sie gleich wieder öffnet, während sie noch verblasst, beginnt auch neu
        let zu_sehen = stand.bild + 1 >= bild && (zu || !stand.zu);
        Self {
            bild,
            zu,
            ..if zu_sehen { stand } else { Self::default() }
        }
    }

    fn umschalten(&mut self, ctx: &Context, aendern: bool) {
        *self = Self {
            bild: self.bild,
            aendern,
            frisch: true,
            ..Self::default()
        };
        // Der gedrückte Knopf verschwindet, die Tastatur macht beim neuen weiter
        let teil = if aendern { ZUR_UEBERSICHT } else { AENDERN };
        ctx.memory_mut(|m| m.request_focus(teile::id(teil)));
        ctx.request_repaint();
    }

    fn warten(&mut self, ctx: &Context, aktion: Aktion, platz: usize) {
        self.wartet = Some((aktion, platz));
        self.sagt = None;
        ctx.memory_mut(|m| m.request_focus(teile::id(&feldname(aktion, platz))));
        ctx.request_repaint();
    }
}

const AENDERN: &str = "tastenaendern";
const ZUR_UEBERSICHT: &str = "tastenuebersicht";

fn feldname(aktion: Aktion, platz: usize) -> String {
    format!("tas:{}:{}", aktion.schluessel(), platz + 1)
}

/// Platz: rechts neben der Navigation, rollt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let mut stand = Stand::holen(ui);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    if stand.aendern {
        aendern(ui, blatt, &mut stand);
    } else {
        uebersicht(ui, &blatt.z.einstellungen, &mut stand);
    }
    ctx.data_mut(|d| d.insert_temp(Stand::platz(), stand));
}

fn uebersicht(ui: &mut Ui, einstellungen: &Einstellungen, stand: &mut Stand) {
    const HOCH: f32 = 38.0;
    const NEBENEINANDER: f32 = 40.0;
    let spalte = (ui.available_width() - NEBENEINANDER) / 2.0;
    for paar in UEBERSICHT.chunks(2) {
        let (_, reihe) = ui.allocate_space(vec2(ui.available_width(), HOCH));
        for (nr, (titel, aktionen)) in paar.iter().enumerate() {
            let links = reihe.left() + nr as f32 * (spalte + NEBENEINANDER);
            let lage = Rect::from_min_size(pos2(links, reihe.top()), vec2(spalte, HOCH));
            eintrag(ui, lage, titel, aktionen, einstellungen);
        }
        ui.add_space(4.0);
    }
    ui.add_space(8.0);
    zeile(ui, "Eigene Tasten", Schnitt::Halbfett, None, 62.0, |ui| {
        let knopf = Knopf::neu(AENDERN, "Tasten ändern").art(Art::Normal);
        if ui.add(knopf.breite(SPALTE)).clicked() {
            stand.umschalten(ui.ctx(), true);
        }
    });
}

/// Eine Handlung mit ihren Tasten. Passen nicht alle hin, stehen sie im Hinweis.
fn eintrag(ui: &Ui, lage: Rect, titel: &str, aktionen: &[Aktion], einstellungen: &Einstellungen) {
    const ENGE: f32 = 4.0;
    let farben = Aussehen::von(ui.ctx()).farben;
    let maler = ui.painter();
    let schrift = Schrift::neu(GRUND, Schnitt::Normal, farben.text);
    schrift.schreiben(ui, maler, lage, Align::Min, titel);

    let tasten = |aktion: Aktion| {
        // Strg+Z gilt immer. Es steht hier nur, wenn es sonst keine Taste gibt
        let eigene = aktion.aenderbare(einstellungen);
        if eigene.is_empty() {
            aktion.tasten(einstellungen)
        } else {
            eigene
        }
    };
    let gruppen: Vec<Vec<String>> = match aktionen {
        [eine] => tasten(*eine).into_iter().map(Kuerzel::einzeln).collect(),
        // Mehrere Handlungen in einer Zeile: von jeder die erste, der Reihe nach
        mehrere => mehrere
            .iter()
            .map(|a| tasten(*a).first().map_or(vec!["–".into()], |t| t.einzeln()))
            .collect(),
    };
    let gross = Tastengroesse::Gross;
    let breite = |gruppe: &Vec<String>| -> f32 {
        let weit = gruppe.iter().map(|w| tastenbreite(ui, w, gross) + ENGE);
        weit.sum()
    };
    let frei = lage.width() - schrift.breite(ui, titel) - 12.0;
    let ganz: f32 = gruppen.iter().map(breite).sum();
    let mut gezeigt = Vec::new();
    if ganz - ENGE <= frei {
        gezeigt = gruppen.concat();
    } else {
        let mut rest = frei - tastenbreite(ui, "…", gross);
        for gruppe in &gruppen {
            rest -= breite(gruppe);
            if rest < 0.0 {
                break;
            }
            gezeigt.extend(gruppe.iter().cloned());
        }
        gezeigt.push("…".into());
    }
    if gezeigt.is_empty() {
        gezeigt.push("–".into());
    }
    let mut rechts = lage.right();
    for wort in gezeigt.iter().rev() {
        let ort = pos2(rechts, lage.center().y);
        let taste = taste_in(
            ui,
            maler,
            ort,
            Align2::RIGHT_CENTER,
            wort,
            gross,
            farben.text,
        );
        rechts = taste.left() - ENGE;
    }

    let alle: Vec<String> = aktionen
        .iter()
        .map(|aktion| {
            let tasten: Vec<_> = tasten(*aktion).into_iter().map(Kuerzel::text).collect();
            let tasten = match tasten.as_slice() {
                [] => "keine Taste".to_owned(),
                tasten => tasten.join(" oder "),
            };
            format!("{}: {tasten}", aktion.name())
        })
        .collect();
    let alle = alle.join(", ");
    let teil = format!("tas:{}", aktionen[0].schluessel());
    let antwort = ui.interact(lage, teile::id(&teil), Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, &alle));
    kennung(ui.ctx(), &antwort, &teil, &alle);
    if ganz - ENGE > frei {
        antwort.on_hover_text(alle);
    }
}

/// Eine Zeile der Einstellungen: links der Text, rechts die Bedienteile in ihrer festen Spalte.
/// `klein` steht unter dem Text.
pub(in crate::ansicht) fn zeile(
    ui: &mut Ui,
    titel: &str,
    schnitt: Schnitt,
    klein: Option<&str>,
    hoehe: f32,
    inhalt: impl FnOnce(&mut Ui),
) -> Rect {
    zeile_mit(ui, titel, schnitt, klein, false, hoehe, inhalt)
}

/// `meldet`: Was klein darunter steht, wird vorgelesen, sobald es sich ändert.
fn zeile_mit(
    ui: &mut Ui,
    titel: &str,
    schnitt: Schnitt,
    klein: Option<&str>,
    meldet: bool,
    hoehe: f32,
    inhalt: impl FnOnce(&mut Ui),
) -> Rect {
    let farben = Aussehen::von(ui.ctx()).farben;
    let breite = ui.available_width();
    let links = breite - SPALTE - LUFT;
    let gross = Schrift::neu(GRUND, schnitt, farben.text);
    let leise = Schrift::neu(NEBEN, Schnitt::Normal, farben.leise).zeile_hoch(1.4);
    let oben = gross.zeile(ui, titel, links);
    let unten = klein.map(|k| (k, leise.zeilen(ui, k, links, 5)));
    // Ungerundet, damit sich über viele Zeilen nichts verschiebt
    let titelhoehe = GRUND * 1.45;
    let zeilen = unten.as_ref().map_or(0, |(_, u)| u.rows.len());
    let text = titelhoehe + zeilen as f32 * NEBEN * 1.4;
    let (_, lage) = ui.allocate_space(vec2(breite, hoehe.max(text + 8.0)));

    let maler = ui.painter();
    let mut ecke = pos2(lage.left(), lage.center().y - text / 2.0);
    if !meldet {
        let satz = klein.map_or(titel.to_owned(), |klein| format!("{titel}. {klein}"));
        let kasten = Rect::from_min_size(ecke, vec2(links, text));
        let id = Id::unique("einstellungen::zeile").with(titel);
        let antwort = ui.interact(kasten, id, Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, &satz));
    }
    gross.setzen(ui, maler, ecke, oben, titel);
    ecke.y += titelhoehe;
    if let Some((text, satz)) = unten {
        let kasten = Rect::from_min_size(ecke, satz.size());
        leise.setzen(ui, maler, ecke, satz, text);
        if meldet {
            let id = Id::unique("tasten::sagt").with(titel);
            let antwort = ui.interact(kasten, id, Sense::hover());
            antwort.widget_info(|| WidgetInfo::labeled(Role::Status, true, text));
            ui.ctx()
                .accesskit_node_builder(id, |knoten| knoten.set_live(Live::Polite));
        }
    }

    let rechts = lage.with_min_x(lage.right() - SPALTE);
    let platz = UiBuilder::new()
        .max_rect(rechts)
        .layout(Layout::left_to_right(Align::Center));
    let mut kind = ui.new_child(platz);
    kind.spacing_mut().item_spacing.x = ZWISCHEN;
    inhalt(&mut kind);
    lage
}

fn aendern(ui: &mut Ui, blatt: &mut Blatt<'_>, stand: &mut Stand) {
    let einstellungen = &blatt.z.einstellungen;
    let mut neu = None;
    if let Some((aktion, platz)) = stand.wartet {
        if ui.is_enabled() {
            let mut geaendert = einstellungen.clone();
            if aufnehmen(ui, stand, aktion, platz, &mut geaendert) {
                neu = Some(geaendert);
            }
        } else {
            stand.wartet = None;
        }
    }

    let hilfe = "Klick auf ein Feld und drück die neue Taste. Esc bricht ab, ein Rechtsklick kann \
                 das Feld leeren.";
    let halb = (SPALTE - ZWISCHEN) / 2.0;
    let schnitt = Schnitt::Halbfett;
    let kopf = zeile(ui, "Eigene Tasten", schnitt, Some(hilfe), 62.0, |ui| {
        let eigene = !einstellungen.tasten.is_empty();
        let standard = Knopf::neu("tastenstandard", "Standard").art(Art::Normal);
        let standard = standard
            .breite(halb)
            .vorlesen("Alle Tasten wieder wie am Anfang")
            .hinweis("Alle Tasten wieder wie am Anfang");
        if ui.add_enabled(eigene, standard).clicked() {
            let mut geaendert = einstellungen.clone();
            geaendert.tasten.clear();
            neu = Some(geaendert);
            (stand.wartet, stand.sagt) = (None, None);
        }
        let zurueck = Knopf::neu(ZUR_UEBERSICHT, "Zur Übersicht").art(Art::Normal);
        if ui.add(zurueck.breite(halb)).clicked() {
            stand.umschalten(ui.ctx(), false);
        }
    });
    if std::mem::take(&mut stand.frisch) && stand.aendern {
        ui.scroll_to_rect(kopf, Some(Align::Min));
    }

    let farben = Aussehen::von(ui.ctx()).farben;
    for (titel, aktionen) in GRUPPEN {
        ui.add_space(18.0);
        let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 20.0));
        let schrift = Schrift::neu(NEBEN, Schnitt::Halbfett, farben.akz);
        schrift.schreiben(ui, ui.painter(), lage, Align::Min, titel);
        let id = Id::unique("tasten::gruppe").with(titel);
        let antwort = ui.interact(lage, id, Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(Role::Heading, true, titel));
        for aktion in aktionen {
            let sagt = stand.sagt.clone().filter(|(a, _)| a == aktion);
            let sagt = sagt.as_ref().map(|(_, text)| text.as_str());
            let name = aktion.name();
            zeile_mit(ui, name, Schnitt::Normal, sagt, true, 48.0, |ui| {
                for platz in 0..2 {
                    if let Some(leerer) = feld(ui, *aktion, platz, einstellungen, stand) {
                        neu = Some(leerer);
                    }
                }
            });
        }
    }
    ui.add_space(18.0);
    let fest = "Esc schließt, Enter bestätigt, Tab geht weiter, Strg+Z nimmt zurück. Diese Tasten \
                bleiben immer so.";
    zeile(ui, "Fest vergeben", schnitt, Some(fest), 62.0, |_| {});

    if let Some(neu) = neu {
        blatt.befehl(Befehl::EinstellungenSetzen(Box::new(neu)));
    }
}

/// Einer der beiden Plätze. Zurück kommen neue Einstellungen, wenn er geleert wurde.
fn feld(
    ui: &mut Ui,
    aktion: Aktion,
    platz: usize,
    einstellungen: &Einstellungen,
    stand: &mut Stand,
) -> Option<Einstellungen> {
    let breite = (SPALTE - ZWISCHEN) / 2.0;
    let teil = feldname(aktion, platz);
    let handlung = aktion.name();
    if platz >= aktion.plaetze() {
        let immer = "Strg+Z nimmt immer zurück";
        let name = format!("{handlung}: {immer}");
        let knopf = Knopf::neu(&teil, "Strg+Z").art(Art::Normal).breite(breite);
        ui.add_enabled(false, knopf.vorlesen(&name))
            .on_disabled_hover_text(immer);
        return None;
    }
    let tasten = aktion.aenderbare(einstellungen);
    let taste = tasten.get(platz).map(|t| t.text());
    let wartet = stand.wartet == Some((aktion, platz));
    let nummer = if platz == 0 { "erste" } else { "zweite" };
    let (text, art, name) = match &taste {
        _ if wartet => (
            "Taste drücken …",
            Art::Haupt,
            format!("{handlung}: Drück die neue Taste, Esc bricht ab"),
        ),
        Some(taste) => (
            taste.as_str(),
            Art::Normal,
            format!("{handlung}, {nummer} Taste: {taste}"),
        ),
        None => (
            "Frei",
            Art::Still,
            format!("{handlung}, {nummer} Taste: frei"),
        ),
    };
    let knopf = Knopf::neu(&teil, text).art(art).breite(breite);
    let antwort = ui.add(knopf.vorlesen(&name));

    // Ist der erste Platz noch frei, kommt die Taste dorthin
    let hierher = platz.min(tasten.len());
    if wartet {
        halten(ui, &antwort);
        let daneben = antwort.clicked_elsewhere()
            || ui.input(|i| i.pointer.button_clicked(PointerButton::Secondary));
        if antwort.clicked() || daneben {
            stand.wartet = None;
        }
    } else if antwort.clicked() {
        stand.warten(ui.ctx(), aktion, hierher);
    }
    if menue::gerufen(ui, &antwort) {
        menue::oeffnen(ui, &antwort);
    }
    let punkte = [
        Menuepunkt::neu("tas:neu", Symbol::Tasten, "Neue Taste drücken"),
        Menuepunkt::neu("tas:weg", Symbol::Entfernen, "Taste entfernen").gesperrt(taste.is_none()),
    ];
    match menue::zeigen(ui, &antwort, &punkte)? {
        0 => stand.warten(ui.ctx(), aktion, hierher),
        _ => {
            let mut geaendert = einstellungen.clone();
            aktion.entfernen(platz, &mut geaendert);
            stand.sagt = None;
            return Some(geaendert);
        }
    }
    None
}

/// Solange ein Platz wartet, gehören ihm alle Tasten, auch Tab, Pfeile und Esc.
fn halten(ui: &Ui, antwort: &Response) {
    let alle = EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    };
    ui.memory_mut(|m| {
        if !m.has_focus(antwort.id) {
            m.request_focus(antwort.id);
        }
        m.set_focus_lock_filter(antwort.id, alle);
    });
}

/// Was beim Warten gedrückt wurde.
#[derive(Debug, PartialEq)]
enum Druck {
    Abbrechen,
    Taste(Kuerzel),
    GehtNicht(String),
}

/// Vergibt die gedrückte Taste. `true`, wenn sich die Einstellungen geändert haben.
fn aufnehmen(
    ui: &Ui,
    stand: &mut Stand,
    aktion: Aktion,
    platz: usize,
    einstellungen: &mut Einstellungen,
) -> bool {
    // Nichts davon soll noch anderswo wirken
    let ereignisse = ui.input_mut(|i| {
        let (nehmen, lassen) = std::mem::take(&mut i.events)
            .into_iter()
            .partition(|e| ist_taste(e) || *e == Event::WindowFocused(false));
        i.events = lassen;
        nehmen
    });
    match gedrueckt(&ereignisse) {
        None => false,
        Some(Druck::Abbrechen) => {
            stand.wartet = None;
            false
        }
        Some(Druck::GehtNicht(text)) => {
            stand.sagt = Some((aktion, text));
            false
        }
        Some(Druck::Taste(taste)) => {
            let getauscht = aktion.vergeben(platz, taste, einstellungen);
            stand.wartet = None;
            stand.sagt = getauscht.map(|g| {
                let bei = g.bei.name();
                let bleibt = g.bei.im_satz(einstellungen);
                let dort = match (g.dafuer, bleibt) {
                    (Some(dafuer), _) => format!("Dort gilt jetzt {}.", dafuer.text()),
                    (None, Some(bleibt)) => format!("Dort bleibt {bleibt}."),
                    (None, None) => "Dort ist jetzt keine Taste mehr.".to_owned(),
                };
                (aktion, format!("{} war bei „{bei}“. {dort}", taste.text()))
            });
            true
        }
    }
}

fn ist_taste(ereignis: &Event) -> bool {
    matches!(
        ereignis,
        Event::Key { pressed: true, .. }
            | Event::Text(_)
            | Event::Copy
            | Event::Cut
            | Event::Paste(_)
    )
}

fn gedrueckt(ereignisse: &[Event]) -> Option<Druck> {
    const ANDERE: &str = "Nimm eine andere Taste.";
    for (nr, ereignis) in ereignisse.iter().enumerate() {
        let (taste, zusatz) = match ereignis {
            Event::WindowFocused(false) => return Some(Druck::Abbrechen),
            // So kommen Strg+C, Strg+X und Strg+V an
            Event::Copy | Event::Cut | Event::Paste(_) => {
                let text = format!("Kopieren und Einfügen bleiben, wie sie sind. {ANDERE}");
                return Some(Druck::GehtNicht(text));
            }
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if !nur_zusatz(*key) => (*key, *modifiers),
            _ => continue,
        };
        if taste == Key::Escape {
            return Some(Druck::Abbrechen);
        }
        let unbekannt = || {
            Some(Druck::GehtNicht(format!(
                "Diese Taste geht hier nicht. {ANDERE}"
            )))
        };
        let Some(kuerzel) = Kuerzel::gedrueckt(taste, zusatz) else {
            return unbekannt();
        };
        if kuerzel.fest() {
            let text = format!("{} ist fest vergeben. {ANDERE}", kuerzel.text());
            return Some(Druck::GehtNicht(text));
        }
        // Für Ö oder ß hat egui keine Taste und nennt die, die auf einer englischen Tastatur dort
        // liegt. Erst das Zeichen dazu verrät es.
        if let Some(Event::Text(zeichen)) = ereignisse.get(nr + 1)
            && Key::from_name(zeichen) != Some(taste)
        {
            let text = format!("„{}“ geht hier nicht. {ANDERE}", zeichen.to_uppercase());
            return Some(Druck::GehtNicht(text));
        }
        return if kuerzel.benannt() {
            Some(Druck::Taste(kuerzel))
        } else {
            unbekannt()
        };
    }
    None
}

/// Umschalt, Strg und Alt zählen erst mit der Taste dazu.
const fn nur_zusatz(taste: Key) -> bool {
    matches!(
        taste,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
            | Key::CapsLock
            | Key::NumLock
            | Key::ScrollLock
            | Key::Fn
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Modifiers;

    fn taste(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn text(zeichen: &str) -> Event {
        Event::Text(zeichen.into())
    }

    #[test]
    fn echte_tasten_werden_erkannt() {
        let strg = Modifiers::COMMAND | Modifiers::CTRL;
        for (ereignisse, soll) in [
            (vec![taste(Key::K, Modifiers::NONE), text("k")], "K"),
            (
                vec![
                    taste(Key::ShiftLeft, Modifiers::SHIFT),
                    taste(Key::K, Modifiers::SHIFT),
                    text("K"),
                ],
                "Umschalt+K",
            ),
            (
                vec![taste(Key::ControlLeft, strg), taste(Key::K, strg)],
                "Strg+K",
            ),
            (
                vec![taste(Key::Space, Modifiers::NONE), text(" ")],
                "Leertaste",
            ),
            (vec![taste(Key::Minus, Modifiers::NONE), text("-")], "−"),
            (vec![taste(Key::Equals, Modifiers::SHIFT), text("=")], "="),
            (vec![taste(Key::F5, Modifiers::NONE)], "F5"),
        ] {
            let Some(Druck::Taste(ist)) = gedrueckt(&ereignisse) else {
                panic!("{soll}: {:?}", gedrueckt(&ereignisse));
            };
            assert_eq!(ist.text(), soll);
            assert_eq!(Kuerzel::lesen(soll), Some(ist));
        }
        assert_eq!(gedrueckt(&[taste(Key::ControlLeft, strg)]), None);
    }

    #[test]
    fn was_nicht_geht_wird_gesagt() {
        let geht_nicht = |ereignisse: &[Event]| match gedrueckt(ereignisse) {
            Some(Druck::GehtNicht(text)) => text,
            sonst => panic!("{ereignisse:?}: {sonst:?}"),
        };
        // „Ö“ kommt als Semikolon an, „ß“ als Minus
        for (key, zeichen) in [(Key::Semicolon, "ö"), (Key::Num3, "§")] {
            let satz = geht_nicht(&[taste(key, Modifiers::NONE), text(zeichen)]);
            assert!(satz.contains(&zeichen.to_uppercase()), "{satz}");
        }
        geht_nicht(&[taste(Key::Q, Modifiers::ALT | Modifiers::CTRL), text("@")]);
        geht_nicht(&[taste(Key::AudioVolumeUp, Modifiers::NONE)]);
        geht_nicht(&[Event::Copy]);
        for key in [Key::Enter, Key::Tab] {
            let satz = geht_nicht(&[taste(key, Modifiers::NONE)]);
            assert!(satz.contains("fest vergeben"), "{satz}");
        }
        assert_eq!(
            gedrueckt(&[taste(Key::Escape, Modifiers::NONE)]),
            Some(Druck::Abbrechen)
        );
    }

    /// Jede Handlung lässt sich ändern, keine steht zweimal da.
    #[test]
    fn alle_handlungen_stehen_zum_aendern_da() {
        let da: Vec<Aktion> = GRUPPEN
            .iter()
            .flat_map(|(_, a)| a.iter().copied())
            .collect();
        assert_eq!(da.len(), Aktion::ALLE.len());
        assert!(Aktion::ALLE.iter().all(|a| da.contains(a)));
    }
}
