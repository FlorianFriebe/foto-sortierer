//! Fertige Bilder ansehen.

use std::collections::HashSet;
use std::path::PathBuf;

use super::{Lauf, blaettern};
use crate::auswahl::{AuswahlId, Entscheidung, FotoId};
use crate::befehl::{Auftrag, Befehl, Hinweis, Welche};
use crate::einstellungen::{DiaBilder, DiaReihenfolge};
use crate::verlauf::{Schritt, setzen};
use crate::zustand::{Ansicht, Export, Filter, Nachbearbeitung, zufall};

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
            Befehl::GrossZeigen(foto) => self.gross_zeigen(foto),
            Befehl::GrossBlaettern(schritt) => {
                let fotos = self.zum_blaettern();
                if self.z.ansehen.gross.is_some()
                    && let Some(foto) = blaettern(&fotos, self.z.ansehen.gross.as_ref(), schritt)
                {
                    self.auftrag(Auftrag::Laden(foto.clone()));
                    self.z.ansehen.gross = Some(foto);
                }
            }
            Befehl::Nachbearbeiten(foto, werkzeug) => {
                if self.zum_blaettern().contains(&foto) && self.z.foto(&foto).is_some() {
                    let gross = self.z.ansehen.gross.take();
                    self.diashow_beenden();
                    self.z.vollansicht = gross.is_some();
                    self.z.nachbearbeitung = Some(Nachbearbeitung {
                        foto: foto.clone(),
                        vorher: self.z.aktuell().cloned(),
                        aus_gross: gross.as_ref() == Some(&foto),
                    });
                    self.z.ansicht = Ansicht::Aussuchen;
                    self.zeigen(Some(foto));
                    self.z.werkzeug = Some(werkzeug);
                }
            }
            Befehl::BildEntfernen(foto) => self.bilder_entfernen(vec![foto]),
            Befehl::BilderEntfernen(welche) => {
                let fotos = self.gemeinte(welche);
                self.bilder_entfernen(fotos);
            }
            Befehl::Exportieren(welche) => {
                let fotos = self.gemeinte(welche);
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
            Befehl::Diashow(true) => self.diashow_beginnen(),
            Befehl::Diashow(false) => {
                self.z.ansehen.gross = None;
                self.diashow_beenden();
            }
            Befehl::DiashowAnhalten(an) => {
                self.z.ansehen.angehalten = an && self.z.ansehen.diashow;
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

    /// Auch ein Bild, das der Filter nicht zeigt: Vielleicht liegt es erst seit eben hochkant.
    pub(super) fn gross_zeigen(&mut self, foto: FotoId) {
        let ja = self.z.aktiv().and_then(|a| a.entscheidung(&foto)) == Some(Entscheidung::Ja);
        if ja && self.z.foto(&foto).is_some() {
            self.auftrag(Auftrag::Laden(foto.clone()));
            self.z.ansehen.gross = Some(foto);
        }
    }

    /// Das große Bild gehört immer dazu, auch wenn der Filter es nach dem Drehen nicht mehr zeigt.
    fn zum_blaettern(&self) -> Vec<FotoId> {
        let ansehen = &self.z.ansehen;
        let Some(a) = self.z.aktiv() else {
            return Vec::new();
        };
        if ansehen.diashow {
            // Ein Laufwerk kann mittendrin fehlen. Auch dann geht es von diesem Bild aus weiter.
            let da = self.z.fotos(a).into_iter().map(|f| &f.id);
            let da: HashSet<_> = da.chain(&ansehen.gross).collect();
            let fotos = ansehen.reihe.iter().filter(|f| da.contains(f));
            return fotos.cloned().collect();
        }
        let mut fotos = self.z.gezeigte(a);
        if let Some(gross) = &ansehen.gross
            && !fotos.contains(gross)
        {
            let alle = self.z.fertige(a, Filter::Alle);
            let davor = alle.iter().take_while(|f| f.id != *gross);
            let gezeigt: HashSet<_> = fotos.iter().collect();
            let stelle = davor.filter(|f| gezeigt.contains(&f.id)).count();
            fotos.insert(stelle, gross.clone());
        }
        fotos
    }

    fn diashow_beginnen(&mut self) {
        let dia = self.z.einstellungen.bedienung.diashow.clone();
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let ansehen = &self.z.ansehen;
        let markierte = self.gemeinte(if ansehen.markiert.is_empty() {
            Welche::Alle
        } else {
            Welche::Markierte
        });
        let filter = match dia.bilder {
            _ if markierte.iter().any(|f| ansehen.markiert.contains(f)) => Filter::Alle,
            DiaBilder::Alle => Filter::Alle,
            DiaBilder::Quer => Filter::Quer,
            DiaBilder::Hochkant => Filter::Hochkant,
        };
        let dabei: HashSet<_> = markierte.iter().chain(&ansehen.gross).collect();
        let mut fotos = self.z.fertige(a, filter);
        fotos.retain(|f| dabei.contains(&f.id));
        fotos.sort_by_key(|f| f.zeit);
        let mut reihe: Vec<_> = fotos.into_iter().map(|f| f.id.clone()).collect();
        if dia.reihenfolge == DiaReihenfolge::Zufall {
            mischen(&mut reihe, zufall());
        }
        let hier = ansehen.gross.as_ref().filter(|g| reihe.contains(g));
        let Some(erstes) = hier.or(reihe.first()).cloned() else {
            return self.hinweis(Hinweis::DiashowLeer);
        };
        self.auftrag(Auftrag::Laden(erstes.clone()));
        let vollbild_an = dia.vollbild && !self.z.vollbild;
        let ansehen = &mut self.z.ansehen;
        ansehen.gross = Some(erstes);
        ansehen.diashow = true;
        ansehen.angehalten = false;
        ansehen.reihe = reihe;
        ansehen.vollbild_an = vollbild_an;
        if vollbild_an {
            self.vollbild(true);
        }
    }

    /// Das große Bild bleibt, wie es ist.
    pub(super) fn diashow_beenden(&mut self) {
        let ansehen = &mut self.z.ansehen;
        ansehen.diashow = false;
        ansehen.angehalten = false;
        ansehen.reihe.clear();
        if std::mem::take(&mut ansehen.vollbild_an) {
            self.vollbild(false);
        }
    }

    fn vollbild(&mut self, an: bool) {
        self.z.vollbild = an;
        self.auftrag(Auftrag::Vollbild(an));
    }

    pub(super) fn gezeigte(&self) -> Vec<FotoId> {
        self.z.aktiv().map_or(Vec::new(), |a| self.z.gezeigte(a))
    }

    /// Leer, wenn der Knopf etwas anderes sagte, als inzwischen gilt. Eine Markierung, die es nicht
    /// mehr gibt, wird nie zu „alle“.
    fn gemeinte(&self, welche: Welche) -> Vec<FotoId> {
        let mut fotos = self.gezeigte();
        let markiert = &self.z.ansehen.markiert;
        match welche {
            Welche::Markierte => fotos.retain(|f| markiert.contains(f)),
            Welche::Alle if markiert.is_empty() => {}
            Welche::Alle => fotos.clear(),
        }
        fotos
    }

    /// Läuft nach jedem Befehl: Markiert ist nur, was auch zu sehen ist. Ein Bild kann durch
    /// Drehen, Beheben oder Neueinlesen aus der Anzeige fallen.
    pub(super) fn markierung_nachfuehren(&mut self) {
        let ansehen = &self.z.ansehen;
        if ansehen.markiert.is_empty() && ansehen.anker.is_none() {
            return;
        }
        let gezeigte: HashSet<_> = self.gezeigte().into_iter().collect();
        let ansehen = &mut self.z.ansehen;
        ansehen.markiert.retain(|f| gezeigte.contains(f));
        ansehen.anker.take_if(|f| !gezeigte.contains(f));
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
        self.z.angewaehlt.take_if(|f| fotos.contains(f));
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

fn mischen(fotos: &mut [FotoId], keim: u64) {
    let mut zahl = keim | 1;
    for i in (1..fotos.len()).rev() {
        zahl ^= zahl << 13;
        zahl ^= zahl >> 7;
        zahl ^= zahl << 17;
        fotos.swap(i, (zahl % (i as u64 + 1)) as usize);
    }
}
