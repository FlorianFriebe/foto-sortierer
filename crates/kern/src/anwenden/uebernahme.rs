//! Stand aus dem Bilderrahmen-Swiper (N10).
//!
//! Was hier schon eingestellt oder entschieden ist, gilt weiter. Dazu kommt nur, was fehlt. So darf
//! man auch ein zweites Mal übernehmen, etwa wenn beim ersten Mal ein Laufwerk nicht da war.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::Lauf;
use super::ersetzen::vergleichbar;
use super::start::ohne_laufwerk;
use crate::auswahl::{Auswahl, AuswahlId, FotoId, FotoStand, OrdnerWahl};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::einstellungen::Einstellungen;
use crate::uebernahme::{Fehlt, Fund, Stammt, Uebernahme, Vorgaenger, fehlt_noch, name_in};
use crate::zustand::{FotoInfo, StartSchritt};

type Fotos = BTreeMap<FotoId, FotoStand>;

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

    /// Es ließ sich nichts lesen. Was schon da ist, bleibt, und ein neuer Versuch geht jederzeit.
    pub(super) fn vorgaenger_unlesbar(&mut self, grund: String) {
        if let Some(karte) = &mut self.z.vorgaenger {
            karte.laeuft = false;
            karte.fund = Fund {
                unlesbar: vec![grund.clone()],
                ..Default::default()
            };
        }
        self.hinweis(Hinweis::Fehler(grund));
    }

    pub(super) fn vorgaenger_eintragen(&mut self, alles: Uebernahme) {
        let mut merker = std::mem::take(&mut self.z.einstellungen.vorgaenger);
        // Der Stand einer Auswahl und die Einstellungen werden einzeln gesichert. Fehlt eines
        // davon, kennt das andere den Ordner noch.
        let hier = self.z.auswahlen.iter().flat_map(|a| &a.ordner);
        let hier = hier.filter_map(Stammt::von).map(|s| s.schluessel());
        let schon: BTreeSet<String> = hier.chain(std::mem::take(&mut merker.ordner)).collect();
        merker.ordner.clone_from(&schon);
        merker.auswahlen.extend(eigene(&self.z.auswahlen));

        let (mut neue, mut fotos) = (0, 0);
        for mut auswahl in alles.auswahlen {
            let mut dazu = Vec::new();
            for ordner in std::mem::take(&mut auswahl.ordner) {
                let stammt = stammt(&ordner);
                let schluessel = stammt.schluessel();
                if schon.contains(&schluessel) {
                    fotos += self.vorgaenger_nachholen(&auswahl, &ordner, &stammt);
                } else {
                    merker.ordner.insert(schluessel);
                    dazu.push(ordner);
                }
            }
            if dazu.is_empty() {
                continue;
            }
            nur_aus(&mut auswahl, &dazu);
            fotos += entschieden(&auswahl);
            let da = self.z.auswahlen.iter().position(|a| a.id == auswahl.id);
            if let Some(nr) = da {
                anhaengen(&mut self.z.auswahlen[nr], dazu, auswahl.fotos);
                self.vorgaenger_sichern(nr, true);
                continue;
            }
            auswahl.ordner = dazu;
            // Eine entfernte Auswahl könnte über „Rückgängig“ wiederkommen.
            auswahl.id = freie_kennung(auswahl.id, &merker.auswahlen);
            merker.auswahlen.insert(auswahl.id.clone());
            neue += 1;
            // Zwischen den eigenen steht sie dort, wo sie nach der Zeit hingehört.
            let spaeter = |a: &Auswahl| a.geaendert >= auswahl.geaendert;
            let stelle = self.z.auswahlen.iter().take_while(|a| spaeter(a)).count();
            self.z.auswahlen.insert(stelle, auswahl);
            self.vorgaenger_sichern(stelle, false);
        }
        self.uebernommene_ordner_lesen();

        // Was hier inzwischen gelöscht oder umbenannt ist, käme sonst jedes Mal wieder.
        if !merker.einstellungen {
            ergaenzen(&mut self.z.einstellungen, alles.einstellungen);
            merker.einstellungen = alles.einstellungen_ganz;
        }
        merker.uebernommen = true;
        merker.rest = fehlt_noch(&self.z.auswahlen);
        merker.rest.extend(alles.rest);
        merker.fertig = merker.rest.is_empty();
        let rest = !merker.fertig;
        self.z.einstellungen.vorgaenger = merker;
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

    /// Trägt nach, was beim letzten Mal in diesem Ordner fehlte. Gibt zurück, wie viele Fotos
    /// dazukamen. Ist der Ordner hier in keiner Auswahl mehr, hat ihn jemand entfernt.
    fn vorgaenger_nachholen(&mut self, neu: &Auswahl, ordner: &OrdnerWahl, s: &Stammt) -> usize {
        let hat = |a: &Auswahl| a.ordner.iter().any(|o| dieselben(o, s));
        let gleiche = |a: &&Auswahl| a.id == neu.id && hat(a);
        // Steht der Ordner dort inzwischen in einer anderen Auswahl, bleibt er hier, wo er ist.
        let genau = self.z.auswahlen.iter().any(|a| gleiche(&a));
        let mut fotos = 0;
        for nr in 0..self.z.auswahlen.len() {
            let a = &mut self.z.auswahlen[nr];
            if genau && a.id != neu.id {
                continue;
            }
            let Some(da) = a.ordner.iter().position(|o| dieselben(o, s)) else {
                continue;
            };
            let vorher = a.ordner[da].clone();
            let dazu = nachholen(a, da, &neu.fotos, ordner, s, &self.z.bestand);
            fotos += dazu;
            if dazu > 0 || self.z.auswahlen[nr].ordner[da] != vorher {
                self.vorgaenger_sichern(nr, dazu > 0);
            }
        }
        fotos
    }

    fn vorgaenger_sichern(&mut self, nr: usize, bilder: bool) {
        let a = &self.z.auswahlen[nr];
        let (id, ort) = (a.id.clone(), !a.ablage.ort.is_empty());
        self.auftrag(Auftrag::StandSofortSichern(id.clone()));
        if bilder && ort {
            self.auftrag(Auftrag::Abgleichen(id));
        }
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

fn eigene(auswahlen: &[Auswahl]) -> impl Iterator<Item = AuswahlId> {
    let ids = auswahlen.iter().map(|a| &a.id);
    ids.filter(|id| id.0.starts_with(KENNUNG)).cloned()
}

fn freie_kennung(id: AuswahlId, vergeben: &BTreeSet<AuswahlId>) -> AuswahlId {
    let mut frei = id.clone();
    let mut nr = 2;
    while vergeben.contains(&frei) {
        frei = AuswahlId(format!("{}-{nr}", id.0));
        nr += 1;
    }
    frei
}

/// Woher der Ordner kommt.
fn stammt(ordner: &OrdnerWahl) -> Stammt {
    Stammt::von(ordner).unwrap_or_else(|| Stammt {
        ordner: ordner.pfad.clone(),
        ..Default::default()
    })
}

fn dieselben(ordner: &OrdnerWahl, s: &Stammt) -> bool {
    stammt(ordner).schluessel() == s.schluessel()
}

/// Lässt nur Fotos aus diesen Ordnern übrig. Die anderen gibt es hier schon.
fn nur_aus(a: &mut Auswahl, ordner: &[OrdnerWahl]) {
    let hierin = |foto: &FotoId| ordner.iter().any(|o| name_in(foto, &o.pfad).is_some());
    a.fotos.retain(|foto, _| hierin(foto));
    a.aktuell.take_if(|foto| !hierin(foto));
    a.verlauf.retain_mut(|schritt| {
        let mut alle = true;
        schritt.kennungen(&mut |foto| alle &= hierin(foto));
        alle
    });
}

/// Hängt Ordner an, die dort erst nach dem ersten Übernehmen dazukamen.
fn anhaengen(hier: &mut Auswahl, ordner: Vec<OrdnerWahl>, fotos: Fotos) {
    for neu in ordner {
        let gleich = |o: &&mut OrdnerWahl| vergleichbar(&o.pfad) == vergleichbar(&neu.pfad);
        match hier.ordner.iter_mut().find(gleich) {
            // Inzwischen hier selbst dazugenommen
            Some(da) => stammt(&neu).merken(da),
            None => hier.ordner.push(neu),
        }
    }
    for (foto, stand) in fotos {
        hier.fotos.entry(foto).or_insert(stand);
    }
}

/// Ergänzt in einem Ordner die Fotos, die beim letzten Mal fehlten. Was hier inzwischen entschieden,
/// bearbeitet oder wieder auf offen gestellt ist, bleibt, und ein selbst gewählter Ordner auch.
fn nachholen(
    hier: &mut Auswahl,
    nr: usize,
    fotos: &Fotos,
    ordner: &OrdnerWahl,
    jetzt: &Stammt,
    bestand: &BTreeMap<String, Vec<FotoInfo>>,
) -> usize {
    let da = &mut hier.ordner[nr];
    let mut alt = stammt(da);
    if alt.fehlt == Fehlt::Nichts {
        return 0;
    }
    if jetzt.fehlt.alles() {
        if alt.fehlt.alles() {
            alt.fehlt = jetzt.fehlt.clone();
            alt.merken(da);
        }
        return 0;
    }
    let vorhanden = match bestand.get(&da.pfad) {
        Some(vorhanden) => Some(vorhanden.iter().map(|f| &f.id).collect::<BTreeSet<_>>()),
        // Ob die Fotos auch dort liegen, zeigt sich erst, wenn er gelesen ist.
        None if alt.ersetzt => return 0,
        None => {
            da.pfad.clone_from(&ordner.pfad);
            None
        }
    };
    let (von, nach) = (ohne_laufwerk(&ordner.pfad), ohne_laufwerk(&da.pfad));
    let (mut weg, mut unlesbar) = match &jetzt.fehlt {
        Fehlt::Fotos { weg, unlesbar } => (weg.clone(), unlesbar.clone()),
        _ => Default::default(),
    };
    weg.retain(|name| alt.fehlt.auch(name));
    unlesbar.retain(|name| alt.fehlt.auch(name));
    let mut dazu = 0;
    for (id, stand) in fotos {
        let Some(name) = name_in(id, &ordner.pfad).filter(|name| alt.fehlt.auch(name)) else {
            continue;
        };
        let Some(id) = id.umgezogen(&von, &nach) else {
            continue;
        };
        if hier.fotos.contains_key(&id) {
            continue;
        }
        if alt.ersetzt && vorhanden.as_ref().is_some_and(|v| !v.contains(&id)) {
            weg.insert(name.to_owned());
            continue;
        }
        dazu += usize::from(stand.entscheidung.is_some());
        hier.fotos.insert(id, stand.clone());
    }
    alt.fehlt = Fehlt::fotos(weg, unlesbar);
    alt.merken(&mut hier.ordner[nr]);
    dazu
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
