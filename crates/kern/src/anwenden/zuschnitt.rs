//! Zuschnitt, Drehung, Horizont, Hilfslinien.

use super::{Lauf, entfernen};
use crate::auswahl::{Auswahl, Bearbeitung, Entscheidung, Lage, Licht, LinienArt, begrenzt};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::einstellungen::{FORMATE, form_gueltig};
use crate::verlauf::Schritt;
use crate::zuschnitt::begradigt;
use crate::zustand::Werkzeug;

impl Lauf<'_> {
    pub(super) fn befehl_zuschnitt(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::Drehen(n) => {
                self.bearbeiten(|b| b.drehung = (b.drehung as i8 + n % 4).rem_euclid(4) as u8);
            }
            Befehl::LageWechseln => self.bearbeiten(|b| {
                b.lage = match b.lage {
                    Lage::Quer => Lage::Hochkant,
                    Lage::Hochkant | Lage::Ganz => Lage::Quer,
                };
            }),
            Befehl::GanzUmschalten => self.bearbeiten(|b| {
                let lage = if b.lage == Lage::Ganz {
                    Lage::Quer
                } else {
                    Lage::Ganz
                };
                lage_setzen(b, lage);
            }),
            Befehl::LageSetzen(lage) => self.bearbeiten(|b| lage_setzen(b, lage)),
            Befehl::FormSetzen(form) => self.form_setzen(form),
            Befehl::FormMerken(form) => {
                if !form_gueltig(form) {
                    return self.hinweis(Hinweis::FormUngueltig);
                }
                let eigene = &mut self.z.einstellungen.formate;
                if !FORMATE.contains(&form) && !eigene.contains(&form) {
                    eigene.push(form);
                    self.einstellungen();
                }
                let [b, h] = form;
                self.hinweis(Hinweis::Gemerkt(format!("{b}:{h}").replace('.', ",")));
            }
            Befehl::FormEntfernen(nr) => {
                if entfernen(&mut self.z.einstellungen.formate, nr) {
                    self.einstellungen();
                }
            }
            Befehl::MitteSetzen(mitte) => {
                self.bearbeiten(|b| b.mitte = mitte.map(|v| begrenzt(v, 0.0, 1.0, 0.5)));
            }
            Befehl::ZoomSetzen(zoom) => self.zoom(|_| zoom),
            Befehl::ZoomMal(faktor) => self.zoom(|zoom| zoom * faktor),
            Befehl::Zuruecksetzen => self.werte_zuruecksetzen(),
            Befehl::RandSetzen(rand) => self.bearbeiten(|b| b.rand = rand),
            Befehl::RandFuerNeue(rand) => {
                self.z.einstellungen.rand = rand;
                self.einstellungen();
            }
            Befehl::BegradigenSetzen(grad) => self.begradigen(grad),
            Befehl::HorizontFinden => {
                if let Some(foto) = self.aktuell() {
                    self.auftrag(Auftrag::HorizontSuchen(foto));
                }
            }
            Befehl::HorizontZeichnen(an) => {
                if an && self.z.werkzeug != Some(Werkzeug::Zuschnitt) {
                    self.werkzeug(Some(Werkzeug::Zuschnitt));
                }
                self.z.horizont = an && self.z.werkzeug == Some(Werkzeug::Zuschnitt);
                if self.z.horizont {
                    // Im unbearbeiteten Foto läge die Linie anders als im fertigen Bild
                    self.z.original = false;
                    self.hinweis(Hinweis::HorizontZeichnen);
                }
            }
            Befehl::HorizontGezogen(neigung) => {
                if self.z.horizont && neigung.is_finite() {
                    self.gerade_richten(|bisher| begradigt(bisher, neigung));
                }
            }
            Befehl::HilfslinieSetzen(mut linie) => {
                linie.drehung %= 4;
                self.bearbeiten(|b| b.hilfslinie = linie);
            }
            Befehl::HilfslinieWechseln => self.bearbeiten(|b| {
                b.hilfslinie.art = match b.hilfslinie.art {
                    LinienArt::Aus => LinienArt::Drittel,
                    LinienArt::Drittel => LinienArt::Raster,
                    LinienArt::Raster => LinienArt::GoldenerSchnitt,
                    LinienArt::GoldenerSchnitt => LinienArt::Diagonale,
                    LinienArt::Diagonale => LinienArt::Dreieck,
                    LinienArt::Dreieck => LinienArt::Spirale,
                    LinienArt::Spirale => LinienArt::Aus,
                };
            }),
            Befehl::HilfslinieDrehen => {
                self.bearbeiten(|b| b.hilfslinie.drehung = (b.hilfslinie.drehung + 1) % 4);
            }
            _ => {}
        }
    }

    pub(super) fn form_setzen(&mut self, form: Option<[f32; 2]>) {
        if form.is_some_and(|f| !form_gueltig(f)) {
            return self.hinweis(Hinweis::FormUngueltig);
        }
        let Some(foto) = self.aktuell() else {
            return;
        };
        let lage = self.z.anfangslage(&foto);
        self.bearbeiten(|b| {
            if b.lage == Lage::Ganz {
                b.lage = lage;
            }
            b.form = form;
        });
    }

    pub(super) fn zoom(&mut self, neu: impl FnOnce(f32) -> f32) {
        self.bearbeiten(|b| {
            if b.lage != Lage::Ganz {
                b.zoom = begrenzt(neu(b.zoom), 1.0, 8.0, b.zoom);
            }
        });
    }

    pub(super) fn begradigen(&mut self, grad: f32) {
        self.bearbeiten(|b| {
            b.begradigen = (begrenzt(grad, -45.0, 45.0, b.begradigen) * 10.0).round() / 10.0;
        });
    }

    /// Dreht das aktuelle Foto gerade, in einem Schritt, der sich zurücknehmen lässt.
    pub(super) fn gerade_richten(&mut self, neu: impl FnOnce(f32) -> f32) {
        let Some((foto, a)) = self.aktuell().zip(self.z.aktiv()) else {
            return;
        };
        let bisher = self.z.bearbeitung(a, &foto).begradigen;
        let vorher = a.fotos.get(&foto).and_then(|f| f.bearbeitung.clone());
        let phase = a.phase;
        self.begradigen(neu(bisher));
        self.z.horizont = false;
        let nachher = self.z.aktiv().map(|a| self.z.bearbeitung(a, &foto));
        let Some(nachher) = nachher.filter(|b| b.begradigen != bisher) else {
            return self.hinweis(Hinweis::SchonGerade);
        };
        let zehntel = ((nachher.begradigen - bisher).abs() * 10.0).round() as u16;
        self.auswahl(|a| {
            a.verlauf.push(Schritt::Begradigt {
                foto,
                vorher,
                nachher,
                phase,
            });
        });
        self.hinweis(Hinweis::Begradigt(zehntel));
    }

    /// Beim Anpassen das Licht, sonst Drehung und Ausschnitt, in einem Schritt, der sich
    /// zurücknehmen lässt. Danach gilt wieder der Vorschlag für das Foto, auch wenn er erst noch
    /// kommt. Einen eigenen Rand lässt es wie im Prototyp stehen.
    pub(super) fn werte_zuruecksetzen(&mut self) {
        let Some((foto, a)) = self.aktuell().zip(self.z.aktiv()) else {
            return;
        };
        let eigene = |a: &Auswahl| a.fotos.get(&foto).and_then(|f| f.bearbeitung.clone());
        let (vorher, phase) = (eigene(a), a.phase);
        let behalten = a.entscheidung(&foto) == Some(Entscheidung::Ja);
        let licht = self.z.werkzeug == Some(Werkzeug::Anpassen);
        let vorschlag = self.z.vorschlag(&a.rahmen, self.z.foto(&foto));
        self.bearbeiten(|b| {
            if licht {
                b.licht = Licht::default();
                return;
            }
            let rand = b.rand;
            b.drehung = 0;
            b.zuschnitt_von(&vorschlag);
            b.rand = rand;
        });
        if self.z.aktiv().and_then(eigene) == vorher {
            return;
        }
        if !licht {
            self.auswahl(|a| {
                let stand = a.fotos.entry(foto.clone()).or_default();
                if let Some(b) = &mut stand.bearbeitung
                    && b.rand == vorschlag.rand
                {
                    b.zuschnitt_offen_lassen();
                }
            });
            if behalten {
                self.vorschlag_festhalten(&foto);
            }
        }
        let Some(nachher) = self.z.aktiv().and_then(eigene) else {
            return;
        };
        self.auswahl(|a| {
            a.verlauf.push(Schritt::Zurueckgesetzt {
                foto,
                vorher,
                nachher,
                licht,
                phase,
            });
        });
    }
}

fn lage_setzen(b: &mut Bearbeitung, lage: Lage) {
    b.lage = lage;
    if lage == Lage::Ganz {
        b.zoom = 1.0;
    }
}
