//! Der Rahmen um alle Ansichten: Kopfzeile, Meldungen, Tasten, Aussehen.

use egui::{Align, Layout, Rect, Theme, Ui, UiBuilder, pos2, vec2};
use kern::{
    befehl::{Befehl, Hinweis},
    einstellungen::{Einstellungen, Fenstergroesse},
    zustand::{Ansicht, Bereich, Zustand},
};

use crate::{
    Aussehen, NAME, aufklapp,
    bewegung::{Takt, Uebergang, bewegt},
    farben::Farben,
    flug::Fluege,
    meldung::Meldungen,
    schrift::Schnitt,
    schritte,
    symbole::Symbol,
    tasten,
    teile::{Art, Knopf, Schrift},
};

/// Schmaler entfallen kleine Zusätze.
pub const ENG: f32 = 1120.0;
/// Kopfzeile: Abstand oben und an den Seiten, Höhe
const OBEN: f32 = 10.0;
const SEITE: f32 = 14.0;
const HOEHE: f32 = 44.0;

/// Alles, was die Oberfläche zwischen zwei Bildern behält. Was zählt, steht im [`Zustand`].
#[derive(Clone, Debug, Default)]
pub struct Fenster {
    takt: Takt,
    meldungen: Meldungen,
    pub fluege: Fluege,
}

impl Fenster {
    /// `windows_animiert` ist die Einstellung „Animationseffekte“ von Windows.
    pub fn neu(windows_animiert: bool) -> Self {
        Self {
            takt: Takt::neu(Default::default(), windows_animiert),
            ..Self::default()
        }
    }

    /// Zeigt, was `kern` nach einem Befehl zu sagen hat.
    pub fn melden(&mut self, hinweise: Vec<Hinweis>) {
        self.meldungen.neu(hinweise);
    }

    /// Zeichnet das ganze Fenster und gibt zurück, was der Mensch getan hat.
    pub fn zeichnen(&mut self, ui: &mut Ui, z: &Zustand) -> Vec<Befehl> {
        let ctx = ui.ctx().clone();
        self.aussehen(&ctx, z);
        tasten::vorbereiten(&ctx);
        if self
            .fluege
            .beginnen(&ctx, (z.ansicht, z.vergleich.is_some()))
        {
            aufklapp::alles_schliessen(&ctx);
        }
        let grund = Aussehen::von(&ctx).farben.grund;
        ui.painter().rect_filled(ctx.content_rect(), 0.0, grund);

        let mut befehle = Vec::new();
        // Den Inhalt der Ansichten bringen die Pakete ab B19
        match z.ansicht {
            Ansicht::Start => kopf_start(ui, &mut befehle),
            _ => kopf(ui, z, &mut befehle, |_, _| {}, |_, _| {}),
        }
        self.fluege.zeichnen(&ctx);
        self.meldungen.zeigen(&ctx, z, &mut befehle);
        tasten::auswerten(&ctx, z, &mut befehle);
        for befehl in &befehle {
            if matches!(befehl, Befehl::Entscheiden(_)) {
                self.takt.entschieden(ctx.input(|i| i.time));
            }
        }
        if !befehle.is_empty() {
            // Das Ergebnis soll gleich zu sehen sein
            ctx.request_repaint();
        }
        befehle
    }

    fn aussehen(&mut self, ctx: &egui::Context, z: &Zustand) {
        let a = &z.einstellungen.aussehen;
        self.takt.feder = a.uebergaenge;
        let aussehen = Aussehen {
            farben: Farben::neu(ist_dunkel(ctx, z), a.akzent),
            takt: self.takt,
            tasten: a.tasten_zeigen,
        };
        if Aussehen::von(ctx) != aussehen {
            aussehen.setzen(ctx);
        }
        let faktor = vergroesserung(ctx, &z.einstellungen);
        if (ctx.zoom_factor() - faktor).abs() > 1e-3 {
            ctx.set_zoom_factor(faktor);
        }
    }
}

fn ist_dunkel(ctx: &egui::Context, z: &Zustand) -> bool {
    use kern::einstellungen::Thema;

    let a = &z.einstellungen.aussehen;
    match a.thema {
        _ if a.aussuchen_dunkel && z.ansicht == Ansicht::Aussuchen => true,
        Thema::Hell => false,
        Thema::Dunkel => true,
        Thema::Windows => ctx.system_theme() == Some(Theme::Dark),
    }
}

/// Größere Schrift macht alles größer, aber nie so sehr, dass die Ansichten nicht mehr passen.
fn vergroesserung(ctx: &egui::Context, einstellungen: &Einstellungen) -> f32 {
    let gewuenscht = f32::from(einstellungen.aussehen.schriftgroesse) / 100.0;
    let [breite, hoehe] = Fenstergroesse::KLEINSTE;
    let platz = ctx.content_rect().size() * ctx.zoom_factor();
    // Beim ersten Bild ist die Größe manchmal noch unbekannt
    if !platz.is_finite() || platz.min_elem() < 1.0 {
        return gewuenscht;
    }
    // Die Titelleiste zählt im Entwurf mit
    let hoechstens = (platz.x / breite).min(platz.y / (hoehe - 32.0)).max(1.0);
    gewuenscht.min(hoechstens)
}

/// Kopfzeile mit Haus, Schritten und Zahnrad.
///
/// `links` kommt nach dem Haus, `rechts` vor dem Zahnrad und wird von rechts nach links gesetzt.
pub fn kopf(
    ui: &mut Ui,
    z: &Zustand,
    befehle: &mut Vec<Befehl>,
    links: impl FnOnce(&mut Ui, &mut Vec<Befehl>),
    rechts: impl FnOnce(&mut Ui, &mut Vec<Befehl>),
) {
    // In der Vollansicht fährt sie nach oben hinaus
    let ziel = if z.vollansicht { 1.0 } else { 0.0 };
    let id = egui::Id::unique("kopf");
    let weg: f32 = bewegt(ui.ctx(), id, ziel, Uebergang::WerkzeugOeffnen);
    if weg >= 1.0 {
        return;
    }
    let lage = platz(ui).translate(vec2(0.0, -84.0 * weg));
    ui.scope(|ui| {
        ui.multiply_opacity(1.0 - weg);
        if z.vollansicht {
            ui.disable();
        }
        let mut links_ui = seite(ui, lage, Layout::left_to_right(Align::Center));
        let haus = Knopf::rund("heim", "Zur Startseite", Symbol::Haus);
        let haus = haus.hinweis("Zur Startseite. Dein Stand wird gemerkt.");
        if links_ui.add(haus).clicked() {
            befehle.push(Befehl::Startseite);
        }
        links(&mut links_ui, befehle);
        schritte::zeigen(ui, lage.center(), z, befehle);
        let mut rechts_ui = seite(ui, lage, Layout::right_to_left(Align::Center));
        let zahnrad = Knopf::rund("einst", "Einstellungen", Symbol::Zahnrad);
        if rechts_ui.add(zahnrad.hinweis("Einstellungen")).clicked() {
            befehle.push(Befehl::EinstellungenOeffnen(Bereich::Aussehen));
        }
        rechts(&mut rechts_ui, befehle);
    });
}

/// Kopfzeile der Startseite: Name und beschriftetes Zahnrad.
fn kopf_start(ui: &mut Ui, befehle: &mut Vec<Befehl>) {
    schritte::vergessen(ui.ctx());
    let farben = Aussehen::von(ui.ctx()).farben;
    let lage = platz(ui);
    let schrift = Schrift::neu(17.0, Schnitt::Halbfett, farben.text);
    let kasten = Rect::from_min_max(lage.min + vec2(6.0, 0.0), lage.max);
    schrift.schreiben(ui, ui.painter(), kasten, Align::Min, NAME);
    let marke = ui.interact(
        kasten.with_max_x(kasten.left() + schrift.breite(ui, NAME)),
        egui::Id::unique("marke"),
        egui::Sense::hover(),
    );
    marke.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, NAME));
    let mut rechts = seite(ui, lage, Layout::right_to_left(Align::Center));
    let zahnrad = Knopf::neu("einst", "Einstellungen")
        .symbol(Symbol::Zahnrad)
        .art(Art::Schwebend);
    if rechts.add(zahnrad).clicked() {
        befehle.push(Befehl::EinstellungenOeffnen(Bereich::Aussehen));
    }
}

fn platz(ui: &Ui) -> Rect {
    let fenster = ui.ctx().content_rect();
    Rect::from_min_max(
        fenster.min + vec2(SEITE, OBEN),
        pos2(fenster.right() - SEITE, fenster.top() + OBEN + HOEHE),
    )
}

fn seite(ui: &mut Ui, lage: Rect, ausrichtung: Layout) -> Ui {
    let mut kind = ui.new_child(UiBuilder::new().max_rect(lage).layout(ausrichtung));
    kind.spacing_mut().item_spacing.x = 12.0;
    kind
}
