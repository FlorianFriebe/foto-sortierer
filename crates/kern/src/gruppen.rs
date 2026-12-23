//! Ähnliche Fotos zusammenfassen und doppelte erkennen, mit den Grenzen des Vorgängers.

use chrono::{NaiveDateTime, TimeDelta};

use crate::auswahl::FotoId;
use crate::zustand::FotoInfo;

/// Bis zu diesem Abstand gehören Aufnahmen immer zusammen.
const SERIE: TimeDelta = TimeDelta::seconds(2);
/// Danach ist es eher ein neues Motiv, auch wenn es ähnlich aussieht.
const MOTIV: TimeDelta = TimeDelta::minutes(10);
/// So viele der 64 Bit dürfen bei ähnlichen Fotos verschieden sein.
const AEHNLICH: u32 = 10;
/// Fast identisch
const GLEICH: u32 = 1;
/// Ähnlich genug für ein doppeltes Foto, wenn auch die Aufnahmezeit gleich ist
const GLEICH_MIT_ZEIT: u32 = 6;

/// In wie vielen Bit sich zwei Fingerabdrücke unterscheiden.
pub fn abstand(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Dasselbe Foto noch einmal, zum Beispiel als Kopie in einem anderen Ordner?
pub fn doppelt(a: u64, b: u64, gleiche_zeit: bool) -> bool {
    let grenze = if gleiche_zeit {
        GLEICH_MIT_ZEIT
    } else {
        GLEICH
    };
    abstand(a, b) <= grenze
}

/// Fingerabdruck und Aufnahmezeit, wenn sie bekannt ist.
pub type Merkmal = (u64, Option<NaiveDateTime>);

/// Das ähnlichste der schon behaltenen Fotos, wenn es dasselbe Motiv zeigt.
pub fn schon_behalten<'a>(
    foto: Merkmal,
    behalten: impl IntoIterator<Item = (&'a FotoId, Merkmal)>,
) -> Option<&'a FotoId> {
    behalten
        .into_iter()
        .filter(|(_, (abdruck, zeit))| {
            doppelt(foto.0, *abdruck, foto.1.is_some() && foto.1 == *zeit)
        })
        .min_by_key(|(_, (abdruck, _))| abstand(foto.0, *abdruck))
        .map(|(id, _)| id)
}

/// Gibt ähnlichen Fotos eines Ordners dieselbe Nummer. Die Fotos sind nach Zeit geordnet,
/// Nachbarn gehören zusammen, wenn sie kurz nacheinander entstanden sind oder sich ähnlich sehen.
///
/// Fingerabdrücke kommen nach und nach dazu, dann wird neu gruppiert. Die Gruppe mit dem Foto
/// `angesehen` bleibt dabei, wie sie ist, sonst wechseln beim Vergleichen die Bilder.
pub fn gruppieren(
    fotos: &mut [FotoInfo],
    abdruck: impl Fn(&FotoId) -> Option<u64>,
    angesehen: Option<&FotoId>,
) {
    let fest = angesehen
        .and_then(|id| fotos.iter().find(|foto| foto.id == *id))
        .and_then(|foto| foto.aehnlich);
    let ist_fest = |foto: &FotoInfo| fest.is_some() && foto.aehnlich == fest;
    let abdruecke: Vec<_> = fotos.iter().map(|foto| abdruck(&foto.id)).collect();
    let mut gruppen: Vec<Vec<usize>> = Vec::new();
    let feste: Vec<_> = (0..fotos.len()).filter(|i| ist_fest(&fotos[*i])).collect();
    let mut vorher: Option<usize> = None;
    for i in (0..fotos.len()).filter(|i| !ist_fest(&fotos[*i])) {
        let dazu = vorher.filter(|v| {
            v + 1 == i && zusammen((&fotos[*v], abdruecke[*v]), (&fotos[i], abdruecke[i]))
        });
        match gruppen.last_mut() {
            Some(gruppe) if dazu.is_some() => gruppe.push(i),
            _ => gruppen.push(vec![i]),
        }
        vorher = Some(i);
    }
    gruppen.push(feste);
    for gruppe in gruppen {
        let nummer = gruppe.first().filter(|_| gruppe.len() > 1);
        let nummer = nummer.and_then(|erstes| u32::try_from(*erstes).ok());
        for i in gruppe {
            fotos[i].aehnlich = nummer;
        }
    }
}

fn zusammen(a: (&FotoInfo, Option<u64>), b: (&FotoInfo, Option<u64>)) -> bool {
    let dazwischen = (b.0.zeit - a.0.zeit).abs();
    // Kopierte Dateien haben oft dieselbe Zeit, das macht sie noch nicht zu einer Serie
    let serie = a.0.aufnahme_bekannt && b.0.aufnahme_bekannt && dazwischen <= SERIE;
    let motiv = || matches!((a.1, b.1), (Some(a), Some(b)) if abstand(a, b) <= AEHNLICH);
    serie || dazwischen <= MOTIV && motiv()
}
