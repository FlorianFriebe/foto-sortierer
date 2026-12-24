//! Liste der Stile (C34): eigene zuerst, dann die mitgelieferten.
//!
//! Es ist immer nur ein Aufklappfeld offen. Deshalb tritt das Menü zu einem Stil an die Stelle der
//! Liste, statt sich darüber zu öffnen.

use egui::{Align, Id, Key, Rect, Response, Ui, vec2};
use kern::{
    auswahl::{Schriftart, TextStil},
    befehl::Befehl,
    einstellungen::{BenannterStil, mitgelieferte_stile},
    textstil::NAMENSLAENGE,
};

use super::{Gruppe, Pfeile, mitrollen, ordner, rollliste, stil, wandern};
use crate::{
    Aussehen,
    ansicht::Blatt,
    schrift::Schnitt,
    symbole::Symbol,
    teile::{
        Art, Eintrag, Knopf, Menuepunkt, Schrift, Textfeld, alles_markieren,
        liste::zeile,
        menue::{self, gerufen},
    },
};

/// Drei Zeilen. Was darüber hinausgeht, lässt sich rollen.
const LISTE: f32 = 3.0 * 44.0 + 2.0 * 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Welcher {
    /// Nummer in den gemerkten Stilen
    Eigener(usize),
    Mitgeliefert(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Seite {
    #[default]
    Liste,
    /// was sich mit einem Stil machen lässt
    Menue(Welcher),
    /// Nummer und ob es gerade erst beginnt
    Umbenennen(usize, bool),
}

/// Was das offene Feld gerade zeigt.
#[derive(Clone, Debug, Default)]
struct Stand {
    /// zuletzt gezeichnet, danach beginnt es wieder bei der Liste
    bild: u64,
    seite: Seite,
    /// getippter Name
    name: String,
}

/// Platz: in einem Aufklappfeld.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let merker = merker();
    let bild = ui.ctx().cumulative_pass_nr();
    let stand: Option<Stand> = ui.data(|d| d.get_temp(merker));
    let stand = stand.filter(|s| s.bild + 1 >= bild);
    let mut stand = stand.unwrap_or_default();
    stand.bild = bild;
    match stand.seite {
        Seite::Liste => liste(ui, blatt, &mut stand),
        Seite::Menue(welcher) => menue(ui, blatt, &mut stand, welcher),
        Seite::Umbenennen(nr, beginnt) => umbenennen(ui, blatt, &mut stand, (nr, beginnt)),
    }
    ui.data_mut(|d| d.insert_temp(merker, stand));
}

fn liste(ui: &mut Ui, blatt: &mut Blatt<'_>, stand: &mut Stand) {
    let z = blatt.z;
    let eigene = z.einstellungen.stile.iter().enumerate().rev();
    let eigene = eigene.map(|(nr, s)| (Welcher::Eigener(nr), s));
    let feste = mitgelieferte_stile();
    let feste = feste.iter().enumerate();
    let feste = feste.map(|(nr, s)| (Welcher::Mitgeliefert(nr), s));
    let eigener_ordner = z
        .aktuell()
        .and_then(|foto| ordner(z, foto))
        .is_some_and(|o| o.stil.is_some());

    let zeilen = rollliste(ui, LISTE, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut zeilen = Vec::new();
        if eigener_ordner {
            let eintrag = eintrag("stil:auswahl", "Wie die anderen Ordner");
            let antwort = zeile(ui, &eintrag, false, Schriftart::Klar);
            if antwort.clicked() {
                blatt.befehl(Befehl::StilFuerOrdner(None));
                ui.close();
            }
            zeilen.push(antwort);
        }
        for (welcher, stil) in eigene.chain(feste) {
            let teil = match welcher {
                Welcher::Eigener(nr) => format!("stil:eigen:{nr}"),
                Welcher::Mitgeliefert(nr) => format!("stil:{nr}"),
            };
            let eintrag = eintrag(&teil, &stil.name);
            let antwort = zeile(ui, &eintrag, false, stil.stil.schriftart);
            if gerufen(ui, &antwort) {
                stand.seite = Seite::Menue(welcher);
            } else if antwort.clicked() {
                blatt.befehl(Befehl::StilAnwenden(Box::new(passend(
                    blatt, welcher, stil,
                ))));
                ui.close();
            }
            zeilen.push(antwort.on_hover_text("Rechtsklick für mehr"));
        }
        let einlesen = Menuepunkt::neu("stil-einlesen", Symbol::OrdnerOffen, "Einlesen …");
        let einlesen = menue::zeile(ui, merker(), &einlesen);
        if einlesen.clicked() {
            blatt.befehl(Befehl::StilEinlesen);
            ui.close();
        }
        zeilen.push(einlesen);
        mitrollen(ui, &zeilen);
        zeilen
    });
    let (feld, knopf) = namensfeld(ui, &mut stand.name, "stilneu", "Merken", 79.5);
    if knopf.clicked() || eingegeben(ui, &feld) {
        blatt.befehl(Befehl::StilMerken(std::mem::take(&mut stand.name)));
        ui.close();
    }
    let zeilen = Gruppe {
        teile: zeilen,
        einstieg: 0,
        pfeile: Pfeile::Hoch,
    };
    let gruppen = [zeilen, Gruppe::einzeln(feld), Gruppe::einzeln(knopf)];
    if stand.seite == Seite::Liste {
        wandern(ui, &gruppen);
    }
}

fn merker() -> Id {
    Id::unique("textstile")
}

fn eintrag<'a>(teil: &'a str, text: &'a str) -> Eintrag<'a> {
    Eintrag {
        teil,
        text,
        erklaerung: None,
    }
}

/// Ein mitgelieferter Stil lässt die Spalte „Textbox“, wie sie ist. Ein eigener enthält sie.
fn passend(blatt: &Blatt<'_>, welcher: Welcher, neu: &BenannterStil) -> BenannterStil {
    let mut neu = neu.clone();
    if let (Welcher::Mitgeliefert(_), Some(gilt)) = (welcher, stil(blatt.z)) {
        neu.stil = TextStil {
            breite: gilt.breite,
            ausrichtung: gilt.ausrichtung,
            umbruch: gilt.umbruch,
            ..neu.stil
        };
    }
    neu
}

/// Feld für den Namen und der Knopf daneben.
fn namensfeld(
    ui: &mut Ui,
    name: &mut String,
    teil: &str,
    text: &str,
    breite: f32,
) -> (Response, Response) {
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 40.0));
    let knopf = Rect::from_min_size(lage.right_top() - vec2(breite, 0.0), vec2(breite, 40.0));
    let feld = Textfeld::neu("stn", "Name für den Stil", name)
        .ohne_beschriftung()
        .leer("Name")
        .hoehe(40.0)
        .innen(10.0)
        .hoechstens(NAMENSLAENGE);
    let feld = ui.put(lage.with_max_x(knopf.left() - 6.0), feld);
    let taste = Knopf::neu(teil, text).art(Art::Haupt).breite(breite);
    (feld, ui.put(knopf, taste))
}

/// Ob im Feld gerade Enter gedrückt wurde.
fn eingegeben(ui: &Ui, feld: &Response) -> bool {
    feld.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

fn menue(ui: &mut Ui, blatt: &mut Blatt<'_>, stand: &mut Stand, welcher: Welcher) {
    let eigene = &blatt.z.einstellungen.stile;
    let gemeint = match welcher {
        Welcher::Eigener(nr) => eigene.get(nr).cloned(),
        Welcher::Mitgeliefert(nr) => mitgelieferte_stile().into_iter().nth(nr),
    };
    let Some(gemeint) = gemeint else {
        stand.seite = Seite::Liste;
        return;
    };
    ui.spacing_mut().item_spacing.y = 2.0;
    let mut punkte = vec![
        Menuepunkt::neu("stil-zurueck", Symbol::Zurueck, "Alle Stile"),
        Menuepunkt::neu("stil-ordner", Symbol::Ordner, "Nur für diesen Ordner"),
    ];
    if matches!(welcher, Welcher::Eigener(_)) {
        punkte.extend([
            Menuepunkt::neu("stil-umbenennen", Symbol::Stift, "Umbenennen"),
            Menuepunkt::neu("stil-ausgeben", Symbol::Kopie, "Ausgeben …"),
            Menuepunkt::neu("stil-loeschen", Symbol::Entfernen, "Löschen"),
        ]);
    }
    kopfzeile(ui, &gemeint);
    let zeilen = punkte.iter().map(|p| menue::zeile(ui, merker(), p));
    let zeilen: Vec<Response> = zeilen.collect();
    match (zeilen.iter().position(Response::clicked), welcher) {
        (Some(0), _) => stand.seite = Seite::Liste,
        (Some(1), _) => {
            let stil = passend(blatt, welcher, &gemeint).stil;
            blatt.befehl(Befehl::StilFuerOrdner(Some(stil)));
            ui.close();
        }
        (Some(2), Welcher::Eigener(nr)) => {
            stand.name = gemeint.name;
            stand.seite = Seite::Umbenennen(nr, true);
        }
        (Some(3), Welcher::Eigener(nr)) => {
            blatt.befehl(Befehl::StilAusgeben(nr));
            ui.close();
        }
        (Some(4), Welcher::Eigener(nr)) => {
            blatt.befehl(Befehl::StilEntfernen(nr));
            stand.seite = Seite::Liste;
        }
        _ => wandern(
            ui,
            &[Gruppe {
                teile: zeilen,
                einstieg: 1,
                pfeile: Pfeile::Hoch,
            }],
        ),
    }
}

/// Um welchen Stil es geht, in seiner Schrift.
fn kopfzeile(ui: &mut Ui, stil: &BenannterStil) {
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 36.0));
    let farbe = Aussehen::von(ui.ctx()).farben.text;
    let schrift = Schrift::neu(16.0, Schnitt::Normal, farbe).in_art(stil.stil.schriftart);
    let innen = lage.shrink2(vec2(12.0, 0.0));
    schrift.schreiben(ui, ui.painter(), innen, Align::Min, &stil.name);
}

fn umbenennen(ui: &mut Ui, blatt: &mut Blatt<'_>, stand: &mut Stand, (nr, beginnt): (usize, bool)) {
    let (feld, knopf) = namensfeld(ui, &mut stand.name, "stil-name", "Ändern", 79.5);
    if beginnt {
        feld.request_focus();
        alles_markieren(ui, feld.id, &stand.name);
        stand.seite = Seite::Umbenennen(nr, false);
    }
    if knopf.clicked() || eingegeben(ui, &feld) {
        let name = std::mem::take(&mut stand.name);
        blatt.befehl(Befehl::StilUmbenennen(nr, name));
        stand.seite = Seite::Liste;
        return;
    }
    wandern(ui, &[Gruppe::einzeln(feld), Gruppe::einzeln(knopf)]);
}
