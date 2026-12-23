//! Ordner der Auswahl.

use std::collections::HashSet;
use std::path::PathBuf;

use super::Lauf;
use crate::auswahl::{AuswahlId, Entscheidung, FotoId, OrdnerWahl};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::namen::natuerlich;
use crate::verlauf::{Schritt, setzen};
use crate::zustand::{Ansicht, FotoInfo};

impl Lauf<'_> {
    pub(super) fn befehl_ordner(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::OrdnerSuchen => self.auftrag(Auftrag::OrdnerSuchen),
            Befehl::OrdnerHinzufuegen(pfade) => {
                let neu_fuer = self.z.aktiv().map(|a| a.id.clone());
                if neu_fuer.is_some() {
                    for pfad in ohne_geschwister(pfade) {
                        self.auftrag(Auftrag::OrdnerLesen {
                            pfad,
                            neu_fuer: neu_fuer.clone(),
                        });
                    }
                }
            }
            Befehl::OrdnerUmschalten(pfad) => {
                self.auswahl_und_bilder(|a| {
                    if let Some(o) = a.ordner.iter_mut().find(|o| o.pfad == pfad) {
                        o.gewaehlt = !o.gewaehlt;
                    }
                });
            }
            Befehl::NurDiesenStarten(pfad) => {
                self.auswahl_und_bilder(|a| {
                    for o in &mut a.ordner {
                        o.gewaehlt = o.pfad == pfad;
                    }
                });
                self.starten();
            }
            Befehl::OrdnerFotoZeigen { ordner, foto } => self.ordner_foto_zeigen(&ordner, &foto),
            Befehl::OrdnerExportieren(pfad) => {
                let fotos = self.im_ordner(&pfad, Some(Entscheidung::Ja));
                self.exportieren(fotos);
            }
            Befehl::NeinsNochmal(pfad) => {
                let fotos = self.im_ordner(&pfad, Some(Entscheidung::Nein));
                let anzahl = fotos.len();
                self.zuruecksetzen(pfad, &fotos);
                self.hinweis(Hinweis::WiederOffen(anzahl));
            }
            Befehl::GanzVonVorn(pfad) => {
                let fotos = self.im_ordner(&pfad, None);
                self.zuruecksetzen(pfad.clone(), &fotos);
                self.hinweis(Hinweis::VonVorn(OrdnerWahl::neu(pfad).name().into()));
            }
            Befehl::OrdnerEntfernen(pfad) => {
                self.auswahl_und_bilder(|a| a.ordner.retain(|o| o.pfad != pfad));
                self.hinweis(Hinweis::OrdnerAusListe(OrdnerWahl::neu(pfad).name().into()));
            }
            Befehl::Starten => self.starten(),
            _ => {}
        }
    }

    /// Lädt ein Foto für die große Vorschau, dazu seine Nachbarn zum Blättern. Kommt das zu spät,
    /// wird schon ausgesucht, und das geht vor.
    fn ordner_foto_zeigen(&mut self, ordner: &str, foto: &FotoId) {
        if self.z.ansicht != Ansicht::Ordner {
            return;
        }
        let Some(fotos) = self.z.bestand.get(ordner) else {
            return;
        };
        let Some(hier) = fotos.iter().position(|f| f.id == *foto) else {
            return;
        };
        let anzahl = fotos.len();
        let reihe = [hier, (hier + 1) % anzahl, (hier + anzahl - 1) % anzahl];
        for id in reihe.map(|nr| fotos[nr].id.clone()) {
            self.auftrag(Auftrag::Laden(id));
        }
    }

    pub(super) fn starten(&mut self) {
        let leer = self.z.aktiv().is_none_or(|a| self.z.fotos(a).is_empty());
        if leer {
            return self.hinweis(Hinweis::KeineFotos);
        }
        if let Some(mut neu) = self.z.entwurf.take() {
            neu.name = match neu.name.trim() {
                "" => "Neue Auswahl".into(),
                name => name.into(),
            };
            self.z.offen = Some(neu.id.clone());
            self.z.auswahlen.insert(0, neu);
        } else {
            self.nach_vorn();
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.auswahl_und_bilder(|_| {});
        self.foto_pruefen();
    }

    /// Fotos eines Ordners mit dieser Entscheidung, `None` nimmt alle entschiedenen.
    pub(super) fn im_ordner(&self, pfad: &str, entscheidung: Option<Entscheidung>) -> Vec<FotoId> {
        let (Some(a), Some(fotos)) = (self.z.aktiv(), self.z.bestand.get(pfad)) else {
            return Vec::new();
        };
        fotos
            .iter()
            .filter(|f| match a.entscheidung(&f.id) {
                None => false,
                e => entscheidung.is_none() || e == entscheidung,
            })
            .map(|f| f.id.clone())
            .collect()
    }

    pub(super) fn zuruecksetzen(&mut self, ordner: String, fotos: &[FotoId]) {
        if fotos.is_empty() {
            return;
        }
        self.auswahl_und_bilder(|a| {
            let vorher: Vec<_> = fotos.iter().map(|f| setzen(a, f, None, false)).collect();
            for v in &vorher {
                if v.entscheidung == Some(Entscheidung::Ja) {
                    a.fotos.entry(v.foto.clone()).or_default().bleibt = true;
                }
            }
            a.verlauf.push(Schritt::OrdnerZurueck { ordner, vorher });
        });
    }

    pub(super) fn ordner_gelesen(
        &mut self,
        ordner: String,
        mut fotos: Vec<FotoInfo>,
        neu_fuer: Option<AuswahlId>,
    ) {
        let name = OrdnerWahl::neu(ordner.as_str()).name().to_owned();
        let fuer_aktive = neu_fuer.is_some() && self.z.aktiv().map(|a| &a.id) == neu_fuer.as_ref();
        if fuer_aktive && fotos.is_empty() {
            return self.hinweis(Hinweis::OrdnerOhneFotos(name));
        }
        let anzahl = fotos.len();
        sortieren(&mut fotos);
        self.z.bestand.insert(ordner.clone(), fotos);
        self.auftrag(Auftrag::Auswerten(ordner.clone()));
        if fuer_aktive {
            let schon_da = self
                .z
                .aktiv()
                .is_some_and(|a| a.ordner.iter().any(|o| o.pfad == ordner));
            if schon_da {
                return self.hinweis(Hinweis::OrdnerSchonDa(name));
            }
            self.auswahl(|a| a.ordner.push(OrdnerWahl::neu(ordner)));
            self.hinweis(Hinweis::OrdnerDabei {
                name,
                fotos: anzahl,
            });
        } else if self.z.ansicht == Ansicht::Aussuchen {
            // erst jetzt ist bekannt, welche Fotos es gibt
            let ort = self.z.aktuell().and_then(|id| self.z.ordner_von(id));
            let hier = ort == Some(ordner.as_str());
            let unbekannt = ort.is_none();
            let alle_da = self.z.aktiv().is_some_and(|a| {
                a.ordner
                    .iter()
                    .filter(|o| o.gewaehlt)
                    .all(|o| self.z.bestand.contains_key(&o.pfad))
            });
            if hier || unbekannt && alle_da {
                self.foto_pruefen();
            }
        }
    }
}

/// Von Fotos aus demselben Ordner nur das erste: Es zählt ohnehin der Ordner. Sonst liest das
/// Programm ihn für jedes gezogene Foto noch einmal.
fn ohne_geschwister(mut pfade: Vec<PathBuf>) -> Vec<PathBuf> {
    // Was hier fehlt, wird nur öfter gelesen. Welche Fotos zählen, entscheidet `ablage::suche`.
    const FOTOS: [&str; 7] = ["jpg", "jpeg", "png", "heic", "webp", "tif", "tiff"];
    let mut ordner = HashSet::new();
    pfade.retain(|pfad| {
        let foto = pfad.extension().is_some_and(|e| {
            let hat = |endung: &&str| e.eq_ignore_ascii_case(endung);
            FOTOS.iter().any(hat)
        });
        !foto || ordner.insert(pfad.parent().map(PathBuf::from))
    });
    pfade
}

/// Fotos kommen nach Aufnahmezeit, bei gleicher Zeit nach dem Namen.
pub(super) fn sortieren(fotos: &mut [FotoInfo]) {
    fotos.sort_by(|a, b| {
        a.zeit
            .cmp(&b.zeit)
            .then_with(|| natuerlich(&a.name, &b.name))
    });
}
