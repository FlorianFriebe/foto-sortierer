//! Stand aus dem Bilderrahmen-Swiper (N10).
//!
//! Was hier schon eingestellt oder entschieden ist, gilt weiter. Dazu kommt nur, was fehlt. So darf
//! man auch ein zweites Mal übernehmen, etwa wenn beim ersten Mal ein Laufwerk nicht da war.

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::Lauf;
use crate::auswahl::{Auswahl, AuswahlId};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::einstellungen::Einstellungen;
use crate::uebernahme::{FEHLT, Fund, Uebernahme, Vorgaenger};
use crate::zustand::StartSchritt;

impl Lauf<'_> {
    pub(super) fn befehl_uebernahme(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::VorgaengerUebernehmen => {
                if let Some(karte) = &mut self.z.vorgaenger
                    && std::mem::replace(&mut karte.laeuft, true)
                {
                    return;
                }
                self.aussen(befehl);
            }
            Befehl::VorgaengerAusblenden => {
                let Some(karte) = self.z.vorgaenger.take_if(|k| !k.laeuft) else {
                    return;
                };
                self.z.einstellungen.vorgaenger.fertig = true;
                self.einstellungen();
                let schritt = StartSchritt::VorgaengerAusgeblendet(Box::new(karte));
                self.z.start_verlauf.push(schritt);
                self.hinweis(Hinweis::VorgaengerAusgeblendet);
            }
            _ => {}
        }
    }

    pub(super) fn vorgaenger_gefunden(&mut self, fund: Fund) {
        if !self.z.einstellungen.vorgaenger.fertig && !fund.ist_leer() {
            self.z.vorgaenger = Some(Vorgaenger {
                fund,
                laeuft: false,
            });
        }
    }

    pub(super) fn vorgaenger_zeigen(&mut self, karte: Vorgaenger) {
        self.z.vorgaenger = Some(karte);
        self.z.einstellungen.vorgaenger.fertig = false;
        self.einstellungen();
    }

    pub(super) fn vorgaenger_eintragen(&mut self, alles: Uebernahme) {
        let schon = std::mem::take(&mut self.z.einstellungen.vorgaenger.auswahlen);
        let (mut neue, mut fotos) = (0, 0);
        let mut stelle = 0;
        for auswahl in alles.auswahlen {
            let id = auswahl.id.clone();
            let da = self.z.auswahlen.iter().position(|a| a.id == id);
            match da {
                Some(nr) => {
                    let dazu = nachholen(&mut self.z.auswahlen[nr], auswahl);
                    if dazu == 0 {
                        continue;
                    }
                    fotos += dazu;
                }
                // Jemand hat sie nach dem Übernehmen entfernt.
                None if schon.contains(&id) => continue,
                None => {
                    neue += 1;
                    fotos += entschieden(&auswahl);
                    // Zwischen den eigenen steht sie dort, wo sie nach der Zeit hingehört.
                    let spaeter = |a: &Auswahl| a.geaendert > auswahl.geaendert;
                    while self.z.auswahlen.get(stelle).is_some_and(spaeter) {
                        stelle += 1;
                    }
                    self.z.auswahlen.insert(stelle, auswahl);
                    stelle += 1;
                }
            }
            self.auftrag(Auftrag::StandSofortSichern(id));
        }
        self.uebernommene_ordner_lesen();

        let e = &mut self.z.einstellungen;
        ergaenzen(e, alles.einstellungen);
        let auswahlen = self.z.auswahlen.iter().map(|a| a.id.clone());
        let eigene = |id: &AuswahlId| id.0.starts_with(KENNUNG);
        let auswahlen: BTreeSet<_> = schon.into_iter().chain(auswahlen.filter(eigene)).collect();
        let merker = &mut e.vorgaenger;
        merker.auswahlen = auswahlen;
        merker.uebernommen = true;
        merker.fertig = alles.rest.is_empty();
        merker.rest = alles.rest;
        let rest = !merker.fertig;
        if rest {
            if let Some(karte) = &mut self.z.vorgaenger {
                karte.laeuft = false;
            }
        } else {
            self.z.vorgaenger = None;
        }
        self.einstellungen();
        self.hinweis(Hinweis::Uebernommen {
            auswahlen: neue,
            fotos,
            rest,
        });
    }

    fn uebernommene_ordner_lesen(&mut self) {
        let alle = self.z.auswahlen.iter().flat_map(|a| &a.ordner);
        let fehlende: BTreeSet<_> = alle
            .map(|o| &o.pfad)
            .filter(|p| !self.z.bestand.contains_key(*p))
            .map(PathBuf::from)
            .collect();
        for pfad in fehlende {
            self.auftrag(Auftrag::OrdnerLesen {
                pfad,
                neu_fuer: None,
            });
        }
    }
}

/// So beginnen alle Kennungen übernommener Auswahlen.
const KENNUNG: &str = "vorgaenger-";

fn entschieden(a: &Auswahl) -> usize {
    let mit = a.fotos.values().filter(|f| f.entscheidung.is_some());
    mit.count()
}

/// Trägt nach, was in Ordnern liegt, die beim letzten Mal nicht da waren. Gibt zurück, wie viele
/// Fotos dazukamen. Was hier inzwischen entschieden oder bearbeitet ist, bleibt.
fn nachholen(hier: &mut Auswahl, neu: Auswahl) -> usize {
    let mut dazu = 0;
    for ordner in neu.ordner {
        // Der alte Pfad steht in der Marke. Inzwischen kann das Laufwerk anders heißen.
        let marke = |o: &&mut crate::auswahl::OrdnerWahl| {
            let alt = o.mehr.get(FEHLT).and_then(|w| w.as_str());
            alt.is_some_and(|alt| gleicher_ordner(alt, &ordner.pfad))
        };
        if ordner.mehr.contains_key(FEHLT) {
            continue;
        }
        let Some(da) = hier.ordner.iter_mut().find(marke) else {
            continue;
        };
        da.mehr.remove(FEHLT);
        da.pfad = ordner.pfad;
        let innen = super::start::ohne_laufwerk(&da.pfad);
        for (id, stand) in &neu.fotos {
            let hierin = super::start::foto_id_teile(id)
                .and_then(|(pfad, _)| super::start::relativ_zu(pfad, &innen))
                .is_some_and(|rest| !rest.contains('\\'));
            if hierin && !hier.fotos.contains_key(id) {
                dazu += usize::from(stand.entscheidung.is_some());
                hier.fotos.insert(id.clone(), stand.clone());
            }
        }
    }
    dazu
}

fn gleicher_ordner(a: &str, b: &str) -> bool {
    super::start::ohne_laufwerk(a) == super::start::ohne_laufwerk(b)
}

/// Übernimmt Einstellungen, die hier noch auf der Vorgabe stehen, und hängt an Listen an, was es
/// unter diesem Namen noch nicht gibt.
fn ergaenzen(hier: &mut Einstellungen, neu: Einstellungen) {
    let vorgabe = Einstellungen::default();
    fn setzen<T: PartialEq>(hier: &mut T, vorgabe: &T, neu: T) {
        if *hier == *vorgabe {
            *hier = neu;
        }
    }
    let (a, va, na) = (&mut hier.aussehen, &vorgabe.aussehen, neu.aussehen);
    setzen(&mut a.thema, &va.thema, na.thema);
    setzen(&mut a.schriftgroesse, &va.schriftgroesse, na.schriftgroesse);
    let (b, vb, nb) = (&mut hier.bedienung, &vorgabe.bedienung, neu.bedienung);
    setzen(&mut b.diashow, &vb.diashow, nb.diashow);
    setzen(
        &mut b.schlauer_ausschnitt,
        &vb.schlauer_ausschnitt,
        nb.schlauer_ausschnitt,
    );
    setzen(&mut hier.rand, &vorgabe.rand, neu.rand);

    let vergeben: BTreeSet<String> = hier.tasten.values().flatten().cloned().collect();
    for (aktion, mut tasten) in neu.tasten {
        if hier.tasten.contains_key(&aktion) {
            continue;
        }
        let leer = tasten.is_empty();
        tasten.retain(|t| !vergeben.contains(t));
        // Bleibt davon nichts übrig, gilt weiter die Vorgabe.
        if leer || !tasten.is_empty() {
            hier.tasten.insert(aktion, tasten);
        }
    }
    for rahmen in neu.rahmen {
        let gleich = |r: &crate::auswahl::Rahmen| {
            r.name == rahmen.name || (r.breite, r.hoehe) == (rahmen.breite, rahmen.hoehe)
        };
        if !hier.rahmen.iter().any(gleich) {
            hier.rahmen.push(rahmen);
        }
    }
    for stil in neu.stile {
        if !hier.stile.iter().any(|s| s.name == stil.name) {
            hier.stile.push(stil);
        }
    }
    for vorlage in neu.vorlagen {
        if !hier.vorlagen.iter().any(|v| v.name == vorlage.name) {
            hier.vorlagen.push(vorlage);
        }
    }
}
