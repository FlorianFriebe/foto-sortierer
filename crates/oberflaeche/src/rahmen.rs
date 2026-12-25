//! Der Rahmen um alle Ansichten: Kopfzeile, Meldungen, Tasten, Aussehen.

use egui::{Align, Layout, Rect, Theme, Ui, UiBuilder, pos2, vec2};
use kern::{
    befehl::{Befehl, Hinweis},
    einstellungen::{Einstellungen, Fenstergroesse},
    zustand::{Ansicht, Bereich, Zustand},
};

use crate::{
    Aussehen, NAME,
    ansicht::{self, Blatt, aussuchen, ordner::karte},
    aufklapp,
    bewegung::{Takt, Uebergang, bewegt},
    bilder::Bilder,
    farben::Farben,
    flug::Fluege,
    meldung::Meldungen,
    schliessen::{Anlass, Antwort, Nachfrage},
    schrift::Schnitt,
    schritte,
    symbole::Symbol,
    tasten::{self, Aktion},
    teile::{Art, Knopf, Schrift, beim_foto_loslassen},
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
    zum_zielordner: bool,
    nachfrage: Nachfrage,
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
        self.zum_zielordner |= hinweise.contains(&Hinweis::ZielordnerFehlt);
        self.meldungen.neu(hinweise);
    }

    /// Fragt nach, bevor das Fenster zugeht.
    pub fn schliessen_nachfragen(&mut self, anlass: Anlass) {
        self.nachfrage.stellen(anlass);
    }

    /// Antwort auf [`Self::schliessen_nachfragen`], jede nur einmal.
    pub fn schliessen_antwort(&mut self) -> Option<Antwort> {
        self.nachfrage.antwort()
    }

    /// Zeichnet das ganze Fenster und gibt zurück, was der Mensch getan hat.
    pub fn zeichnen(&mut self, ui: &mut Ui, z: &Zustand, bilder: &Bilder) -> Vec<Befehl> {
        let ctx = ui.ctx().clone();
        self.aussehen(&ctx, z);
        tasten::vorbereiten(&ctx);
        beim_foto_loslassen(&ctx, z.aktuell());
        if self
            .fluege
            .beginnen(&ctx, (z.ansicht, z.vergleich.is_some()))
        {
            aufklapp::alles_schliessen(&ctx);
        }
        if std::mem::take(&mut self.zum_zielordner) {
            karte::zum_zielordner(&ctx);
        }
        let grund = Aussehen::von(&ctx).farben.grund;
        ui.painter().rect_filled(ctx.content_rect(), 0.0, grund);

        let mut blatt = Blatt::neu(z, bilder, &mut self.fluege);
        let mut seite = ui.new_child(UiBuilder::new());
        if ansicht::verdeckt(z) {
            // Mit Tab geht es nur durch das, was zu sehen ist
            seite.visuals_mut().disabled_alpha = 1.0;
            seite.disable();
        }
        ansicht::inhalt(&mut seite, &mut blatt);
        // Die Kopfzeile liegt über dem Inhalt
        match z.ansicht {
            Ansicht::Start => kopf_start(&mut seite, &mut blatt),
            Ansicht::Aussuchen => kopf(&mut seite, &mut blatt, kopf_links, kopf_rechts),
            Ansicht::Ordner | Ansicht::Ansehen => {
                kopf(&mut seite, &mut blatt, |_, _| {}, |_, _| {});
            }
        }
        ansicht::darueber(ui, &mut blatt);
        let mut befehle = blatt.fertig();
        self.fluege.zeichnen(&ctx);
        self.meldungen.zeigen(&ctx, z, &mut befehle);
        if z.export.is_none() {
            self.nachfrage.export_fertig();
        }
        if self.nachfrage.offen() {
            // Dahinter ändert sich nichts, auch nicht mit Tasten.
            befehle.clear();
            self.nachfrage.zeigen(&ctx);
        } else {
            tasten::auswerten(&ctx, z, &mut befehle);
        }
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
    blatt: &mut Blatt<'_>,
    links: impl FnOnce(&mut Ui, &mut Blatt<'_>),
    rechts: impl FnOnce(&mut Ui, &mut Blatt<'_>),
) {
    let z = blatt.z;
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
            blatt.befehl(Befehl::Startseite);
        }
        links(&mut links_ui, blatt);
        schritte::zeigen(ui, lage.center(), blatt);
        let mut rechts_ui = seite(ui, lage, Layout::right_to_left(Align::Center));
        let zahnrad = Knopf::rund("einst", "Einstellungen", Symbol::Zahnrad);
        if rechts_ui.add(zahnrad.hinweis("Einstellungen")).clicked() {
            blatt.befehl(Befehl::EinstellungenOeffnen(Bereich::Aussehen));
        }
        rechts(&mut rechts_ui, blatt);
    });
}

fn kopf_links(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    if blatt.z.vergleich.is_none() {
        aussuchen::ordnerliste::zeichnen(ui, blatt);
    }
}

fn kopf_rechts(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    if blatt.z.vergleich.is_none() && blatt.z.aktuell().is_some() {
        let name = match Aktion::Vollansicht.hinweis(&blatt.z.einstellungen) {
            Some(taste) => format!("Vollansicht ({taste})"),
            None => "Vollansicht".to_owned(),
        };
        let voll = Knopf::rund("voll", &name, Symbol::Vollansicht);
        if ui.add(voll).clicked() {
            blatt.befehl(Befehl::Vollansicht(true));
        }
    }
    aussuchen::kopf::zeichnen(ui, blatt);
}

/// Kopfzeile der Startseite: Name und beschriftetes Zahnrad.
fn kopf_start(ui: &mut Ui, blatt: &mut Blatt<'_>) {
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
    let zahnrad = rechts.add(zahnrad);
    if zahnrad.clicked() {
        blatt.befehl(Befehl::EinstellungenOeffnen(Bereich::Aussehen));
    }
    let frei = Rect::from_min_max(
        pos2(marke.rect.right() + 24.0, lage.top()),
        pos2(zahnrad.rect.left() - 12.0, lage.bottom()),
    );
    ansicht::programm::hinweis(ui, frei, blatt);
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
