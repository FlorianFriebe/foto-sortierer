//! Wo jedes Bild liegt: Zeilen je Ordner, die Bilder einer Zeile sind gleich hoch.

use std::collections::HashSet;

use egui::{Align, Id, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use kern::{
    auswahl::{Auswahl, Bearbeitung, Lage},
    zuschnitt,
    zustand::{FotoInfo, Zustand},
};

use super::{KOPF, OBEN};
use crate::{Aussehen, schrift::Schnitt, teile::Schrift};

/// Unter der Überschrift mit den Zahlen
pub(super) const ANFANG: f32 = OBEN + KOPF;
/// Zeile mit dem Namen des Ordners
pub(super) const UEBERSCHRIFT: f32 = 21.8;
const VOR_ORDNER: f32 = 20.0;
const NACH_UEBERSCHRIFT: f32 = 10.0;
const LUECKE: f32 = 10.0;
/// So hoch sind die Bilder mindestens, wenn eine Zeile voll ist …
const HOEHE: f32 = 168.0;
/// … und höchstens, wenn wenige sie füllen.
const HOEHE_MAX: f32 = 250.0;
/// So stark nimmt in der letzten Zeile der leere Rest am freien Platz teil.
const REST: f32 = 10.0;

pub(super) struct Platz<'a> {
    pub foto: &'a FotoInfo,
    pub lage: Rect,
}

pub(super) struct Ordner<'a> {
    pub oben: f32,
    pfad: &'a str,
    name: &'a str,
    anzahl: usize,
}

/// Die ganze Seite. Lagen zählen ab ihrem Anfang.
pub(super) struct Seite<'a> {
    pub breite: f32,
    pub hoehe: f32,
    pub ordner: Vec<Ordner<'a>>,
    pub bilder: Vec<Platz<'a>>,
}

impl<'a> Seite<'a> {
    pub fn neu(z: &'a Zustand, auswahl: &'a Auswahl, breite: f32) -> Self {
        let mut seite = Self {
            breite,
            hoehe: ANFANG,
            ordner: Vec::new(),
            bilder: Vec::new(),
        };
        let gezeigte = z.gezeigte(auswahl);
        // Liegt ein Foto in zwei Ordnern, steht es wie überall nur beim ersten.
        let mut offen: HashSet<_> = gezeigte.iter().collect();
        for ordner in auswahl.ordner.iter().filter(|o| o.gewaehlt) {
            let fotos = z.bestand.get(&ordner.pfad).into_iter().flatten();
            let fotos: Vec<_> = fotos.filter(|f| offen.remove(&f.id)).collect();
            if fotos.is_empty() {
                continue;
            }
            seite.hoehe += VOR_ORDNER;
            seite.ordner.push(Ordner {
                oben: seite.hoehe,
                pfad: &ordner.pfad,
                name: ordner.name(),
                anzahl: fotos.len(),
            });
            seite.hoehe += UEBERSCHRIFT + NACH_UEBERSCHRIFT;
            seite.zeilen(auswahl, &fotos);
        }
        seite
    }

    fn zeilen(&mut self, auswahl: &Auswahl, fotos: &[&'a FotoInfo]) {
        let formen: Vec<f32> = fotos.iter().map(|f| form(auswahl, f)).collect();
        let mut ab = 0;
        while ab < fotos.len() {
            let mut summe = formen[ab];
            let mut bis = ab + 1;
            let breite = |summe: f32, anzahl: usize| summe * HOEHE + LUECKE * (anzahl - 1) as f32;
            while bis < fotos.len()
                && breite(summe + formen[bis], bis - ab + 1) <= self.breite + 0.01
            {
                summe += formen[bis];
                bis += 1;
            }
            let voll = breite(summe, bis - ab);
            // Der leere Rest braucht auch eine Lücke. Passt sie nicht mehr, steht er für sich.
            let mit_rest = bis == fotos.len() && voll + LUECKE <= self.breite;
            let (frei, teile) = if mit_rest {
                (self.breite - voll - LUECKE, summe + REST)
            } else {
                (self.breite - voll, summe)
            };
            // Unter null wird nur ein einzelnes, sehr breites Bild kleiner.
            let hoehe = if frei >= 0.0 {
                (HOEHE + frei / teile).min(HOEHE_MAX)
            } else {
                self.breite / summe
            };
            let mut x = 0.0;
            for (foto, form) in fotos[ab..bis].iter().zip(&formen[ab..bis]) {
                let groesse = vec2(form * hoehe, hoehe);
                let lage = Rect::from_min_size(pos2(x, self.hoehe), groesse);
                self.bilder.push(Platz { foto, lage });
                x += groesse.x + LUECKE;
            }
            self.hoehe += hoehe;
            if bis < fotos.len() {
                self.hoehe += LUECKE;
            }
            ab = bis;
        }
    }

    /// Das Bild darunter, mindestens so weit weg. Gibt es keines, das letzte.
    pub fn darunter(&self, nr: usize, weit: f32) -> usize {
        let hier = self.bilder[nr].lage;
        let grenze = hier.top() + weit.max(1.0);
        let danach = || self.bilder.iter().enumerate().skip(nr + 1);
        let zeile = danach().find(|(_, b)| b.lage.top() >= grenze);
        let Some((_, erstes)) = zeile else {
            return self.bilder.len() - 1;
        };
        naechstes(danach(), erstes.lage.top(), hier).unwrap_or(nr)
    }

    /// Das Bild darüber, mindestens so weit weg. Gibt es keines, das erste.
    pub fn darueber(&self, nr: usize, weit: f32) -> usize {
        let hier = self.bilder[nr].lage;
        let grenze = hier.top() - weit.max(1.0);
        let davor = || self.bilder.iter().enumerate().take(nr);
        let zeile = davor().rev().find(|(_, b)| b.lage.top() <= grenze);
        let Some((_, letztes)) = zeile else {
            return 0;
        };
        naechstes(davor(), letztes.lage.top(), hier).unwrap_or(nr)
    }
}

/// In der Zeile, die bei `oben` beginnt, das Bild, das am ehesten unter oder über `hier` liegt.
fn naechstes<'b, 'a: 'b>(
    bilder: impl Iterator<Item = (usize, &'b Platz<'a>)>,
    oben: f32,
    hier: Rect,
) -> Option<usize> {
    let weg = |b: &Platz<'_>| (b.lage.center().x - hier.center().x).abs();
    bilder
        .filter(|(_, b)| (b.lage.top() - oben).abs() < 0.5)
        .min_by(|(_, a), (_, b)| weg(a).total_cmp(&weg(b)))
        .map(|(nr, _)| nr)
}

/// Seitenverhältnis des fertigen Bilds. Es hängt nicht von der Größe des Fotos ab.
fn form(auswahl: &Auswahl, foto: &FotoInfo) -> f32 {
    let stand = auswahl.fotos.get(&foto.id);
    let anfang;
    let bearbeitung = match stand.and_then(|s| s.bearbeitung.as_ref()) {
        Some(b) => b,
        None => {
            anfang = Bearbeitung {
                lage: foto.lage().unwrap_or(Lage::Quer),
                ..Bearbeitung::default()
            };
            &anfang
        }
    };
    zuschnitt::lage((3, 2), bearbeitung, &auswahl.rahmen).verhaeltnis
}

impl Ordner<'_> {
    pub fn zeichnen(&self, ui: &Ui, lage: Rect) {
        let farben = Aussehen::von(ui.ctx()).farben;
        let titel = Schrift::neu(15.0, Schnitt::Halbfett, farben.text);
        let leise = Schrift::neu(15.0, Schnitt::Halbfett, farben.leise);
        let anzahl = self.anzahl.to_string();
        let neben = titel.breite(ui, " ") + leise.breite(ui, &anzahl);
        let breite = titel.breite(ui, self.name).min(lage.width() - neben);
        let maler = ui.painter();
        let kasten = Rect::from_min_size(lage.min, vec2(breite, lage.height()));
        let gekuerzt = titel.schreiben(ui, maler, kasten, Align::Min, self.name);
        let kasten = Rect::from_min_max(pos2(kasten.right(), lage.top()), lage.max);
        leise.schreiben(
            ui,
            maler,
            kasten.with_min_x(kasten.left() + titel.breite(ui, " ")),
            Align::Min,
            &anzahl,
        );
        let id = Id::unique(("ansehen::ordner", self.pfad));
        let bilder = if self.anzahl == 1 { "Bild" } else { "Bilder" };
        let name = format!("{}, {anzahl} {bilder}", self.name);
        let antwort = ui.interact(lage.with_max_x(lage.left() + breite), id, Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(Role::Heading, true, &name));
        crate::teile::mit_hinweis(antwort, gekuerzt, self.name, None);
    }
}
