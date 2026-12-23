//! Was die Arbeiter melden.

use std::collections::HashMap;
use std::path::PathBuf;

use super::Lauf;
use super::ordner::sortieren;
use super::start::{foto_id_teile, ohne_laufwerk, pfad_vergleichbar, relativ_zu};
use crate::auswahl::{AuswahlId, Entscheidung};
use crate::befehl::{Auftrag, Hinweis, Meldung};
use crate::verlauf::Schritt;
use crate::zustand::{Ansicht, FotoInfo, OrdnerFehler};

impl Lauf<'_> {
    pub(super) fn gemeldet(&mut self, meldung: Meldung) {
        match meldung {
            Meldung::OrdnerGelesen {
                ordner,
                fotos,
                neu_fuer,
            } => {
                let ordner_norm = ohne_laufwerk(&ordner);
                let war_neu = neu_fuer.is_some();
                self.z.nicht_erreichbar.remove(&ordner);
                self.ordner_gelesen(ordner, fotos, neu_fuer);
                if !war_neu
                    && self.z.ansicht == Ansicht::Aussuchen
                    && let Some(id) = self.z.aktuell()
                    && self.z.foto(id).is_none()
                    && foto_id_teile(id)
                        .is_some_and(|(pfad, _)| relativ_zu(pfad, &ordner_norm).is_some())
                {
                    self.foto_pruefen();
                }
            }
            Meldung::OrdnerNichtErreichbar {
                ordner,
                fehlt,
                grund,
            } => {
                self.z.nicht_erreichbar.insert(
                    ordner,
                    OrdnerFehler {
                        fehlt,
                        grund: grund.clone(),
                    },
                );
                if !fehlt || self.z.ansicht != Ansicht::Start {
                    self.hinweis(Hinweis::Fehler(grund));
                }
            }
            Meldung::OrdnerFuerErsatzGelesen {
                auswahl,
                alt,
                ordner,
                fotos,
            } => self.ordner_ersetzen(auswahl, alt, ordner, fotos),
            Meldung::LaufwerkeAngepasst {
                auswahl,
                ordner,
                ziel,
            } => self.laufwerke_angepasst(auswahl, ordner, ziel),
            Meldung::FotoAusgewertet(info) => self.ausgewertet(vec![info]),
            Meldung::FotosAusgewertet(infos) => self.ausgewertet(infos),
            Meldung::HorizontGefunden { foto, grad: None } => {
                if self.aktuell() == Some(foto) {
                    self.hinweis(Hinweis::KeinHorizont);
                }
            }
            Meldung::HorizontGefunden {
                foto,
                grad: Some(grad),
            } => {
                if self.aktuell() == Some(foto) {
                    self.begradigen(grad);
                }
            }
            Meldung::Abgelegt {
                auswahl,
                foto,
                datei,
            } => {
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == auswahl) {
                    a.fotos.entry(foto.clone()).or_default().datei = datei;
                    a.aufraeumen(&foto);
                    self.auftrag(Auftrag::StandSichern(auswahl));
                }
            }
            Meldung::ImZielGeloescht { auswahl, fotos } => {
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == auswahl) {
                    for foto in fotos {
                        // Kam die Meldung doppelt, ist inzwischen vielleicht neu entschieden.
                        let Some(stand) = a.fotos.get_mut(&foto).filter(|f| f.datei.is_some())
                        else {
                            continue;
                        };
                        stand.datei = None;
                        stand.bleibt = false;
                        if stand.entscheidung == Some(Entscheidung::Ja) {
                            stand.entscheidung = Some(Entscheidung::Nein);
                            stand.zugeschnitten = false;
                        }
                        a.aufraeumen(&foto);
                    }
                    self.auftrag(Auftrag::StandSichern(auswahl));
                }
            }
            Meldung::BilderMitHinweis(fotos) => {
                self.z.ansehen.mit_hinweis = fotos.into_iter().collect();
            }
            Meldung::Fehler(text) => self.hinweis(Hinweis::Fehler(text)),
        }
    }

    fn laufwerke_angepasst(
        &mut self,
        auswahl_id: AuswahlId,
        ordner: Vec<(String, String)>,
        ziel: Option<(String, String)>,
    ) {
        let Some(nr) = self.z.auswahlen.iter().position(|a| a.id == auswahl_id) else {
            return;
        };
        let mut ersetzt_alt = Vec::new();
        let mut neu_lesen = Vec::new();
        let mut ziel_geaendert = false;
        {
            let a = &mut self.z.auswahlen[nr];
            for (alt, neu) in ordner {
                let neu_norm = pfad_vergleichbar(&neu);
                let Some(pos) = a.ordner.iter().position(|o| o.pfad == alt) else {
                    continue;
                };
                if a.ordner
                    .iter()
                    .enumerate()
                    .any(|(i, o)| i != pos && pfad_vergleichbar(&o.pfad) == neu_norm)
                {
                    continue;
                }
                for schritt in &mut a.verlauf {
                    if let Schritt::OrdnerZurueck { ordner, .. } = schritt
                        && *ordner == alt
                    {
                        ordner.clone_from(&neu);
                    }
                }
                a.ordner[pos].pfad = neu.clone();
                ersetzt_alt.push(alt);
                neu_lesen.push(neu);
            }
            if let Some((alt_ziel, neu_ziel)) = ziel
                && a.ablage.ort == alt_ziel
            {
                a.ablage.ort = neu_ziel;
                ziel_geaendert = true;
            }
        }
        for alt in ersetzt_alt {
            let noch_genutzt = self
                .z
                .auswahlen
                .iter()
                .any(|a| a.ordner.iter().any(|o| o.pfad == alt));
            if !noch_genutzt {
                self.z.nicht_erreichbar.remove(&alt);
            }
        }
        for pfad in neu_lesen {
            self.z.nicht_erreichbar.remove(&pfad);
            if !self.z.bestand.contains_key(&pfad) {
                self.auftrag(Auftrag::OrdnerLesen {
                    pfad: PathBuf::from(pfad),
                    neu_fuer: None,
                });
            }
        }
        if ziel_geaendert {
            let hat_fertige = self.z.auswahlen[nr]
                .fotos
                .values()
                .any(|f| f.datei.is_some() || f.entscheidung == Some(Entscheidung::Ja));
            if hat_fertige {
                self.auftrag(Auftrag::Abgleichen(auswahl_id));
            }
        }
    }

    fn ausgewertet(&mut self, infos: Vec<FotoInfo>) {
        let infos: HashMap<_, _> = infos.into_iter().map(|i| (i.id.clone(), i)).collect();
        for fotos in self.z.bestand.values_mut() {
            let mut umsortieren = false;
            for foto in fotos.iter_mut() {
                if let Some(info) = infos.get(&foto.id) {
                    umsortieren |= foto.zeit != info.zeit;
                    foto.clone_from(info);
                }
            }
            if umsortieren {
                sortieren(fotos);
            }
        }
    }
}
