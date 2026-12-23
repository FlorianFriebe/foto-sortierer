//! Der Zielordner mit der Liste der selbst geschriebenen Dateien.
//!
//! Vor jedem Verschieben steht in der Liste, wohin eine Datei kommt und wo sie liegt (`von`).
//! Nach einem Abbruch lässt sich dadurch jede begonnene Bewegung zu Ende führen.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use kern::auswahl::{Auswahl, AuswahlId, FotoId, Mehr};

use super::papierkorb::liegt_darin;
use super::{Fehler, kennzahl};
use crate::orte::Orte;
use crate::stand::datei::{self, Gelesen, umbenennen};
use crate::stand::{Abdruck, Geschrieben, Zielstand};

const EIGENE_ORDNER: [&str; 2] = ["Quer/", "Hochkant/"];
const VORN: &str = ".foto-sortierer-";
const TEIL: &str = ".teil";

pub(super) struct Ziel<'a> {
    pub wurzel: PathBuf,
    stand: Zielstand,
    /// Die Liste ist die neueste. Sonst sagt eine fehlende Datei nichts aus.
    pub liste_sicher: bool,
    geaendert: bool,
    pub halt: &'a mut dyn FnMut() -> io::Result<()>,
}

/// Name, unter dem ein Bild kurz liegt, wenn zwei ihre Namen tauschen.
pub(super) fn zwischenname(auswahl: &AuswahlId, foto: &FotoId) -> String {
    let kennzahl = kennzahl(&format!("{}|{}", auswahl.0, foto.als_text()));
    format!("{VORN}{kennzahl}.jpg")
}

fn ist_teil(pfad: &str) -> bool {
    pfad.starts_with(VORN) && pfad.ends_with(TEIL)
}

/// Pfade kommen aus einer Datei, die jeder ändern kann. Es gelten nur Orte, die das Programm
/// selbst benutzt, nie einer außerhalb des Zielordners.
fn erlaubt(pfad: &str) -> bool {
    let name = EIGENE_ORDNER
        .iter()
        .chain(&[".papierkorb/"])
        .find_map(|o| pfad.strip_prefix(o))
        .unwrap_or(pfad);
    name.ends_with(".jpg") && !name.contains(['/', '\\', ':']) || ist_teil(name) && name == pfad
}

fn abdruck(pfad: &Path) -> io::Result<Option<Abdruck>> {
    match fs::symlink_metadata(pfad) {
        Ok(daten) if daten.is_file() => {
            let zeit = daten.modified()?;
            let geaendert = match zeit.duration_since(UNIX_EPOCH) {
                Ok(d) => d.as_secs().cast_signed(),
                Err(e) => -e.duration().as_secs().cast_signed(),
            };
            Ok(Some(Abdruck {
                groesse: daten.len(),
                geaendert,
            }))
        }
        Ok(_) => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Speicherkarten merken sich Zeiten auf zwei Sekunden genau und ohne Sommerzeit.
fn gleich(a: Abdruck, b: Abdruck) -> bool {
    let abstand = a.geaendert.abs_diff(b.geaendert);
    a.groesse == b.groesse && (abstand <= 2 || abstand.abs_diff(3600) <= 2)
}

impl<'a> Ziel<'a> {
    pub fn oeffnen(
        auswahl: &Auswahl,
        halt: &'a mut dyn FnMut() -> io::Result<()>,
    ) -> Result<Self, Fehler> {
        let wurzel = PathBuf::from(&auswahl.ablage.ort);
        if !wurzel.is_dir() {
            // Beim ersten Mal darf der Ordner entstehen. Später fehlt eher das Laufwerk.
            let schon_da = auswahl.fotos.values().any(|f| f.datei.is_some());
            if schon_da || !wurzel.parent().is_some_and(Path::is_dir) {
                return Err(Fehler::Fehlt(wurzel));
            }
            fs::create_dir(&wurzel).map_err(|e| Fehler::aus(&wurzel, e))?;
        }
        let gelesen = datei::lesen::<Zielstand>(&Orte::kopie(&wurzel));
        let (mut stand, liste_sicher) = match gelesen.map_err(Fehler::Stand)? {
            Gelesen::Da(stand) => (stand, true),
            Gelesen::Vorige(stand) => (stand, false),
            Gelesen::Nichts | Gelesen::Verloren => (Zielstand::default(), false),
        };
        let vorher = stand.dateien.len();
        stand.dateien.retain(|pfad, d| {
            erlaubt(pfad) && !ist_teil(pfad) && d.von.as_deref().is_none_or(erlaubt)
        });
        let mut ziel = Self {
            geaendert: stand.dateien.len() != vorher,
            wurzel,
            stand,
            liste_sicher,
            halt,
        };
        ziel.nachholen()?;
        ziel.reste_entfernen()?;
        if !liste_sicher {
            ziel.wiederfinden(auswahl)?;
        }
        Ok(ziel)
    }

    fn fehler(&self, pfad: &str, e: io::Error) -> Fehler {
        Fehler::aus(&self.wurzel.join(pfad), e)
    }

    fn abdruck(&self, pfad: &str) -> Result<Option<Abdruck>, Fehler> {
        abdruck(&self.wurzel.join(pfad)).map_err(|e| self.fehler(pfad, e))
    }

    // ---- Liste ----

    pub fn alle(&self) -> impl Iterator<Item = (&String, &Geschrieben)> {
        self.stand.dateien.iter()
    }

    /// Fertige Bilder einer Auswahl, ohne Papierkorb.
    pub fn eigene<'b>(
        &'b self,
        auswahl: &'b AuswahlId,
    ) -> impl Iterator<Item = (&'b String, &'b Geschrieben)> {
        self.alle()
            .filter(move |(pfad, d)| d.auswahl == *auswahl && !liegt_darin(pfad))
    }

    pub fn eintrag(&mut self, pfad: &str) -> Option<&mut Geschrieben> {
        self.geaendert = true;
        self.stand.dateien.get_mut(pfad)
    }

    pub fn kennt(&self, pfad: &str) -> bool {
        self.stand.dateien.contains_key(pfad)
    }

    pub fn vergessen(&mut self, pfad: &str) {
        self.geaendert = true;
        self.stand.dateien.remove(pfad);
    }

    pub fn rezept(&self, pfad: &str) -> Option<&String> {
        self.stand.dateien.get(pfad).map(|d| &d.rezept)
    }

    pub fn nummer_setzen(&mut self, pfad: &str, nummer: Option<u32>) {
        if let Some(d) = self.stand.dateien.get_mut(pfad)
            && d.nummer != nummer
        {
            d.nummer = nummer;
            self.geaendert = true;
        }
    }

    /// Hat seit dem Schreiben niemand die Datei geändert?
    pub fn unveraendert(&self, pfad: &str) -> bool {
        self.stand.dateien.get(pfad).is_some_and(
            |d| matches!(self.abdruck(pfad), Ok(Some(jetzt)) if gleich(jetzt, d.abdruck)),
        )
    }

    /// Merkt sich eine Datei so, wie sie noch am alten Platz liegt.
    pub fn abdruck_erneuern(&mut self, pfad: &str) {
        let Some(von) = self.stand.dateien.get(pfad).and_then(|d| d.von.clone()) else {
            return;
        };
        if let (Ok(Some(jetzt)), Some(d)) = (self.abdruck(&von), self.eintrag(pfad)) {
            d.abdruck = jetzt;
        }
    }

    /// Einträge, zu denen es keine Datei mehr gibt.
    pub fn verschwundene(&self, auswahl: &AuswahlId) -> Vec<(String, FotoId)> {
        self.eigene(auswahl)
            .filter(|(pfad, _)| matches!(self.abdruck(pfad), Ok(None)))
            .map(|(pfad, d)| (pfad.clone(), d.foto.clone()))
            .collect()
    }

    /// Kleingeschriebene Pfade von allem, was nicht zu dieser Auswahl gehört.
    pub fn fremde(&self, auswahl: &AuswahlId) -> Result<BTreeSet<String>, Fehler> {
        let mut fremde: BTreeSet<_> = self
            .alle()
            .filter(|(_, d)| d.auswahl != *auswahl)
            .map(|(pfad, _)| pfad.to_lowercase())
            .collect();
        let eigene: BTreeSet<_> = self
            .eigene(auswahl)
            .map(|(pfad, _)| pfad.to_lowercase())
            .collect();
        for ordner in [""].iter().chain(&EIGENE_ORDNER) {
            let eintraege = match fs::read_dir(self.wurzel.join(ordner)) {
                Ok(eintraege) => eintraege,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(self.fehler(ordner, e)),
            };
            for eintrag in eintraege {
                let eintrag = eintrag.map_err(|e| self.fehler(ordner, e))?;
                let name = eintrag.file_name().to_string_lossy().to_lowercase();
                let pfad = format!("{}{name}", ordner.to_lowercase());
                if !eigene.contains(&pfad) {
                    fremde.insert(pfad);
                }
            }
        }
        Ok(fremde)
    }

    pub fn sichern(&mut self) -> Result<(), Fehler> {
        if self.geaendert {
            let pfad = Orte::kopie(&self.wurzel);
            (self.halt)()
                .and_then(|()| Ok(serde_json::to_vec(&self.stand)?))
                .and_then(|inhalt| datei::schreiben(&pfad, &inhalt))
                .map_err(|e| Fehler::aus(&pfad, e))?;
            self.geaendert = false;
        }
        Ok(())
    }

    // ---- Dateien ----

    /// Merkt vor, eine eigene Datei zu verschieben.
    pub fn vormerken(&mut self, von: &str, nach: &str) {
        if let Some(mut d) = self.stand.dateien.remove(von) {
            d.von = Some(von.to_owned());
            d.entfernt = None;
            self.stand.dateien.insert(nach.to_owned(), d);
            self.geaendert = true;
        }
    }

    /// Schreibt ein Bild neben seinen Platz und merkt das Verschieben dorthin vor. Eine ältere
    /// Fassung wird ersetzt. Hat jemand sie geändert, kommt sie in den Papierkorb.
    pub fn hinlegen(
        &mut self,
        pfad: &str,
        inhalt: &[u8],
        jetzt: i64,
        neu: impl FnOnce(Abdruck) -> Geschrieben,
    ) -> Result<(), Fehler> {
        let teil = format!("{VORN}{}{TEIL}", kennzahl(pfad));
        let ort = self.wurzel.join(&teil);
        let mut schreiben = || {
            (self.halt)()?;
            let mut datei = File::create(&ort)?;
            datei.write_all(inhalt)?;
            datei.sync_all()?;
            drop(datei);
            abdruck(&ort)?.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        };
        let abdruck = match schreiben() {
            Ok(abdruck) => abdruck,
            Err(e) => {
                // Bei vollem Datenträger soll nicht noch ein halbes Bild Platz wegnehmen.
                let _ = fs::remove_file(&ort);
                return Err(self.fehler(pfad, e));
            }
        };
        let mut eintrag = neu(abdruck);
        eintrag.von = Some(teil);
        if self.kennt(pfad) {
            if self.unveraendert(pfad) && self.rezept(pfad).is_some_and(|r| !r.is_empty()) {
                eintrag.ersetzt = self.stand.dateien.get(pfad).map(|d| d.abdruck);
            } else {
                self.wegwerfen(pfad, jetzt);
            }
        }
        self.stand.dateien.insert(pfad.to_owned(), eintrag);
        self.geaendert = true;
        Ok(())
    }

    /// Schreibt die Liste und verschiebt danach alles Vorgemerkte.
    pub fn ausfuehren(&mut self) -> Result<(), Fehler> {
        if self.stand.dateien.values().any(|d| d.von.is_some()) {
            self.sichern()?;
            self.nachholen()?;
        }
        Ok(())
    }

    /// Führt jede vorgemerkte Bewegung aus, auch wenn sie vor einem Abbruch schon geschah.
    fn nachholen(&mut self) -> Result<(), Fehler> {
        let mut offen: Vec<_> = self
            .alle()
            .filter(|(_, d)| d.von.is_some())
            .map(|(pfad, _)| pfad.clone())
            .collect();
        // zuerst in den Papierkorb, das macht Plätze frei
        offen.sort_by_key(|pfad| !liegt_darin(pfad));
        for pfad in offen {
            self.bewegen(&pfad)?;
        }
        Ok(())
    }

    fn bewegen(&mut self, nach: &str) -> Result<(), Fehler> {
        let Some(eintrag) = self.stand.dateien.get(nach).cloned() else {
            return Ok(());
        };
        let Some(von) = eintrag.von.clone() else {
            return Ok(());
        };
        let hier = |a: Option<Abdruck>| a.is_some_and(|a| gleich(a, eintrag.abdruck));
        let quelle = self.abdruck(&von)?;
        let platz = self.abdruck(nach)?;
        let neues_bild = ist_teil(&von);
        // Ein neues Bild kann dem alten zufällig gleichen, dann zählt, ob es noch danebenliegt.
        let schon_da = hier(platz) && !(neues_bild && hier(quelle));

        let mut danach = eintrag.clone();
        danach.von = None;
        danach.ersetzt = None;
        if schon_da {
            self.ersetzen(nach, Some((nach, danach)));
            return Ok(());
        }
        let alte_da = match (platz, eintrag.ersetzt) {
            (Some(da), Some(alte)) => gleich(da, alte),
            _ => false,
        };
        let nichts_da = platz.is_none() && self.nichts_unter(nach)?;
        if hier(quelle) && (nichts_da || alte_da) {
            if let Some((ordner, _)) = nach.rsplit_once('/') {
                fs::create_dir_all(self.wurzel.join(ordner)).map_err(|e| self.fehler(nach, e))?;
            }
            (self.halt)()
                .and_then(|()| umbenennen(&self.wurzel.join(&von), &self.wurzel.join(nach)))
                .map_err(|e| self.fehler(nach, e))?;
            self.ersetzen(nach, Some((nach, danach)));
        } else if neues_bild {
            // Der Platz ist inzwischen vergeben oder das neue Bild ist weg. Liegt da noch eine
            // eigene Fassung, gilt sie als geändert und kommt beim nächsten Mal in den Papierkorb.
            danach.rezept.clear();
            danach.abdruck = platz.unwrap_or(danach.abdruck);
            let eigene = eintrag.ersetzt.is_some() && platz.is_some();
            self.ersetzen(nach, eigene.then_some((nach, danach)));
        } else {
            // Entweder ist die Datei ganz weg, oder am Ziel liegt Fremdes und sie bleibt, wo sie ist.
            let bleibt = hier(quelle) && !self.kennt(&von);
            self.ersetzen(nach, bleibt.then_some((&von, danach)));
        }
        Ok(())
    }

    /// Auch ein Ordner oder eine Verknüpfung belegt einen Namen.
    fn nichts_unter(&self, pfad: &str) -> Result<bool, Fehler> {
        match fs::symlink_metadata(self.wurzel.join(pfad)) {
            Ok(_) => Ok(false),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
            Err(e) => Err(self.fehler(pfad, e)),
        }
    }

    fn ersetzen(&mut self, alt: &str, neu: Option<(&str, Geschrieben)>) {
        self.geaendert = true;
        self.stand.dateien.remove(alt);
        if let Some((pfad, eintrag)) = neu {
            self.stand.dateien.insert(pfad.to_owned(), eintrag);
        }
    }

    /// Halbe Bilder eines abgebrochenen Laufs.
    fn reste_entfernen(&mut self) -> Result<(), Fehler> {
        let eintraege = fs::read_dir(&self.wurzel).map_err(|e| self.fehler("", e))?;
        for eintrag in eintraege.flatten() {
            if ist_teil(&eintrag.file_name().to_string_lossy()) {
                (self.halt)().map_err(|e| self.fehler("", e))?;
                fs::remove_file(eintrag.path()).map_err(|e| self.fehler("", e))?;
            }
        }
        Ok(())
    }

    /// Ging die Liste verloren, sagt der Stand der Auswahl, welche Dateien von ihr stammen.
    /// Ohne Rezept werden sie neu gerechnet, die alten kommen in den Papierkorb.
    fn wiederfinden(&mut self, auswahl: &Auswahl) -> Result<(), Fehler> {
        for (foto, stand) in &auswahl.fotos {
            let Some(pfad) = &stand.datei else { continue };
            let bekannt =
                self.kennt(pfad) || self.eigene(&auswahl.id).any(|(_, d)| d.foto == *foto);
            if bekannt || !erlaubt(pfad) || pfad.starts_with('.') {
                continue;
            }
            if let Some(abdruck) = self.abdruck(pfad)? {
                let eintrag = Geschrieben {
                    auswahl: auswahl.id.clone(),
                    foto: foto.clone(),
                    rezept: String::new(),
                    abdruck,
                    nummer: None,
                    von: None,
                    ersetzt: None,
                    entfernt: None,
                    mehr: Mehr::new(),
                };
                self.ersetzen(pfad, Some((pfad, eintrag)));
            }
        }
        Ok(())
    }
}
