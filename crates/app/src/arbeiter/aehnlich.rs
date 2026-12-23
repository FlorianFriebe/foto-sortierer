//! Fasst ähnliche Fotos zusammen, sobald im Hintergrund genug über sie bekannt ist.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use ablage::zwischen::{Merkmal, Zwischen};
use bild::auswerten::{Urteil, vergleichen};
use kern::auswahl::{Entscheidung, FotoId};
use kern::befehl::Meldung;
use kern::gruppen::{self, gruppieren};
use kern::zustand::{FotoInfo, Zustand};

use super::schlange::{Arbeit, Schlange, Stufe};

type Merkmale = HashMap<FotoId, Merkmal>;

/// Nach so vielen neuen Fingerabdrücken wird neu geordnet, spätestens am Ende des Ordners.
const NEUE: usize = 25;
/// Nach so vielen neuen Merkmalen wird gesichert, spätestens am Ende des Ordners.
const UNGESICHERTE: usize = 500;

#[derive(Default)]
pub(super) struct Aehnlich {
    merkmale: Merkmale,
    ordner: BTreeMap<String, Stand>,
    /// Fotos, deren Schärfe schon angefragt ist. Was sich nicht messen lässt, bleibt stehen.
    gefragt: HashSet<FotoId>,
    /// Anfragen nach Schärfe, die noch laufen
    unterwegs: usize,
    pub sicherung: Arc<Sicherung>,
}

/// Merkmale auf dem Weg in den Zwischenspeicher. Sorgt dafür, dass beim Beenden kein älterer
/// Stand mehr über den neuesten geschrieben wird.
#[derive(Default)]
pub(super) struct Sicherung {
    wartend: Mutex<HashMap<String, Merkmale>>,
    /// Hält, wer gerade schreibt. Getrennt, damit die Oberfläche beim Vormerken nie wartet.
    schreibt: Mutex<()>,
}

impl Sicherung {
    fn vormerken(&self, ordner: &str, merkmale: Merkmale) {
        let mut wartend = self.wartend.lock().unwrap_or_else(PoisonError::into_inner);
        wartend.insert(ordner.to_owned(), merkmale);
    }

    pub fn schreiben(&self, zwischen: &Zwischen) {
        let _allein = self.schreibt.lock().unwrap_or_else(PoisonError::into_inner);
        let mut wartend = self.wartend.lock().unwrap_or_else(PoisonError::into_inner);
        let liste = std::mem::take(&mut *wartend);
        drop(wartend);
        for (ordner, merkmale) in liste {
            // Geht das schief, dauert es nur beim nächsten Start wieder so lang.
            let _ = zwischen.merkmale_sichern(Path::new(&ordner), &merkmale);
        }
    }
}

#[derive(Default)]
struct Stand {
    /// Fotos, deren Fingerabdruck noch kommt
    offen: HashSet<FotoId>,
    neue: usize,
    ungesichert: usize,
    ordnen: bool,
    /// Eine Schärfe kam dazu.
    vergleichen: bool,
    /// Nummer der Gruppe, die beim letzten Ordnen angesehen wurde und deshalb so blieb
    gehalten: Option<u32>,
}

impl Aehnlich {
    /// Der Ordner ist gelesen: Stellt an, was noch fehlt.
    pub fn ordner_bereit(
        &mut self,
        z: &Zustand,
        ordner: &str,
        bekannt: Merkmale,
        schlange: &Schlange,
    ) {
        for (foto, merkmal) in bekannt {
            self.merkmale.entry(foto).or_insert(merkmal);
        }
        let stand = self.ordner.entry(ordner.to_owned()).or_default();
        stand.ordnen = true;
        let mut arbeiten = Vec::new();
        for info in z.bestand.get(ordner).into_iter().flatten() {
            let da = self.merkmale.get(&info.id);
            if da.is_none_or(|m| m.abdruck.is_none()) && stand.offen.insert(info.id.clone()) {
                arbeiten.push(Arbeit::Abdruck(info.clone()));
            }
        }
        schlange.merkmale(arbeiten, false);
    }

    pub fn abdruck(&mut self, foto: FotoId, abdruck: Option<u64>) {
        for stand in self.ordner.values_mut() {
            if stand.offen.remove(&foto) {
                stand.neue += 1;
                stand.ungesichert += usize::from(abdruck.is_some());
                stand.ordnen |= stand.neue >= NEUE || stand.offen.is_empty();
            }
        }
        if abdruck.is_some() {
            self.merkmale.entry(foto).or_default().abdruck = abdruck;
        }
    }

    pub fn schaerfe(&mut self, foto: FotoId, schaerfe: Option<f32>) {
        self.unterwegs = self.unterwegs.saturating_sub(1);
        for stand in self.ordner.values_mut() {
            stand.vergleichen = true;
            stand.ungesichert += usize::from(schaerfe.is_some());
        }
        if schaerfe.is_some() {
            self.merkmale.entry(foto).or_default().schaerfe = schaerfe;
        }
    }

    /// Ordnet neu, wo etwas dazugekommen ist. Die gerade angesehene Gruppe bleibt, wie sie ist,
    /// bis jemand weitergeht.
    pub fn ordnen(&mut self, z: &Zustand, schlange: &Schlange) -> Vec<Meldung> {
        let angesehen = match &z.vergleich {
            Some(vergleich) => vergleich.fotos.first(),
            None => z.aktuell(),
        };
        let mut meldungen = Vec::new();
        for (ordner, stand) in &mut self.ordner {
            let Some(fotos) = z.bestand.get(ordner) else {
                continue;
            };
            let gruppe = || {
                let info = fotos.iter().find(|f| Some(&f.id) == angesehen);
                info.and_then(|f| f.aehnlich)
            };
            let verlassen = stand.gehalten.is_some() && stand.gehalten != gruppe();
            if !stand.ordnen && !verlassen && !stand.vergleichen {
                continue;
            }
            let mut neu = fotos.clone();
            if stand.ordnen || verlassen {
                let abdruck = |id: &FotoId| self.merkmale.get(id)?.abdruck;
                gruppieren(&mut neu, abdruck, angesehen);
                stand.gehalten = gruppe().filter(|_| stand.ordnen || neu != *fotos);
                stand.ordnen = false;
                stand.neue = 0;
            }
            stand.vergleichen = false;
            verwackelte(&mut neu, &self.merkmale);

            // Schärfe zählt nur im Vergleich, also erst, wenn es ähnliche gibt.
            let ohne: Vec<_> = neu
                .iter()
                .filter(|f| f.aehnlich.is_some())
                .filter(|f| {
                    self.merkmale
                        .get(&f.id)
                        .is_none_or(|m| m.schaerfe.is_none())
                })
                .filter(|f| self.gefragt.insert(f.id.clone()))
                .map(|f| Arbeit::Schaerfe(f.clone()))
                .collect();
            self.unterwegs += ohne.len();
            schlange.merkmale(ohne, true);

            let fertig = self.unterwegs == 0 && stand.offen.is_empty() && stand.ungesichert > 0;
            if fertig || stand.ungesichert >= UNGESICHERTE {
                stand.ungesichert = 0;
                self.sicherung
                    .vormerken(ordner, auszug(&self.merkmale, fotos));
                let arbeit = Arbeit::MerkmaleSichern;
                schlange.einreihen(Stufe::Nebenbei, arbeit);
            }
            let geaendert = neu.into_iter().zip(fotos).filter(|(neu, alt)| neu != *alt);
            let geaendert: Vec<_> = geaendert.map(|(neu, _)| neu).collect();
            if !geaendert.is_empty() {
                meldungen.push(Meldung::FotosAusgewertet(geaendert));
            }
        }
        meldungen
    }

    /// Sichert beim Beenden, was noch nicht gesichert ist.
    pub fn sichern(&mut self, z: &Zustand, zwischen: &Zwischen) {
        for (ordner, stand) in &mut self.ordner {
            if let Some(fotos) = z.bestand.get(ordner)
                && std::mem::take(&mut stand.ungesichert) > 0
            {
                self.sicherung
                    .vormerken(ordner, auszug(&self.merkmale, fotos));
            }
        }
        self.sicherung.schreiben(zwischen);
    }

    pub fn urteile(&self, fotos: &[FotoId]) -> Vec<Urteil> {
        let schaerfen: Option<Vec<_>> = fotos
            .iter()
            .map(|id| self.merkmale.get(id)?.schaerfe)
            .collect();
        vergleichen(&schaerfen.unwrap_or_default())
    }

    pub fn schon_behalten(&self, z: &Zustand, foto: &FotoId) -> Option<FotoId> {
        let auswahl = z.aktiv()?;
        let merkmal = |info: &FotoInfo| {
            let zeit = info.aufnahme_bekannt.then_some(info.zeit);
            Some((self.merkmale.get(&info.id)?.abdruck?, zeit))
        };
        let hier = merkmal(z.foto(foto)?)?;
        let behalten = z
            .fotos(auswahl)
            .into_iter()
            .filter(|f| f.id != *foto && auswahl.entscheidung(&f.id) == Some(Entscheidung::Ja))
            .filter_map(|f| Some((&f.id, merkmal(f)?)));
        gruppen::schon_behalten(hier, behalten).cloned()
    }
}

fn auszug(merkmale: &Merkmale, fotos: &[FotoInfo]) -> Merkmale {
    let bekannt = fotos.iter().filter_map(|f| merkmale.get_key_value(&f.id));
    bekannt.map(|(id, m)| (id.clone(), *m)).collect()
}

/// Vergleicht die Schärfe in jeder Gruppe, von der alle Fotos gemessen sind.
fn verwackelte(fotos: &mut [FotoInfo], merkmale: &Merkmale) {
    let mut gruppen: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, foto) in fotos.iter_mut().enumerate() {
        match foto.aehnlich {
            Some(nummer) => gruppen.entry(nummer).or_default().push(i),
            None => foto.verwackelt = false,
        }
    }
    for gruppe in gruppen.into_values() {
        let schaerfen: Option<Vec<_>> = gruppe
            .iter()
            .map(|i| merkmale.get(&fotos[*i].id)?.schaerfe)
            .collect();
        if let Some(schaerfen) = schaerfen {
            for (i, urteil) in gruppe.into_iter().zip(vergleichen(&schaerfen)) {
                fotos[i].verwackelt = urteil == Urteil::Verwackelt;
            }
        }
    }
}
