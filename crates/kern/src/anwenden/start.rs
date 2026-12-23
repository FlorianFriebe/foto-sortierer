//! Startseite: anlegen, weitermachen, umbenennen, rückgängig, fehlende Ordner ersetzen.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use super::Lauf;
use super::ordner::sortieren;
use crate::auswahl::{Auswahl, AuswahlId, Entscheidung, FotoId, FotoStand, OrdnerWahl};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::verlauf::{Schritt, Vorher};
use crate::zustand::{Ansicht, FotoInfo, StartSchritt};

impl Lauf<'_> {
    pub(super) fn befehl_start(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::NeueAuswahl => self.neue_auswahl(),
            Befehl::Startseite => self.startseite(),
            Befehl::Weitermachen(id) => self.weitermachen(id),
            Befehl::Umbenennen(id, name) => self.umbenennen(&id, &name),
            Befehl::AuswahlEntfernen(id) => self.auswahl_entfernen(id),
            Befehl::OrdnerErsetzenSuchen { auswahl, alt } => {
                if self.hat_ordner(&auswahl, &alt) {
                    self.auftrag(Auftrag::OrdnerErsetzenSuchen { auswahl, alt });
                }
            }
            Befehl::OrdnerErsetzen { auswahl, alt, neu } => {
                let Some(auswahl_nr) = self.z.auswahlen.iter().position(|a| a.id == auswahl) else {
                    return;
                };
                let Some(ordner_nr) = self.z.auswahlen[auswahl_nr]
                    .ordner
                    .iter()
                    .position(|o| o.pfad == alt)
                else {
                    return;
                };
                let pfad = neu.to_string_lossy().into_owned();
                let pfad_norm = pfad_vergleichbar(&pfad);
                if self.z.auswahlen[auswahl_nr]
                    .ordner
                    .iter()
                    .enumerate()
                    .any(|(i, o)| i != ordner_nr && pfad_vergleichbar(&o.pfad) == pfad_norm)
                {
                    let name = OrdnerWahl::neu(pfad.as_str()).name().to_owned();
                    return self.hinweis(Hinweis::OrdnerSchonDa(name));
                }
                if let Some(fotos) = self
                    .z
                    .bestand
                    .iter()
                    .find(|(k, _)| pfad_vergleichbar(k) == pfad_norm)
                    .map(|(_, f)| f.clone())
                {
                    self.ordner_ersetzen(auswahl, alt, pfad, fotos);
                } else {
                    self.auftrag(Auftrag::OrdnerErsetzenLesen {
                        pfad: neu,
                        auswahl,
                        alt,
                    });
                }
            }
            _ => {}
        }
    }

    fn hat_ordner(&self, auswahl: &AuswahlId, pfad: &str) -> bool {
        self.z
            .auswahlen
            .iter()
            .any(|a| a.id == *auswahl && a.ordner.iter().any(|o| o.pfad == pfad))
    }

    pub(super) fn neue_auswahl(&mut self) {
        let uhr = self.z.jetzt.uhr;
        let grund = uhr.format("%Y%m%d-%H%M%S").to_string();
        let mut id = AuswahlId(grund.clone());
        let mut nr = 2;
        while self.z.auswahlen.iter().any(|a| a.id == id) {
            id = AuswahlId(format!("{grund}-{nr}"));
            nr += 1;
        }
        let mut neu = Auswahl::neu(id, uhr);
        if self.z.einstellungen.wie_zuletzt
            && let Some(letzte) = self.z.auswahlen.first()
        {
            neu.uebernehmen(letzte.vorgaben());
        }
        if neu.ablage.ort.is_empty() {
            neu.ablage.ort = self.z.einstellungen.zielordner.clone();
        }
        self.z.entwurf = Some(neu);
        self.z.ansicht = Ansicht::Ordner;
    }

    pub(super) fn startseite(&mut self) {
        if self.z.entwurf.take().is_none()
            && let Some((id, name)) = self.z.aktiv().map(|a| (a.id.clone(), a.name.clone()))
        {
            // auch die Lücken in den Nummern schließen, siehe Entscheidung 0008
            self.auswahl_und_bilder(|_| {});
            self.nach_vorn();
            self.auftrag(Auftrag::StandSofortSichern(id));
            self.hinweis(Hinweis::Pausiert(name));
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Start;
    }

    pub(super) fn weitermachen(&mut self, id: AuswahlId) {
        if !self.z.auswahlen.iter().any(|a| a.id == id) {
            return;
        }
        self.z.entwurf = None;
        self.z.offen = Some(id);
        self.z.ansehen.mit_hinweis.clear();
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.fehlende_ordner_lesen();
        self.foto_pruefen();
    }

    pub(super) fn fehlende_ordner_lesen(&mut self) {
        let fehlende: Vec<_> = self
            .z
            .aktiv()
            .into_iter()
            .flat_map(|a| &a.ordner)
            .filter(|o| !self.z.bestand.contains_key(&o.pfad))
            .map(|o| PathBuf::from(&o.pfad))
            .collect();
        for pfad in fehlende {
            self.auftrag(Auftrag::OrdnerLesen {
                pfad,
                neu_fuer: None,
            });
        }
    }

    pub(super) fn umbenennen(&mut self, id: &AuswahlId, name: &str) {
        let name = name.trim();
        let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == *id) else {
            return;
        };
        if name.is_empty() || a.name == name {
            return;
        }
        let vorher = std::mem::replace(&mut a.name, name.to_owned());
        self.z.start_verlauf.push(StartSchritt::Umbenannt {
            id: id.clone(),
            vorher,
        });
        self.auftrag(Auftrag::StandSichern(id.clone()));
        self.hinweis(Hinweis::Umbenannt(name.to_owned()));
    }

    pub(super) fn auswahl_entfernen(&mut self, id: AuswahlId) {
        let Some(stelle) = self.z.auswahlen.iter().position(|a| a.id == id) else {
            return;
        };
        let auswahl = self.z.auswahlen.remove(stelle);
        let name = auswahl.name.clone();
        let war_offen = self.z.offen.as_ref() == Some(&id);
        if war_offen {
            self.z.offen = None;
            self.z.ansicht = Ansicht::Start;
        }
        self.z.start_verlauf.push(StartSchritt::Entfernt {
            stelle,
            auswahl: Box::new(auswahl),
            war_offen,
        });
        self.auftrag(Auftrag::StandAblegen(id));
        self.hinweis(Hinweis::AuswahlEntfernt(name));
    }

    pub(super) fn start_rueckgaengig(&mut self) {
        let Some(schritt) = self.z.start_verlauf.pop() else {
            return self.hinweis(Hinweis::NichtsRueckgaengig);
        };
        match schritt {
            StartSchritt::Umbenannt { id, vorher } => {
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == id) {
                    a.name = vorher;
                    self.auftrag(Auftrag::StandSichern(id));
                }
            }
            StartSchritt::Entfernt {
                stelle,
                auswahl,
                war_offen,
            } => {
                let id = auswahl.id.clone();
                let ort = stelle.min(self.z.auswahlen.len());
                self.z.auswahlen.insert(ort, *auswahl);
                if war_offen && self.z.offen.is_none() {
                    self.z.offen = Some(id.clone());
                }
                self.auftrag(Auftrag::StandSichern(id));
                self.hinweis(Hinweis::WiederDa(1));
            }
            StartSchritt::OrdnerErsetzt {
                id,
                vorher,
                alt,
                alt_fehler,
                neu,
                neu_vorher_da,
            } => {
                let mut abgleichen = false;
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == id) {
                    abgleichen = vorher
                        .fotos
                        .values()
                        .any(|f| f.datei.is_some() || f.entscheidung == Some(Entscheidung::Ja));
                    *a = *vorher;
                    self.auftrag(Auftrag::StandSichern(id.clone()));
                }
                if let Some(fehler) = alt_fehler {
                    self.z.nicht_erreichbar.insert(alt, fehler);
                }
                if !neu_vorher_da
                    && !self
                        .z
                        .auswahlen
                        .iter()
                        .any(|a| a.ordner.iter().any(|o| o.pfad == neu))
                {
                    self.z.bestand.remove(&neu);
                }
                if abgleichen {
                    self.auftrag(Auftrag::Abgleichen(id));
                }
            }
        }
    }

    /// Ersetzt einen fehlenden Quellordner durch `ordner`, wenn passende Fotos gefunden werden.
    /// Entscheidungen, Bearbeitungen, `aktuell` und `verlauf` werden auf die neuen Kennungen umgestellt.
    pub(super) fn ordner_ersetzen(
        &mut self,
        auswahl_id: AuswahlId,
        alt: String,
        ordner: String,
        mut fotos: Vec<FotoInfo>,
    ) {
        let name = OrdnerWahl::neu(ordner.as_str()).name().to_owned();
        let Some(auswahl_nr) = self.z.auswahlen.iter().position(|a| a.id == auswahl_id) else {
            return;
        };
        let Some(ordner_nr) = self.z.auswahlen[auswahl_nr]
            .ordner
            .iter()
            .position(|o| o.pfad == alt)
        else {
            return;
        };
        let ordner_vergleich = pfad_vergleichbar(&ordner);
        if self.z.auswahlen[auswahl_nr]
            .ordner
            .iter()
            .enumerate()
            .any(|(i, o)| i != ordner_nr && pfad_vergleichbar(&o.pfad) == ordner_vergleich)
        {
            return self.hinweis(Hinweis::OrdnerSchonDa(name));
        }
        if fotos.is_empty() {
            return self.hinweis(Hinweis::OrdnerOhneFotos(name));
        }

        let alt_norm = ohne_laufwerk(&alt);
        let neu_norm = ohne_laufwerk(&ordner);
        let auswahl = &self.z.auswahlen[auswahl_nr];
        let andere_ordner: Vec<String> = auswahl
            .ordner
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != ordner_nr)
            .map(|(_, o)| ohne_laufwerk(&o.pfad))
            .collect();
        let belegt = belegte_fotos(auswahl, &self.z.bestand, ordner_nr);
        let entschiedene_alt = entschiedene_fotos(auswahl, &alt_norm, &andere_ordner);
        let alle_alt = bekannte_fotos(auswahl, &alt_norm, &andere_ordner);
        let umzug = zuordnen(
            &alle_alt,
            &alt_norm,
            &fotos,
            &neu_norm,
            &belegt,
            &andere_ordner,
        );
        let fehlend = if !entschiedene_alt.is_empty() {
            let gefunden = entschiedene_alt
                .iter()
                .filter(|id| umzug.contains_key(*id))
                .count();
            if gefunden == 0 {
                return self.hinweis(Hinweis::OrdnerPasstNicht(name));
            }
            entschiedene_alt.len() - gefunden
        } else {
            if !alle_alt.is_empty() && umzug.is_empty() {
                return self.hinweis(Hinweis::OrdnerPasstNicht(name));
            }
            0
        };

        let vorher = Box::new(self.z.auswahlen[auswahl_nr].clone());
        let alt_fehler = self.z.nicht_erreichbar.get(&alt).cloned();
        let neu_vorher_da = self.z.bestand.contains_key(&ordner);

        let anzahl = fotos.len();
        sortieren(&mut fotos);
        self.z.nicht_erreichbar.remove(&ordner);
        self.z.bestand.insert(ordner.clone(), fotos);
        self.auftrag(Auftrag::Auswerten(ordner.clone()));

        let auswahl = &mut self.z.auswahlen[auswahl_nr];
        auswahl.ordner[ordner_nr].pfad = ordner.clone();
        auswahl.geaendert = self.z.jetzt.uhr;
        umstellen(auswahl, &alt, &ordner, &umzug);
        if !self
            .z
            .auswahlen
            .iter()
            .any(|a| a.ordner.iter().any(|o| o.pfad == alt))
        {
            self.z.nicht_erreichbar.remove(&alt);
        }
        self.z.start_verlauf.push(StartSchritt::OrdnerErsetzt {
            id: auswahl_id.clone(),
            vorher,
            alt,
            alt_fehler,
            neu: ordner,
            neu_vorher_da,
        });
        self.auftrag(Auftrag::StandSichern(auswahl_id));
        self.hinweis(Hinweis::OrdnerErsetzt {
            name,
            fotos: anzahl,
            fehlend,
        });
    }
}

/// Normalisiert einen Ordnerpfad zum Vergleich (Groß/klein, Schrägstriche, Schlussstrich).
pub(super) fn pfad_vergleichbar(pfad: &str) -> String {
    pfad.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// Normalisiert einen Ordnerpfad wie [`FotoId::neu`], ohne Laufwerksbuchstaben und Schlussstrich.
pub(super) fn ohne_laufwerk(pfad: &str) -> String {
    let ohne = match pfad.as_bytes() {
        [b, b':', ..] if b.is_ascii_alphabetic() => &pfad[2..],
        _ => pfad,
    };
    pfad_vergleichbar(ohne)
}

/// Zerlegt eine `FotoId` in den normalisierten Pfadteil und den Abdruck `groesse|geaendert`.
pub(super) fn foto_id_teile(id: &FotoId) -> Option<(&str, &str)> {
    let text = id.als_text();
    let (vor, _) = text.rsplit_once('|')?;
    let (pfad, _) = vor.rsplit_once('|')?;
    Some((pfad, &text[pfad.len() + 1..]))
}

pub(super) fn relativ_zu<'a>(foto_pfad: &'a str, ordner_norm: &str) -> Option<&'a str> {
    foto_pfad.strip_prefix(ordner_norm)?.strip_prefix('\\')
}

fn hat_stand(stand: &FotoStand) -> bool {
    stand.entscheidung.is_some()
        || stand.bearbeitung.is_some()
        || stand.zugeschnitten
        || stand.bleibt
        || stand.datei.is_some()
}

fn in_einem_ordner(id: &FotoId, ordner: &[String]) -> bool {
    foto_id_teile(id).is_some_and(|(pfad, _)| ordner.iter().any(|o| relativ_zu(pfad, o).is_some()))
}

/// Alle `FotoId`s, die in dieser Auswahl schon belegt sind (Stand, Verlauf, aktuell oder
/// eingelesener Bestand eines anderen Ordners). Auf sie darf kein umgezogenes Foto geschrieben werden.
fn belegte_fotos(
    auswahl: &Auswahl,
    bestand: &std::collections::BTreeMap<String, Vec<FotoInfo>>,
    ordner_nr: usize,
) -> BTreeSet<FotoId> {
    let mut ids = BTreeSet::new();
    for id in auswahl.fotos.keys() {
        ids.insert(id.clone());
    }
    if let Some(id) = &auswahl.aktuell {
        ids.insert(id.clone());
    }
    for schritt in &auswahl.verlauf {
        schritt_fotos(schritt, &mut |id| {
            ids.insert(id.clone());
        });
    }
    for (i, o) in auswahl.ordner.iter().enumerate() {
        if i != ordner_nr
            && let Some(fotos) = bestand.get(&o.pfad)
        {
            for f in fotos {
                ids.insert(f.id.clone());
            }
        }
    }
    ids
}

/// Entschiedene oder bearbeitete Fotos der Auswahl im alten Ordner (ohne andere Quellen).
fn entschiedene_fotos(
    auswahl: &Auswahl,
    alt_norm: &str,
    andere_ordner: &[String],
) -> BTreeSet<FotoId> {
    auswahl
        .fotos
        .iter()
        .filter(|(_, stand)| hat_stand(stand))
        .filter(|(id, _)| {
            foto_id_teile(id).is_some_and(|(pfad, _)| relativ_zu(pfad, alt_norm).is_some())
                && !in_einem_ordner(id, andere_ordner)
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// Alle in der Auswahl gespeicherten `FotoId`s, die unter `alt_norm` liegen (ohne andere Quellen).
fn bekannte_fotos(auswahl: &Auswahl, alt_norm: &str, andere_ordner: &[String]) -> BTreeSet<FotoId> {
    let mut ids = BTreeSet::new();
    let mut merken = |id: &FotoId| {
        if let Some((pfad, _)) = foto_id_teile(id)
            && relativ_zu(pfad, alt_norm).is_some()
            && !in_einem_ordner(id, andere_ordner)
        {
            ids.insert(id.clone());
        }
    };
    for id in auswahl.fotos.keys() {
        merken(id);
    }
    if let Some(id) = &auswahl.aktuell {
        merken(id);
    }
    for schritt in &auswahl.verlauf {
        schritt_fotos(schritt, &mut merken);
    }
    ids
}

fn schritt_fotos(schritt: &Schritt, merken: &mut impl FnMut(&FotoId)) {
    match schritt {
        Schritt::Entschieden { vorher, .. } => merken(&vorher.foto),
        Schritt::Gruppe(schritte) => {
            for s in schritte {
                schritt_fotos(s, merken);
            }
        }
        Schritt::Entfernt { vorher } | Schritt::OrdnerZurueck { vorher, .. } => {
            for v in vorher {
                merken(&v.foto);
            }
        }
        Schritt::Uebertragen { vorher } => {
            for (id, _) in vorher {
                merken(id);
            }
        }
    }
}

/// Ordnet bekannte alte `FotoId`s den passenden neuen Fotos zu (gleicher relativer Pfad,
/// gleiche Größe und Änderungszeit). Bereits belegte Ziele oder Fotos anderer Quellen bleiben frei.
fn zuordnen(
    bekannt: &BTreeSet<FotoId>,
    alt_norm: &str,
    fotos: &[FotoInfo],
    neu_norm: &str,
    belegt: &BTreeSet<FotoId>,
    andere_ordner: &[String],
) -> HashMap<FotoId, FotoId> {
    let neu_nach_schluessel: HashMap<(&str, &str), &FotoId> = fotos
        .iter()
        .filter_map(|info| {
            let (pfad, abdruck) = foto_id_teile(&info.id)?;
            let rel = relativ_zu(pfad, neu_norm)?;
            Some(((rel, abdruck), &info.id))
        })
        .collect();
    let mut umzug = HashMap::new();
    let mut ziele = HashSet::new();
    for alt_id in bekannt {
        let Some((pfad, abdruck)) = foto_id_teile(alt_id) else {
            continue;
        };
        let Some(rel) = relativ_zu(pfad, alt_norm) else {
            continue;
        };
        let Some(&neu_id) = neu_nach_schluessel.get(&(rel, abdruck)) else {
            continue;
        };
        if neu_id != alt_id && (belegt.contains(neu_id) || in_einem_ordner(neu_id, andere_ordner)) {
            continue;
        }
        if ziele.insert(neu_id.clone()) {
            umzug.insert(alt_id.clone(), neu_id.clone());
        }
    }
    umzug
}

/// Überträgt Entscheidungen, Bearbeitungen, `aktuell` und `verlauf` auf die neuen Kennungen.
/// Vorhandene Einträge werden nie überschrieben.
fn umstellen(auswahl: &mut Auswahl, alt: &str, neu: &str, umzug: &HashMap<FotoId, FotoId>) {
    let ersetzen = |id: &mut FotoId| {
        if let Some(ziel) = umzug.get(id) {
            *id = ziel.clone();
        }
    };
    let mut verschoben = Vec::new();
    for (alt_id, neu_id) in umzug {
        if alt_id != neu_id
            && !auswahl.fotos.contains_key(neu_id)
            && let Some(stand) = auswahl.fotos.remove(alt_id)
        {
            verschoben.push((neu_id.clone(), stand));
        }
    }
    for (neu_id, stand) in verschoben {
        auswahl.fotos.entry(neu_id).or_insert(stand);
    }
    if let Some(aktuell) = &mut auswahl.aktuell {
        ersetzen(aktuell);
    }
    for schritt in &mut auswahl.verlauf {
        schritt_umstellen(schritt, alt, neu, &ersetzen);
    }
}

fn schritt_umstellen(schritt: &mut Schritt, alt: &str, neu: &str, ersetzen: &impl Fn(&mut FotoId)) {
    let vorher_umstellen = |liste: &mut [Vorher]| {
        for v in liste {
            ersetzen(&mut v.foto);
        }
    };
    match schritt {
        Schritt::Entschieden { vorher, .. } => ersetzen(&mut vorher.foto),
        Schritt::Gruppe(schritte) => {
            for s in schritte {
                schritt_umstellen(s, alt, neu, ersetzen);
            }
        }
        Schritt::Entfernt { vorher } => vorher_umstellen(vorher),
        Schritt::OrdnerZurueck { ordner, vorher } => {
            if *ordner == alt {
                *ordner = neu.to_owned();
            }
            vorher_umstellen(vorher);
        }
        Schritt::Uebertragen { vorher } => {
            for (id, _) in vorher {
                ersetzen(id);
            }
        }
    }
}
