//! Text auf dem Foto.

use super::{Lauf, entfernen};
use crate::auswahl::{Auswahl, TextTeil, begrenzt};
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
            Befehl::StilSetzen(mut stil) => {
                stil.begrenzen();
                let ordner = self
                    .aktuell()
                    .and_then(|f| self.z.ordner_von(&f).map(str::to_owned));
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
            Befehl::StilMerken(name) => self.stil_merken(name),
            Befehl::StilEntfernen(nr) => {
                if entfernen(&mut self.z.einstellungen.stile, nr) {
                    self.einstellungen();
                }
            }
            Befehl::StilFuerOrdner(mut stil) => {
                if let Some(stil) = &mut stil {
                    stil.begrenzen();
                }
                let Some(foto) = self.aktuell() else {
                    return;
                };
                let ordner = self.z.ordner_von(&foto).map(str::to_owned);
                self.text(|a| {
                    if let Some(o) = a
                        .ordner
                        .iter_mut()
                        .find(|o| Some(&o.pfad) == ordner.as_ref())
                    {
                        o.stil = stil;
                    }
                });
            }
            Befehl::StilAusgeben(_) => self.fehlt("Textstil ausgeben"),
            Befehl::StilEinlesen => self.fehlt("Textstil einlesen"),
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
                for b in a.fotos.values_mut().filter_map(|s| s.bearbeitung.as_mut()) {
                    b.textplatz = None;
                }
            }
        });
        if !alle {
            self.bearbeiten(|b| b.textplatz = Some(platz));
        }
    }

    pub(super) fn stil_merken(&mut self, name: String) {
        let ordner = self
            .aktuell()
            .and_then(|f| self.z.ordner_von(&f).map(str::to_owned));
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
            "" => format!("Mein Stil {}", stile.len() + 1),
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
