//! Knopf in der Kopfzeile und Liste der Ordner (B27).

use egui::{Align, Color32, Id, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use kern::{
    auswahl::{Auswahl, Entscheidung, OrdnerWahl, Phase},
    befehl::Befehl,
    zustand::{Ansicht, FotoInfo, ist_offen},
};

use crate::{
    Aussehen,
    ansicht::{
        Blatt,
        ordner::karte::{feld_vergessen, klapp, verlauf_beginnen},
    },
    aufklapp::Aufklappfeld,
    bewegung::{Uebergang, bewegt},
    bilder::Fassung,
    farben::rund,
    kennung::{Merkmal, melden},
    schrift::{GRUND, KLEIN, Schnitt},
    symbole::Symbol,
    teile::{
        self, Art, Bild, FertigesBild, Knopf, Schalter, Schrift, Sicht, Stand, Textfeld,
        Zahlenfeld, fokusring, gefaerbt, mit_hinweis, taster_mit,
    },
};

/// Innenbreite des Felds
const BREITE: f32 = 272.0;
/// So weit ragt eine Zeile links und rechts hinaus.
const UEBER: f32 = 8.0;
/// Rand in einer Zeile, Abstand zwischen zweien
const RAND: f32 = 8.0;
const LUECKE: f32 = 8.0;
/// Zwischen den Gruppen im Feld
const GRUPPE: f32 = 16.0;
const FOTO: egui::Vec2 = vec2(58.0, 42.0);
const HAKEN: f32 = 20.0;
/// Längere Orte passen nicht auf ein Bild.
const ORT_LAENGE: usize = 60;
const ORT: &str = "ordnerliste-ort";

/// Ein gewählter Ordner und was davon schon erledigt ist. Im zweiten Durchgang zählen nur die
/// behaltenen Fotos.
struct Zeile<'a> {
    ordner: &'a OrdnerWahl,
    erstes: Option<&'a FotoInfo>,
    gesamt: usize,
    fertig: usize,
}

/// Platz: in der Kopfzeile links, von links nach rechts.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    let ordner: Vec<&OrdnerWahl> = auswahl.ordner.iter().filter(|o| o.gewaehlt).collect();
    let hier = z.aktuell().and_then(|foto| {
        // Ein Foto kann in zwei Ordnern stehen, gezählt wird es im ersten
        ordner
            .iter()
            .position(|o| z.bestand.get(&o.pfad).is_some_and(|f| hat(f, foto)))
    });
    let Some(gezeigt) = ordner.get(hier.unwrap_or(0)) else {
        return;
    };

    let merker = Id::unique("ordnerliste::offen");
    let offen = ui.data(|d| d.get_temp(merker)).unwrap_or(false);
    let name = format!("Ordner: {}", gezeigt.name());
    let knopf = Knopf::rund("pop:ordner", &name, Symbol::OrdnerOffen);
    let antwort = if offen {
        // Zu wem das Feld gehört, bleibt an der helleren Fläche zu sehen
        let stand = Stand {
            ueberfahren: true,
            ..Default::default()
        };
        teile::zeige_als(ui, stand, |ui| ui.add(knopf))
    } else {
        ui.add(knopf)
    };
    Aufklappfeld::neu(&antwort).abstand(0.0).zeige(ui, |ui| {
        inhalt(ui, blatt, auswahl, &ordner, (hier, *gezeigt));
    });
    let offen = Aufklappfeld::ist_offen(&antwort);
    ui.data_mut(|d| d.insert_temp(merker, offen));
}

fn hat(fotos: &[FotoInfo], foto: &kern::auswahl::FotoId) -> bool {
    fotos.iter().any(|f| f.id == *foto)
}

fn inhalt(
    ui: &mut Ui,
    blatt: &mut Blatt<'_>,
    auswahl: &Auswahl,
    ordner: &[&OrdnerWahl],
    (hier, gezeigt): (Option<usize>, &OrdnerWahl),
) {
    let farben = Aussehen::von(ui.ctx()).farben;
    let (_, titel) = ui.allocate_space(vec2(BREITE, 20.3));
    let schrift = Schrift::neu(GRUND, Schnitt::Halbfett, farben.text);
    schrift.schreiben(ui, ui.painter(), titel, Align::Min, &auswahl.name);
    ui.add_space(GRUPPE - 4.0);

    let zeilen = zaehlen(blatt, auswahl, ordner);
    for (nr, zeile) in zeilen.iter().enumerate() {
        if nr > 0 {
            ui.add_space(LUECKE);
        }
        if zeile.zeichnen(ui, blatt, nr, auswahl.phase, hier == Some(nr)) {
            blatt.befehl(Befehl::ZuOrdnerSpringen(zeile.ordner.pfad.clone()));
            ui.close();
        }
    }
    ui.add_space(GRUPPE - 4.0);
    zielmenge(ui, blatt, auswahl);
    ui.add_space(GRUPPE);
    ort(ui, blatt, gezeigt);
    // Zwischen Beschriftung und Feld liegt hier ein Punkt mehr als im Bauteil
    ui.add_space(GRUPPE + 1.0);
    let mehr = Knopf::neu("go:ordner", "Grundeinstellung ändern")
        .symbol(Symbol::Zahnrad)
        .art(Art::Normal)
        .breite(BREITE);
    if ui.add(mehr).clicked() {
        blatt.befehl(Befehl::AnsichtOeffnen(Ansicht::Ordner));
        ui.close();
    }
}

/// Verteilt die Fotos der Auswahl auf ihre Ordner. Jedes zählt nur im ersten, in dem es liegt.
fn zaehlen<'a>(blatt: &Blatt<'a>, auswahl: &Auswahl, ordner: &[&'a OrdnerWahl]) -> Vec<Zeile<'a>> {
    let mut zeilen: Vec<_> = ordner
        .iter()
        .map(|ordner| Zeile {
            ordner,
            erstes: None,
            gesamt: 0,
            fertig: 0,
        })
        .collect();
    let bestand = |o: &OrdnerWahl| blatt.z.bestand.get(&o.pfad).map_or(&[][..], |f| f);
    // `fotos` geht die Ordner der Reihe nach durch, deshalb reicht ein Zeiger
    let mut nr = 0;
    let mut rest = ordner.first().map_or(&[][..], |o| bestand(o));
    for foto in blatt.z.fotos(auswahl) {
        let stelle = loop {
            if let Some(i) = rest.iter().position(|f| std::ptr::eq(f, foto)) {
                break Some(i);
            }
            nr += 1;
            match ordner.get(nr) {
                Some(o) => rest = bestand(o),
                None => break None,
            }
        };
        let Some(stelle) = stelle else {
            break;
        };
        rest = &rest[stelle + 1..];
        let zeile = &mut zeilen[nr];
        zeile.erstes.get_or_insert(foto);
        let zaehlt = auswahl.phase == Phase::Aussuchen
            || auswahl.entscheidung(&foto.id) == Some(Entscheidung::Ja);
        zeile.gesamt += usize::from(zaehlt);
        zeile.fertig += usize::from(zaehlt && !ist_offen(auswahl, &foto.id));
    }
    zeilen
}

impl Zeile<'_> {
    /// Sagt, ob sie gedrückt wurde.
    fn zeichnen(
        &self,
        ui: &mut Ui,
        blatt: &Blatt<'_>,
        nr: usize,
        phase: Phase,
        hier: bool,
    ) -> bool {
        let ctx = ui.ctx().clone();
        let farben = Aussehen::von(&ctx).farben;
        let (vorn, leise) = if hier {
            (farben.aufaw, farben.aufaw)
        } else {
            (farben.text, farben.leise)
        };
        let erledigt = self.gesamt > 0 && self.fertig == self.gesamt;
        let was = match phase {
            Phase::Aussuchen => "entschieden",
            Phase::Zuschneiden => "zugeschnitten",
        };
        let stand = match (self.gesamt, hier) {
            (0, _) if phase == Phase::Zuschneiden => "Nichts behalten".to_owned(),
            (0, _) => "Keine passenden Fotos".to_owned(),
            (gesamt, true) => format!("Hier bist du gerade, {} von {gesamt} {was}", self.fertig),
            (gesamt, false) => format!("{} von {gesamt} {was}", self.fertig),
        };
        let links = RAND + FOTO.x + 12.0;
        let rechts = if erledigt { RAND + HAKEN + 12.0 } else { RAND };
        let platz = BREITE + 2.0 * UEBER - links - rechts;
        let titel = Schrift::neu(GRUND, Schnitt::Halbfett, vorn);
        let klein = Schrift::neu(KLEIN, Schnitt::Normal, leise);
        let name = titel.zeile(ui, self.ordner.name(), platz);
        let satz = klein.zeilen(ui, &stand, platz, 3);
        // egui rundet die Höhe von Text, über alle Zeilen wäre das zu viel
        let hoehe = satz.rows.len() as f32 * 17.4;
        let inhalt = 20.3 + 3.0 + hoehe + 3.0 + 4.0;
        let (_, zeile) = ui.allocate_space(vec2(BREITE, inhalt + 2.0 * RAND));
        let lage = zeile.expand2(vec2(UEBER, 0.0));

        let teil = format!("spring:{nr}");
        let gelesen = format!("{}, {stand}", self.ordner.name());
        let info = WidgetInfo::selected(Role::Button, ui.is_enabled(), hier, gelesen);
        let id = Id::unique(("ordnerliste::spring", &self.ordner.pfad));
        let antwort = ui
            .add_enabled_ui(self.gesamt > 0, |ui| {
                taster_mit(ui, id, &teil, lage, Sense::click(), info)
            })
            .inner;
        let stand_jetzt = Stand::von(&ctx, &antwort);
        let grund = match (hier, stand_jetzt.ueberfahren) {
            (true, _) => Some(farben.aw),
            (false, true) => Some(farben.hoch),
            _ => None,
        };
        let maler = ui.painter();
        let jetzt = gefaerbt(&ctx, id, grund.unwrap_or(Color32::TRANSPARENT));
        maler.rect_filled(lage, rund(14.0), jetzt);
        melden(&ctx, || Merkmal {
            grund,
            ..Merkmal::neu(teil, lage).ecken(14.0)
        });

        let foto = Rect::from_min_size(
            pos2(lage.left() + RAND, lage.center().y - FOTO.y / 2.0),
            FOTO,
        );
        let textur = self
            .erstes
            .and_then(|f| blatt.bilder.holen(&f.id, Fassung::Klein));
        match textur {
            Some(textur) => {
                let ganz = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let bild = FertigesBild::neu(textur, Sicht::neu(textur.size, ganz));
                bild.fuellend(FOTO)
                    .malen(maler, foto, 8.0, 0.0, Color32::WHITE);
            }
            None => {
                maler.rect_filled(foto, rund(8.0), farben.druck);
            }
        }
        melden(&ctx, || Merkmal::neu("foto", foto).ecken(8.0));

        let mut ecke = lage.min + vec2(links, RAND);
        let gekuerzt = name.elided;
        titel.setzen(ui, maler, ecke, name, self.ordner.name());
        ecke.y += 23.3;
        klein.setzen(ui, maler, ecke, satz, &stand);
        ecke.y += hoehe + 3.0;
        self.strich(ui, Rect::from_min_size(ecke, vec2(platz, 4.0)), id);
        if erledigt {
            let mitte = pos2(lage.right() - RAND - HAKEN / 2.0, lage.center().y);
            Bild::Voll(Symbol::Haken).zeichnen(ui, maler, mitte, HAKEN, vorn);
        }
        if stand_jetzt.tastatur {
            fokusring(ui, lage, 14.0, 0.0);
        }
        mit_hinweis(antwort, gekuerzt, self.ordner.name(), None).clicked()
    }

    fn strich(&self, ui: &Ui, lage: Rect, id: Id) {
        let farben = Aussehen::von(ui.ctx()).farben;
        let anteil = self.fertig as f32 / self.gesamt.max(1) as f32;
        let voll = |anteil: f32| {
            let breite = lage.width() * anteil.clamp(0.0, 1.0);
            lage.with_max_x(lage.left() + breite)
        };
        let jetzt = bewegt(ui.ctx(), id.with("strich"), anteil, Uebergang::FotoLage);
        let maler = ui.painter();
        maler.rect_filled(lage, rund(3.0), farben.druck);
        maler.rect_filled(voll(jetzt), rund(3.0), farben.akz);
        melden(ui.ctx(), || {
            Merkmal::neu("strich", lage).grund(farben.druck).ecken(3.0)
        });
        if anteil > 0.0 {
            melden(ui.ctx(), || {
                Merkmal::neu("form", voll(anteil))
                    .grund(farben.akz)
                    .ecken(3.0)
            });
        }
    }
}

fn zielmenge(ui: &mut Ui, blatt: &mut Blatt<'_>, auswahl: &Auswahl) {
    let mut an = auswahl.ziel.is_some();
    let schalter = Schalter::neu("zielan", "Zielmenge", &mut an).symbol(Symbol::Ziel);
    if ui.add(schalter).changed() {
        blatt.befehl(Befehl::ZielmengeAn(an));
    }
    klapp(ui, "zielz", auswahl.ziel.is_some(), |ui| {
        let farben = Aussehen::von(ui.ctx()).farben;
        let (_, zeile) = ui.allocate_space(vec2(ui.available_width(), 40.0));
        let feld = zeile.with_min_x(zeile.right() - 156.0);
        let schrift = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
        let text = zeile.with_max_x(feld.left() - 10.0);
        schrift.schreiben(ui, ui.painter(), text, Align::Min, "Bilder");
        verlauf_beginnen(ui.ctx(), "zielz:wert");
        let mut menge = auswahl.ziel.unwrap_or(auswahl.ziel_zuletzt);
        let mut rechts = ui.new_child(UiBuilder::new().max_rect(feld));
        let zahl = Zahlenfeld::neu("zielz", "Anzahl eintippen", &mut menge, 1..=9999);
        if rechts.add(zahl).changed() {
            blatt.befehl(Befehl::ZielmengeSetzen(menge));
        }
    });
}

/// Jeder Buchstabe gilt sofort, für den Ordner des Fotos, das gerade dran ist.
fn ort(ui: &mut Ui, blatt: &mut Blatt<'_>, ordner: &OrdnerWahl) {
    let merker = Id::unique("ordnerliste::ort");
    let zuletzt: Option<String> = ui.data(|d| d.get_temp(merker));
    if zuletzt.as_deref() != Some(&ordner.pfad) {
        // Strg+Z soll nicht den Ort eines anderen Ordners zurückholen
        feld_vergessen(ui.ctx(), ORT);
        ui.data_mut(|d| d.insert_temp(merker, ordner.pfad.clone()));
    }
    verlauf_beginnen(ui.ctx(), ORT);
    let name = format!("Ort für „{}“", ordner.name());
    let mut text = ordner.ort.clone();
    let feld = Textfeld::neu(ORT, &name, &mut text)
        .hoehe(40.0)
        .innen(10.0)
        .hoechstens(ORT_LAENGE);
    if ui.add(feld).changed() {
        blatt.befehl(Befehl::OrtSetzen {
            ordner: ordner.pfad.clone(),
            ort: text,
        });
    }
}
