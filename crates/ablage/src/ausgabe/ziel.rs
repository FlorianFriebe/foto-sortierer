//! Der Zielordner mit der Liste der selbst geschriebenen Dateien.
//!
//! Vor jedem Verschieben steht in der Liste, wohin eine Datei kommt und wo sie liegt (`von`).
//! Nach einem Abbruch lässt sich dadurch jede begonnene Bewegung zu Ende führen.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use kern::auswahl::{Auswahl, AuswahlId, FotoId};

use super::papierkorb::liegt_darin;
use super::{Fehler, kennzahl};
use crate::orte::Orte;
use crate::stand::datei::{self, Gelesen, umbenennen};
use crate::stand::{Abdruck, Geschrieben, Zielstand};
use crate::uebernahme::gehoert_vorgaenger;

const EIGENE_ORDNER: [&str; 2] = ["Quer/", "Hochkant/"];
const VORN: &str = ".foto-sortierer-";
const ARBEIT: &str = ".foto-sortierer-arbeit";
const INHALT: &str = "inhalt_fnv128";
const VON_HAND: &str = "von_hand";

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

/// Eine angefangene Ausgabe darf nur aus dem Arbeitsordner kommen. Auch im
/// Arbeitsordner ist ein Name allein kein Grund, eine Datei anzufassen.
fn ist_teil(pfad: &str) -> bool {
    pfad.split_once('/').is_some_and(|(ordner, name)| {
        ordner == ARBEIT && name.ends_with(".teil") && !name.contains(['/', '\\', ':'])
    })
}

fn erlaubt(pfad: &str) -> bool {
    let name = EIGENE_ORDNER
        .iter()
        .chain(&[".papierkorb/"])
        .find_map(|o| pfad.strip_prefix(o))
        .unwrap_or(pfad);
    name.ends_with(".jpg") && !name.contains(['/', '\\', ':'])
}

/// FNV-1a wie im Zwischenspeicher. Beim Schreiben zählen die erzeugten Bytes,
/// beim Prüfen lesen wir die Datei stückweise, auch bei voller Auflösung.
fn inhalt(mut quelle: impl Read) -> io::Result<String> {
    let mut wert = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128;
    let mut puffer = [0; 16384];
    loop {
        let n = quelle.read(&mut puffer)?;
        if n == 0 {
            return Ok(format!("{wert:032x}"));
        }
        for &byte in &puffer[..n] {
            wert =
                (wert ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
        }
    }
}

fn ordner_pruefen(pfad: &Path) -> io::Result<()> {
    match fs::symlink_metadata(pfad) {
        Ok(daten) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                // Auch Verzeichnisverbindungen (Junctions) führen womöglich aus dem Ziel.
                if daten.file_attributes() & 0x400 != 0 {
                    return Err(io::Error::other("Der Unterordner ist eine Verknüpfung."));
                }
            }
            if daten.is_dir() {
                Ok(())
            } else {
                Err(io::Error::other("Hier fehlt ein normaler Unterordner."))
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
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

/// Beschreibt eine frisch angelegte Datei und schließt sie.
fn fuellen(mut datei: File, ort: &Path, bild: &[u8]) -> io::Result<Abdruck> {
    datei.write_all(bild)?;
    datei.sync_all()?;
    drop(datei);
    abdruck(ort)?.ok_or_else(|| io::ErrorKind::NotFound.into())
}

/// Hat jemand unser Bild geändert, gehört es ihm: Wir merken uns nur noch, dass es für das
/// Foto dort liegt.
pub(super) fn von_hand(d: &Geschrieben) -> bool {
    d.mehr.contains_key(VON_HAND)
}

impl<'a> Ziel<'a> {
    pub fn oeffnen(
        auswahl: &Auswahl,
        halt: &'a mut dyn FnMut() -> io::Result<()>,
    ) -> Result<Self, Fehler> {
        let wurzel = PathBuf::from(&auswahl.ablage.ort);
        if gehoert_vorgaenger(&wurzel) {
            return Err(Fehler::Vorgaenger(wurzel));
        }
        if !wurzel.is_dir() {
            // Beim ersten Mal darf der Ordner entstehen. Später fehlt eher das Laufwerk.
            let schon_da = auswahl.fotos.values().any(|f| f.datei.is_some());
            if schon_da || !wurzel.parent().is_some_and(Path::is_dir) {
                return Err(Fehler::Fehlt(wurzel));
            }
            fs::create_dir(&wurzel).map_err(|e| Fehler::aus(&wurzel, e))?;
        }
        for name in ["Quer", "Hochkant", ".papierkorb", ARBEIT] {
            let ort = wurzel.join(name);
            ordner_pruefen(&ort).map_err(|e| Fehler::aus(&ort, e))?;
        }
        let gelesen = datei::lesen::<Zielstand>(&Orte::kopie(&wurzel));
        let (mut stand, liste_sicher) = match gelesen.map_err(Fehler::Stand)? {
            Gelesen::Da(stand) => (stand, true),
            Gelesen::Vorige(stand) => (stand, false),
            Gelesen::Nichts | Gelesen::Verloren => (Zielstand::default(), false),
        };
        // Vor jeder Bewegung, sonst kämen Bilder in den Papierkorb, die nur der andere Stand kennt.
        if let Some(fremd) = stand.fremder(auswahl) {
            return Err(Fehler::Fremd(fremd));
        }
        let vorher = stand.dateien.len();
        stand.dateien.retain(|pfad, d| {
            erlaubt(pfad)
                && d.von
                    .as_deref()
                    .is_none_or(|von| erlaubt(von) || ist_teil(von))
        });
        let mut ziel = Self {
            geaendert: stand.dateien.len() != vorher,
            wurzel,
            stand,
            liste_sicher,
            halt,
        };
        ziel.nachholen()?;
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

    /// Fertige Bilder einer Auswahl, ohne Papierkorb und ohne von Hand geänderte, die nach
    /// einem Nein oder einer neuen Bearbeitung nur noch daliegen.
    pub fn eigene<'b>(
        &'b self,
        auswahl: &'b AuswahlId,
    ) -> impl Iterator<Item = (&'b String, &'b Geschrieben)> {
        self.alle().filter(move |(pfad, d)| {
            d.auswahl == *auswahl && !liegt_darin(pfad) && d.entfernt.is_none()
        })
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

    /// Ist das die Datei aus der Liste? Bei gleicher Größe entscheidet der beim Schreiben
    /// gemerkte Inhalt, nicht die Zeit: Sie ändert sich schon beim Kopieren auf eine andere Karte.
    ///
    /// Frühere Listen kennen keinen Inhalt. Dort müssen Größe und Zeit stimmen. Das reicht zum
    /// Verschieben, zum endgültigen Entfernen nie.
    fn passt(&self, pfad: &str, d: &Geschrieben) -> Result<bool, Fehler> {
        let Some(a) = self.abdruck(pfad)? else {
            return Ok(false);
        };
        let Some(soll) = d.mehr.get(INHALT) else {
            return Ok(gleich(a, d.abdruck));
        };
        if a.groesse != d.abdruck.groesse {
            return Ok(false);
        }
        let ist = File::open(self.wurzel.join(pfad))
            .and_then(inhalt)
            .map_err(|e| self.fehler(pfad, e))?;
        Ok(soll.as_str() == Some(&ist))
    }

    pub fn unveraendert(&self, pfad: &str) -> Result<bool, Fehler> {
        match self.stand.dateien.get(pfad) {
            Some(d) => self.passt(pfad, d),
            None => Ok(false),
        }
    }

    /// Vergleicht die Liste mit dem Ordner und gibt zurück, was fehlt (S58). Kopierte Bilder
    /// bekommen ihre neue Zeit, geänderte gelten als von Hand geändert.
    pub fn bestand(&mut self, auswahl: &AuswahlId) -> Result<Vec<(String, FotoId)>, Fehler> {
        let mut fehlt = Vec::new();
        let mut kopiert = Vec::new();
        let mut geaendert = Vec::new();
        for (pfad, d) in self.eigene(auswahl) {
            let da = self.abdruck(pfad)?;
            match da {
                None if self.nichts_unter(pfad)? => fehlt.push((pfad.clone(), d.foto.clone())),
                Some(a) if gleich(a, d.abdruck) && !von_hand(d) => {}
                _ => match (da, self.passt(pfad, d)) {
                    (Some(a), Ok(true)) => kopiert.push((pfad.clone(), a)),
                    (_, Ok(_)) if !von_hand(d) => geaendert.push(pfad.clone()),
                    // Schon bekannt, oder jemand hat die Datei gerade offen. Dann klärt es der
                    // nächste Abgleich. Vor jeder Bewegung prüfen wir ohnehin noch einmal.
                    _ => {}
                },
            }
        }
        for (pfad, a) in kopiert {
            if let Some(d) = self.eintrag(&pfad) {
                d.abdruck = a;
                d.mehr.remove(VON_HAND);
            }
        }
        for pfad in geaendert {
            self.von_hand_merken(&pfad);
        }
        self.verlassene_vergessen(auswahl)?;
        Ok(fehlt)
    }

    /// Von Hand geänderte Bilder, die nur noch daliegen, kann der Nutzer jederzeit löschen.
    fn verlassene_vergessen(&mut self, auswahl: &AuswahlId) -> Result<(), Fehler> {
        let mut weg = Vec::new();
        for (pfad, _) in self.verlassene(auswahl) {
            if self.nichts_unter(pfad)? {
                weg.push(pfad.clone());
            }
        }
        for pfad in weg {
            self.vergessen(&pfad);
        }
        Ok(())
    }

    fn verlassene<'b>(
        &'b self,
        auswahl: &'b AuswahlId,
    ) -> impl Iterator<Item = (&'b String, &'b Geschrieben)> {
        self.alle().filter(move |(pfad, d)| {
            d.auswahl == *auswahl && !liegt_darin(pfad) && d.entfernt.is_some()
        })
    }

    pub fn von_hand_merken(&mut self, pfad: &str) {
        if let Some(d) = self.eintrag(pfad) {
            d.mehr.insert(VON_HAND.into(), true.into());
        }
    }

    /// Das Foto gibt sein von Hand geändertes Bild auf. Die Datei bleibt, wo sie ist.
    pub fn verlassen(&mut self, pfad: &str, jetzt: i64) {
        if let Some(d) = self.eintrag(pfad) {
            d.entfernt = Some(jetzt);
        }
    }

    /// Nach Rückgängig gilt das von Hand geänderte Bild wieder. Sonst käme ein zweites dazu.
    pub fn wieder_aufnehmen(&mut self, auswahl: &AuswahlId, foto: &FotoId, rezept: &str) {
        let pfad = self
            .verlassene(auswahl)
            .find(|(_, d)| d.foto == *foto && d.rezept == rezept)
            .map(|(pfad, _)| pfad.clone());
        if let Some(d) = pfad.and_then(|p| self.eintrag(&p)) {
            d.entfernt = None;
        }
    }

    /// Frühere Listen haben nur Größe und Zeit.
    pub fn kennt_inhalt(&self, pfad: &str) -> bool {
        self.stand
            .dateien
            .get(pfad)
            .is_some_and(|d| d.mehr.contains_key(INHALT))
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

    /// Findet einen freien Namen auch dann, wenn jemand dort schon eine
    /// gleichnamige Datei oder eine Verknüpfung abgelegt hat.
    pub fn freier_name(&self, wunsch: &str) -> Result<String, Fehler> {
        let mut name = wunsch.to_owned();
        let mut nr = 2;
        while self.kennt(&name) || !self.nichts_unter(&name)? {
            name = format!("{}-{nr}.jpg", wunsch.strip_suffix(".jpg").unwrap_or(wunsch));
            nr += 1;
        }
        Ok(name)
    }

    /// Nur eine frisch angelegte Datei beschreiben. Unbekannte Reste eines
    /// Abbruchs bleiben stehen, auch wenn sie wie unsere Arbeitsdateien heißen.
    fn beginnen(&self, pfad: &str) -> io::Result<(String, File)> {
        fs::create_dir_all(self.wurzel.join(ARBEIT))?;
        let stamm = kennzahl(pfad);
        for nr in 0_u64.. {
            let teil = format!("{ARBEIT}/{stamm}-{nr}.teil");
            match File::create_new(self.wurzel.join(&teil)) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                ergebnis => return ergebnis.map(|datei| (teil, datei)),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }

    pub fn hinlegen(
        &mut self,
        pfad: &str,
        bild: &[u8],
        jetzt: i64,
        neu: impl FnOnce(Abdruck) -> Geschrieben,
    ) -> Result<(), Fehler> {
        let mut schreiben = || {
            (self.halt)()?;
            let (teil, datei) = self.beginnen(pfad)?;
            let ort = self.wurzel.join(&teil);
            match (self.halt)().and_then(|()| fuellen(datei, &ort, bild)) {
                Ok(stand) => Ok((teil, stand)),
                Err(e) => {
                    // Eben erst angelegt, also sicher unsere. Bei vollem Datenträger soll nicht
                    // jeder Versuch ein halbes Bild zurücklassen.
                    let _ = fs::remove_file(&ort);
                    Err(e)
                }
            }
        };
        let (teil, stand) = schreiben().map_err(|e| self.fehler(pfad, e))?;
        if self.kennt(pfad) {
            self.wegwerfen(pfad, jetzt)?;
        }
        let mut eintrag = neu(stand);
        eintrag.von = Some(teil);
        let wert = inhalt(bild).map_err(|e| self.fehler(pfad, e))?;
        eintrag.mehr.insert(INHALT.into(), wert.into());
        self.ersetzen(pfad, Some((pfad, eintrag)));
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
        let mut danach = eintrag;
        danach.von = None;
        danach.ersetzt = None;
        if self.passt(nach, &danach)? && !self.passt(&von, &danach)? {
            // Der Abbruch lag zwischen Verschieben und Bestätigen. Am alten
            // Platz kann bereits die nächste Fassung liegen.
            self.ersetzen(nach, Some((nach, danach)));
            return Ok(());
        }
        if let Some((ordner, _)) = nach.rsplit_once('/') {
            fs::create_dir_all(self.wurzel.join(ordner)).map_err(|e| self.fehler(nach, e))?;
        }
        (self.halt)().map_err(|e| self.fehler(nach, e))?;
        let eigene = self.passt(&von, &danach)?;
        if eigene && self.nichts_unter(nach)? {
            umbenennen(&self.wurzel.join(&von), &self.wurzel.join(nach))
                .map_err(|e| self.fehler(nach, e))?;
            self.ersetzen(nach, Some((nach, danach)));
        } else {
            // Ein inzwischen belegter Platz gehört uns nicht, unser Bild bleibt am bisherigen
            // Ort. Hat es jemand inzwischen geändert, merken wir uns auch das.
            let sichtbar = !von.starts_with('.');
            let bleibt = !self.kennt(&von)
                && if eigene {
                    !ist_teil(&von)
                } else {
                    sichtbar && !self.nichts_unter(&von)?
                };
            if !eigene {
                danach.mehr.insert(VON_HAND.into(), true.into());
            } else if !liegt_darin(&von) {
                danach.entfernt = None;
            }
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
}
