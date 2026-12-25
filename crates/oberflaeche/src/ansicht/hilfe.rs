//! „So geht’s“ in den Einstellungen (E42): je Reiter fünf Handgriffe mit einer kleinen Szene.

mod szene;

use std::borrow::Cow;

use egui::{Context, Id, Key, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};
use kern::einstellungen::{Doppeltippen, Einstellungen};

use self::szene::Szene;
use super::{
    Blatt, einfuehrung,
    einstellungen::tasten::{SPALTE, zeile},
};
use crate::{
    Aussehen,
    farben::rund,
    kennung::{Merkmal, kennung, melden},
    schrift::{GRUND, NEBEN, Schnitt},
    tasten::{Aktion, Kuerzel},
    teile::{Art, Knopf, Schrift, Teil, Umschaltung},
};

/// Womit das Foto bewegt wird.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Geraet {
    #[default]
    Touchpad,
    Maus,
}

/// Merkt sich, was an diesem PC zu finden ist. Einmal beim Start.
pub fn geraet_setzen(ctx: &Context, geraet: Geraet) {
    ctx.data_mut(|d| d.insert_temp(geraet_platz(), geraet));
}

pub(super) fn geraet(ctx: &Context) -> Geraet {
    ctx.data(|d| d.get_temp(geraet_platz())).unwrap_or_default()
}

fn geraet_platz() -> Id {
    Id::unique("hilfe::geraet")
}

/// Szene, Handgriff und Wirkung
pub(super) struct Handgriff {
    szene: Szene,
    titel: &'static str,
    text: Cow<'static, str>,
}

impl Handgriff {
    fn neu(szene: Szene, titel: &'static str, text: impl Into<Cow<'static, str>>) -> Self {
        Self {
            szene,
            titel,
            text: text.into(),
        }
    }

    /// Was Vorleseprogramme sagen.
    pub(super) fn satz(&self) -> String {
        format!("{}. {}", self.titel, self.text)
    }
}

const JA: &str = "Ja, das Foto kommt in deine Auswahl.";
const NEIN: &str = "Nein, das Foto bleibt draußen. Es wird nicht gelöscht.";
const ZUSCHNITT: &str = "Öffnet den Zuschnitt. In der Mitte verschiebst du ihn, an einer Ecke \
                         änderst du seine Größe.";
const VOLLANSICHT: &str = "Zeigt nur dein Foto. Noch einmal bringt dich zurück.";

/// Das zweite Tippen tut, was unter „Bedienung“ eingestellt ist.
fn doppelt(einstellungen: &Einstellungen, [halten, kurz]: [&'static str; 2]) -> Handgriff {
    match einstellungen.bedienung.doppeltippen {
        Doppeltippen::Zuschnitt => Handgriff::neu(Szene::Doppel, halten, ZUSCHNITT),
        Doppeltippen::Vollansicht => Handgriff::neu(Szene::Halten, kurz, VOLLANSICHT),
    }
}

/// Die fünf Handgriffe eines Geräts.
pub(super) fn handgriffe(geraet: Geraet, einstellungen: &Einstellungen) -> [Handgriff; 5] {
    use Handgriff as H;
    match geraet {
        Geraet::Touchpad => [
            H::neu(Szene::Rechts, "Zwei Finger nach rechts", JA),
            H::neu(Szene::Links, "Zwei Finger nach links", NEIN),
            H::neu(
                Szene::Zoom,
                "Zwei Finger hoch oder runter",
                "Vergrößert beim Zuschneiden den Ausschnitt oder macht ihn kleiner.",
            ),
            doppelt(
                einstellungen,
                ["Doppeltippen und festhalten", "Doppeltippen"],
            ),
            H::neu(
                Szene::Streifen,
                "In der Vorschauleiste wischen",
                "Blättert nur durch die kleinen Bilder. Entschieden wird dabei nichts.",
            ),
        ],
        Geraet::Maus => [
            H::neu(Szene::Rechts, "Foto nach rechts ziehen", JA),
            H::neu(Szene::Links, "Foto nach links ziehen", NEIN),
            H::neu(
                Szene::Zoom,
                "Mausrad im Zuschnitt",
                "Vergrößert den Ausschnitt oder macht ihn kleiner.",
            ),
            doppelt(
                einstellungen,
                ["Doppelklicken und festhalten", "Doppelklicken"],
            ),
            H::neu(
                Szene::Griff,
                "Am Strich über den kleinen Bildern ziehen",
                "Macht die Vorschauleiste größer oder kleiner. Ein Klick klappt sie ein.",
            ),
        ],
    }
}

fn werkzeuge(einstellungen: &Einstellungen) -> [Handgriff; 5] {
    use Handgriff as H;
    let umschalten = "zwischen dem Original und deiner Fassung um.";
    let vorher = match Aktion::Vorher.im_satz(einstellungen) {
        Some(taste) => format!("Mit {taste} schaltest du {umschalten}"),
        None => format!("Unter „Anpassen“ schaltest du {umschalten}"),
    };
    let zurueck = match Aktion::Rueckgaengig.tasten(einstellungen).first() {
        Some(taste) if *taste != Kuerzel::nur(Key::Backspace) => format!(
            "Mit {} holst du das letzte Foto zurück, so oft du willst.",
            taste.text()
        ),
        _ => "Die Rücktaste holt das letzte Foto zurück, so oft du willst.".to_owned(),
    };
    let horizont = match Aktion::HorizontZeichnen.im_satz(einstellungen) {
        Some(taste) => format!("Drück {taste}"),
        None => "Schalte im Zuschnitt „Horizont zeichnen“ ein".to_owned(),
    };
    let horizont = format!(
        "{horizont} und zieh eine Linie entlang des Horizonts. Das Foto dreht sich gerade."
    );
    [
        H::neu(Szene::Linie, "Horizont zeichnen", horizont),
        H::neu(
            Szene::Text,
            "Text verschieben",
            "Öffne „Text“ und zieh die Schrift auf dem Foto dorthin, wo sie stehen soll. An den \
             Seiten ziehst du die Textbox breiter oder schmaler.",
        ),
        H::neu(
            Szene::Halten,
            "Ähnliche Fotos vergleichen",
            "Antippen öffnet ein Foto groß. Gedrückt halten zeigt es nur kurz.",
        ),
        H::neu(Szene::Vorher, "Vorher und Nachher", vorher),
        H::neu(Szene::Zurueck, "Rückgängig", zurueck),
    ]
}

/// Höhe einer Zeile, wenn der Text neben die Szene passt
pub(super) const HOEHE: f32 = 100.0;

/// Eine Zeile: links die Szene, rechts Handgriff und Wirkung. Bewegt sich nur, solange sie im Blick
/// ist. `beginn` ist die Zeit, zu der die Szene anfing.
pub(super) fn zeigen(ui: &mut Ui, h: &Handgriff, id: Id, beginn: f64) -> egui::Response {
    const INNEN: f32 = 8.0;
    const LUFT: f32 = 18.0;
    let Aussehen { farben, takt, .. } = Aussehen::von(ui.ctx());
    let breite = ui.available_width();
    let gross = Schrift::neu(GRUND, Schnitt::Halbfett, farben.text);
    let klein = Schrift::neu(NEBEN, Schnitt::Normal, farben.leise);
    let links = INNEN + szene::GROESSE.x + LUFT;
    let platz = breite - links - INNEN;
    let titel = gross.zeile(ui, h.titel, platz);
    let text = klein.zeilen(ui, &h.text, platz, 6);
    let hoch = titel.size().y + 2.0 + text.size().y;
    let hoehe = (hoch + 2.0 * INNEN).max(HOEHE);
    let (_, lage) = ui.allocate_space(vec2(breite, hoehe));

    let maler = ui.painter().clone();
    let im_blick = maler.clip_rect().intersects(lage);
    if im_blick {
        maler.rect_filled(lage, rund(16.0), farben.hoch);
    }
    melden(ui.ctx(), || {
        Merkmal::neu("hz", lage).grund(farben.hoch).ecken(16.0)
    });
    let bewegt = !takt.steht() && im_blick;
    let zeit = bewegt.then(|| (ui.input(|i| i.time) - beginn).max(0.0));
    let ort = pos2(
        lage.left() + INNEN,
        lage.center().y - szene::GROESSE.y / 2.0,
    );
    szene::zeichnen(&maler, h.szene, ort, zeit, &farben);
    if bewegt {
        ui.ctx().request_repaint();
    }
    let mut ecke = pos2(lage.left() + links, lage.center().y - hoch / 2.0);
    let weiter = titel.size().y + 2.0;
    gross.setzen(ui, &maler, ecke, titel, h.titel);
    ecke.y += weiter;
    klein.setzen(ui, &maler, ecke, text, &h.text);

    let antwort = ui.interact(lage, id, Sense::hover());
    let satz = h.satz();
    antwort.widget_info(|| WidgetInfo::labeled(Role::Label, true, &satz));
    kennung(ui.ctx(), &antwort, h.szene.name(), &satz);
    antwort
}

const REITER: [&str; 3] = ["Touchpad", "Maus", "Werkzeuge"];

/// Welcher Reiter offen ist und seit wann
#[derive(Clone, Copy, Debug)]
struct Stand {
    reiter: usize,
    beginn: f64,
}

/// Platz: rechts neben der Navigation, rollt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let ctx = ui.ctx().clone();
    let platz = Id::unique("einstellungen::hilfe");
    let jetzt = ui.input(|i| i.time);
    let mut stand = ctx
        .data(|d| d.get_temp::<Stand>(platz))
        .unwrap_or_else(|| Stand {
            reiter: usize::from(geraet(&ctx) == Geraet::Maus),
            beginn: jetzt,
        });
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let teile = REITER.map(Teil::text);
    let breite = ui.available_width().min(360.0);
    let wahl = Umschaltung::neu("hg", &teile, stand.reiter).breite(breite);
    if let Some(neu) = wahl.zeige(ui) {
        stand = Stand {
            reiter: neu,
            beginn: jetzt,
        };
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(platz, stand));

    let einstellungen = &blatt.z.einstellungen;
    let alle = match stand.reiter {
        0 => handgriffe(Geraet::Touchpad, einstellungen),
        1 => handgriffe(Geraet::Maus, einstellungen),
        _ => werkzeuge(einstellungen),
    };
    ui.add_space(18.0);
    for (nr, handgriff) in alle.iter().enumerate() {
        if nr > 0 {
            ui.add_space(10.0);
        }
        zeigen(ui, handgriff, platz.with(nr), stand.beginn);
    }
    ui.add_space(14.0);
    let klein = Some("Zeigt die wichtigsten Handgriffe.");
    zeile(ui, "Einführung", Schnitt::Halbfett, klein, 62.0, |ui| {
        let knopf = Knopf::neu("einfuehrung", "Noch einmal zeigen").art(Art::Normal);
        if ui.add(knopf.breite(SPALTE)).clicked() {
            einfuehrung::noch_einmal(ui.ctx(), blatt);
        }
    });
}
