//! Startseite (B19): Karte „Neue Auswahl“, Karten zum Weitermachen und Kartenmenü.

mod vorgaenger;

use std::f32::consts::FRAC_PI_2;

use egui::{
    Align, Color32, Id, Key, Layout, Pos2, Rect, Response, Role, ScrollArea, Sense, TextEdit, Ui,
    UiBuilder, Vec2, WidgetInfo,
    emath::Rot2,
    epaint::RectShape,
    pos2,
    scroll_area::ScrollBarVisibility,
    text::{CCursor, CCursorRange},
    vec2,
};
use kern::{
    auswahl::{Auswahl, AuswahlId, Entscheidung, Phase},
    befehl::Befehl,
    zuschnitt,
    zustand::{FotoInfo, OrdnerFehler, Zustand},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Uebergang, bewegt},
    bilder::{Bilder, Fassung},
    farben::{Farben, Platzhalter, Tiefe, flaeche, rund},
    kennung::{Merkmal, melden},
    schrift::{GRUND, NEBEN, Schnitt},
    symbole::{Symbol, symbol},
    teile::{
        Art, Faecher, FertigesBild, Fortschritt, Knopf, Menuepunkt, Schrift, Sicht, Stand,
        Textfeld, fokusring, gerundet, id, menue, mit_hinweis, taster_mit, vergroessert,
    },
};

/// Abstand über der Karte „Neue Auswahl“ (unter der schwebenden Kopfzeile).
const OBEN: f32 = 76.0;
const SEITE: f32 = 32.0;
const UNTEN: f32 = 104.0;
/// Höchste Breite des Inhalts samt Seitenrändern (wie `.inhalt.start` im Prototyp).
const MAX_BREITE: f32 = 1020.0;
const ABSCHNITT: f32 = 20.0;

const NEU_HOEHE: f32 = 196.0;
const NEU_INNEN_X: f32 = 34.0;
const PLUS_GROESSE: f32 = 68.0;
const PLUS_SYMBOL: f32 = 30.0;
const NEU_LUECKE: f32 = 22.0;
const NEU_FAECHER_BREITE: f32 = 196.0;
const NEU_FAECHER_RECHTS: f32 = 46.0;

const RASTER_LUECKE: f32 = 16.0;
const MIN_KARTE: f32 = 270.0;
/// S14: zunächst höchstens acht Karten, ab der neunten mit „Alle zeigen“.
const ZUNAECHST: usize = 8;

const KARTE_OBEN: f32 = 22.0;
const KARTE_SEITE: f32 = 20.0;
const KARTE_UNTEN: f32 = 18.0;
const KARTE_ZEILE: f32 = 12.0;
const FAECHER_UNTEN: f32 = 8.0;
const ZEILE_TITEL: f32 = 23.2;
const STRICH_HOEHE: f32 = 6.0;
const ZEILE_ZAHLEN: f32 = 20.3;
const WARN_LUECKE: f32 = 10.0;
const ZEILE_WARN: f32 = 20.3;
const SUCHEN_HOEHE: f32 = 40.0;

const EINS: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 { x: 1.0, y: 1.0 },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EingabeArt {
    Umbenennen,
    Vorlage,
}

/// Feld im Kartenmenü für einen Namen.
#[derive(Clone, Debug)]
struct Eingabe {
    art: EingabeArt,
    text: String,
    fokus_gesetzt: bool,
}

fn alle_zeigen_id() -> Id {
    Id::unique("start::alle_zeigen")
}

/// Zu welcher Auswahl das offene Kartenmenü gehört. Karten zählen nur durch.
fn menue_zu_id() -> Id {
    Id::unique("start::menue_zu")
}

fn eingabe_id() -> Id {
    Id::unique("start::menue_eingabe")
}

/// Was über das Kartenmenü aus der Liste kam und zurückkehren könnte.
fn entfernt_id() -> Id {
    Id::unique("start::entfernt")
}

/// Platz: der ganze Platz unter der Kopfzeile, die Seite rollt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let gesamt = ui.max_rect();
    let breite = (gesamt.width() - 2.0 * SEITE).clamp(0.0, MAX_BREITE - 2.0 * SEITE);
    let links = gesamt.left() + ((gesamt.width() - breite) / 2.0).max(0.0);

    ScrollArea::vertical()
        .id_salt("start::inhalt")
        .auto_shrink(false)
        .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let oben = ui.cursor().top() + OBEN;
            ui.set_min_width(gesamt.width());

            let mut y = oben;
            let neu_lage = Rect::from_min_size(pos2(links, y), vec2(breite, NEU_HOEHE));
            let mut neu_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(neu_lage)
                    .layout(Layout::top_down(Align::Min)),
            );
            let neu_befehl = blatt.fluege.erscheinen(&mut neu_ui, 0, |ui| {
                neue_auswahl_karte(ui, neu_lage, blatt.z, blatt.bilder)
            });
            if let Some(befehl) = neu_befehl {
                blatt.befehl(befehl);
            }
            y += NEU_HOEHE + ABSCHNITT;

            if let Some(karte) = &blatt.z.vorgaenger {
                let platz = Rect::from_min_size(pos2(links, y), vec2(breite, NEU_HOEHE));
                let mut karte_ui = ui.new_child(UiBuilder::new().max_rect(platz));
                let (hoehe, befehl) = blatt.fluege.erscheinen(&mut karte_ui, 1, |ui| {
                    vorgaenger::zeichnen(ui, karte, platz, blatt.z)
                });
                if let Some(befehl) = befehl {
                    blatt.befehl(befehl);
                }
                y += hoehe + ABSCHNITT;
            }

            zurueckgeholte_waehlen(ui, blatt.z);
            if blatt.z.auswahlen.is_empty() {
                y = leere_startseite(ui, links, y, breite);
            } else {
                y = weitermachen_bereich(ui, links, y, breite, blatt);
            }

            let hoehe = (y - oben) + OBEN + UNTEN;
            ui.allocate_space(vec2(0.0, hoehe));
        });
}

/// Nach „Rückgängig“ liegt die Tastatur auf der Karte, die wieder da ist.
fn zurueckgeholte_waehlen(ui: &Ui, z: &Zustand) {
    let mut entfernt: Vec<AuswahlId> = ui.data(|d| d.get_temp(entfernt_id())).unwrap_or_default();
    let stelle = |id: &AuswahlId| z.auswahlen.iter().position(|a| a.id == *id);
    let Some(nr) = entfernt.iter().rev().find_map(stelle) else {
        return;
    };
    entfernt.retain(|id| stelle(id).is_none());
    ui.data_mut(|d| {
        d.insert_temp(entfernt_id(), entfernt);
        if nr >= ZUNAECHST {
            d.insert_temp(alle_zeigen_id(), true);
        }
    });
    let karte = id(&format!("weiter:{nr}"));
    ui.memory_mut(|m| m.request_focus(karte));
}

/// Große grüne Karte „Neue Auswahl“.
fn neue_auswahl_karte(ui: &mut Ui, lage: Rect, z: &Zustand, bilder: &Bilder) -> Option<Befehl> {
    let ctx = ui.ctx().clone();
    let farben = Aussehen::von(&ctx).farben;
    let karten_id = id("neu");
    let stand_vorher = ctx
        .read_response(karten_id)
        .map_or(Stand::default(), |r| Stand::von(&ctx, &r));
    let gesperrt = z.einstellungen_offen.is_some();
    let ueber = !gesperrt && stand_vorher.ueberfahren;
    let gedrueckt = !gesperrt && stand_vorher.gedrueckt;

    let ecken_ziel = if gedrueckt { 44.0 } else { 28.0 };
    let ecken_jetzt = gerundet(&ctx, karten_id, ecken_ziel);
    let hub = bewegt(
        &ctx,
        karten_id.with("hub"),
        if ueber { -3.0 } else { 0.0 },
        Uebergang::Druecken,
    );
    let faktor = bewegt(
        &ctx,
        karten_id.with("groesse"),
        if gedrueckt { 0.985 } else { 1.0 },
        Uebergang::Druecken,
    );
    let zeichen_lage = lage.translate(vec2(0.0, hub));

    let fotos = beispiel_fotos(z, bilder);

    vergroessert(&mut *ui, zeichen_lage.center(), faktor, |ui| {
        let hintergrund = Platzhalter::neu(ui.painter());
        hintergrund.flaeche(
            ui.painter(),
            zeichen_lage,
            ecken_jetzt,
            farben.aw,
            Tiefe::Kante,
            &farben,
        );
        melden(&ctx, || {
            Merkmal::neu("neu", zeichen_lage)
                .grund(farben.aw)
                .ecken(ecken_ziel)
        });

        // Plus-Kachel links
        let plus_lage = Rect::from_min_size(
            pos2(
                zeichen_lage.left() + NEU_INNEN_X,
                zeichen_lage.center().y - PLUS_GROESSE / 2.0,
            ),
            Vec2::splat(PLUS_GROESSE),
        );
        let plus_ecken_ziel = if ueber { 34.0 } else { 22.0 };
        let plus_ecken = bewegt(
            &ctx,
            karten_id.with("plus-ecken"),
            plus_ecken_ziel,
            Uebergang::FotoLage,
        );
        let plus_winkel = bewegt(
            &ctx,
            karten_id.with("plus-winkel"),
            if ueber { FRAC_PI_2 } else { 0.0 },
            Uebergang::FotoLage,
        );
        flaeche(
            ui.painter(),
            plus_lage,
            plus_ecken,
            farben.akz,
            Tiefe::Kraeftig,
            &farben,
        );
        melden(&ctx, || {
            Merkmal::neu("plus", plus_lage)
                .grund(farben.akz)
                .ecken(plus_ecken_ziel)
        });
        symbol(
            ui.painter(),
            plus_lage.center(),
            PLUS_SYMBOL,
            Symbol::Plus,
            false,
            plus_winkel,
            farben.aufakz,
        );
        melden(&ctx, || {
            Merkmal::neu(
                "symbol",
                Rect::from_center_size(plus_lage.center(), Vec2::splat(PLUS_SYMBOL)),
            )
        });

        // Fächer rechts
        let fan_hoehe = NEU_FAECHER_BREITE / 1.5;
        let fan_links =
            zeichen_lage.right() - NEU_INNEN_X - NEU_FAECHER_RECHTS - NEU_FAECHER_BREITE;
        let fan_lage = Rect::from_min_size(
            pos2(fan_links, zeichen_lage.center().y - fan_hoehe / 2.0),
            vec2(NEU_FAECHER_BREITE, fan_hoehe),
        );
        if !fotos.is_empty() {
            let mut fan_ui = ui.new_child(UiBuilder::new().max_rect(fan_lage));
            fan_ui.add(Faecher::neu("neu-faecher", &fotos, NEU_FAECHER_BREITE, ueber).weit());
        } else {
            leerer_neu_faecher(ui, fan_lage, &farben);
        }

        // Überschrift und Unterzeile in der Mitte
        let text_links = plus_lage.right() + NEU_LUECKE;
        let text_breite = (fan_links - NEU_LUECKE - text_links).max(0.0);
        let titel_lage = Rect::from_min_size(
            pos2(text_links, zeichen_lage.top() + 69.8),
            vec2(text_breite, 36.0),
        );
        Schrift::neu(30.0, Schnitt::Halbfett, farben.aufaw)
            .gesperrt(-0.02)
            .schreiben(ui, ui.painter(), titel_lage, Align::Min, "Neue Auswahl");

        let unter_lage = Rect::from_min_size(
            pos2(text_links, zeichen_lage.top() + 106.8),
            vec2(text_breite, 17.0),
        );
        Schrift::neu(GRUND, Schnitt::Normal, farben.aufaw).schreiben(
            ui,
            ui.painter(),
            unter_lage,
            Align::Min,
            "Ordner wählen, Ziel festlegen, loslegen",
        );
    });

    let info = WidgetInfo::labeled(Role::Button, !gesperrt, "Neue Auswahl");
    let antwort = taster_mit(ui, karten_id, "neu", lage, Sense::click(), info);
    let stand = Stand::von(&ctx, &antwort);
    if !gesperrt && stand.tastatur {
        fokusring(ui, zeichen_lage, ecken_ziel, 2.0);
    }
    (!gesperrt && antwort.clicked()).then_some(Befehl::NeueAuswahl)
}

/// Sanfter Platzhalter-Fächer für eine noch leere Startseite ohne eingelesene Fotos.
fn leerer_neu_faecher(ui: &Ui, lage: Rect, farben: &Farben) {
    let maler = ui.painter();
    let ecken = 10.0;
    let winkel = 10.0_f32.to_radians();
    let seitlich = 0.2 * lage.width();
    for i in 0..3 {
        let stelle = i as f32 - 1.0;
        let richtung = stelle * winkel;
        let drehung = Rot2::from_angle(richtung);
        let blatt = lage.translate(drehung * vec2(stelle * seitlich, 0.0));
        let schatten = blatt.translate(drehung * vec2(0.0, 4.0));
        let dunkel = Color32::from_black_alpha(0x28);
        maler.add(
            RectShape::filled(schatten, rund(ecken), dunkel)
                .with_angle(richtung)
                .with_blur_width(10.0),
        );
        let fuellung = if i == 2 { farben.flaeche } else { farben.hoch };
        maler.add(RectShape::filled(blatt, rund(ecken), fuellung).with_angle(richtung));
    }
    let mitte = lage.center() + Rot2::from_angle(winkel) * vec2(seitlich, 0.0);
    symbol(
        maler,
        mitte,
        28.0,
        Symbol::Bild,
        false,
        winkel,
        farben.leise,
    );
}

/// Hinweis, wenn noch keine Auswahl gemerkt ist.
fn leere_startseite(ui: &mut Ui, links: f32, y: f32, breite: f32) -> f32 {
    let farben = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    let text = "Noch keine Auswahl gemerkt. Wähle oben „Neue Auswahl“, um loszulegen.";
    let satz = schrift.zeilen(ui, text, breite, 3);
    let hoehe = satz.size().y;
    schrift.setzen(ui, ui.painter(), pos2(links, y + 4.0), satz, text);
    y + 4.0 + hoehe
}

/// Überschrift „Weitermachen“, Kartenraster und ggf. „Alle zeigen“ / „Weniger zeigen“.
fn weitermachen_bereich(
    ui: &mut Ui,
    links: f32,
    mut y: f32,
    breite: f32,
    blatt: &mut Blatt<'_>,
) -> f32 {
    let ctx = ui.ctx().clone();
    let farben = Aussehen::von(&ctx).farben;

    let h2_hoehe = 26.4;
    let h2_lage = Rect::from_min_size(pos2(links, y), vec2(breite, h2_hoehe));
    let mut h2_ui = ui.new_child(UiBuilder::new().max_rect(h2_lage));
    blatt.fluege.erscheinen(&mut h2_ui, 1, |ui| {
        Schrift::neu(22.0, Schnitt::Halbfett, farben.text)
            .gesperrt(-0.015)
            .schreiben(ui, ui.painter(), h2_lage, Align::Min, "Weitermachen");
    });
    let h2_antwort = ui.interact(h2_lage, Id::unique("start::h2"), Sense::hover());
    h2_antwort.widget_info(|| WidgetInfo::labeled(Role::Heading, true, "Weitermachen"));
    y += h2_hoehe + ABSCHNITT;

    let gesamt_anzahl = blatt.z.auswahlen.len();
    let mut alle_zeigen = ui.data(|d| d.get_temp::<bool>(alle_zeigen_id()).unwrap_or(false));
    if gesamt_anzahl <= ZUNAECHST {
        alle_zeigen = false;
        ui.data_mut(|d| d.remove::<bool>(alle_zeigen_id()));
    }
    let sichtbar = if alle_zeigen {
        gesamt_anzahl
    } else {
        gesamt_anzahl.min(ZUNAECHST)
    };

    let spalten = ((breite + RASTER_LUECKE) / (MIN_KARTE + RASTER_LUECKE))
        .floor()
        .max(1.0) as usize;
    let karten_breite = (breite - RASTER_LUECKE * (spalten - 1) as f32) / spalten as f32;
    let innen_breite = (karten_breite - 2.0 * KARTE_SEITE).max(0.0);
    let fan_breite = innen_breite * 0.64;
    let fan_hoehe = fan_breite / 1.5;
    let grund_hoehe = KARTE_OBEN
        + fan_hoehe
        + FAECHER_UNTEN
        + KARTE_ZEILE
        + ZEILE_TITEL
        + KARTE_ZEILE
        + STRICH_HOEHE
        + KARTE_ZEILE
        + ZEILE_ZAHLEN
        + KARTE_UNTEN;

    let mut reihe_start = 0;
    while reihe_start < sichtbar {
        let reihe_ende = (reihe_start + spalten).min(sichtbar);
        let reihe_hat_warnung = (reihe_start..reihe_ende)
            .any(|i| !fehlende_ordner(blatt.z, &blatt.z.auswahlen[i]).is_empty());
        let karten_hoehe = if reihe_hat_warnung {
            grund_hoehe + WARN_LUECKE + ZEILE_WARN + KARTE_ZEILE + SUCHEN_HOEHE
        } else {
            grund_hoehe
        };

        for idx in reihe_start..reihe_ende {
            let spalte = idx - reihe_start;
            let x = links + spalte as f32 * (karten_breite + RASTER_LUECKE);
            let lage = Rect::from_min_size(pos2(x, y), vec2(karten_breite, karten_hoehe));
            let mut karte_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(lage)
                    .layout(Layout::top_down(Align::Min)),
            );
            let befehl = blatt.fluege.erscheinen(&mut karte_ui, 2 + idx, |ui| {
                auswahl_karte(ui, idx, lage, fan_breite, fan_hoehe, blatt.z, blatt.bilder)
            });
            if let Some(befehl) = befehl {
                blatt.befehl(befehl);
            }
        }
        y += karten_hoehe;
        if reihe_ende < sichtbar {
            y += RASTER_LUECKE;
        }
        reihe_start = reihe_ende;
    }

    if gesamt_anzahl > ZUNAECHST {
        y += ABSCHNITT;
        let text = if alle_zeigen {
            "Weniger zeigen"
        } else {
            "Alle zeigen"
        };
        let knopf_lage = Rect::from_min_size(pos2(links, y), vec2(breite, 40.0));
        let mut knopf_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(knopf_lage)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let gesperrt = blatt.z.einstellungen_offen.is_some();
        let antwort =
            knopf_ui.add_enabled(!gesperrt, Knopf::neu("start:alle", text).art(Art::Normal));
        if antwort.clicked() {
            ui.data_mut(|d| d.insert_temp(alle_zeigen_id(), !alle_zeigen));
            ctx.request_repaint();
        }
        y += 40.0;
    }

    y
}

/// Eine Karte im Bereich „Weitermachen“.
fn auswahl_karte(
    ui: &mut Ui,
    idx: usize,
    lage: Rect,
    fan_breite: f32,
    fan_hoehe: f32,
    z: &Zustand,
    bilder: &Bilder,
) -> Option<Befehl> {
    let ctx = ui.ctx().clone();
    let farben = Aussehen::von(&ctx).farben;
    let auswahl = &z.auswahlen[idx];
    let auswahl_id = auswahl.id.clone();
    let name = auswahl.name.clone();
    let teil = format!("weiter:{idx}");
    let karten_id = id(&teil);
    let suchen_teil = format!("{teil}:suchen");
    let gesperrt = z.einstellungen_offen.is_some();

    let stand_vorher = ctx
        .read_response(karten_id)
        .map_or(Stand::default(), |r| Stand::von(&ctx, &r));
    // Auch über dem Knopf bleibt die Karte angehoben, sonst rutschte er unter der Maus weg.
    let ueber_suchen = ctx
        .read_response(id(&suchen_teil))
        .is_some_and(|r| Stand::von(&ctx, &r).ueberfahren);
    let ueber = !gesperrt && (stand_vorher.ueberfahren || ueber_suchen);
    let gedrueckt = !gesperrt && stand_vorher.gedrueckt;

    let ecken_ziel = if gedrueckt { 32.0 } else { 22.0 };
    let ecken_jetzt = gerundet(&ctx, karten_id, ecken_ziel);
    let hub = bewegt(
        &ctx,
        karten_id.with("hub"),
        if ueber { -3.0 } else { 0.0 },
        Uebergang::Druecken,
    );
    let faktor = bewegt(
        &ctx,
        karten_id.with("groesse"),
        if gedrueckt { 0.98 } else { 1.0 },
        Uebergang::Druecken,
    );
    let zeichen_lage = lage.translate(vec2(0.0, hub));

    let fehlende = fehlende_ordner(z, auswahl);
    let zahlen = z.zahlen(auswahl);
    let (entschieden, gesamt) = fortschritt(auswahl, zahlen);
    let anteil = if gesamt > 0 {
        entschieden as f32 / gesamt as f32
    } else {
        0.0
    };
    let zeit = zeit_text(auswahl, z);
    let (links_text, rechts_text) = zaehler_texte(z, auswahl, zahlen, !fehlende.is_empty());
    let fotos = karten_fotos(z, bilder, auswahl);
    let mut name_gekuerzt = false;

    vergroessert(&mut *ui, zeichen_lage.center(), faktor, |ui| {
        let hintergrund = Platzhalter::neu(ui.painter());
        hintergrund.flaeche(
            ui.painter(),
            zeichen_lage,
            ecken_jetzt,
            farben.flaeche,
            Tiefe::Schwebend,
            &farben,
        );
        melden(&ctx, || {
            Merkmal::neu(&teil, zeichen_lage)
                .grund(farben.flaeche)
                .ecken(ecken_ziel)
        });

        let innen_links = zeichen_lage.left() + KARTE_SEITE;
        let innen_breite = (zeichen_lage.width() - 2.0 * KARTE_SEITE).max(0.0);

        // Zeile 1: Fächer aus bis zu drei Fotos
        let mut y = zeichen_lage.top() + KARTE_OBEN;
        let fan_lage = Rect::from_min_size(
            pos2(zeichen_lage.center().x - fan_breite / 2.0, y),
            vec2(fan_breite, fan_hoehe),
        );
        if !fotos.is_empty() {
            let mut fan_ui = ui.new_child(UiBuilder::new().max_rect(fan_lage));
            let faecher_id = format!("start:faecher:{}", auswahl.id.0);
            fan_ui.add(Faecher::neu(&faecher_id, &fotos, fan_breite, ueber));
        } else {
            leerer_karten_faecher(ui, fan_lage, !fehlende.is_empty(), &farben);
        }
        y += fan_hoehe + FAECHER_UNTEN + KARTE_ZEILE;

        // Zeile 2: Name und Zeit
        let zeit_schrift = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
        let zeit_breite = zeit_schrift.breite(ui, &zeit).min(innen_breite);
        let name_breite = (innen_breite - zeit_breite - 10.0).max(0.0);
        let name_kasten = Rect::from_min_size(pos2(innen_links, y), vec2(name_breite, ZEILE_TITEL));
        name_gekuerzt = Schrift::neu(16.0, Schnitt::Halbfett, farben.text).schreiben(
            ui,
            ui.painter(),
            name_kasten,
            Align::Min,
            &name,
        );
        let zeit_kasten = Rect::from_min_size(
            pos2(innen_links + innen_breite - zeit_breite, y),
            vec2(zeit_breite, ZEILE_TITEL),
        );
        zeit_schrift.schreiben(ui, ui.painter(), zeit_kasten, Align::Max, &zeit);
        y += ZEILE_TITEL + KARTE_ZEILE;

        // Zeile 3: Fortschrittsbalken
        let strich_lage =
            Rect::from_min_size(pos2(innen_links, y), vec2(innen_breite, STRICH_HOEHE));
        let mut strich_ui = ui.new_child(UiBuilder::new().max_rect(strich_lage));
        strich_ui.add(Fortschritt::neu(&name, anteil));
        y += STRICH_HOEHE + KARTE_ZEILE;

        // Zeile 4: Zähler
        let rechts_schrift = Schrift::neu(GRUND, Schnitt::Halbfett, farben.akz);
        let rechts_breite = rechts_schrift.breite(ui, &rechts_text).min(innen_breite);
        let links_breite = (innen_breite - rechts_breite - 10.0).max(0.0);
        let links_kasten =
            Rect::from_min_size(pos2(innen_links, y), vec2(links_breite, ZEILE_ZAHLEN));
        Schrift::neu(GRUND, Schnitt::Normal, farben.text).schreiben(
            ui,
            ui.painter(),
            links_kasten,
            Align::Min,
            &links_text,
        );
        let rechts_kasten = Rect::from_min_size(
            pos2(innen_links + innen_breite - rechts_breite, y),
            vec2(rechts_breite, ZEILE_ZAHLEN),
        );
        rechts_schrift.schreiben(ui, ui.painter(), rechts_kasten, Align::Max, &rechts_text);

        // Zeile 5: Hinweis auf nicht erreichbare Quellordner, darunter kommt „Ordner suchen“
        if !fehlende.is_empty() {
            y += ZEILE_ZAHLEN + WARN_LUECKE;
            let warn_text = warnung_text(&fehlende);
            let zeichen_mitte = pos2(innen_links + 8.0, y + ZEILE_WARN / 2.0);
            symbol(
                ui.painter(),
                zeichen_mitte,
                16.0,
                Symbol::Warnung,
                true,
                0.0,
                farben.warn,
            );
            let text_kasten = Rect::from_min_size(
                pos2(innen_links + 22.0, y),
                vec2((innen_breite - 22.0).max(0.0), ZEILE_WARN),
            );
            Schrift::neu(NEBEN, Schnitt::Mittel, farben.text).schreiben(
                ui,
                ui.painter(),
                text_kasten,
                Align::Min,
                &warn_text,
            );
        }
    });

    let beschriftung = if fehlende.is_empty() {
        format!("{name}, {links_text}, {rechts_text}")
    } else {
        format!("{name}, {}", warnung_text(&fehlende))
    };
    let info = WidgetInfo::labeled(Role::Button, !gesperrt, beschriftung);
    let antwort = taster_mit(ui, karten_id, &teil, lage, Sense::click(), info);
    let stand = Stand::von(&ctx, &antwort);
    if !gesperrt && stand.tastatur {
        fokusring(ui, zeichen_lage, ecken_ziel, 2.0);
    }

    let hinweis = (!fehlende.is_empty()).then(|| warnung_hinweis(&fehlende));
    let antwort = mit_hinweis(antwort, name_gekuerzt, &name, hinweis.as_deref());

    // Erst nach der Karte, damit der Knopf über ihr liegt und nicht „Weitermachen“ auslöst.
    let suchen = fehlende.first().map(|(pfad, _)| {
        let innen = zeichen_lage.shrink2(vec2(KARTE_SEITE, KARTE_UNTEN));
        let knopf_lage = innen.with_min_y(innen.bottom() - SUCHEN_HOEHE);
        let frage = format!("Wo liegt jetzt {pfad}?");
        let knopf = Knopf::neu(&suchen_teil, "Ordner suchen")
            .art(Art::Normal)
            .breite(knopf_lage.width())
            .hoehe(SUCHEN_HOEHE)
            .hinweis(&frage);
        let antwort = vergroessert(&mut *ui, zeichen_lage.center(), faktor, |ui| {
            ui.new_child(UiBuilder::new().max_rect(knopf_lage))
                .add_enabled(!gesperrt, knopf)
        });
        (antwort, *pfad)
    });

    if gesperrt {
        return None;
    }
    if let Some((knopf, alt)) = &suchen
        && knopf.clicked()
    {
        return Some(Befehl::OrdnerErsetzenSuchen {
            auswahl: auswahl_id,
            alt: (*alt).to_owned(),
        });
    }

    let am_knopf = suchen.is_some_and(|(knopf, _)| menue::gerufen(ui, &knopf));
    if menue::gerufen(ui, &antwort) || am_knopf {
        ui.data_mut(|d| {
            d.remove::<Eingabe>(eingabe_id());
            d.insert_temp(menue_zu_id(), auswahl_id.clone());
        });
        menue::oeffnen(ui, &antwort);
    }
    kartenmenue(ui, &antwort, z, idx).or_else(|| {
        antwort
            .clicked()
            .then_some(Befehl::Weitermachen(auswahl_id))
    })
}

fn leerer_karten_faecher(ui: &Ui, lage: Rect, nicht_erreichbar: bool, farben: &Farben) {
    let maler = ui.painter();
    maler.rect_filled(lage, rund(10.0), farben.hoch);
    let (zeichen, farbe) = if nicht_erreichbar {
        (Symbol::Warnung, farben.warn)
    } else {
        (Symbol::Bild, farben.leise)
    };
    symbol(
        maler,
        lage.center(),
        24.0,
        zeichen,
        nicht_erreichbar,
        0.0,
        farbe,
    );
}

/// Kartenmenü und Eingabe zum Umbenennen oder „Als Vorlage merken“.
fn kartenmenue(ui: &Ui, karte: &Response, z: &Zustand, nr: usize) -> Option<Befehl> {
    let auswahl = &z.auswahlen[nr];
    let gehoert_zu: Option<AuswahlId> = ui.data(|d| d.get_temp(menue_zu_id()));
    if gehoert_zu.as_ref() != Some(&auswahl.id) {
        return None;
    }
    if let Some(mut eingabe) = ui.data(|d| d.get_temp::<Eingabe>(eingabe_id())) {
        let gezeigt = menue::feld(ui, karte)
            .breite(300.0)
            .innen(16.0)
            .abstand(12.0)
            .zeige(ui, |ui| eingabe_zeigen(ui, &mut eingabe, &auswahl.id));
        ui.data_mut(|d| match gezeigt {
            Some(_) => {
                d.insert_temp(eingabe_id(), eingabe);
            }
            None => d.remove::<Eingabe>(eingabe_id()),
        });
        return gezeigt.flatten();
    }

    let punkte = [
        Menuepunkt::neu("start:menue:umbenennen", Symbol::Stift, "Umbenennen"),
        Menuepunkt::neu("start:menue:vorlage", Symbol::Kopie, "Als Vorlage merken"),
        Menuepunkt::neu(
            "start:menue:entfernen",
            Symbol::Entfernen,
            "Aus der Liste nehmen",
        )
        .erklaerung("Fertige Bilder bleiben"),
    ];
    let art = match menue::zeigen(ui, karte, &punkte)? {
        0 => EingabeArt::Umbenennen,
        1 => EingabeArt::Vorlage,
        _ => {
            // Die nächste Karte rückt an diese Stelle
            let danach = match (nr + 1 < z.auswahlen.len(), nr.checked_sub(1)) {
                (true, _) => format!("weiter:{nr}"),
                (false, Some(davor)) => format!("weiter:{davor}"),
                (false, None) => "neu".into(),
            };
            ui.memory_mut(|m| m.request_focus(id(&danach)));
            ui.data_mut(|d| {
                let entfernt = d.get_temp_mut_or_default::<Vec<AuswahlId>>(entfernt_id());
                entfernt.push(auswahl.id.clone());
            });
            return Some(Befehl::AuswahlEntfernen(auswahl.id.clone()));
        }
    };
    let eingabe = Eingabe {
        art,
        text: auswahl.name.clone(),
        fokus_gesetzt: false,
    };
    ui.data_mut(|d| d.insert_temp(eingabe_id(), eingabe));
    menue::offen_lassen(ui, karte);
    ui.ctx().request_repaint();
    None
}

fn eingabe_zeigen(ui: &mut Ui, eingabe: &mut Eingabe, auswahl: &AuswahlId) -> Option<Befehl> {
    let farben = Aussehen::von(ui.ctx()).farben;
    let Eingabe {
        art,
        text,
        fokus_gesetzt,
    } = eingabe;
    let (titel, ok_text) = match art {
        EingabeArt::Umbenennen => ("Auswahl umbenennen", "Speichern"),
        EingabeArt::Vorlage => ("Als Vorlage merken", "Merken"),
    };
    let titel_schrift = Schrift::neu(16.0, Schnitt::Halbfett, farben.text);
    let satz = titel_schrift.zeile(ui, titel, ui.available_width());
    let (_, titel_lage) = ui.allocate_space(vec2(ui.available_width(), satz.size().y));
    titel_schrift.setzen(ui, ui.painter(), titel_lage.min, satz, titel);

    if *art == EingabeArt::Vorlage {
        let hinweis = "Merkt Rahmen, Ablage und Qualität dieser Auswahl.";
        let klein = Schrift::neu(NEBEN, Schnitt::Normal, farben.leise);
        let satz = klein.zeilen(ui, hinweis, ui.available_width(), 3);
        let (_, h_lage) = ui.allocate_space(vec2(ui.available_width(), satz.size().y));
        klein.setzen(ui, ui.painter(), h_lage.min, satz, hinweis);
    }

    let feld_antwort = ui.add(
        Textfeld::neu("start:eingabe", titel, text)
            .ohne_beschriftung()
            .leer("Name")
            .hoechstens(80),
    );
    if !*fokus_gesetzt {
        feld_antwort.request_focus();
        alles_markieren(ui, id("start:eingabe"), text);
        *fokus_gesetzt = true;
    }

    let enter = feld_antwort.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let gueltig = !text.trim().is_empty();
    let zeile = vec2(ui.available_width(), 40.0);
    let (abbrechen, bestaetigen) = ui
        .allocate_ui_with_layout(zeile, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let ok = ui.add_enabled(
                gueltig,
                Knopf::neu("start:eingabe:ok", ok_text).art(Art::Haupt),
            );
            let abr = ui.add(Knopf::neu("start:eingabe:abbrechen", "Abbrechen").art(Art::Still));
            (abr.clicked(), ok.clicked())
        })
        .inner;

    if abbrechen {
        ui.close();
    } else if bestaetigen || (enter && gueltig) {
        ui.close();
        let name = text.trim().to_owned();
        return Some(match art {
            EingabeArt::Umbenennen => Befehl::Umbenennen(auswahl.clone(), name),
            EingabeArt::Vorlage => Befehl::VorlageMerken(Some(auswahl.clone()), name),
        });
    } else if enter {
        feld_antwort.request_focus();
    }
    None
}

fn alles_markieren(ui: &Ui, feld: Id, text: &str) {
    let mut stand = TextEdit::load_state(ui.ctx(), feld).unwrap_or_default();
    let ende = CCursor::new(text.chars().count());
    stand
        .cursor
        .set_char_range(Some(CCursorRange::two(CCursor::new(0), ende)));
    TextEdit::store_state(ui.ctx(), feld, stand);
}

/// Bis zu drei Vorschaubilder für die Karte „Neue Auswahl“ aus den eingelesenen Ordnern.
fn beispiel_fotos(z: &Zustand, bilder: &Bilder) -> Vec<FertigesBild> {
    let mut gewaehlt: Vec<&FotoInfo> = Vec::with_capacity(3);
    // Erst je ein Querformat-Foto aus verschiedenen Ordnern für Abwechslung
    for fotos in z.bestand.values() {
        if gewaehlt.len() >= 3 {
            break;
        }
        if let Some(foto) = fotos
            .iter()
            .find(|f| !f.hochkant())
            .or_else(|| fotos.first())
        {
            gewaehlt.push(foto);
        }
    }
    // Falls weniger als drei Ordner da sind, mit weiteren Fotos auffüllen
    if gewaehlt.len() < 3 {
        for foto in z.bestand.values().flatten() {
            if gewaehlt.len() >= 3 {
                break;
            }
            if !gewaehlt.iter().any(|g| g.id == foto.id) {
                gewaehlt.push(foto);
            }
        }
    }
    gewaehlt
        .into_iter()
        .filter_map(|info| {
            let textur = bilder.holen(&info.id, Fassung::Klein)?;
            Some(FertigesBild::neu(textur, Sicht::neu(textur.size, EINS)))
        })
        .collect()
}

/// Bis zu drei Fotos für eine Auswahlkarte: ab drei „Ja“ die letzten drei, sonst die ersten drei.
fn karten_fotos(z: &Zustand, bilder: &Bilder, auswahl: &Auswahl) -> Vec<FertigesBild> {
    let alle = z.fotos(auswahl);
    let ja: Vec<&FotoInfo> = alle
        .iter()
        .copied()
        .filter(|f| auswahl.entscheidung(&f.id) == Some(Entscheidung::Ja))
        .collect();
    let auswahl_fotos: &[&FotoInfo] = if ja.len() >= 3 {
        &ja[ja.len() - 3..]
    } else {
        &alle[..alle.len().min(3)]
    };
    auswahl_fotos
        .iter()
        .filter_map(|info| bild_fuer_auswahl(bilder, auswahl, info))
        .collect()
}

fn bild_fuer_auswahl(bilder: &Bilder, auswahl: &Auswahl, info: &FotoInfo) -> Option<FertigesBild> {
    let klein = bilder.holen(&info.id, Fassung::Klein);
    let textur = bilder.holen(&info.id, Fassung::KleinBearbeitet).or(klein)?;
    let sicht = match auswahl
        .fotos
        .get(&info.id)
        .and_then(|s| s.zugeschnitten_als())
    {
        Some(b) => {
            let groesse = if info.breite > 0 && info.hoehe > 0 {
                (info.breite, info.hoehe)
            } else {
                (textur.size.x.max(1.0) as u32, textur.size.y.max(1.0) as u32)
            };
            Sicht::von(&zuschnitt::lage(groesse, b, &auswahl.rahmen))
        }
        None => Sicht::neu(textur.size, EINS),
    };
    Some(FertigesBild::neu(textur, sicht))
}

fn fehlende_ordner<'a>(z: &'a Zustand, auswahl: &Auswahl) -> Vec<(&'a str, &'a OrdnerFehler)> {
    auswahl
        .ordner
        .iter()
        .filter_map(|o| {
            z.nicht_erreichbar
                .get_key_value(&o.pfad)
                .map(|(pfad, fehler)| (pfad.as_str(), fehler))
        })
        .collect()
}

fn warnung_text(fehlende: &[(&str, &OrdnerFehler)]) -> String {
    let alle_fehlen = fehlende.iter().all(|(_, f)| f.fehlt);
    match (fehlende.len(), alle_fehlen) {
        (1, true) => "Ordner nicht gefunden".into(),
        (1, false) => "Ordner nicht erreichbar".into(),
        (n, true) => format!("{n} Ordner nicht gefunden"),
        (n, false) => format!("{n} Ordner nicht erreichbar"),
    }
}

fn warnung_hinweis(fehlende: &[(&str, &OrdnerFehler)]) -> String {
    fehlende
        .iter()
        .map(|(pfad, f)| {
            if f.grund.is_empty() {
                (*pfad).to_owned()
            } else {
                format!("{pfad}: {}", f.grund)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// So viel ist im laufenden Durchgang geschafft und so viel gibt es zu tun. Im zweiten zählen nur die
/// behaltenen Fotos.
fn fortschritt(auswahl: &Auswahl, zahlen: kern::zustand::Zahlen) -> (usize, usize) {
    match auswahl.phase {
        Phase::Aussuchen => (zahlen.ja + zahlen.nein, zahlen.gesamt),
        Phase::Zuschneiden => (zahlen.ja - zahlen.offen.min(zahlen.ja), zahlen.ja),
    }
}

fn zaehler_texte(
    z: &Zustand,
    auswahl: &Auswahl,
    zahlen: kern::zustand::Zahlen,
    hat_fehlende: bool,
) -> (String, String) {
    let laedt = zahlen.gesamt == 0
        && !hat_fehlende
        && auswahl
            .ordner
            .iter()
            .any(|o| o.gewaehlt && !z.bestand.contains_key(&o.pfad));
    let ja = if zahlen.gesamt > 0 {
        zahlen.ja
    } else {
        auswahl
            .fotos
            .values()
            .filter(|f| f.entscheidung == Some(Entscheidung::Ja))
            .count()
    };
    let links = if zahlen.gesamt > 0 {
        let (fertig, gesamt) = fortschritt(auswahl, zahlen);
        let was = match auswahl.phase {
            Phase::Zuschneiden => "zugeschnitten",
            Phase::Aussuchen => "entschieden",
        };
        format!("{fertig} von {gesamt} {was}")
    } else if laedt {
        "Wird geladen …".into()
    } else if hat_fehlende {
        let gespeichert = auswahl
            .fotos
            .values()
            .filter(|f| f.entscheidung.is_some())
            .count();
        if gespeichert > 0 {
            format!("{gespeichert} entschieden")
        } else {
            "Nicht erreichbar".into()
        }
    } else {
        "0 von 0 entschieden".into()
    };
    let bilder = if ja == 1 {
        "1 Bild".to_owned()
    } else {
        format!("{ja} Bilder")
    };
    let rechts = match auswahl.ziel {
        Some(ziel) => format!("{bilder} von {ziel}"),
        None => bilder,
    };
    (links, rechts)
}

/// Zeitangabe auf der Auswahlkarte: „Heute, HH:MM“, „Gestern“, Wochentag oder Datum.
fn zeit_text(auswahl: &Auswahl, z: &Zustand) -> String {
    let zeit = auswahl.geaendert;
    let tage = z
        .jetzt
        .uhr
        .date()
        .signed_duration_since(zeit.date())
        .num_days();
    if tage == 0 {
        format!("Heute, {}", zeit.format("%H:%M"))
    } else if tage == 1 {
        "Gestern".into()
    } else if (2..7).contains(&tage) {
        match zeit.format("%u").to_string().as_str() {
            "1" => "Montag",
            "2" => "Dienstag",
            "3" => "Mittwoch",
            "4" => "Donnerstag",
            "5" => "Freitag",
            "6" => "Samstag",
            _ => "Sonntag",
        }
        .into()
    } else {
        zeit.format("%d.%m.%Y").to_string()
    }
}
