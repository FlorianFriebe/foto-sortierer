//! Zeitraum wählen (B21). Die linke Seite rollt mit der ganzen Karte.

use std::collections::{BTreeSet, HashSet};

use chrono::{Datelike, Months, NaiveDate};
use egui::{
    Align, EventFilter, Id, Key, Modifiers, Rect, Response, Role, ScrollArea, Sense, Ui, UiBuilder,
    WidgetInfo, pos2, scroll_area::ScrollSource, vec2,
};
use kern::{
    auswahl::{Zeitraum, ZeitraumArt},
    befehl::Befehl,
    zeitraum::{MONATE, Monat, Saeule, saeulen},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    aufklapp::Aufklappfeld,
    bewegung::{Uebergang, bewegt},
    farben::{Tiefe, durchsichtig, flaeche, rund},
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::Symbol,
    teile::{self, Art, Auswahlliste, Eintrag, Knopf, Schrift, Stand, Teil, Textfeld, Umschaltung},
};

const ARTEN: [(ZeitraumArt, &str); 5] = [
    (ZeitraumArt::Alle, "Alle"),
    (ZeitraumArt::LetztesJahr, "Letztes Jahr"),
    (ZeitraumArt::Jahr, "Jahr"),
    (ZeitraumArt::Monat, "Monat"),
    (ZeitraumArt::Eigener, "Eigener"),
];
const HISTOGRAMM: f32 = 58.0 + 3.0 + 17.4 + 3.0 + 15.0;
const LUECKE: f32 = 3.0;

/// Platz: links unter den Kacheln, Höhe nach Inhalt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(a) = z.aktiv() else { return };
    let heute = z.jetzt.uhr.date();
    let mut zeit = a.zeitraum;
    // Wie die Ordnerkacheln vor der Einschränkung auf Quer- oder Hochformat zählen.
    let mut gesehen = HashSet::new();
    let tage = a
        .ordner
        .iter()
        .filter(|o| o.gewaehlt)
        .filter_map(|o| z.bestand.get(&o.pfad))
        .flatten()
        .filter(|f| gesehen.insert(&f.id))
        .filter_map(|f| f.tag_fuer_zeitraum());
    let monate = saeulen(tage, &zeit, heute);
    let anzahl = gesehen.len();
    if anzahl == 0 {
        return;
    }
    let ohne = anzahl - monate.iter().map(|m| m.fotos).sum::<usize>();
    let gewaehlt = if zeit.art == ZeitraumArt::Alle {
        anzahl
    } else {
        monate.iter().map(|m| m.gewaehlt).sum()
    };
    let jahre: BTreeSet<_> = monate
        .iter()
        .filter(|m| m.fotos > 0)
        .map(|m| m.monat.jahr)
        .collect();

    let f = Aussehen::von(ui.ctx()).farben;
    let hinweis = ohne > 0 && zeit.art != ZeitraumArt::Alle;
    let rollt = monate.len() as f32 * (20.0 + LUECKE) - LUECKE > ui.available_width() - 40.0;
    let hoehe = 14.0
        + 3.0 * 40.0
        + 12.0
        + if rollt { 12.0 } else { 0.0 }
        + if hinweis { 30.3 } else { 0.0 }
        + if monate.is_empty() {
            20.0
        } else {
            30.0 + HISTOGRAMM
        };
    let (_, karte) = ui.allocate_space(vec2(ui.available_width(), hoehe));
    // Nach der Wahl können die Kacheln darüber eine Zeile höher sein.
    // Erst im nächsten Bild steht fest, wo der untere Rand dann liegt.
    let zeigen = ui.scope_id().with(("zeitraum", &a.id.0));
    if ui.data_mut(|d| d.remove_temp::<bool>(zeigen)).is_some() {
        ui.scroll_to_rect(karte, None);
    }
    if !ui.is_rect_visible(karte) {
        // Die Höhe bleibt beim Rollen erhalten. Tab erreicht den ersten Schalter
        // auch dann, wenn noch die ganze Karte unter dem Fensterrand liegt.
        let anfang = ui.interact(
            karte,
            teile::id("zart:Alle"),
            Sense::focusable_noninteractive(),
        );
        anfang.widget_info(|| WidgetInfo::labeled(Role::Group, true, "Aus welcher Zeit?"));
        if anfang.gained_focus() {
            anfang.scroll_to_me(None);
        }
        return;
    }
    flaeche(ui.painter(), karte, 22.0, f.flaeche, Tiefe::Kante, &f);
    melden(ui.ctx(), || {
        Merkmal::neu("zeit", karte).grund(f.flaeche).ecken(22.0)
    });
    let innen = Rect::from_min_max(karte.min + vec2(20.0, 14.0), karte.max - vec2(20.0, 12.0));
    let mut kind = ui.new_child(UiBuilder::new().max_rect(innen).id_salt(&a.id.0));
    let ui = &mut kind;
    ui.spacing_mut().item_spacing.y = 10.0;
    let breite = innen.width();
    let (_, kopf) = ui.allocate_space(vec2(breite, 40.0));
    Schrift::neu(18.0, Schnitt::Halbfett, f.text)
        .gesperrt(-0.02)
        .schreiben(ui, ui.painter(), kopf, Align::Min, "Aus welcher Zeit?");
    let leise = Schrift::neu(GRUND, Schnitt::Normal, f.leise);
    let zahl = format!("{gewaehlt} von {}", super::fotozahl(anzahl));
    ui.interact(kopf, ui.scope_id().with("zeitkopf"), Sense::hover())
        .widget_info(|| {
            WidgetInfo::labeled(Role::Label, true, format!("Aus welcher Zeit? {zahl}"))
        });
    // Inter hat hier feste Ziffernbreiten, in der Vorlage stehen die Zahlen enger.
    leise
        .gesperrt(-0.035)
        .schreiben(ui, ui.painter(), kopf, Align::Max, &zahl);
    let arten = ARTEN.map(|(_, text)| Teil::text(text));
    let index = ARTEN
        .iter()
        .position(|(art, _)| *art == zeit.art)
        .unwrap_or_default();
    if let Some(i) = Umschaltung::neu("zart", &arten, index)
        .breite(breite)
        .zeige(ui)
    {
        zeit.art = ARTEN[i].0;
        if matches!(zeit.art, ZeitraumArt::Jahr | ZeitraumArt::Monat)
            && !jahre.contains(&zeit.jahr)
            && let Some(jahr) = jahre.last()
        {
            zeit.jahr = *jahr;
        }
    }
    let (_, zeile) = ui.allocate_space(vec2(breite, 40.0));
    match zeit.art {
        ZeitraumArt::Alle | ZeitraumArt::LetztesJahr => {
            leise.schreiben(
                ui,
                ui.painter(),
                zeile,
                Align::Min,
                "Tipp auf einen Monat oder zieh über mehrere.",
            );
        }
        ZeitraumArt::Jahr | ZeitraumArt::Monat => listen(ui, zeile, &mut zeit, jahre),
        ZeitraumArt::Eigener => {
            datum(ui, zeile, &mut zeit, heute, true);
            datum(ui, zeile, &mut zeit, heute, false);
        }
    }
    if hinweis {
        let (_, lage) = ui.allocate_space(vec2(breite, 20.3));
        let text = format!(
            "{} ohne Aufnahmedatum findest du unter „Alle“.",
            super::fotozahl(ohne)
        );
        leise.schreiben(ui, ui.painter(), lage, Align::Min, &text);
        ui.interact(lage, ui.scope_id().with("ohne"), Sense::hover())
            .widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    }
    if !monate.is_empty() {
        histogramm(ui, &monate, &mut zeit, rollt);
    }
    if zeit != a.zeitraum {
        ui.data_mut(|d| d.insert_temp(zeigen, true));
        blatt.befehl(Befehl::ZeitraumSetzen(zeit));
    }
}

fn listen(ui: &mut Ui, zeile: Rect, zeit: &mut Zeitraum, mut jahre: BTreeSet<i32>) {
    let mut links = zeile.min + vec2(0.0, 2.0);
    if zeit.art == ZeitraumArt::Monat {
        let lage = Rect::from_min_size(links, vec2(144.0, 36.0));
        if let Some(i) = liste(
            ui,
            lage,
            "zmon",
            "Monat",
            &MONATE,
            zeit.monat.saturating_sub(1) as usize,
        ) {
            zeit.monat = i as u32 + 1;
        }
        links.x += 152.0;
    }
    // Auch nach einem Ordnerwechsel muss der gerade wirksame Filter erkennbar bleiben.
    jahre.insert(zeit.jahr);
    let index = jahre.range(..zeit.jahr).count();
    let angaben: Vec<_> = jahre.iter().map(i32::to_string).collect();
    let texte: Vec<_> = angaben.iter().map(String::as_str).collect();
    let lage = Rect::from_min_size(links, vec2(104.0, 36.0));
    if let Some(i) = liste(ui, lage, "zjahr", "Jahr", &texte, index)
        && let Some(jahr) = jahre.iter().nth(i)
    {
        zeit.jahr = *jahr;
    }
}

fn liste(
    ui: &mut Ui,
    lage: Rect,
    teil: &str,
    name: &str,
    texte: &[&str],
    index: usize,
) -> Option<usize> {
    let ids: Vec<_> = texte.iter().map(|s| format!("{teil}:{s}")).collect();
    let eintraege: Vec<_> = ids
        .iter()
        .zip(texte)
        .map(|(teil, text)| Eintrag {
            teil,
            text,
            erklaerung: None,
        })
        .collect();
    let mut kind = ui.new_child(UiBuilder::new().max_rect(lage));
    Auswahlliste::neu(teil, name, &eintraege, index)
        .listenbreite(182.0)
        .zeige(&mut kind)
}

fn histogramm(ui: &mut Ui, monate: &[Saeule], zeit: &mut Zeitraum, rollt: bool) {
    let n = monate.len() as f32;
    let schritt = ((ui.available_width() + LUECKE) / n).clamp(20.0 + LUECKE, 72.0 + LUECKE);
    let maximum = monate.iter().map(|m| m.fotos).max().unwrap_or(1).max(1);
    let mut fokus = false;
    let aus = ScrollArea::horizontal()
        .id_salt("monate")
        .animated(false)
        .scroll_source(ScrollSource::SCROLL_BAR | ScrollSource::MOUSE_WHEEL)
        .show_viewport(ui, |ui, sicht| {
            let (_, reihe) = ui.allocate_space(vec2(n * schritt - LUECKE, HISTOGRAMM));
            if rollt {
                ui.set_min_height(HISTOGRAMM + 12.0);
            }
            let lage = |i: usize| {
                Rect::from_min_size(
                    reihe.min + vec2(i as f32 * schritt, 0.0),
                    vec2(schritt - LUECKE, HISTOGRAMM),
                )
            };
            let teil = |i: usize| {
                let m = monate[i].monat;
                format!("monat:{}-{}", m.jahr, m.monat)
            };
            // Ein Nachbar je Seite bleibt für die Pfeiltasten erreichbar.
            let von = (sicht.left() / schritt) as usize;
            let bis = ((sicht.right() / schritt).ceil() as usize + 1).min(monate.len());
            // Die Monatsreihe ist eine Tab-Station. Auch bei Jahrzehnten an Fotos
            // führt ein einziger Tab weiter zu den Reitern.
            let fokus_id = ui.memory(|m| m.focused());
            let tab = fokus_id
                .and_then(|id| (von.saturating_sub(1)..bis).find(|&i| teile::id(&teil(i)) == id))
                .unwrap_or(von);
            let mut knoepfe = Vec::new();
            let mut vorschau = None;
            for (i, &m) in monate
                .iter()
                .enumerate()
                .take(bis)
                .skip(von.saturating_sub(1))
            {
                let name = format!("{}, {}", m.monat.text(), super::fotozahl(m.fotos));
                let info =
                    WidgetInfo::selected(Role::Button, ui.is_enabled(), m.gewaehlt > 0, &name);
                let id = teil(i);
                let knopf = teile::id(&id);
                // Vorleseprogramme können jede Säule direkt ansteuern, auch außerhalb
                // der Tab-Reihenfolge.
                if ui.input(|e| {
                    e.has_accesskit_action_request(knopf, egui::accesskit::Action::Focus)
                }) {
                    ui.memory_mut(|m| m.request_focus(knopf));
                }
                let sinn = if i == tab || ui.memory(|m| m.has_focus(knopf)) {
                    Sense::click_and_drag()
                } else {
                    Sense::click_and_drag() - Sense::focusable_noninteractive()
                };
                let antwort = teile::taster_mit(ui, knopf, &id, lage(i), sinn, info);
                ui.ctx().accesskit_node_builder(knopf, |k| {
                    k.add_action(egui::accesskit::Action::Focus)
                });
                fokus |= antwort.gained_focus();
                if antwort.clicked() {
                    *zeit = zeit.aus_monaten(m.monat, m.monat);
                }
                if (antwort.dragged_by(egui::PointerButton::Primary)
                    || antwort.drag_stopped_by(egui::PointerButton::Primary))
                    && let Some(ort) = antwort.interact_pointer_pos()
                {
                    let j = (((ort.x - reihe.left() + LUECKE / 2.0) / schritt) as usize)
                        .min(monate.len() - 1);
                    vorschau = Some(i.min(j)..=i.max(j));
                    if antwort.drag_stopped() {
                        *zeit = zeit.aus_monaten(m.monat, monate[j].monat);
                    }
                }
                if antwort.has_focus()
                    && let Some((j, erweitern)) = monatsziel(ui, i, monate.len())
                {
                    let anker = ui.scope_id().with("anfang");
                    if erweitern {
                        let von = ui
                            .data(|d| d.get_temp::<(Monat, Monat)>(anker))
                            .filter(|(_, bis)| *bis == m.monat && zeit.art == ZeitraumArt::Eigener)
                            .map_or(m.monat, |(von, _)| von);
                        let bis = monate[j].monat;
                        ui.data_mut(|d| d.insert_temp(anker, (von, bis)));
                        *zeit = zeit.aus_monaten(von, bis);
                    } else {
                        ui.data_mut(|d| d.remove::<(Monat, Monat)>(anker));
                    }
                    ui.scroll_to_rect_animation(
                        lage(j),
                        None,
                        egui::style::ScrollAnimation::none(),
                    );
                    ui.memory_mut(|m| m.request_focus(teile::id(&teil(j))));
                    ui.ctx().request_repaint();
                }
                knoepfe.push((i, antwort.on_hover_text(name)));
            }
            for (i, antwort) in knoepfe {
                let an = vorschau
                    .as_ref()
                    .map_or(monate[i].gewaehlt > 0, |bereich| bereich.contains(&i));
                saeule(ui, &antwort, monate[i], maximum, an);
            }
        });
    // Der innere Rollbereich übernimmt nur die waagerechte Bewegung.
    if fokus {
        ui.scroll_to_rect(aus.inner_rect, None);
    }
}

/// Mit Umschalt wird die Auswahl wie beim Ziehen vom Ausgangsmonat aus erweitert.
fn monatsziel(ui: &Ui, i: usize, n: usize) -> Option<(usize, bool)> {
    ui.input_mut(|e| {
        for (taste, ziel) in [
            (Key::Home, 0),
            (Key::End, n - 1),
            (Key::ArrowLeft, i.saturating_sub(1)),
            (Key::ArrowRight, (i + 1).min(n - 1)),
        ] {
            if e.consume_key(Modifiers::SHIFT, taste) {
                return Some((ziel, true));
            }
            if e.consume_key(Modifiers::NONE, taste) {
                return Some((ziel, false));
            }
        }
        None
    })
}

fn saeule(ui: &Ui, antwort: &Response, m: Saeule, maximum: usize, an: bool) {
    let f = Aussehen::von(ui.ctx()).farben;
    let stand = Stand::von(ui.ctx(), antwort);
    let lage = antwort.rect;
    melden(ui.ctx(), || Merkmal::neu("knopf", lage));
    let maler = ui.painter();
    let mut balken = lage;
    balken.set_height(58.0);
    let grund = if stand.ueberfahren {
        f.druck
    } else if an {
        f.aw
    } else {
        durchsichtig(f.hoch, 0.6)
    };
    maler.rect_filled(
        balken,
        rund(7.0),
        teile::gefaerbt(ui.ctx(), antwort.id, grund),
    );
    melden(ui.ctx(), || {
        Merkmal::neu("sb", balken).grund(grund).ecken(7.0)
    });
    let anteil = if m.fotos == 0 {
        0.0
    } else {
        0.18 + 0.82 * m.fotos as f32 / maximum as f32
    };
    let hoehe = bewegt(
        ui.ctx(),
        antwort.id.with("hoehe"),
        anteil,
        Uebergang::FotoLage,
    );
    if hoehe > 0.0 {
        let farbe = if an {
            f.akz
        } else {
            durchsichtig(f.leise, 0.45)
        };
        let mut fuellung = balken;
        fuellung.min.y = balken.bottom() - balken.height() * hoehe.min(1.0);
        maler.rect_filled(
            fuellung,
            rund(7.0),
            teile::gefaerbt(ui.ctx(), antwort.id.with("menge"), farbe),
        );
        melden(ui.ctx(), || {
            Merkmal::neu("form", fuellung).grund(farbe).ecken(7.0)
        });
    }
    let (schnitt, farbe) = if an {
        (Schnitt::Halbfett, f.text)
    } else {
        (Schnitt::Normal, f.leise)
    };
    let buchstabe = MONATE[m.monat.monat as usize - 1]
        .chars()
        .next()
        .unwrap_or_default();
    let ort = Rect::from_min_size(lage.min + vec2(0.0, 61.0), vec2(lage.width(), 17.4));
    Schrift::neu(12.0, schnitt, farbe).schreiben(
        ui,
        maler,
        ort,
        Align::Center,
        &buchstabe.to_string(),
    );
    let reihe = ui.min_rect();
    let erste = lage.left() == reihe.left();
    if erste || m.monat.monat == 1 {
        // Auch am Rand der Reihe und bei Dezember direkt vor Januar passen beide Jahreszahlen.
        let links = if erste {
            reihe.left()
        } else {
            reihe.left() + 34.0
        };
        let x = lage.center().x.max(links + 16.0).min(reihe.right() - 16.0);
        let jahr = Rect::from_center_size(pos2(x, lage.bottom() - 7.5), vec2(52.0, 15.0));
        Schrift::neu(12.0, Schnitt::Halbfett, f.leise).schreiben(
            ui,
            maler,
            jahr,
            Align::Center,
            &m.monat.jahr.to_string(),
        );
    }
    if stand.tastatur {
        teile::fokusring(ui, balken, 7.0, -2.0);
    }
}

fn datum(ui: &mut Ui, zeile: Rect, zeit: &mut Zeitraum, heute: NaiveDate, von: bool) {
    let (teil, name, wert, versatz) = if von {
        ("zvon", "Von", zeit.von, 0.0)
    } else {
        ("zbis", "Bis", zeit.bis, 202.0)
    };
    let lage = Rect::from_min_size(zeile.min + vec2(versatz, 0.0), vec2(194.0, 40.0));
    let f = Aussehen::von(ui.ctx()).farben;
    flaeche(ui.painter(), lage, 12.0, f.hoch, Tiefe::Kante, &f);
    let links = lage.shrink2(vec2(12.0, 0.0));
    Schrift::neu(GRUND, Schnitt::Mittel, f.text).schreiben(
        ui,
        ui.painter(),
        links,
        Align::Min,
        name,
    );

    let feld = teile::id(teil);
    let speicher = ui.scope_id().with(teil);
    super::karte::verlauf_beginnen(ui.ctx(), teil);
    let mut text = ui
        .memory(|m| m.had_focus_last_frame(feld))
        .then(|| ui.data(|d| d.get_temp::<String>(speicher)))
        .flatten()
        .unwrap_or_else(|| {
            wert.map(|t| t.format("%d.%m.%Y").to_string())
                .unwrap_or_default()
        });
    let eingabe = Rect::from_min_size(lage.min + vec2(44.0, 2.0), vec2(108.0, 36.0));
    let mut kind = ui.new_child(UiBuilder::new().max_rect(eingabe));
    let antwort = kind.add(
        Textfeld::neu(teil, name, &mut text)
            .ohne_beschriftung()
            .innen(4.0)
            .hoehe(36.0)
            .hoechstens(10)
            .leer("TT.MM.JJJJ"),
    );
    let mut neu = None;
    let tag = text
        .rsplit('.')
        .next()
        .filter(|s| s.len() == 4)
        .and_then(|_| NaiveDate::parse_from_str(&text, "%d.%m.%Y").ok());
    if antwort.changed() && tag.is_some() {
        neu = Some(tag);
    }
    if antwort.has_focus() {
        if !text.is_empty() && tag.is_none() {
            ui.painter()
                .hline(eingabe.x_range(), eingabe.bottom() - 2.0, (2.0, f.rot));
            antwort.on_hover_text("Gib ein gültiges Datum ein, zum Beispiel 24.12.2026.");
        }
        ui.data_mut(|d| d.insert_temp(speicher, text));
    } else if antwort.lost_focus() {
        if text.is_empty() {
            neu = Some(None);
        }
        ui.data_mut(|d| d.remove::<String>(speicher));
        ui.ctx().request_repaint();
    }

    let knopf = Rect::from_min_size(lage.right_top() - vec2(40.0, 0.0), vec2(40.0, 40.0));
    let id = format!("{teil}:kalender");
    let antwort = ui.new_child(UiBuilder::new().max_rect(knopf)).add(
        Knopf::rund(&id, &format!("Kalender für {name}"), Symbol::Datum)
            .art(Art::Still)
            .innen(8.0)
            .breite(40.0),
    );
    let platz = speicher.with("kalender");
    if antwort.clicked() {
        ui.data_mut(|d| d.insert_temp(platz, wert.unwrap_or(heute)));
    }
    if let Some(tag) = Aufklappfeld::neu(&antwort)
        .innen(16.0)
        .abstand(4.0)
        .zeige(ui, |ui| kalender(ui, platz, teil, wert, heute))
        .flatten()
    {
        neu = Some(Some(tag));
    }
    if let Some(tag) = neu {
        *zeit = if von {
            zeit.mit_von(tag)
        } else {
            zeit.mit_bis(tag)
        };
    }
}

/// Der Kalender merkt sich den Tag unter dem Tastaturfokus. Erst die Wahl übernimmt ihn.
fn kalender(
    ui: &mut Ui,
    platz: Id,
    teil: &str,
    wert: Option<NaiveDate>,
    heute: NaiveDate,
) -> Option<NaiveDate> {
    let tag = ui.data(|d| d.get_temp::<NaiveDate>(platz)).unwrap_or(heute);
    let monat = Monat::von(tag);
    let erster = monat.erster()?;
    let f = Aussehen::von(ui.ctx()).farben;
    let (_, kopf) = ui.allocate_space(vec2(280.0, 36.0));
    Schrift::neu(16.0, Schnitt::Halbfett, f.text).schreiben(
        ui,
        ui.painter(),
        kopf,
        Align::Center,
        &monat.text(),
    );
    let pfeil = |ui: &mut Ui, x, name, symbol| {
        let ort = Rect::from_min_size(pos2(x, kopf.top()), vec2(36.0, 36.0));
        ui.new_child(UiBuilder::new().max_rect(ort)).add(
            Knopf::rund(&format!("{teil}:{name}"), name, symbol)
                .art(Art::Still)
                .innen(6.0)
                .breite(36.0)
                .hoehe(36.0),
        )
    };
    let zurueck = pfeil(ui, kopf.left(), "Voriger Monat", Symbol::Zurueck);
    let weiter = pfeil(ui, kopf.right() - 36.0, "Nächster Monat", Symbol::Weiter);
    let (_, woche) = ui.allocate_space(vec2(280.0, 20.0));
    let (_, tage) = ui.allocate_space(vec2(280.0, 6.0 * 34.0));
    let spalte = |i: u32| kopf.left() + 40.0 * (i as f32 + 0.5);
    for (i, kopf) in ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"]
        .iter()
        .enumerate()
    {
        let ort =
            Rect::from_center_size(pos2(spalte(i as u32), woche.center().y), vec2(40.0, 20.0));
        Schrift::neu(12.0, Schnitt::Mittel, f.leise).schreiben(
            ui,
            ui.painter(),
            ort,
            Align::Center,
            kopf,
        );
    }
    let mut aktuell = None;
    for t in erster.iter_days().take_while(|t| t.month() == tag.month()) {
        let stelle = erster.weekday().num_days_from_monday() + t.day0();
        let mitte = pos2(
            spalte(stelle % 7),
            tage.top() + 34.0 * ((stelle / 7) as f32 + 0.5),
        );
        let ort = Rect::from_center_size(mitte, vec2(36.0, 32.0));
        let an = Some(t) == wert;
        let info = WidgetInfo::selected(
            Role::Button,
            ui.is_enabled(),
            an,
            format!("{}. {}", t.day(), monat.text()),
        );
        let id = format!("{teil}:{t}");
        let antwort = teile::taster_mit(ui, teile::id(&id), &id, ort, Sense::click(), info);
        if antwort.clicked() {
            ui.close();
            return Some(t);
        }
        let stand = Stand::von(ui.ctx(), &antwort);
        if an || stand.ueberfahren {
            ui.painter()
                .rect_filled(ort, rund(10.0), if an { f.aw } else { f.druck });
        }
        if stand.tastatur {
            teile::fokusring(ui, ort, 10.0, -2.0);
        }
        Schrift::neu(GRUND, Schnitt::Mittel, if an { f.aufaw } else { f.text }).schreiben(
            ui,
            ui.painter(),
            ort,
            Align::Center,
            &t.day().to_string(),
        );
        if t == tag {
            aktuell = Some(antwort);
        }
    }
    let aktuell = aktuell?;
    if !ui.is_enabled() {
        return None;
    }
    let knoepfe = [&zurueck, &weiter, &aktuell];
    let fokus = knoepfe.iter().position(|k| k.has_focus());
    let i = fokus.unwrap_or(2);
    if fokus.is_none() {
        aktuell.request_focus();
    }
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            knoepfe[i].id,
            EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
    let taste = |key| ui.input_mut(|e| e.consume_key(Modifiers::NONE, key));
    if ui.input_mut(|e| e.consume_key(Modifiers::SHIFT, Key::Tab)) {
        knoepfe[(i + 2) % 3].request_focus();
    } else if taste(Key::Tab) {
        knoepfe[(i + 1) % 3].request_focus();
    }
    let neu = if zurueck.clicked() || taste(Key::PageUp) {
        tag.checked_sub_months(Months::new(1))
    } else if weiter.clicked() || taste(Key::PageDown) {
        tag.checked_add_months(Months::new(1))
    } else if taste(Key::ArrowLeft) {
        tag.pred_opt()
    } else if taste(Key::ArrowRight) {
        tag.succ_opt()
    } else if taste(Key::ArrowUp) {
        tag.checked_sub_days(chrono::Days::new(7))
    } else if taste(Key::ArrowDown) {
        tag.checked_add_days(chrono::Days::new(7))
    } else {
        None
    };
    if let Some(neu) = neu {
        ui.data_mut(|d| d.insert_temp(platz, neu));
        ui.ctx().request_repaint();
    }
    None
}
