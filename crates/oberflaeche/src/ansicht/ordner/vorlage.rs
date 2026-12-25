//! Vorlagen im Reiter „Auswahl“ (E43): merken, anwenden, umbenennen, entfernen.
//!
//! Ohne Vorlage steht dort nur „Als Vorlage merken“, sonst die Liste mit diesem Punkt am Ende. Wie
//! bei den Stilen tritt das Menü zu einer Vorlage an die Stelle der Liste.

use egui::{Align, Id, Key, Rect, Response, Ui, UiBuilder, pos2, vec2};
use kern::{
    auswahl::{NAME_LAENGE, Schriftart},
    befehl::Befehl,
    einstellungen::Vorlage,
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    aufklapp::Aufklappfeld,
    schrift::{GRUND, NEBEN, Schnitt},
    symbole::Symbol,
    teile::{
        self, Art, Eintrag, Knopf, Menuepunkt, Schrift, Textfeld, alles_markieren,
        liste::{self, zeile},
        menue::{self, gerufen, zeilentasten},
    },
};

/// Kennung des Knopfs und der Liste. Beide stehen an derselben Stelle, nie zugleich.
const TEIL: &str = "pvorl";
const HOEHE: f32 = 34.0;
const BREITE: f32 = 312.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Seite {
    #[default]
    Liste,
    /// was sich mit der Vorlage dieser Nummer machen lässt
    Menue(usize),
    Merken,
    Umbenennen(usize),
}

/// Was das offene Feld gerade zeigt.
#[derive(Clone, Debug, Default)]
struct Stand {
    /// zuletzt gezeichnet, danach beginnt es wieder von vorn
    bild: u64,
    seite: Seite,
    /// getippter Name
    name: String,
    /// Das Namensfeld ist schon gewählt
    gewaehlt: bool,
}

impl Stand {
    fn benennen(&mut self, seite: Seite, name: &str) {
        (self.seite, self.gewaehlt) = (seite, false);
        name.clone_into(&mut self.name);
    }
}

/// Platz: im Reiter „Auswahl“ unter dem Namen.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    let vorlagen = &z.einstellungen.vorlagen;
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), HOEHE));
    let schrift = Schrift::neu(GRUND, Schnitt::Mittel, farben.text);
    schrift.schreiben(ui, ui.painter(), lage, Align::Min, "Vorlage");

    let passt = vorlagen.iter().position(|v| v.passt_zu(auswahl));
    let antwort = if vorlagen.is_empty() {
        let knopf = Knopf::neu(TEIL, "Als Vorlage merken").art(Art::Normal);
        let breite = knopf.bedarf(ui);
        rechts(ui, lage, breite).add(knopf.breite(breite).hoehe(HOEHE))
    } else {
        let gezeigt = passt.map_or("Keine", |nr| &vorlagen[nr].name);
        let ui = &mut rechts(ui, lage, 230.0);
        liste::feld(ui, TEIL, "Vorlage", gezeigt, true, false, Schriftart::Klar)
    };

    let merker = Id::unique("ordner::vorlage");
    let bild = ui.ctx().cumulative_pass_nr();
    let stand: Option<Stand> = ui.data(|d| d.get_temp(merker));
    let mut stand = stand.filter(|s| s.bild + 1 >= bild).unwrap_or_default();
    if stand.seite == Seite::Liste && vorlagen.is_empty() {
        stand.seite = Seite::Merken;
    }
    let innen = match stand.seite {
        Seite::Liste | Seite::Menue(_) => 8.0,
        Seite::Merken | Seite::Umbenennen(_) => 16.0,
    };
    let feld = Aufklappfeld::neu(&antwort).breite(BREITE).innen(innen);
    let offen = feld.abstand(2.0).zeige(ui, |ui| match stand.seite {
        Seite::Liste => liste(ui, blatt, &mut stand, passt),
        Seite::Menue(nr) => menue(ui, blatt, &mut stand, nr),
        Seite::Merken => merken(ui, blatt, &mut stand),
        Seite::Umbenennen(nr) => umbenennen(ui, blatt, &mut stand, nr),
    });
    if offen.is_some() {
        stand.bild = bild;
        ui.data_mut(|d| d.insert_temp(merker, stand));
    }
}

fn rechts(ui: &mut Ui, lage: Rect, breite: f32) -> Ui {
    let platz = lage.with_min_x(lage.right() - breite);
    ui.new_child(UiBuilder::new().max_rect(platz))
}

fn liste(ui: &mut Ui, blatt: &mut Blatt<'_>, stand: &mut Stand, passt: Option<usize>) {
    let mut zeilen = Vec::new();
    for (nr, vorlage) in blatt.z.einstellungen.vorlagen.iter().enumerate() {
        let eintrag = Eintrag {
            teil: &format!("vorl:{nr}"),
            text: &vorlage.name,
            erklaerung: Some(&kurz(vorlage)),
        };
        let antwort = zeile(ui, &eintrag, passt == Some(nr), Schriftart::Klar);
        if gerufen(ui, &antwort) {
            stand.seite = Seite::Menue(nr);
        } else if antwort.clicked() {
            if passt != Some(nr) {
                blatt.befehl(Befehl::VorlageAnwenden(nr));
            }
            ui.close();
        }
        zeilen.push(antwort.on_hover_text("Rechtsklick für mehr"));
    }
    let neu = Menuepunkt::neu("vorl-merken", Symbol::Kopie, "Als Vorlage merken");
    let neu = menue::zeile(ui, teile::id(TEIL), &neu);
    if neu.clicked() {
        stand.benennen(Seite::Merken, "");
    }
    zeilen.push(neu);
    if stand.seite == Seite::Liste {
        wandern(ui, &zeilen, passt.unwrap_or(0));
    }
}

/// Woran man eine Vorlage erkennt: ihr Rahmen und wohin die fertigen Bilder kommen.
fn kurz(vorlage: &Vorlage) -> String {
    let (rahmen, ort) = (&vorlage.vorgaben.rahmen, &vorlage.vorgaben.ablage.ort);
    let rahmen = match rahmen.name.as_str() {
        "" => format!("{} × {}", rahmen.breite, rahmen.hoehe),
        name => name.to_owned(),
    };
    match ort.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next() {
        Some(ordner) if !ordner.is_empty() => format!("{rahmen}, nach „{ordner}“"),
        _ => rahmen,
    }
}

/// Tasten in den Zeilen. Eine lange Liste rollt mit.
fn wandern(ui: &Ui, zeilen: &[Response], beginn: usize) {
    zeilentasten(ui, zeilen, beginn);
    if let Some(neu) = zeilen.iter().find(|z| z.gained_focus()) {
        neu.scroll_to_me(None);
    }
}

fn menue(ui: &mut Ui, blatt: &mut Blatt<'_>, stand: &mut Stand, nr: usize) {
    let vorlagen = &blatt.z.einstellungen.vorlagen;
    let Some(vorlage) = vorlagen.get(nr) else {
        stand.seite = Seite::Liste;
        return;
    };
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 36.0));
    let farbe = Aussehen::von(ui.ctx()).farben.text;
    let schrift = Schrift::neu(GRUND, Schnitt::Halbfett, farbe);
    let innen = lage.shrink2(vec2(12.0, 0.0));
    schrift.schreiben(ui, ui.painter(), innen, Align::Min, &vorlage.name);

    let punkte = [
        Menuepunkt::neu("vorl-zurueck", Symbol::Zurueck, "Alle Vorlagen"),
        Menuepunkt::neu("vorl-umbenennen", Symbol::Stift, "Umbenennen"),
        Menuepunkt::neu("vorl-entfernen", Symbol::Entfernen, "Entfernen")
            .erklaerung("Deine Auswahlen bleiben, wie sie sind"),
    ];
    let zeilen = punkte.map(|p| menue::zeile(ui, teile::id(TEIL), &p));
    match zeilen.iter().position(Response::clicked) {
        Some(0) => stand.seite = Seite::Liste,
        Some(1) => stand.benennen(Seite::Umbenennen(nr), &vorlage.name),
        Some(_) => {
            blatt.befehl(Befehl::VorlageEntfernen(nr));
            stand.seite = Seite::Liste;
            if vorlagen.len() == 1 {
                ui.close();
            }
        }
        None => wandern(ui, &zeilen, 1),
    }
}

fn merken(ui: &mut Ui, blatt: &mut Blatt<'_>, stand: &mut Stand) {
    let name = stand.name.trim();
    let gibt_es = blatt.z.einstellungen.vorlagen.iter();
    let gibt_es = gibt_es.map(|v| &v.name).any(|n| n == name);
    let (satz, knopf) = if gibt_es {
        ("Die Vorlage gibt es schon, sie wird ersetzt.", "Ersetzen")
    } else {
        (
            "Merkt alles, was du für diese Auswahl eingestellt hast, nur nicht ihre Ordner.",
            "Merken",
        )
    };
    klein(ui, satz);
    if namensfeld(ui, stand, "vorl-neu", knopf) {
        let name = std::mem::take(&mut stand.name);
        blatt.befehl(Befehl::VorlageMerken(None, name));
        ui.close();
    }
}

fn umbenennen(ui: &mut Ui, blatt: &mut Blatt<'_>, stand: &mut Stand, nr: usize) {
    if namensfeld(ui, stand, "vorl-name", "Ändern") {
        let name = std::mem::take(&mut stand.name);
        blatt.befehl(Befehl::VorlageUmbenennen(nr, name));
        stand.seite = Seite::Liste;
    }
}

fn klein(ui: &mut Ui, text: &str) {
    let farbe = Aussehen::von(ui.ctx()).farben.leise;
    let schrift = Schrift::neu(NEBEN, Schnitt::Normal, farbe);
    // Immer zwei Zeilen hoch, sonst spränge das Feld beim Tippen
    let satz = schrift.zeilen(ui, text, ui.available_width(), 2);
    let hoehe = 2.0 * satz.size().y / satz.rows.len().max(1) as f32;
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), hoehe));
    schrift.setzen(ui, ui.painter(), lage.min, satz, text);
    ui.add_space(10.0);
}

/// Feld für den Namen und der Knopf daneben. Sagt, ob der Name gelten soll.
fn namensfeld(ui: &mut Ui, stand: &mut Stand, teil: &str, text: &str) -> bool {
    let (_, lage) = ui.allocate_space(vec2(ui.available_width(), 40.0));
    let taste = Knopf::neu(teil, text).art(Art::Haupt);
    let breite = taste.bedarf(ui);
    let knopf = Rect::from_min_max(pos2(lage.right() - breite, lage.top()), lage.max);
    let feld = Textfeld::neu("vorl-feld", "Name der Vorlage", &mut stand.name)
        .ohne_beschriftung()
        .leer("Name")
        .hoehe(40.0)
        .innen(10.0)
        .hoechstens(NAME_LAENGE);
    let feld = ui.put(lage.with_max_x(knopf.left() - 6.0), feld);
    let knopf = ui.put(knopf, taste.breite(breite));
    if !std::mem::replace(&mut stand.gewaehlt, true) {
        feld.request_focus();
        alles_markieren(ui, feld.id, &stand.name);
    }
    knopf.clicked() || feld.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}
