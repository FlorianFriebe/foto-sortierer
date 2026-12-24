//! Fertige Bilder ansehen.

use std::path::PathBuf;

use super::{Lauf, blaettern};
use crate::auswahl::{AuswahlId, Entscheidung, FotoId};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::verlauf::{Schritt, setzen};
use crate::zustand::{Ansicht, Export};

impl Lauf<'_> {
    pub(super) fn befehl_ansehen(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::FilterSetzen(filter) => {
                self.z.ansehen.filter = filter;
                self.z.ansehen.markiert.clear();
                self.z.ansehen.anker = None;
            }
            Befehl::Markieren(foto) => {
                if self.gezeigte().contains(&foto) {
                    let ansehen = &mut self.z.ansehen;
                    if !ansehen.markiert.remove(&foto) {
                        ansehen.markiert.insert(foto.clone());
                    }
                    ansehen.anker = Some(foto);
                }
            }
            Befehl::MarkierenBis(foto) => {
                let gezeigte = self.gezeigte();
                let ort = |f: &FotoId| gezeigte.iter().position(|x| x == f);
                let Some(bis) = ort(&foto) else {
                    return;
                };
                let von = self.z.ansehen.anker.as_ref().and_then(ort).unwrap_or(0);
                let bereich = von.min(bis)..=von.max(bis);
                self.z
                    .ansehen
                    .markiert
                    .extend(gezeigte[bereich].iter().cloned());
            }
            Befehl::AlleMarkieren => {
                self.z.ansehen.markiert = self.gezeigte().into_iter().collect()
            }
            Befehl::MarkierungAufheben => self.markierung_aufheben(),
            Befehl::GrossZeigen(foto) => {
                if self.gezeigte().contains(&foto) {
                    self.auftrag(Auftrag::Laden(foto.clone()));
                    self.z.ansehen.gross = Some(foto);
                }
            }
            Befehl::GrossBlaettern(schritt) => {
                let foto = blaettern(&self.gezeigte(), self.z.ansehen.gross.as_ref(), schritt);
                if self.z.ansehen.gross.is_some()
                    && let Some(foto) = foto
                {
                    self.auftrag(Auftrag::Laden(foto.clone()));
                    self.z.ansehen.gross = Some(foto);
                }
            }
            Befehl::Nachbearbeiten(foto, werkzeug) => {
                if self.gezeigte().contains(&foto) {
                    self.z.vollansicht = self.z.ansehen.gross.take().is_some();
                    self.z.ansicht = Ansicht::Aussuchen;
                    self.zeigen(Some(foto));
                    self.z.werkzeug = Some(werkzeug);
                }
            }
            Befehl::BildEntfernen(foto) => self.bilder_entfernen(vec![foto]),
            Befehl::BilderEntfernen => {
                let fotos = self.markierte_oder_alle();
                self.bilder_entfernen(fotos);
            }
            Befehl::Exportieren => {
                let fotos = self.markierte_oder_alle();
                self.exportieren(fotos);
            }
            Befehl::ExportierenNach {
                auswahl,
                fotos,
                ort,
            } => self.exportieren_nach(auswahl, fotos, ort),
            Befehl::ExportAbbrechen => {
                if self.z.export.as_ref().is_some_and(|e| e.wartet) {
                    // Es läuft noch nichts, das sich melden würde.
                    self.export_fertig(0, 0, true, None);
                } else if let Some(export) = &mut self.z.export {
                    export.bricht_ab = true;
                    self.auftrag(Auftrag::ExportAbbrechen);
                }
            }
            Befehl::Diashow(an) => {
                if an {
                    let fotos = self.markierte_oder_alle();
                    let Some(erstes) = fotos.first() else {
                        return self.hinweis(Hinweis::KeineFotos);
                    };
                    self.auftrag(Auftrag::Laden(erstes.clone()));
                    self.z.ansehen.gross = Some(erstes.clone());
                } else {
                    self.z.ansehen.gross = None;
                }
                self.z.ansehen.diashow = an;
            }
            Befehl::ZielordnerOeffnen => {
                if let Some(a) = self.z.aktiv() {
                    let ort = a.ablage.ort.clone();
                    self.auftrag(Auftrag::OrdnerOeffnen(ort));
                }
            }
            _ => {}
        }
    }

    pub(super) fn gezeigte(&self) -> Vec<FotoId> {
        self.z.aktiv().map_or(Vec::new(), |a| self.z.gezeigte(a))
    }

    pub(super) fn markierte_oder_alle(&self) -> Vec<FotoId> {
        let mut fotos = self.gezeigte();
        let markiert = &self.z.ansehen.markiert;
        if fotos.iter().any(|f| markiert.contains(f)) {
            fotos.retain(|f| markiert.contains(f));
        }
        fotos
    }

    pub(super) fn markierung_aufheben(&mut self) {
        self.z.ansehen.markiert.clear();
        self.z.ansehen.anker = None;
    }

    pub(super) fn bilder_entfernen(&mut self, mut fotos: Vec<FotoId>) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        fotos.retain(|f| a.entscheidung(f) == Some(Entscheidung::Ja));
        if fotos.is_empty() {
            return;
        }
        self.auswahl_und_bilder(|a| {
            let vorher = fotos
                .iter()
                .map(|f| setzen(a, f, Some(Entscheidung::Nein), false))
                .collect();
            a.verlauf.push(Schritt::Entfernt { vorher });
        });
        self.markierung_aufheben();
        self.z.ansehen.gross.take_if(|g| fotos.contains(g));
        self.hinweis(Hinweis::Entfernt(fotos.len()));
    }

    pub(super) fn exportieren(&mut self, fotos: Vec<FotoId>) {
        if fotos.is_empty() {
            self.hinweis(Hinweis::NichtsZuExportieren);
        } else if self.z.export.is_none() {
            // Läuft schon einer, ist er zu sehen.
            self.auftrag(Auftrag::Exportieren(fotos));
        }
    }

    fn exportieren_nach(&mut self, auswahl: AuswahlId, fotos: Vec<FotoId>, ort: PathBuf) {
        if self.z.export.is_some() || fotos.is_empty() {
            return;
        }
        self.z.export = Some(Export {
            auswahl,
            fotos,
            ort,
            fertig: 0,
            wartet: true,
            bricht_ab: false,
        });
        self.export_schreiben(false);
    }

    /// Erst wenn im Zielordner nichts mehr in Arbeit ist, liegt dort jedes Bild so, wie es
    /// zuletzt bearbeitet wurde.
    pub(super) fn export_schreiben(&mut self, bereit: bool) {
        let Some(export) = self.z.export.as_ref().filter(|e| e.wartet) else {
            return;
        };
        self.auftrag(Auftrag::ExportSchreiben {
            auswahl: export.auswahl.clone(),
            fotos: export.fotos.clone(),
            ort: export.ort.clone(),
            bereit,
        });
    }

    pub(super) fn export_laeuft(&mut self, fertig: usize) {
        if let Some(export) = &mut self.z.export {
            export.wartet = false;
            export.fertig = fertig.min(export.fotos.len());
        }
    }

    pub(super) fn export_fertig(
        &mut self,
        bilder: usize,
        fehlend: usize,
        abgebrochen: bool,
        fehler: Option<String>,
    ) {
        if self.z.export.take().is_none() {
            return;
        }
        self.hinweis(match fehler {
            Some(grund) => Hinweis::ExportGescheitert { grund, bilder },
            None => Hinweis::Exportiert {
                bilder,
                fehlend,
                abgebrochen,
            },
        });
    }
}
