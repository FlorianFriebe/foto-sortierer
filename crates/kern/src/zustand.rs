//! Alles, was das Programm gerade weiß. Geändert wird es nur in [`crate::anwenden`].

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::PathBuf;

use chrono::NaiveDateTime;

use crate::anwenden::start::{foto_id_teile, ohne_laufwerk, relativ_zu};
use crate::auswahl::{
    Auswahl, AuswahlId, Bearbeitung, Entscheidung, FotoId, Lage, Phase, Rahmen, Sammeln, TextTeil,
    ZeitraumArt,
};
use crate::einstellungen::Einstellungen;
use crate::kontrolle::Grund;
use crate::version::Version;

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
    /// Änderungszeit der Datei in Nanosekunden. Die Kennung kennt nur ganze Sekunden.
    pub geaendert: i64,
    /// die Zeit stammt aus dem Foto
    pub aufnahme_bekannt: bool,
    /// ähnliche Fotos eines Ordners haben dieselbe Nummer
    pub aehnlich: Option<u32>,
    pub verwackelt: bool,
    /// vorgeschlagener Ausschnitt (S32, N19)
    pub vorschlag: Option<Vorschlag>,
}

/// Vorgeschlagene Mitten eines Fotos. Jede gilt nur für das Seitenverhältnis, für das sie berechnet
/// ist, denn dasselbe Foto kann in mehreren Auswahlen mit verschiedenen Rahmen liegen.
#[derive(Clone, Debug, PartialEq)]
pub struct Vorschlag(Vec<(f32, [f32; 2])>);

impl Vorschlag {
    pub fn neu(rahmen: &Rahmen, mitte: [f32; 2]) -> Self {
        Self(vec![(rahmen.verhaeltnis(), mitte)])
    }

    pub fn dazu(&mut self, neuer: Self) {
        self.0.retain(|(v, _)| neuer.0.iter().all(|(n, _)| n != v));
        self.0.extend(neuer.0);
    }

    fn mitte(&self, rahmen: &Rahmen) -> Option<[f32; 2]> {
        let gesucht = rahmen.verhaeltnis();
        let passend = self.0.iter().find(|(v, _)| *v == gesucht);
        passend.map(|(_, mitte)| *mitte)
    }
}

impl FotoInfo {
    /// Vorgeschlagene Mitte für diesen Rahmen, falls schon eine berechnet ist.
    pub fn mitte(&self, rahmen: &Rahmen) -> Option<[f32; 2]> {
        self.vorschlag.as_ref().and_then(|v| v.mitte(rahmen))
    }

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

    /// Für den Zeitraum schätzen wir den Tag bis zum Auswerten anhand der Datei.
    /// Fehlt danach die Aufnahmezeit, gehört das Foto nur zu „Alle“.
    pub fn tag_fuer_zeitraum(&self) -> Option<chrono::NaiveDate> {
        (self.aufnahme_bekannt || !self.zeit_steht_fest()).then(|| self.zeit.date())
    }

    /// Steht fest, ob eine Aufnahmezeit vorhanden ist?
    fn zeit_steht_fest(&self) -> bool {
        self.aufnahme_bekannt || self.lage().is_some()
    }

    /// Übernimmt, was über dasselbe Foto schon ermittelt ist. Ort und Name bleiben die eigenen.
    pub(crate) fn angaben_von(&mut self, bekannt: &Self) {
        *self = Self {
            pfad: std::mem::take(&mut self.pfad),
            name: std::mem::take(&mut self.name),
            ..bekannt.clone()
        };
    }
}

/// Gehört ein Foto zur Auswahl? Das Strengste zählt, deshalb steht es zuletzt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dabei {
    Ja,
    /// Maße, Aufnahmezeit oder das Foto selbst sind noch nicht gelesen.
    Unklar,
    Nein,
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
    /// `gross` wechselt dann von allein.
    pub diashow: bool,
    /// Bilder der Diashow in ihrer Reihenfolge
    pub reihe: Vec<FotoId>,
    pub angehalten: bool,
    /// Die Diashow hat das Vollbild eingeschaltet und beendet es auch wieder.
    pub vollbild_an: bool,
    /// Bilder mit Hinweis und warum, ermittelt außerhalb von `kern`
    pub mit_hinweis: BTreeMap<FotoId, Vec<Grund>>,
}

/// Fertige Bilder werden gerade an einen anderen Ort kopiert (S6, S52). Das geht weiter, auch wenn
/// die Ansicht wechselt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    pub auswahl: AuswahlId,
    pub fotos: Vec<FotoId>,
    pub ort: PathBuf,
    /// so viele sind durch
    pub fertig: usize,
    /// Die letzten Bilder entstehen noch im Zielordner, kopiert ist noch nichts.
    pub wartet: bool,
    /// „Abbrechen“ ist gedrückt, das Bild in Arbeit kommt noch an
    pub bricht_ab: bool,
}

/// Wie weit es mit einer neuen Version ist (G9)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Update {
    #[default]
    Nichts,
    /// Jemand wollte es wissen. Die tägliche Suche ist nicht zu sehen.
    Sucht,
    Gefunden(Version),
    /// so viel Prozent sind da
    Laedt(Version, u8),
    /// Sie ist eingesetzt und gilt ab dem nächsten Start.
    Bereit(Version),
}

/// Alles rund um das Programm selbst: Updates, Absturz, Problem melden (E44)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rundum {
    pub update: Update,
    /// Der Hinweis auf der Startseite ist für diesen Lauf weg.
    pub update_spaeter: bool,
    /// Beim letzten Mal ist das Programm abgestürzt, und der Hinweis steht noch da.
    pub absturz: bool,
    /// Die vorbereitete Meldung liegt zum Lesen offen. Genau dieser Text geht an GitHub.
    pub bericht: Option<String>,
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
    /// `pfad` ist sicher ein Ordner. Vorher kann es auch ein gezogenes Foto sein.
    pub geklaert: bool,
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
    /// stand schon vor der Wahl in der Liste, zählt nicht für die Reihenfolge
    Erneut,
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
    /// Auswahlen, deren Zielordner zuletzt voll, gesperrt oder nicht da war, mit dem Grund
    pub ziel_gestoert: BTreeMap<AuswahlId, String>,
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
    /// Dieses Foto kam aus der großen Ansicht. Nach dem Bearbeiten geht es dorthin zurück.
    pub aus_gross: Option<FotoId>,
    pub vollbild: bool,
    pub vergleich: Option<Vergleich>,
    pub ansehen: Ansehen,
    pub export: Option<Export>,
    pub einstellungen_offen: Option<Bereich>,
    pub rundum: Rundum,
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
            ziel_gestoert: BTreeMap::new(),
            angefordert: Vec::new(),
            ansicht: Ansicht::Start,
            werkzeug: None,
            textfeld: TextTeil::Notiz,
            horizont: false,
            original: false,
            vollansicht: false,
            aus_gross: None,
            vollbild: false,
            vergleich: None,
            ansehen: Ansehen::default(),
            export: None,
            einstellungen_offen: None,
            rundum: Rundum::default(),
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

    /// Die Auswahl, deren fertige Bilder gerade nicht in den Zielordner kommen, und warum. Auf der
    /// Startseite irgendeine, sonst nur die, an der gearbeitet wird.
    pub fn ziel_stoerung<'a>(&'a self) -> Option<(&'a Auswahl, &'a str)> {
        let stoerung = |a: &'a Auswahl| Some((a, self.ziel_gestoert.get(&a.id)?.as_str()));
        if self.ansicht == Ansicht::Start {
            self.auswahlen.iter().find_map(stoerung)
        } else {
            self.aktiv().and_then(stoerung)
        }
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
            .filter(|f| self.koennte_passen(auswahl, f) && gesehen.insert(&f.id))
            .collect()
    }

    pub fn im_zeitraum(&self, auswahl: &Auswahl, foto: &FotoInfo) -> bool {
        let heute = self.jetzt.uhr.date();
        auswahl.zeitraum.art == ZeitraumArt::Alle
            || foto
                .tag_fuer_zeitraum()
                .is_some_and(|tag| auswahl.zeitraum.enthaelt(tag, heute))
    }

    /// Passt das Foto zu Zeitraum und Lage, soweit das schon feststeht? In welchem Ordner es liegt,
    /// zählt hier nicht.
    pub(crate) fn koennte_passen(&self, auswahl: &Auswahl, foto: &FotoInfo) -> bool {
        self.im_zeitraum(auswahl, foto) && self.passt(auswahl, foto) != Dabei::Nein
    }

    /// Passt das Foto zu Zeitraum und Lage? Was davon schon feststeht, schließt es auch dann aus,
    /// wenn das andere noch fehlt.
    fn passt(&self, auswahl: &Auswahl, foto: &FotoInfo) -> Dabei {
        let zeit = if auswahl.zeitraum.art == ZeitraumArt::Alle {
            Dabei::Ja
        } else if !foto.zeit_steht_fest() {
            Dabei::Unklar
        } else if self.im_zeitraum(auswahl, foto) {
            Dabei::Ja
        } else {
            Dabei::Nein
        };
        let lage = match (auswahl.sammeln, foto.lage()) {
            (Sammeln::Beides, _)
            | (Sammeln::Quer, Some(Lage::Quer))
            | (Sammeln::Hochkant, Some(Lage::Hochkant)) => Dabei::Ja,
            (_, None) => Dabei::Unklar,
            _ => Dabei::Nein,
        };
        zeit.max(lage)
    }

    /// Gehört das Foto zur Auswahl? Nur diese Stelle entscheidet das, und jedes Ja fragt sie.
    pub fn dabei(&self, auswahl: &Auswahl, id: &FotoId) -> Dabei {
        let mut gelesen = auswahl
            .ordner
            .iter()
            .filter(|o| o.gewaehlt)
            .filter_map(|o| self.bestand.get(&o.pfad));
        let foto = self.foto(id);
        // Aus einem anderen Ordner kann das Foto schon bekannt sein.
        let im_ordner = foto.is_some() && gelesen.any(|fotos| fotos.iter().any(|f| f.id == *id))
            || self.ordner_noch_offen(auswahl, id);
        match foto {
            _ if !im_ordner => Dabei::Nein,
            Some(foto) => self.passt(auswahl, foto),
            None => Dabei::Unklar,
        }
    }

    /// Bekannte Fotos mit Ja, die nach [`Self::dabei`] sicher nicht mehr zur Auswahl gehören, etwa
    /// wegen Zeitraum, Lage oder abgewähltem Ordner. Unbekannte fehlen hier: Ihr Ordner ist
    /// vielleicht nur abgesteckt.
    pub fn ausgeschlossen(&self, auswahl: &Auswahl) -> BTreeSet<FotoId> {
        let gewaehlt = auswahl.ordner.iter().filter(|o| o.gewaehlt);
        let gelesen = gewaehlt.filter_map(|o| self.bestand.get(&o.pfad)).flatten();
        let im_ordner: HashSet<_> = gelesen.map(|f| &f.id).collect();
        let (mut raus, mut vielleicht) = (BTreeSet::new(), HashSet::new());
        for foto in self.bestand.values().flatten() {
            if auswahl.entscheidung(&foto.id) != Some(Entscheidung::Ja) {
                continue;
            }
            let da = im_ordner.contains(&foto.id) || self.ordner_noch_offen(auswahl, &foto.id);
            if da && self.passt(auswahl, foto) != Dabei::Nein {
                vielleicht.insert(&foto.id);
            } else {
                raus.insert(foto.id.clone());
            }
        }
        // In einem zweiten Ordner sind seine Angaben vielleicht noch nicht gelesen.
        raus.retain(|id| !vielleicht.contains(id));
        raus
    }

    /// Liegt `id` in einem gewählten Ordner der Auswahl, der noch nicht eingelesen ist?
    fn ordner_noch_offen(&self, auswahl: &Auswahl, id: &FotoId) -> bool {
        let Some((foto_pfad, _)) = foto_id_teile(id) else {
            return false;
        };
        let mut offene = auswahl
            .ordner
            .iter()
            .filter(|o| o.gewaehlt && !self.bestand.contains_key(&o.pfad));
        offene.any(|o| relativ_zu(foto_pfad, &ohne_laufwerk(&o.pfad)).is_some())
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
            Some(b) if !b.zuschnitt_offen => b.clone(),
            b => {
                let vorschlag = self.vorschlag(&auswahl.rahmen, self.foto(id));
                match b {
                    Some(b) => b.clone().mit_vorschlag(&vorschlag),
                    None => vorschlag,
                }
            }
        }
    }

    pub(crate) fn anfangslage(&self, id: &FotoId) -> Lage {
        let info = self.foto(id);
        info.and_then(FotoInfo::lage).unwrap_or(Lage::Quer)
    }

    /// Womit ein Foto beginnt.
    pub(crate) fn vorschlag(&self, rahmen: &Rahmen, info: Option<&FotoInfo>) -> Bearbeitung {
        Bearbeitung {
            lage: info.and_then(FotoInfo::lage).unwrap_or(Lage::Quer),
            mitte: info.and_then(|f| f.mitte(rahmen)).unwrap_or([0.5; 2]),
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
        let fotos = self.fertige(auswahl, self.ansehen.filter);
        fotos.into_iter().map(|f| f.id.clone()).collect()
    }

    pub(crate) fn fertige(&self, auswahl: &Auswahl, filter: Filter) -> Vec<&FotoInfo> {
        self.fotos(auswahl)
            .into_iter()
            .filter(|f| auswahl.entscheidung(&f.id) == Some(Entscheidung::Ja))
            .filter(|f| {
                // „Ganz“ zählt als quer, so liegt es auch im Rahmen. Steht noch nichts fest, ist das
                // Foto nur unter „Alle“ zu sehen.
                let lage = auswahl
                    .fotos
                    .get(&f.id)
                    .and_then(|s| s.zugeschnitten_als())
                    .map_or_else(|| f.lage(), |b| Some(b.lage));
                let hoch = lage.map(|lage| lage == Lage::Hochkant);
                match filter {
                    Filter::Alle => true,
                    Filter::Quer => hoch == Some(false),
                    Filter::Hochkant => hoch == Some(true),
                    Filter::MitHinweis => self.ansehen.mit_hinweis.contains_key(&f.id),
                }
            })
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
