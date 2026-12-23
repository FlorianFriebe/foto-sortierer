//! Ordner der Auswahl.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::Lauf;
use crate::auswahl::{AuswahlId, Entscheidung, FotoId, OrdnerWahl};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::namen::natuerlich;
use crate::verlauf::{Schritt, setzen};
use crate::zustand::{Anforderung, AnforderungStand, Ansicht, FotoInfo};

impl Lauf<'_> {
    pub(super) fn befehl_ordner(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::OrdnerSuchen => self.auftrag(Auftrag::OrdnerSuchen),
            Befehl::OrdnerHinzufuegen(pfade) => {
                let neu_fuer = self.z.aktiv().map(|a| a.id.clone());
                if neu_fuer.is_some() {
                    for pfad in ohne_geschwister(pfade) {
                        self.anfordern(&pfad);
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
        if self.ohne_ziel() {
            return;
        }
        if self.entwurf_aufnehmen().is_none() {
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

    /// Merkt sich, in welcher Reihenfolge Ordner gewählt wurden.
    fn anfordern(&mut self, pfad: &Path) {
        let pfad = gemeinter_ordner(pfad);
        let Some(a) = self.z.aktiv() else {
            return;
        };
        if a.ordner.iter().any(|o| o.pfad == pfad) {
            return;
        }
        let auswahl = a.id.clone();
        let alle = &mut self.z.angefordert;
        alle.retain(|x| {
            x.stand == AnforderungStand::Laeuft || x.auswahl != auswahl || x.pfad != pfad
        });
        let neu = Anforderung {
            auswahl,
            pfad,
            stand: AnforderungStand::Laeuft,
        };
        if !alle.contains(&neu) {
            alle.push(neu);
        }
    }

    /// Die aktive Auswahl wird verlassen. Was für sie noch gelesen wird, kommt schon jetzt in ihre
    /// Liste, sonst ginge es verloren.
    pub(super) fn ordner_uebernehmen(&mut self) {
        let Some(id) = self.z.aktiv().map(|a| a.id.clone()) else {
            return;
        };
        let offene: Vec<_> = self
            .z
            .angefordert
            .iter_mut()
            .filter(|x| x.auswahl == id && x.stand == AnforderungStand::Laeuft)
            .map(|x| {
                x.stand = AnforderungStand::Uebernommen;
                x.pfad.clone()
            })
            .collect();
        for pfad in offene {
            self.einordnen(pfad);
        }
    }

    /// Trägt einen Ordner in die aktive Auswahl ein, vor allen, die nach ihm gewählt wurden.
    fn einordnen(&mut self, pfad: String) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let rang = |pfad: &str| {
            let mut alle = self.z.angefordert.iter();
            alle.position(|x| x.auswahl == a.id && x.pfad == pfad)
        };
        let spaeter = rang(&pfad).and_then(|hier| {
            let mut ordner = a.ordner.iter();
            ordner.position(|o| rang(&o.pfad).is_some_and(|r| r > hier))
        });
        let stelle = spaeter.unwrap_or(a.ordner.len());
        self.auswahl(|a| a.ordner.insert(stelle, OrdnerWahl::neu(pfad)));
    }

    /// Ein Ordner ist gelesen oder nicht erreichbar. Stand er schon vorher in der Liste, weil die
    /// Auswahl verlassen wurde, sagt das `true`. Ohne `fuer` gilt es für alle Auswahlen.
    pub(super) fn anforderung_erledigt(&mut self, pfad: &str, fuer: Option<&AuswahlId>) -> bool {
        let pfad = gemeinter_ordner(Path::new(pfad));
        let gemeint = |x: &Anforderung| x.pfad == pfad && fuer.is_none_or(|id| x.auswahl == *id);
        let alle = &mut self.z.angefordert;
        let vorher = alle.len();
        alle.retain(|x| x.stand != AnforderungStand::Uebernommen || !gemeint(x));
        let uebernommen = alle.len() < vorher;
        for x in alle.iter_mut().filter(|x| gemeint(x)) {
            x.stand = AnforderungStand::Da;
        }
        uebernommen
    }

    /// Ist nichts mehr unterwegs, zählt auch die Reihenfolge nicht mehr.
    pub(super) fn anforderungen_aufraeumen(&mut self) {
        let alle = &mut self.z.angefordert;
        if alle.iter().all(|x| x.stand == AnforderungStand::Da) {
            alle.clear();
        }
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
            self.einordnen(ordner);
            self.hinweis(Hinweis::OrdnerDabei {
                name,
                fotos: anzahl,
            });
        } else if self.z.ansicht == Ansicht::Aussuchen {
            // erst jetzt ist bekannt, welche Fotos es gibt
            let ort = self.z.aktuell().and_then(|id| self.z.ordner_von(id));
            let hier = ort == Some(ordner.as_str());
            let unbekannt = ort.is_none();
            let alle_da = self.z.aktiv().is_some_and(|a| self.z.alles_gelesen(a));
            if hier || unbekannt && alle_da {
                self.foto_pruefen();
            }
        }
    }
}

/// Trennt Ordner und Dateiname. Es sind Pfade von Windows, `Path` kennt `\` aber nur dort als
/// Trenner. Der Ordner endet nur dann mit einem, wenn er sonst etwas anderes hieße, wie bei `D:\`
/// und der Freigabe `\\nas\fotos\`.
fn zerlegen(pfad: &str) -> (&str, &str) {
    const TRENNER: [char; 2] = ['\\', '/'];
    let Some(stelle) = pfad.rfind(TRENNER) else {
        return ("", pfad);
    };
    let ordner = pfad[..stelle].trim_end_matches(TRENNER);
    let freigabe = pfad
        .strip_prefix(r"\\")
        .or_else(|| pfad.strip_prefix("//"))
        .is_some_and(|_| {
            let mut teile = ordner.split(TRENNER).filter(|teil| !teil.is_empty());
            teile.by_ref().take(2).count() == 2 && teile.next().is_none()
        });
    let wurzel = ordner.is_empty() || ordner.ends_with(':') || freigabe;
    // Der Trenner ist immer ein Byte lang.
    let ende = ordner.len() + usize::from(wurzel);
    (&pfad[..ende], &pfad[stelle + 1..])
}

/// Zieht jemand ein Foto hinein, ist sein Ordner gemeint.
fn gemeinter_ordner(pfad: &Path) -> String {
    let pfad = pfad.to_string_lossy();
    if ist_foto(&pfad) {
        zerlegen(&pfad).0.to_owned()
    } else {
        pfad.into_owned()
    }
}

fn ist_foto(pfad: &str) -> bool {
    // Was hier fehlt, wird nur öfter gelesen. Welche Fotos zählen, entscheidet `ablage::suche`.
    const FOTOS: [&str; 7] = ["jpg", "jpeg", "png", "heic", "webp", "tif", "tiff"];
    let endung = zerlegen(pfad).1.rsplit_once('.');
    endung.is_some_and(|(name, e)| {
        !name.is_empty() && FOTOS.iter().any(|foto| e.eq_ignore_ascii_case(foto))
    })
}

/// Von Fotos aus demselben Ordner nur das erste: Es zählt ohnehin der Ordner. Sonst liest das
/// Programm ihn für jedes gezogene Foto noch einmal.
fn ohne_geschwister(mut pfade: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut ordner = HashSet::new();
    pfade
        .retain(|pfad| !ist_foto(&pfad.to_string_lossy()) || ordner.insert(gemeinter_ordner(pfad)));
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
