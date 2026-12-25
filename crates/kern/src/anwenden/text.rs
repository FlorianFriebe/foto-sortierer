//! Text auf dem Foto.

use super::Lauf;
use crate::auswahl::{Auswahl, TextStil, TextTeil, begrenzt};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::einstellungen::{BenannterStil, TextplatzFuer};
use crate::zustand::Werkzeug;

/// So viele zuletzt genutzte Farben merkt sich die Farbauswahl.
const FARBEN: usize = 8;

impl Lauf<'_> {
    pub(super) fn befehl_text(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::OrtSetzen { ordner, ort } => {
                let im_werkzeug = self.z.werkzeug == Some(Werkzeug::Text);
                self.text(|a| {
                    if im_werkzeug && !ort.is_empty() {
                        a.text.einschalten(TextTeil::Ort);
                    }
                    if let Some(o) = a.ordner.iter_mut().find(|o| o.pfad == ordner) {
                        o.ort = ort;
                    }
                });
            }
            Befehl::TextTeilTippen(teil) => self.text_teil(teil),
            Befehl::DatumsformatSetzen(format) => self.text(|a| a.text.datumsformat = format),
            Befehl::NotizSetzen(notiz) => {
                if self.aktuell().is_none() {
                    return;
                }
                if !notiz.is_empty() {
                    self.text(|a| {
                        if !(a.text.an && a.text.notiz) {
                            a.text.einschalten(TextTeil::Notiz);
                        }
                    });
                }
                self.bearbeiten(|b| b.notiz = notiz);
            }
            Befehl::StilSetzen(stil) => self.stil_setzen(stil),
            Befehl::StilAnwenden(stil) => {
                if self.z.aktiv().is_some() {
                    self.stil_setzen(stil.stil);
                    self.hinweis(Hinweis::StilUebernommen(stil.name));
                }
            }
            Befehl::StilMerken(name) => self.stil_merken(name),
            Befehl::StilUmbenennen(nr, name) => {
                let name = name.trim().to_owned();
                let stile = &mut self.z.einstellungen.stile;
                // Gäbe es den Namen zweimal, wüsste niemand, welcher gemeint ist
                let name = freier_name(stile, &name, Some(nr));
                let Some(stil) = stile.get_mut(nr).filter(|s| s.name != name) else {
                    return;
                };
                if !name.is_empty() {
                    stil.name.clone_from(&name);
                    self.einstellungen();
                    self.hinweis(Hinweis::StilUmbenannt(name));
                }
            }
            Befehl::StilEntfernen(nr) => {
                if nr < self.z.einstellungen.stile.len() {
                    let stil = self.z.einstellungen.stile.remove(nr);
                    self.einstellungen();
                    self.hinweis(Hinweis::StilEntfernt(stil.name));
                }
            }
            Befehl::StilFuerOrdner(mut stil) => {
                if let Some(stil) = &mut stil {
                    stil.begrenzen();
                }
                let Some(pfad) = self.ordner_hier() else {
                    return;
                };
                let eigener = stil.is_some();
                let mut name = None;
                self.text(|a| {
                    if let Some(o) = a.ordner.iter_mut().find(|o| o.pfad == pfad) {
                        name = Some(o.name().to_owned());
                        if stil.is_none() {
                            o.textplatz = None;
                        }
                        o.stil = stil;
                    }
                });
                if let Some(ordner) = name {
                    self.hinweis(Hinweis::OrdnerStil { ordner, eigener });
                }
            }
            Befehl::StilEingelesen(mut stil) => {
                stil.stil.begrenzen();
                let stile = &mut self.z.einstellungen.stile;
                // Ein vorhandener Stil geht dabei nie verloren
                stil.name = match stil.name.trim() {
                    "" => naechster_name(stile),
                    name => freier_name(stile, name, None),
                };
                let name = stil.name.clone();
                stile.push(*stil);
                self.einstellungen();
                self.hinweis(Hinweis::Gemerkt(name));
            }
            Befehl::StilAusgeben(_) | Befehl::StilEinlesen => self.aussen(befehl),
            Befehl::TextplatzSetzen(platz) => self.textplatz(platz),
            Befehl::FarbeMerken(farbe) => {
                let farben = &mut self.z.einstellungen.farben_zuletzt;
                farben.retain(|f| *f != farbe);
                farben.insert(0, farbe);
                farben.truncate(FARBEN);
                self.einstellungen();
            }
            _ => {}
        }
    }

    pub(super) fn text(&mut self, aendern: impl FnOnce(&mut Auswahl)) {
        self.auswahl_und_bilder(aendern);
        if let Some(foto) = self.aktuell() {
            self.auftrag(Auftrag::Vorschau(foto));
        }
    }

    /// Im offenen Werkzeug zeigt der erste Klick auf ein eingeschaltetes Wort nur sein Feld,
    /// erst der zweite schaltet es aus.
    pub(super) fn text_teil(&mut self, teil: TextTeil) {
        if self.aktuell().is_none() {
            return;
        }
        let nur_zeigen = self.z.werkzeug == Some(Werkzeug::Text) && self.z.textfeld != teil;
        self.z.textfeld = teil;
        self.text(|a| {
            let t = &mut a.text;
            if !(t.an && t.hat(teil)) {
                t.einschalten(teil);
            } else if !nur_zeigen {
                t.setzen(teil, false);
                t.an = t.datum || t.ort || t.notiz;
            }
        });
    }

    pub(super) fn textplatz(&mut self, platz: [f32; 2]) {
        if self.aktuell().is_none() {
            return;
        }
        let platz = platz.map(|v| begrenzt(v, 0.0, 1.0, 0.5));
        let alle = self.z.einstellungen.bedienung.textplatz_fuer == TextplatzFuer::AlleFotos;
        self.text(|a| {
            if !a.text.an {
                a.text.an = true;
                a.text.datum = true;
            }
            if alle {
                a.text.platz = platz;
                a.ordner.iter_mut().for_each(|o| o.textplatz = None);
                for b in a.fotos.values_mut().filter_map(|s| s.bearbeitung.as_mut()) {
                    b.textplatz = None;
                }
            }
        });
        if !alle {
            self.bearbeiten(|b| b.textplatz = Some(platz));
        }
    }

    /// Ordner des Fotos, das gerade dran ist.
    fn ordner_hier(&self) -> Option<String> {
        let foto = self.aktuell()?;
        self.z.ordner_von(&foto).map(str::to_owned)
    }

    fn stil_setzen(&mut self, mut stil: TextStil) {
        stil.begrenzen();
        let ordner = self.ordner_hier();
        self.text(|a| {
            // hat der Ordner einen eigenen Stil, wird dieser geändert
            let eigener = a
                .ordner
                .iter_mut()
                .find(|o| Some(&o.pfad) == ordner.as_ref() && o.stil.is_some());
            match eigener {
                Some(o) => o.stil = Some(stil),
                None => a.text.stil = stil,
            }
        });
    }

    pub(super) fn stil_merken(&mut self, name: String) {
        let ordner = self.ordner_hier();
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let stil = a
            .ordner
            .iter()
            .find(|o| Some(&o.pfad) == ordner.as_ref())
            .and_then(|o| o.stil.clone())
            .unwrap_or_else(|| a.text.stil.clone());
        let stile = &mut self.z.einstellungen.stile;
        let name = match name.trim() {
            "" => naechster_name(stile),
            name => name.to_owned(),
        };
        stile.retain(|s| s.name != name);
        stile.push(BenannterStil {
            name: name.clone(),
            stil,
        });
        self.einstellungen();
        self.hinweis(Hinweis::Gemerkt(name));
    }
}

/// Name für einen Stil, dem niemand einen gegeben hat. Keiner wird dadurch ersetzt.
fn naechster_name(stile: &[BenannterStil]) -> String {
    let mut nr = stile.len() + 1;
    loop {
        let name = format!("Mein Stil {nr}");
        if stile.iter().all(|s| s.name != name) {
            return name;
        }
        nr += 1;
    }
}

/// `name`, mit einer Zahl dahinter, wenn ihn schon ein anderer Stil als der mit der Nummer `selbst` hat.
fn freier_name(stile: &[BenannterStil], name: &str, selbst: Option<usize>) -> String {
    let vergeben = |name: &str| {
        let mut andere = stile.iter().enumerate();
        andere.any(|(nr, s)| Some(nr) != selbst && s.name == name)
    };
    let mut frei = name.to_owned();
    let mut nr = 2;
    while vergeben(&frei) {
        frei = format!("{name} {nr}");
        nr += 1;
    }
    frei
}
