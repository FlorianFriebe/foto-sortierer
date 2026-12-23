//! Alles, was das Programm gerade weiß. Geändert wird es nur in [`crate::anwenden`].

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::PathBuf;

use chrono::NaiveDateTime;

use crate::auswahl::{
    Auswahl, AuswahlId, Bearbeitung, Entscheidung, FotoId, Lage, Phase, Sammeln, TextTeil,
};
use crate::einstellungen::Einstellungen;

/// Zeitpunkt eines Befehls. `kern` hat keine eigene Uhr.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zeit {
    /// fortlaufend, zum Messen von Abständen
    pub ms: u64,
    /// örtliche Zeit
    pub uhr: NaiveDateTime,
}

/// Was über ein Foto bekannt ist. Wird beim Einlesen ermittelt und nicht im Stand gespeichert.
#[derive(Clone, Debug, PartialEq)]
pub struct FotoInfo {
    pub id: FotoId,
    pub pfad: PathBuf,
    /// Dateiname ohne Endung
    pub name: String,
    /// Maße nach der Ausrichtung aus EXIF, 0 solange unbekannt
    pub breite: u32,
    pub hoehe: u32,
    /// Aufnahmezeit, sonst die Zeit der Datei
    pub zeit: NaiveDateTime,
    /// die Zeit stammt aus dem Foto
    pub aufnahme_bekannt: bool,
    /// ähnliche Fotos eines Ordners haben dieselbe Nummer
    pub aehnlich: Option<u32>,
    pub verwackelt: bool,
    /// vorgeschlagener Ausschnitt (S32, N19)
    pub vorschlag: Option<[f32; 2]>,
}

impl FotoInfo {
    pub fn hochkant(&self) -> bool {
        self.lage() == Some(Lage::Hochkant)
    }

    /// `None`, solange die Maße unbekannt sind.
    pub fn lage(&self) -> Option<Lage> {
        if self.breite == 0 || self.hoehe == 0 {
            None
        } else if self.breite < self.hoehe {
            Some(Lage::Hochkant)
        } else {
            Some(Lage::Quer)
        }
    }

    /// Übernimmt, was über dasselbe Foto schon ermittelt ist. Ort und Name bleiben die neuen.
    pub(crate) fn angaben_von(&mut self, bekannt: &Self) {
        *self = Self {
            pfad: std::mem::take(&mut self.pfad),
            name: std::mem::take(&mut self.name),
            ..bekannt.clone()
        };
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ansicht {
    #[default]
    Start,
    Ordner,
    Aussuchen,
    Ansehen,
}

/// Werkzeuge in der unteren Leiste, höchstens eines ist offen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Werkzeug {
    Zuschnitt,
    Anpassen,
    Text,
}

/// Bereiche der Einstellungen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bereich {
    Aussehen,
    Bedienung,
    SoGehts,
    Tasten,
    NeueAuswahlen,
    Ueber,
}

/// Offener Vergleich ähnlicher Fotos.
#[derive(Clone, Debug, PartialEq)]
pub struct Vergleich {
    pub fotos: Vec<FotoId>,
    pub gewaehlt: BTreeSet<FotoId>,
    pub gross: Option<FotoId>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    Alle,
    Quer,
    Hochkant,
    /// nur Bilder mit Hinweis, für die letzte Kontrolle (N13)
    MitHinweis,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ansehen {
    pub filter: Filter,
    pub markiert: BTreeSet<FotoId>,
    /// von hier aus markiert Umschalt+Klick
    pub anker: Option<FotoId>,
    pub gross: Option<FotoId>,
    pub diashow: bool,
    /// Bilder mit Hinweis, ermittelt außerhalb von `kern`
    pub mit_hinweis: BTreeSet<FotoId>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zahlen {
    pub gesamt: usize,
    pub ja: usize,
    pub nein: usize,
    /// im laufenden Durchgang noch zu tun
    pub offen: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StartSchritt {
    Umbenannt {
        id: AuswahlId,
        vorher: String,
    },
    Entfernt {
        stelle: usize,
        auswahl: Box<Auswahl>,
        war_offen: bool,
    },
    OrdnerErsetzt(Box<Ersetzung>),
}

/// Ein Quellordner wurde durch einen anderen ersetzt, dazu was zum Zurücknehmen nötig ist.
#[derive(Clone, Debug, PartialEq)]
pub struct Ersetzung {
    pub auswahl: AuswahlId,
    pub alt: String,
    pub neu: String,
    /// Vertauschte Kennungen, zuerst die im alten Ordner
    pub paare: Vec<(FotoId, FotoId)>,
    /// Fotos im neuen Ordner, zu denen sich die Auswahl vorher schon etwas gemerkt hatte
    pub schon_dort: BTreeSet<FotoId>,
    pub alt_fehler: Option<OrdnerFehler>,
}

/// Ein Ordner, den jemand für eine Auswahl gewählt hat. Gelesen sind sie in beliebiger Reihenfolge,
/// in der Liste stehen sie so, wie sie gewählt wurden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anforderung {
    pub auswahl: AuswahlId,
    pub pfad: String,
    pub stand: AnforderungStand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnforderungStand {
    /// wird noch gelesen und steht noch nicht in der Liste
    Laeuft,
    /// gelesen, zählt nur noch für die Reihenfolge der übrigen
    Da,
    /// steht schon in der Liste, weil die Auswahl vorher verlassen wurde
    Uebernommen,
}

/// Warum ein Quellordner zuletzt nicht erreichbar war.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrdnerFehler {
    /// Ordner nicht vorhanden (etwa abgestecktes Laufwerk oder verschoben)
    pub fehlt: bool,
    pub grund: String,
}

#[derive(Clone, Debug)]
pub struct Zustand {
    pub einstellungen: Einstellungen,
    /// zuletzt benutzte zuerst
    pub auswahlen: Vec<Auswahl>,
    /// Verlauf der Startseite (S13), übersteht keinen Neustart
    pub start_verlauf: Vec<StartSchritt>,
    /// neue Auswahl, die noch nicht gestartet ist
    pub entwurf: Option<Auswahl>,
    /// die Auswahl, an der gearbeitet wird
    pub offen: Option<AuswahlId>,
    /// eingelesene Ordner nach Pfad
    pub bestand: BTreeMap<String, Vec<FotoInfo>>,
    /// Quellordner, die zuletzt nicht erreichbar waren, nach Pfad
    pub nicht_erreichbar: BTreeMap<String, OrdnerFehler>,
    /// gewählte Ordner, von denen noch nicht alle gelesen sind, in der Reihenfolge der Wahl
    pub angefordert: Vec<Anforderung>,
    pub ansicht: Ansicht,
    pub werkzeug: Option<Werkzeug>,
    /// das eine sichtbare Feld im Text-Werkzeug
    pub textfeld: TextTeil,
    pub horizont: bool,
    /// „Vorher“ wird gezeigt
    pub original: bool,
    pub vollansicht: bool,
    pub vollbild: bool,
    pub vergleich: Option<Vergleich>,
    pub ansehen: Ansehen,
    pub einstellungen_offen: Option<Bereich>,
    pub jetzt: Zeit,
    /// Kennung dieses Programmlaufs, siehe [`Auswahl::herkunft`]
    pub lauf: String,
}

impl Zustand {
    pub fn neu(einstellungen: Einstellungen, mut auswahlen: Vec<Auswahl>, jetzt: Zeit) -> Self {
        auswahlen.iter_mut().for_each(Auswahl::herkunft_festhalten);
        Self {
            einstellungen,
            auswahlen,
            start_verlauf: Vec::new(),
            entwurf: None,
            offen: None,
            bestand: BTreeMap::new(),
            nicht_erreichbar: BTreeMap::new(),
            angefordert: Vec::new(),
            ansicht: Ansicht::Start,
            werkzeug: None,
            textfeld: TextTeil::Notiz,
            horizont: false,
            original: false,
            vollansicht: false,
            vollbild: false,
            vergleich: None,
            ansehen: Ansehen::default(),
            einstellungen_offen: None,
            jetzt,
            lauf: format!("{:016x}", zufall()),
        }
    }

    /// Der Entwurf, sonst die offene Auswahl.
    pub fn aktiv(&self) -> Option<&Auswahl> {
        self.entwurf.as_ref().or_else(|| {
            let id = self.offen.as_ref()?;
            self.auswahlen.iter().find(|a| a.id == *id)
        })
    }

    pub(crate) fn aktiv_mut(&mut self) -> Option<&mut Auswahl> {
        if self.entwurf.is_some() {
            return self.entwurf.as_mut();
        }
        let id = self.offen.as_ref()?;
        self.auswahlen.iter_mut().find(|a| a.id == *id)
    }

    pub fn aktuell(&self) -> Option<&FotoId> {
        self.aktiv()?.aktuell.as_ref()
    }

    pub fn foto(&self, id: &FotoId) -> Option<&FotoInfo> {
        self.bestand.values().flatten().find(|f| f.id == *id)
    }

    /// Ordner, in dem das Foto liegt.
    pub fn ordner_von(&self, id: &FotoId) -> Option<&str> {
        self.bestand
            .iter()
            .find(|(_, fotos)| fotos.iter().any(|f| f.id == *id))
            .map(|(pfad, _)| pfad.as_str())
    }

    /// Sind alle gewählten Ordner eingelesen?
    pub(crate) fn alles_gelesen(&self, auswahl: &Auswahl) -> bool {
        let mut ordner = auswahl.ordner.iter().filter(|o| o.gewaehlt);
        ordner.all(|o| self.bestand.contains_key(&o.pfad))
    }

    /// Alle Fotos einer Auswahl in ihrer Reihenfolge, nach Ordnern, Zeitraum und Lage gefiltert.
    /// Liegt ein Foto in zwei gewählten Ordnern, zählt es einmal. Solange nicht feststeht, ob es
    /// quer oder hochkant ist, bleibt es dabei, sonst ginge es unbemerkt verloren.
    pub fn fotos<'a>(&'a self, auswahl: &Auswahl) -> Vec<&'a FotoInfo> {
        let mut gesehen = HashSet::new();
        auswahl
            .ordner
            .iter()
            .filter(|o| o.gewaehlt)
            .filter_map(|o| self.bestand.get(&o.pfad))
            .flatten()
            .filter(|f| self.passt(auswahl, f) && gesehen.insert(&f.id))
            .collect()
    }

    /// Passt das Foto zu Zeitraum und Lage?
    fn passt(&self, auswahl: &Auswahl, foto: &FotoInfo) -> bool {
        let heute = self.jetzt.uhr.date();
        auswahl.zeitraum.enthaelt(foto.zeit.date(), heute)
            && match auswahl.sammeln {
                Sammeln::Beides => true,
                Sammeln::Quer => foto.lage() != Some(Lage::Hochkant),
                Sammeln::Hochkant => foto.lage() != Some(Lage::Quer),
            }
    }

    /// Ist das Foto eines aus [`Self::fotos`]?
    pub(crate) fn gehoert_dazu(&self, auswahl: &Auswahl, id: &FotoId) -> bool {
        let gewaehlte = auswahl.ordner.iter().filter(|o| o.gewaehlt);
        gewaehlte
            .filter_map(|o| self.bestand.get(&o.pfad))
            .flatten()
            .any(|f| f.id == *id && self.passt(auswahl, f))
    }

    /// Nächstes offenes Foto nach `von`: vorwärts, am Ende von vorn.
    pub fn naechstes(&self, auswahl: &Auswahl, von: Option<&FotoId>) -> Option<FotoId> {
        let fotos = self.fotos(auswahl);
        let nach = von
            .and_then(|von| fotos.iter().position(|f| f.id == *von))
            .map_or(0, |i| i + 1);
        fotos[nach..]
            .iter()
            .chain(&fotos[..nach])
            .find(|f| Some(&f.id) != von && ist_offen(auswahl, &f.id))
            .map(|f| f.id.clone())
    }

    pub fn zahlen(&self, auswahl: &Auswahl) -> Zahlen {
        let mut zahlen = Zahlen::default();
        for foto in self.fotos(auswahl) {
            zahlen.gesamt += 1;
            match auswahl.entscheidung(&foto.id) {
                Some(Entscheidung::Ja) => zahlen.ja += 1,
                Some(Entscheidung::Nein) => zahlen.nein += 1,
                None => {}
            }
            zahlen.offen += usize::from(ist_offen(auswahl, &foto.id));
        }
        zahlen
    }

    /// Bearbeitung eines Fotos, solange nichts geändert ist der Vorschlag.
    pub fn bearbeitung(&self, auswahl: &Auswahl, id: &FotoId) -> Bearbeitung {
        match auswahl.fotos.get(id).and_then(|s| s.bearbeitung.as_ref()) {
            Some(b) => b.clone(),
            None => self.vorschlag(self.foto(id)),
        }
    }

    /// Womit ein Foto beginnt.
    pub(crate) fn vorschlag(&self, info: Option<&FotoInfo>) -> Bearbeitung {
        Bearbeitung {
            lage: info.and_then(FotoInfo::lage).unwrap_or(Lage::Quer),
            mitte: info.and_then(|f| f.vorschlag).unwrap_or([0.5; 2]),
            rand: self.einstellungen.rand,
            ..Bearbeitung::default()
        }
    }

    /// Alle gleichen Fotos im Ordner des Fotos, auch es selbst. Leer ohne ähnliche.
    pub fn aehnliche(&self, auswahl: &Auswahl, id: &FotoId) -> Vec<FotoId> {
        let (Some(ordner), Some(info)) = (self.ordner_von(id), self.foto(id)) else {
            return Vec::new();
        };
        if info.aehnlich.is_none() {
            return Vec::new();
        }
        let im_ordner = self.ids_im_ordner(ordner);
        self.fotos(auswahl)
            .into_iter()
            .filter(|f| f.aehnlich == info.aehnlich && im_ordner.contains(&f.id))
            .map(|f| f.id.clone())
            .collect()
    }

    pub(crate) fn ids_im_ordner(&self, ordner: &str) -> HashSet<&FotoId> {
        self.bestand
            .get(ordner)
            .into_iter()
            .flatten()
            .map(|f| &f.id)
            .collect()
    }

    /// Was „Ansehen“ mit dem gewählten Filter zeigt.
    pub fn gezeigte(&self, auswahl: &Auswahl) -> Vec<FotoId> {
        self.fotos(auswahl)
            .into_iter()
            .filter(|f| auswahl.entscheidung(&f.id) == Some(Entscheidung::Ja))
            .filter(|f| {
                // „Ganz“ zählt als quer, so liegt es auch im Rahmen. Steht noch nichts fest, ist das
                // Foto nur unter „Alle“ zu sehen.
                let lage = auswahl
                    .fotos
                    .get(&f.id)
                    .and_then(|s| s.bearbeitung.as_ref())
                    .map_or_else(|| f.lage(), |b| Some(b.lage));
                let hoch = lage.map(|lage| lage == Lage::Hochkant);
                match self.ansehen.filter {
                    Filter::Alle => true,
                    Filter::Quer => hoch == Some(false),
                    Filter::Hochkant => hoch == Some(true),
                    Filter::MitHinweis => self.ansehen.mit_hinweis.contains(&f.id),
                }
            })
            .map(|f| f.id.clone())
            .collect()
    }
}

/// Ist im laufenden Durchgang noch etwas zu entscheiden?
pub fn ist_offen(auswahl: &Auswahl, foto: &FotoId) -> bool {
    let stand = auswahl.fotos.get(foto);
    let entscheidung = stand.and_then(|s| s.entscheidung);
    match auswahl.phase {
        Phase::Aussuchen => entscheidung.is_none(),
        Phase::Zuschneiden => {
            entscheidung == Some(Entscheidung::Ja) && !stand.is_some_and(|s| s.zugeschnitten)
        }
    }
}

/// Eine Zahl, die sich auch über Neustarts und Rechner hinweg nicht wiederholt.
pub(crate) fn zufall() -> u64 {
    // Jeder `RandomState` hat eigene, vom Betriebssystem gewürfelte Schlüssel.
    RandomState::new().build_hasher().finish()
}
