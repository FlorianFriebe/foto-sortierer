//! Übergabe mit Foto-Collage (N28).

use chrono::NaiveDateTime;

use super::Lauf;
use super::ersetzen::vergleichbar;
use super::start::neue_kennung;
use crate::auswahl::{Auswahl, AuswahlId};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::uebergabe::Uebergabe;
use crate::zustand::{Ansicht, Dabei, Zustand};

/// So viele Fotos braucht ein Vergleich.
const MINDESTENS: usize = 2;

impl Lauf<'_> {
    pub(super) fn befehl_uebergabe(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::UebergabeOeffnen(uebergabe) => self.uebergabe_oeffnen(*uebergabe),
            Befehl::AnCollageGeben => self.aussen(befehl),
            _ => {}
        }
    }

    /// Öffnet die Auswahl zu dieser Übergabe. Gibt es sie noch nicht, wird sie eingerichtet. Woran
    /// gerade gearbeitet wird, ist danach pausiert wie nach einem Klick aufs Haus.
    fn uebergabe_oeffnen(&mut self, uebergabe: Uebergabe) {
        let Some(id) = vorhandene(self.z, &uebergabe).map(|a| a.id.clone()) else {
            self.hinweis(Hinweis::UebergabeDa(uebergabe.name.clone()));
            self.platz_machen();
            let id = neue_kennung(self.z.jetzt);
            self.z.entwurf = Some(eingerichtet(id, self.z.jetzt.uhr, uebergabe));
            self.z.ansicht = Ansicht::Ordner;
            return self.zielordner_pruefen();
        };
        self.nachziehen(&id, uebergabe);
        let name = self.mit_kennung(&id).map(|a| a.name.clone());
        self.hinweis(Hinweis::UebergabeSchonDa(name.unwrap_or_default()));
        let hier = self.z.ansicht != Ansicht::Start && self.z.aktiv().is_some_and(|a| a.id == id);
        if !hier {
            self.platz_machen();
            self.hingehen(id);
        }
    }

    fn mit_kennung(&mut self, id: &AuswahlId) -> Option<&mut Auswahl> {
        let mut alle = self.z.auswahlen.iter_mut().chain(&mut self.z.entwurf);
        alle.find(|a| a.id == *id)
    }

    /// Name und Anzahl folgen der Collage, aber nur, was sich dort geändert hat. Was jemand hier
    /// selbst eingestellt hat, bleibt. Kein fertiges Bild ändert sich dadurch.
    fn nachziehen(&mut self, id: &AuswahlId, neu: Uebergabe) {
        let uhr = self.z.jetzt.uhr;
        let entwurf = self.z.entwurf.as_ref().is_some_and(|a| a.id == *id);
        let Some(a) = self.mit_kennung(id) else {
            return;
        };
        let Some(alt) = a.uebergabe.replace(neu.clone()) else {
            return;
        };
        if alt == neu {
            return;
        }
        if alt.name != neu.name {
            a.name = neu.name;
        }
        if alt.anzahl != neu.anzahl {
            zielmenge(a, neu.anzahl);
        }
        a.geaendert = uhr;
        if !entwurf {
            self.auftrag(Auftrag::StandSichern(id.clone()));
        }
    }

    /// Pausiert, was offen ist. Der Klick aufs Haus verwirft einen Entwurf ohne Ordner und die
    /// Marken in einem Vergleich. Hier hat aber niemand geklickt, deshalb bleibt beides.
    fn platz_machen(&mut self) {
        self.z.einstellungen_offen = None;
        if self.z.ansicht == Ansicht::Start {
            return;
        }
        if let Some(vergleich) = self.z.vergleich.take() {
            let id = self.z.aktiv().map(|a| a.id.clone());
            self.z.vergleich_pausiert = id.map(|id| (id, vergleich));
        }
        self.ordner_uebernehmen();
        if let Some(entwurf) = &self.z.entwurf {
            let mut frisch = self.frischer_entwurf();
            frisch.id = entwurf.id.clone();
            frisch.geaendert = entwurf.geaendert;
            if frisch != *entwurf {
                self.entwurf_eintragen();
            }
        }
        self.startseite();
    }

    fn hingehen(&mut self, id: AuswahlId) {
        let mut alle = self.z.auswahlen.iter();
        if alle.any(|a| a.id == id && a.ordner.is_empty()) {
            self.z.offen = Some(id);
            self.z.ansicht = Ansicht::Ordner;
        } else {
            self.weitermachen(id);
        }
    }

    /// Öffnet wieder den Vergleich, den eine Übergabe unterbrochen hat. Was inzwischen entschieden
    /// ist oder nicht mehr dazugehört, fehlt darin.
    pub(super) fn vergleich_fortsetzen(&mut self) {
        if self.z.ansicht != Ansicht::Aussuchen {
            return;
        }
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let id = a.id.clone();
        let pausiert = &mut self.z.vergleich_pausiert;
        let Some((_, mut v)) = pausiert.take_if(|(auswahl, _)| *auswahl == id) else {
            return;
        };
        let Some(a) = self.z.aktiv() else {
            return;
        };
        v.fotos.retain(|f| {
            a.entscheidung(f).is_none()
                && self.z.foto(f).is_some()
                && self.z.dabei(a, f) != Dabei::Nein
        });
        v.gewaehlt.retain(|f| v.fotos.contains(f));
        v.gross.take_if(|f| !v.fotos.contains(f));
        if v.fotos.len() < MINDESTENS {
            return;
        }
        for foto in &v.fotos {
            self.auftrag(Auftrag::Laden(foto.clone()));
        }
        self.z.vergleich = Some(v);
    }
}

/// Die Auswahl zu dieser Übergabe: derselbe Zielordner und dasselbe Seitenverhältnis. Mit einem
/// anderen Verhältnis müssten fertige Bilder neu entstehen, das ist dann eine neue Auswahl.
pub(super) fn vorhandene<'a>(z: &'a Zustand, neu: &Uebergabe) -> Option<&'a Auswahl> {
    let ort = vergleichbar(&neu.zielordner);
    let mut alle = z.entwurf.iter().chain(&z.auswahlen);
    alle.find(|a| {
        let alt = a.uebergabe.as_ref();
        alt.is_some_and(|alt| vergleichbar(&alt.zielordner) == ort && alt.rahmen() == neu.rahmen())
    })
}

/// Richtet eine neue Auswahl ein. Alles andere beginnt mit den Vorgaben des Programms und nicht
/// wie zuletzt: Für Abzüge gilt anderes als für den Bilderrahmen.
fn eingerichtet(id: AuswahlId, uhr: NaiveDateTime, uebergabe: Uebergabe) -> Auswahl {
    let mut neu = Auswahl::neu(id, uhr);
    neu.name.clone_from(&uebergabe.name);
    neu.ablage.ort.clone_from(&uebergabe.zielordner);
    neu.rahmen = uebergabe.rahmen();
    // Die Größe des Abzugs ist nicht bekannt. Verkleinern kann ihn auch die Collage.
    neu.volle_aufloesung = true;
    zielmenge(&mut neu, uebergabe.anzahl);
    neu.uebergabe = Some(uebergabe);
    neu
}

fn zielmenge(a: &mut Auswahl, anzahl: Option<u32>) {
    a.ziel = anzahl;
    a.ziel_zuletzt = anzahl.unwrap_or(a.ziel_zuletzt);
}
