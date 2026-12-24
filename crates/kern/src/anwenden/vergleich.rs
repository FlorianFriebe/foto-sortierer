//! Ähnliche Fotos vergleichen.

use std::collections::BTreeSet;

use super::{Lauf, blaettern};
use crate::auswahl::Entscheidung;
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::verlauf::{Schritt, setzen};
use crate::zustand::{Ansicht, Dabei, Vergleich};

/// So viele Fotos liegen höchstens nebeneinander.
const HOECHSTENS: usize = 12;

impl Lauf<'_> {
    pub(super) fn befehl_vergleich(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::VergleichOeffnen => self.vergleich_oeffnen(),
            Befehl::VergleichWaehlen(foto) => {
                if let Some(v) = &mut self.z.vergleich
                    && v.fotos.contains(&foto)
                    && !v.gewaehlt.remove(&foto)
                {
                    v.gewaehlt.insert(foto);
                }
            }
            Befehl::VergleichGross(foto) => {
                if let Some(v) = &mut self.z.vergleich {
                    v.gross = foto.filter(|f| v.fotos.contains(f));
                }
            }
            Befehl::VergleichBlaettern(schritt) => {
                if let Some(v) = &mut self.z.vergleich
                    && v.gross.is_some()
                {
                    v.gross = blaettern(&v.fotos, v.gross.as_ref(), schritt);
                }
            }
            Befehl::VergleichFertig => self.vergleich_fertig(),
            _ => {}
        }
    }

    pub(super) fn vergleich_oeffnen(&mut self) {
        if self.z.ansicht != Ansicht::Aussuchen {
            return;
        }
        let (Some(foto), Some(a)) = (self.aktuell(), self.z.aktiv()) else {
            return;
        };
        let mut fotos: Vec<_> = self
            .z
            .aehnliche(a, &foto)
            .into_iter()
            .filter(|f| a.entscheidung(f).is_none())
            .collect();
        if fotos.len() < 2 {
            return self.hinweis(Hinweis::KeineAehnlichen);
        }
        if fotos.len() > HOECHSTENS {
            // Der Teil, in dem das aktuelle Foto liegt. Der Rest bleibt offen und kommt danach dran.
            let hier = fotos.iter().position(|f| *f == foto).unwrap_or(0);
            let ab = (hier / HOECHSTENS * HOECHSTENS).min(fotos.len() - HOECHSTENS);
            fotos = fotos.drain(ab..ab + HOECHSTENS).collect();
        }
        for foto in &fotos {
            self.auftrag(Auftrag::Laden(foto.clone()));
        }
        self.z.werkzeug = None;
        self.z.vollansicht = false;
        self.z.vergleich = Some(Vergleich {
            fotos,
            gewaehlt: BTreeSet::new(),
            gross: None,
        });
    }

    pub(super) fn vergleich_fertig(&mut self) {
        let Some(mut v) = self.z.vergleich.take_if(|v| !v.gewaehlt.is_empty()) else {
            return;
        };
        // Während des Vergleichs kann sich gezeigt haben, dass ein Foto nicht zur Auswahl gehört.
        v.fotos.retain(|f| self.dabei(f) != Dabei::Nein);
        v.gewaehlt.retain(|f| v.fotos.contains(f));
        if v.gewaehlt.is_empty() {
            return self.foto_pruefen();
        }
        if let Some(grund) = v.gewaehlt.iter().find_map(|f| self.kein_ja(f)) {
            // Die Gruppe bleibt offen, bis das feststeht oder jemand anders wählt.
            v.gross.take_if(|f| !v.fotos.contains(f));
            self.z.vergleich = Some(v);
            return self.hinweis(grund);
        }
        let vorher = self.ja_zahl();
        for foto in &v.gewaehlt {
            self.vorschlag_festhalten(foto);
        }
        self.auswahl_und_bilder(|a| {
            let phase = a.phase;
            let gruppe = v
                .fotos
                .iter()
                .map(|foto| {
                    let entscheidung = if v.gewaehlt.contains(foto) {
                        Entscheidung::Ja
                    } else {
                        Entscheidung::Nein
                    };
                    let vorher = setzen(a, foto, Some(entscheidung), false);
                    Schritt::Entschieden { vorher, phase }
                })
                .collect();
            a.verlauf.push(Schritt::Gruppe(gruppe));
        });
        self.ziel_pruefen(vorher);
        if let Some(letztes) = v.fotos.last() {
            self.weiter(letztes);
        }
    }
}
