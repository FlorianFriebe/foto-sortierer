//! Einführung beim ersten Aussuchen (E42): vier Handgriffe aus „So geht’s“ als Karte über dem Foto.

use egui::{
    Align, Area, Color32, Context, Event, Id, Key, Layout, Modifiers, Order, Rect, Sense, Ui,
    UiBuilder, Vec2, accesskit::Live, vec2,
};
use kern::{
    befehl::Befehl,
    zustand::{Ansicht, Zustand},
};

use crate::{
    Aussehen,
    ansicht::{
        Blatt,
        aussuchen::Flaechen,
        hilfe::{self, Geraet},
    },
    aufklapp,
    bewegung::{Bewegung, Uebergang, bewegt},
    farben::{Tiefe, flaeche, schatten},
    kennung::{Merkmal, melden},
    schrift::{KARTE, NEBEN, Schnitt},
    teile::{self, Art, Knopf, Schrift, Teil, Umschaltung},
};

const BREITE: f32 = 560.0;
const RAND: f32 = 28.0;
const OBEN: f32 = 24.0;
const ECKEN: f32 = 26.0;
/// Zwischen Kopf, Handgriff und Knöpfen
const LUFT: f32 = 16.0;
const KNOPF: f32 = 40.0;
/// Abstand zum Fensterrand
const AUSSEN: f32 = 16.0;

const WEITER: &str = "einf:weiter";
const WEG: &str = "einf:weg";

/// Vier der fünf Handgriffe. Der Zuschnitt kommt vor dem, was in ihm geschieht.
const REIHE: [usize; 4] = [0, 1, 3, 2];

/// Wo jemand in der Einführung ist. Gibt es nur, solange sie zu sehen ist.
#[derive(Clone, Copy, Debug)]
struct Stand {
    schritt: usize,
    geraet: Geraet,
    /// Seit wann dieser Handgriff zu sehen ist
    beginn: f64,
}

fn platz() -> Id {
    Id::unique("einfuehrung")
}

/// „Noch einmal zeigen“ gilt sofort und nicht erst beim nächsten Foto.
fn gleich() -> Id {
    Id::unique("einfuehrung::gleich")
}

/// Liegt sie gerade über allem? Dann wirken Gesten und Tasten nicht auf das Foto.
pub fn offen(ctx: &Context, z: &Zustand) -> bool {
    if z.einstellungen.einfuehrung_gesehen || z.einstellungen_offen.is_some() {
        return false;
    }
    let foto = z.ansicht == Ansicht::Aussuchen && z.vergleich.is_none() && z.aktuell().is_some();
    foto || ctx.data(|d| d.get_temp(gleich()).unwrap_or(false))
}

/// Zeigt sie von vorn. Die Einstellungen gehen dafür zu.
pub fn noch_einmal(ctx: &Context, blatt: &mut Blatt<'_>) {
    ctx.data_mut(|d| {
        d.remove::<Stand>(platz());
        d.insert_temp(gleich(), true);
    });
    blatt.befehl(Befehl::EinfuehrungZeigen(true));
    if blatt.z.einstellungen_offen.is_some() {
        blatt.befehl(Befehl::Schliessen);
    }
}

fn beenden(ctx: &Context, blatt: &mut Blatt<'_>) {
    ctx.data_mut(|d| {
        d.remove::<Stand>(platz());
        d.remove::<bool>(gleich());
    });
    ctx.memory_mut(|m| m.stop_text_input());
    blatt.befehl(Befehl::EinfuehrungZeigen(false));
}

/// Platz: das ganze Fenster.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let jetzt = ctx.input(|i| i.time);
    let bekannt = ctx.data(|d| d.get_temp::<Stand>(platz()));
    let auf = platz().with("auf");
    if bekannt.is_none() {
        aufklapp::alles_schliessen(&ctx);
        // Sie blendet sich jedes Mal neu ein
        ctx.data_mut(|d| d.remove::<Bewegung<f32>>(auf));
        bewegt(&ctx, auf, 0.0, Uebergang::AnsichtWechseln);
    }
    let mut stand = bekannt.unwrap_or_else(|| Stand {
        schritt: 0,
        geraet: hilfe::geraet(&ctx),
        beginn: jetzt,
    });
    let auf: f32 = bewegt(&ctx, auf, 1.0, Uebergang::AnsichtWechseln);
    let mut weg = ctx.input_mut(|i| {
        // Enter ist vielleicht noch vom Starten unten. Weiter geht es erst mit einem neuen Druck.
        i.events.retain(|e| !gehalten(e));
        i.consume_key(Modifiers::NONE, Key::Escape)
    });

    let ganz = ctx.content_rect();
    let antwort = Area::new(platz())
        .order(Order::Middle)
        .fixed_pos(ganz.min)
        .constrain(false)
        .fade_in(false)
        .show(&ctx, |ui| {
            ui.set_clip_rect(ganz);
            ui.multiply_opacity(auf);
            blende(ui, ganz);
            karte(ui, ganz, blatt, &mut stand)
        });
    // Dahinter reagiert nichts, auch nicht auf Tab
    ctx.memory_mut(|m| m.set_modal_layer(antwort.response.layer_id));
    match antwort.inner {
        Some(Knopfdruck::Weiter) if stand.schritt + 1 < REIHE.len() => {
            stand = Stand {
                schritt: stand.schritt + 1,
                beginn: jetzt,
                ..stand
            };
            ctx.request_repaint();
        }
        Some(_) => weg = true,
        None => {}
    }
    if weg {
        beenden(&ctx, blatt);
    } else {
        ctx.data_mut(|d| d.insert_temp(platz(), stand));
    }
}

/// Enter oder Leertaste, die nur wiederholt, weil sie noch unten ist
fn gehalten(ereignis: &Event) -> bool {
    matches!(
        ereignis,
        Event::Key {
            key: Key::Enter | Key::Space,
            repeat: true,
            ..
        }
    )
}

/// Dunkelt alles dahinter ab. Ein Klick daneben schließt nicht, sonst wäre sie versehentlich weg.
fn blende(ui: &Ui, ganz: Rect) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let deckt = if farben.dunkel { 0x80 } else { 0x3d };
    let voll = Color32::from_black_alpha(deckt);
    ui.painter().rect_filled(ganz, 0.0, voll);
    ui.interact(ganz, platz().with("blende"), Sense::click_and_drag());
}

enum Knopfdruck {
    Weiter,
    Ueberspringen,
}

fn karte(ui: &mut Ui, ganz: Rect, blatt: &Blatt<'_>, stand: &mut Stand) -> Option<Knopfdruck> {
    let farben = Aussehen::von(ui.ctx()).farben;
    let hoch = 2.0 * OBEN + 2.0 * KNOPF + 2.0 * LUFT + hilfe::HOEHE;
    let groesse = vec2(BREITE.min(ganz.width() - 2.0 * AUSSEN), hoch);
    // Über dem Foto, damit Leiste und Knöpfe darunter zu sehen bleiben
    let mitte = match blatt.z.ansicht {
        Ansicht::Aussuchen => Flaechen::neu(blatt.z, ganz).foto.center(),
        _ => ganz.center(),
    };
    let grenze = ganz.shrink(AUSSEN).shrink2(groesse / 2.0);
    let lage = Rect::from_center_size(grenze.clamp(mitte), groesse);
    let maler = ui.painter().clone();
    let dunkel = Color32::from_black_alpha(0xaa);
    schatten(&maler, lage, ECKEN, [0.0, 30.0], 80.0, -20.0, dunkel);
    flaeche(&maler, lage, ECKEN, farben.flaeche, Tiefe::Kante, &farben);
    melden(ui.ctx(), || {
        Merkmal::neu("einfuehrung", lage)
            .grund(farben.flaeche)
            .ecken(ECKEN)
    });

    let innen = lage.shrink2(vec2(RAND, OBEN));
    let zeile = |oben: f32, hoehe: f32| {
        Rect::from_min_size(
            innen.left_top() + vec2(0.0, oben),
            vec2(innen.width(), hoehe),
        )
    };
    let kopf = zeile(0.0, KNOPF);
    let titel = Schrift::neu(KARTE, Schnitt::Halbfett, farben.text).gesperrt(-0.01);
    titel.schreiben(ui, &maler, kopf, Align::Min, "So geht’s");
    let mut rechts = seite(ui, kopf, Layout::right_to_left(Align::Center));
    let teile = [Geraet::Touchpad, Geraet::Maus];
    let namen = ["Touchpad", "Maus"].map(Teil::text);
    let wahl = usize::from(stand.geraet == Geraet::Maus);
    if let Some(neu) = Umschaltung::neu("einf", &namen, wahl)
        .breite(200.0)
        .zeige(&mut rechts)
    {
        stand.geraet = teile[neu];
        stand.beginn = ui.input(|i| i.time);
    }

    let alle = hilfe::handgriffe(stand.geraet, &blatt.z.einstellungen);
    let handgriff = &alle[REIHE[stand.schritt]];
    let mut mitte = seite(
        ui,
        zeile(KNOPF + LUFT, hilfe::HOEHE),
        Layout::top_down(Align::Min),
    );
    let id = platz().with("handgriff");
    hilfe::zeigen(&mut mitte, handgriff, id, stand.beginn);
    // Vorleseprogramme sagen jeden neuen Handgriff von allein
    ui.ctx()
        .accesskit_node_builder(id, |knoten| knoten.set_live(Live::Polite));

    let fuss = zeile(KNOPF + hilfe::HOEHE + 2.0 * LUFT, KNOPF);
    let zahl = format!("{} von {}", stand.schritt + 1, REIHE.len());
    let leise = Schrift::neu(NEBEN, Schnitt::Normal, farben.leise);
    leise.schreiben(ui, &maler, fuss, Align::Min, &zahl);
    let letzter = stand.schritt + 1 == REIHE.len();
    let mut unten = seite(ui, fuss, Layout::right_to_left(Align::Center));
    let mut gedrueckt = None;
    let weiter = if letzter { "Fertig" } else { "Weiter" };
    let weiter = Knopf::neu(WEITER, weiter).art(Art::Haupt).taste("↵");
    if unten.add(weiter).clicked() {
        gedrueckt = Some(Knopfdruck::Weiter);
    }
    if !letzter {
        let weg = Knopf::neu(WEG, "Überspringen").taste("Esc");
        if unten.add(weg).clicked() {
            gedrueckt = Some(Knopfdruck::Ueberspringen);
        }
    }
    // Enter führt weiter, solange nichts anderes gewählt ist
    let [weiter, weg] = [WEITER, WEG].map(teile::id);
    ui.memory_mut(|m| {
        if m.focused().is_none() || (letzter && m.focused() == Some(weg)) {
            m.request_focus(weiter);
        }
    });
    gedrueckt
}

fn seite(ui: &mut Ui, lage: Rect, ausrichtung: Layout) -> Ui {
    let mut kind = ui.new_child(UiBuilder::new().max_rect(lage).layout(ausrichtung));
    kind.spacing_mut().item_spacing = Vec2::splat(8.0);
    kind
}
