//! Vorlagen (N9) und der Zielordner für neue Auswahlen (N27).

use super::{Lauf, entfernen};
use crate::auswahl::{Ablauf, Auswahl, AuswahlId, Phase, auswahl_name};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::einstellungen::Vorlage;

impl Vorlage {
    /// Merkt sich, wie diese Auswahl eingestellt ist.
    pub fn von(auswahl: &Auswahl, name: String) -> Self {
        // Ohne `..`, damit jedes neue Feld hier auffällt: Gehört es in eine Vorlage?
        let Auswahl {
            sammeln: _,
            rahmen: _,
            volle_aufloesung: _,
            ablauf: _,
            ablage: _,
            text,
            ziel,
            ziel_zuletzt,
            // Ordner und was man mit ihren Fotos schon gemacht hat
            fassung: _,
            id: _,
            name: _,
            geaendert: _,
            folge: _,
            herkunft: _,
            ordner: _,
            zeitraum: _,
            fotos: _,
            verlauf: _,
            aktuell: _,
            phase: _,
            dauer_ms: _,
            uebergabe: _,
            mehr: _,
        } = auswahl;
        Self {
            name,
            vorgaben: auswahl.vorgaben(),
            text: Some(text.clone()),
            ziel: *ziel,
            ziel_zuletzt: Some(*ziel_zuletzt),
            mehr: Default::default(),
        }
    }

    /// Stellt die Auswahl so ein. Kopiert wird jeder Wert, deshalb ändert sich an ihr nichts mehr,
    /// wenn die Vorlage später anders ist oder fehlt. Was die Vorlage nicht kennt, bleibt.
    pub fn uebertragen(&self, auswahl: &mut Auswahl) {
        let ort = auswahl.ablage.ort.clone();
        auswahl.uebernehmen(self.vorgaben.clone());
        if auswahl.ablage.ort.is_empty() {
            auswahl.ablage.ort = ort;
        }
        if auswahl.ablauf == Ablauf::Zusammen {
            auswahl.phase = Phase::Aussuchen;
        }
        if let Some(text) = &self.text {
            auswahl.text = text.clone();
        }
        if let Some(zuletzt) = self.ziel_zuletzt {
            (auswahl.ziel, auswahl.ziel_zuletzt) = (self.ziel, zuletzt);
        }
    }

    /// Ist die Auswahl gerade so eingestellt?
    pub fn passt_zu(&self, auswahl: &Auswahl) -> bool {
        let mut hier = Self::von(auswahl, self.name.clone());
        hier.mehr.clone_from(&self.mehr);
        hier.vorgaben.mehr.clone_from(&self.vorgaben.mehr);
        if self.vorgaben.ablage.ort.is_empty() {
            hier.vorgaben.ablage.ort.clear();
        }
        if self.text.is_none() {
            hier.text = None;
        }
        if self.ziel_zuletzt.is_none() {
            (hier.ziel, hier.ziel_zuletzt) = (self.ziel, None);
        }
        hier == *self
    }

    pub(crate) fn begrenzen(&mut self) {
        self.vorgaben.rahmen.begrenzen();
        self.vorgaben.ablage.begrenzen();
        if let Some(text) = &mut self.text {
            text.begrenzen();
        }
        for menge in [&mut self.ziel, &mut self.ziel_zuletzt] {
            *menge = menge.map(|m| m.clamp(1, 9999));
        }
    }
}

impl Lauf<'_> {
    pub(super) fn befehl_vorlagen(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::VorlageMerken(auswahl, name) => self.vorlage_merken(auswahl, &name),
            Befehl::VorlageAnwenden(nr) => {
                let vorlage = self.z.einstellungen.vorlagen.get(nr).cloned();
                if let Some(vorlage) = vorlage.filter(|_| self.z.aktiv().is_some()) {
                    self.text(|a| vorlage.uebertragen(a));
                    self.hinweis(Hinweis::VorlageUebernommen(vorlage.name));
                }
            }
            Befehl::VorlageUmbenennen(nr, name) => self.vorlage_umbenennen(nr, &name),
            Befehl::VorlageEntfernen(nr) => {
                let vorlagen = &mut self.z.einstellungen.vorlagen;
                let name = vorlagen.get(nr).map(|v| v.name.clone());
                if let Some(name) = name.filter(|_| entfernen(vorlagen, nr)) {
                    self.einstellungen();
                    self.hinweis(Hinweis::VorlageEntfernt(name));
                }
            }
            Befehl::VorgabeZielordnerSuchen => self.auftrag(Auftrag::VorgabeZielordnerSuchen),
            Befehl::VorgabeZielordnerSetzen(ort) => {
                self.z.einstellungen.zielordner = ort;
                self.einstellungen();
            }
            _ => {}
        }
    }

    /// Eine Vorlage mit demselben Namen wird ersetzt und behält ihren Platz.
    fn vorlage_merken(&mut self, auswahl: Option<AuswahlId>, name: &str) {
        let quelle = match auswahl {
            Some(id) => self.z.auswahlen.iter().find(|a| a.id == id),
            None => self.z.aktiv(),
        };
        let Some(quelle) = quelle else {
            return;
        };
        let vorlagen = &self.z.einstellungen.vorlagen;
        let name = auswahl_name(name).unwrap_or_else(|| freier_name(vorlagen, "Vorlage", None));
        let neu = Vorlage::von(quelle, name.clone());
        let vorlagen = &mut self.z.einstellungen.vorlagen;
        match vorlagen.iter_mut().find(|v| v.name == name) {
            Some(alt) => *alt = neu,
            None => vorlagen.push(neu),
        }
        self.einstellungen();
        self.hinweis(Hinweis::Gemerkt(name));
    }

    fn vorlage_umbenennen(&mut self, nr: usize, name: &str) {
        let vorlagen = &mut self.z.einstellungen.vorlagen;
        let Some(name) = auswahl_name(name) else {
            return;
        };
        // Gäbe es den Namen zweimal, wüsste niemand, welche gemeint ist
        let name = freier_name(vorlagen, &name, Some(nr));
        let Some(vorlage) = vorlagen.get_mut(nr).filter(|v| v.name != name) else {
            return;
        };
        vorlage.name.clone_from(&name);
        self.einstellungen();
        self.hinweis(Hinweis::VorlageUmbenannt(name));
    }
}

/// `name`, mit einer Zahl dahinter, wenn ihn schon eine andere Vorlage als die mit der Nummer
/// `selbst` hat.
fn freier_name(vorlagen: &[Vorlage], name: &str, selbst: Option<usize>) -> String {
    let vergeben = |name: &str| {
        let mut andere = vorlagen.iter().enumerate();
        andere.any(|(nr, v)| Some(nr) != selbst && v.name == name)
    };
    let mut frei = name.to_owned();
    let mut nr = 2;
    while vergeben(&frei) {
        frei = format!("{name} {nr}");
        nr += 1;
    }
    frei
}
