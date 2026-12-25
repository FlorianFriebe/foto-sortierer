//! Was die Arbeiter melden.

use std::collections::HashMap;

use super::Lauf;
use super::ordner::sortieren;
use crate::auswahl::Entscheidung;
use crate::befehl::{Auftrag, Hinweis, Meldung};
use crate::zustand::{Ansicht, FotoInfo, OrdnerFehler};

impl Lauf<'_> {
    pub(super) fn gemeldet(&mut self, meldung: Meldung) {
        let bestand = matches!(
            meldung,
            Meldung::OrdnerGeklaert(_)
                | Meldung::OrdnerGelesen { .. }
                | Meldung::ErsatzGelesen { .. }
                | Meldung::FotoAusgewertet(_)
                | Meldung::FotosAusgewertet(_)
        );
        let war_da = bestand && self.aktuelles_da();
        self.eintragen(meldung);
        if bestand {
            self.aktives_foto_sichern(war_da);
        }
    }

    fn eintragen(&mut self, meldung: Meldung) {
        match meldung {
            Meldung::OrdnerGeklaert(pfade) => self.ordner_geklaert(pfade),
            Meldung::OrdnerGelesen {
                ordner,
                fotos,
                neu_fuer,
            } => {
                let neu_fuer = neu_fuer.filter(|id| !self.anforderung_erledigt(&ordner, Some(id)));
                self.z.nicht_erreichbar.remove(&ordner);
                self.ordner_gelesen(ordner, fotos, neu_fuer);
                self.anforderungen_aufraeumen();
            }
            Meldung::OrdnerNichtErreichbar {
                ordner,
                fehlt,
                grund,
            } => {
                self.anforderung_erledigt(&ordner, None);
                self.anforderungen_aufraeumen();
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
            Meldung::ErsatzGelesen {
                auswahl,
                alt,
                ordner,
                fotos,
            } => self.ersatz_gelesen(auswahl, alt, ordner, fotos),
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
                    self.gerade_richten(|_| grad);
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
            Meldung::ZielGestoert {
                auswahl,
                ort,
                grund,
            } => {
                let mut alle = self.z.auswahlen.iter().chain(&self.z.entwurf);
                if !alle.any(|a| a.id == auswahl && a.ablage.ort == ort) {
                    return;
                }
                match grund {
                    Some(grund) => self.z.ziel_gestoert.insert(auswahl, grund),
                    None => self.z.ziel_gestoert.remove(&auswahl),
                };
            }
            Meldung::StandImZiel {
                stand,
                sicherung,
                abweichend,
            } => self.stand_im_ziel(*stand, &sicherung, abweichend),
            Meldung::BilderMitHinweis(fotos) => {
                self.z.ansehen.mit_hinweis = fotos.into_iter().collect();
            }
            Meldung::ExportWartet { bereit } => self.export_schreiben(bereit),
            Meldung::ExportLaeuft(fertig) => self.export_laeuft(fertig),
            Meldung::ExportFertig {
                bilder,
                fehlend,
                abgebrochen,
                fehler,
            } => self.export_fertig(bilder, fehlend, abgebrochen, fehler),
            Meldung::UpdateGesucht(_)
            | Meldung::UpdateLaedt(_)
            | Meldung::UpdateBereit(_)
            | Meldung::UpdateGescheitert(_)
            | Meldung::VerknuepfungAngelegt
            | Meldung::Abgestuerzt
            | Meldung::BerichtFertig(_) => self.rundum_gemeldet(meldung),
            Meldung::StilAusgegeben(name) => self.hinweis(Hinweis::StilAusgegeben(name)),
            Meldung::Fehler(text) => self.hinweis(Hinweis::Fehler(text)),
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
        self.fruehes_ja_festhalten(infos.values());
    }

    /// Fiel ein Ja, bevor das Foto geladen war, steht erst jetzt fest, womit es beginnt. Das gilt
    /// dann. Sonst käme das fertige Bild mit dem nächsten Vorschlag noch einmal anders heraus.
    /// Wartet eine Auswahl noch auf den Vorschlag für ihren Rahmen, bleibt es bei ihr offen.
    pub(super) fn fruehes_ja_festhalten<'f>(
        &mut self,
        infos: impl Iterator<Item = &'f FotoInfo> + Clone,
    ) {
        let schlau = self.z.einstellungen.bedienung.schlauer_ausschnitt;
        for nr in 0..self.z.auswahlen.len() {
            let a = &self.z.auswahlen[nr];
            let offen = |i: &&FotoInfo| {
                let stand = a.fotos.get(&i.id);
                i.breite > 0
                    && stand.is_some_and(|s| {
                        s.entscheidung == Some(Entscheidung::Ja) && s.zugeschnitten_als().is_none()
                    })
                    && (!schlau || i.mitte(&a.rahmen).is_some())
            };
            let fest: Vec<_> = infos
                .clone()
                .filter(offen)
                .map(|i| {
                    let vorschlag = self.z.vorschlag(&a.rahmen, Some(i));
                    let stand = a.fotos.get(&i.id).and_then(|s| s.bearbeitung.clone());
                    let fest = match stand {
                        Some(b) => b.mit_vorschlag(&vorschlag),
                        None => vorschlag,
                    };
                    (&i.id, fest)
                })
                .collect();
            if fest.is_empty() {
                continue;
            }
            let a = &mut self.z.auswahlen[nr];
            for (foto, vorschlag) in fest {
                a.fotos.entry(foto.clone()).or_default().bearbeitung = Some(vorschlag);
            }
            let id = a.id.clone();
            self.auftrag(Auftrag::StandSichern(id));
        }
    }
}
