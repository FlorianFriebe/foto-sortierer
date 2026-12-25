//! Rund um das Programm (E44): der Hinweis oben rechts auf der Startseite und die vorbereitete
//! Meldung zum Lesen.

use egui::{
    Align, Color32, Context, Frame, Id, Key, Layout, Modal, Modifiers, Rect, Role, ScrollArea,
    Sense, Ui, Vec2, WidgetInfo, accesskit::Live, pos2, vec2,
};
use kern::{
    befehl::Befehl,
    zustand::{Update, Zustand},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    aufklapp,
    farben::{Tiefe, flaeche, rund},
    kennung::{Merkmal, melden},
    meldung,
    schrift::{GRUND, NEBEN, Schnitt},
    symbole::Symbol,
    teile::{self, Art, Bild, Knopf, Schrift},
};

/// Kennung und Wort eines Knopfs, dazu was er tut
type Weg = (&'static str, &'static str, Befehl);

/// Was gerade zu sagen ist, immer nur eins. Ein Absturz geht vor.
fn zu_sagen(z: &Zustand) -> Option<(Symbol, String, Vec<Weg>)> {
    let r = &z.rundum;
    if r.absturz {
        let wege = vec![
            ("absturz:melden", "Melden", Befehl::ProblemMelden),
            ("absturz:zu", "Schließen", Befehl::AbsturzGelesen),
        ];
        let text = "Das Programm ist zuletzt abgestürzt.".to_owned();
        return Some((Symbol::Warnung, text, wege));
    }
    if r.update_spaeter {
        return None;
    }
    let spaeter = ("update:spaeter", "Später", Befehl::UpdateSpaeter);
    let (text, wege) = match r.update {
        Update::Nichts | Update::Sucht => return None,
        Update::Gefunden(version) => (
            format!("Version {version} ist da."),
            vec![("update:laden", "Laden", Befehl::UpdateLaden), spaeter],
        ),
        Update::Laedt(version, prozent) => {
            (format!("Version {version} lädt … {prozent} %"), vec![])
        }
        Update::Bereit(version) => (
            format!("Version {version} ist bereit."),
            vec![
                ("update:neustart", "Neu starten", Befehl::NeuStarten),
                spaeter,
            ],
        ),
    };
    Some((Symbol::Info, text, wege))
}

/// Hinweis in der Kopfzeile der Startseite. `platz` ist frei, er steht darin ganz rechts und
/// wächst nach unten, wenn der Text umbricht.
pub fn hinweis(ui: &mut Ui, platz: Rect, blatt: &mut Blatt<'_>) {
    const SYMBOL: f32 = 20.0;
    const LUFT: f32 = 10.0;
    let Some((symbol, text, wege)) = zu_sagen(blatt.z) else {
        return;
    };
    let f = Aussehen::von(ui.ctx()).farben;
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, f.grund);
    let breiten: Vec<f32> = wege
        .iter()
        .map(|(_, wort, _)| meldung::knopf_breite(ui, wort))
        .collect();
    let knoepfe: f32 = breiten.iter().map(|b| b + 6.0).sum();
    let rand = if wege.is_empty() { 18.0 } else { 2.0 + LUFT };
    let neben = 14.0 + SYMBOL + LUFT + knoepfe + rand;
    let satz = schrift.zeilen(ui, &text, platz.width() - neben, 3);
    let groesse = vec2(neben + satz.size().x, satz.size().y + 22.0);
    let oben = platz.top() + ((platz.height() - groesse.y) / 2.0).max(0.0);
    let lage = Rect::from_min_size(pos2(platz.right() - groesse.x, oben), groesse);

    let antwort = ui.interact(lage, Id::unique("rundum"), Sense::hover());
    antwort.widget_info(|| WidgetInfo::labeled(Role::Status, true, &text));
    ui.ctx()
        .accesskit_node_builder(antwort.id, |knoten| knoten.set_live(Live::Polite));
    flaeche(ui.painter(), lage, 18.0, f.text, Tiefe::Schwebend, &f);
    melden(ui.ctx(), || {
        Merkmal::neu("rundum", lage).grund(f.text).ecken(18.0)
    });
    let bild = pos2(lage.left() + 14.0 + SYMBOL / 2.0, lage.center().y);
    Bild::Voll(symbol).zeichnen(ui, ui.painter(), bild, SYMBOL, f.grund);
    let ecke = pos2(bild.x + SYMBOL / 2.0 + LUFT, lage.top() + 11.0);
    schrift.setzen(ui, ui.painter(), ecke, satz, &text);

    let mut links = lage.right() - 2.0 - knoepfe;
    for ((teil, wort, befehl), breite) in wege.into_iter().zip(breiten) {
        let ort = Rect::from_min_size(
            pos2(links, lage.center().y - meldung::KNOPF / 2.0),
            vec2(breite, meldung::KNOPF),
        );
        melden(ui.ctx(), || Merkmal::neu(teil, ort).ecken(10.0));
        if meldung::knopf(ui, teil, ort, wort) {
            blatt.befehl(befehl);
        }
        links += breite + 6.0;
    }
}

const ABBRECHEN: &str = "melden:zu";
const BREITE: f32 = 520.0;
const RAND: f32 = 28.0;
const ECKEN: f32 = 26.0;
const TITEL: &str = "Problem melden";
const DAVOR: &str =
    "Das steht in der vorbereiteten Nachricht. Pfade und Namen von dir sind nicht dabei.";
const DANACH: &str = "Von allein wird nichts gesendet. Auf GitHub schreibst du dazu, was passiert \
     ist, und schickst die Nachricht selbst ab. Dort kann sie jeder lesen.";

fn merker() -> Id {
    Id::unique("melden")
}

/// Was die offene Karte sich merkt
#[derive(Clone, Copy, Debug, Default)]
struct Karte {
    kopiert: bool,
}

/// Zeigt die vorbereitete Meldung im Wortlaut. Zeichnet nichts, solange keine da ist.
pub fn bericht(ctx: &Context, blatt: &mut Blatt<'_>) {
    let Some(text) = blatt.z.rundum.bericht.clone() else {
        ctx.data_mut(|d| d.remove::<Karte>(merker()));
        return;
    };
    let bisher: Option<Karte> = ctx.data(|d| d.get_temp(merker()));
    if bisher.is_none() {
        aufklapp::alles_schliessen(ctx);
    }
    // Esc schließt nur die Karte, nicht auch noch die Einstellungen dahinter
    let esc = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    let mut karte = bisher.unwrap_or_default();
    let farben = Aussehen::von(ctx).farben;
    let deckt = if farben.dunkel { 0x80 } else { 0x3d };
    let rahmen = Frame::new()
        .fill(farben.flaeche)
        .corner_radius(rund(ECKEN))
        .inner_margin(RAND);
    let gezeigt = Modal::new(Id::unique("melden::karte"))
        .backdrop_color(Color32::from_black_alpha(deckt))
        .frame(rahmen)
        .show(ctx, |ui| {
            inhalt(ui, &text, bisher.is_none(), &mut karte, blatt);
        });
    let lage = gezeigt.response.rect;
    melden(ctx, || {
        Merkmal::neu("melden", lage)
            .grund(farben.flaeche)
            .ecken(ECKEN)
    });
    if esc || gezeigt.backdrop_response.clicked() {
        blatt.befehl(Befehl::Schliessen);
    }
    ctx.data_mut(|d| d.insert_temp(merker(), karte));
}

fn inhalt(ui: &mut Ui, text: &str, neu: bool, karte: &mut Karte, blatt: &mut Blatt<'_>) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let fenster = ui.ctx().content_rect().size();
    let breite = BREITE.min(fenster.x - 2.0 * RAND - 32.0);
    ui.set_width(breite);
    ui.spacing_mut().item_spacing = vec2(8.0, 12.0);
    ui.ctx().accesskit_node_builder(ui.unique_id(), |knoten| {
        knoten.set_role(Role::Dialog);
        knoten.set_modal();
        knoten.set_label(TITEL);
        knoten.set_description(format!("{DAVOR}\n{text}\n{DANACH}"));
    });
    let absatz = |ui: &mut Ui, schrift: Schrift, text: &str| {
        let breite = ui.available_width();
        let satz = schrift.zeilen(ui, text, breite, 40);
        let (_, lage) = ui.allocate_space(vec2(breite, satz.size().y));
        schrift.setzen(ui, ui.painter(), lage.min, satz, text);
    };
    let normal = Schrift::neu(GRUND, Schnitt::Normal, farben.text);
    let titel = Schrift::neu(18.0, Schnitt::Halbfett, farben.text);
    absatz(ui, titel, TITEL);
    absatz(ui, normal, DAVOR);

    let kasten = Frame::new()
        .fill(farben.hoch)
        .corner_radius(rund(14.0))
        .inner_margin(14.0);
    let kasten = kasten.show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        // Ist das Fenster klein, rollt nur dieser Text. Die Knöpfe bleiben zu sehen.
        ScrollArea::vertical()
            .id_salt("melden::text")
            .max_height((fenster.y - 360.0).max(60.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let schrift = Schrift::neu(NEBEN, Schnitt::Normal, farben.text);
                absatz(ui, schrift, text);
            });
    });
    let lage = kasten.response.rect;
    melden(ui.ctx(), || {
        Merkmal::neu("melden:text", lage)
            .grund(farben.hoch)
            .ecken(14.0)
    });
    absatz(ui, normal, DANACH);
    ui.add_space(8.0);

    ui.allocate_ui_with_layout(
        vec2(breite, 40.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            let github = Knopf::neu("melden:github", "Auf GitHub öffnen").art(Art::Haupt);
            if ui.add(github).clicked() {
                blatt.befehl(Befehl::MeldungOeffnen(text.to_owned()));
            }
            let wort = if karte.kopiert { "Kopiert" } else { "Kopieren" };
            if ui
                .add(Knopf::neu("melden:kopieren", wort).art(Art::Normal))
                .clicked()
            {
                ui.ctx().copy_text(text.to_owned());
                karte.kopiert = true;
            }
            if ui.add(Knopf::neu(ABBRECHEN, "Abbrechen")).clicked() {
                blatt.befehl(Befehl::Schliessen);
            }
            if neu {
                // Erst lesen: Enter öffnet nicht aus Versehen den Browser
                ui.memory_mut(|m| m.request_focus(teile::id(ABBRECHEN)));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let protokoll = Knopf::neu("melden:protokoll", "Protokoll öffnen")
                    .hinweis("Die Aufzeichnung auf diesem PC. Sie wird nicht mitgeschickt.");
                if ui.add(protokoll).clicked() {
                    blatt.befehl(Befehl::ProtokollOeffnen);
                }
            });
        },
    );
}
