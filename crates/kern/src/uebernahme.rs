//! Was aus dem Bilderrahmen-Swiper kommt (N10). Gelesen und übersetzt wird es in `ablage`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::anwenden::ersetzen::vergleichbar;
use crate::anwenden::start::{foto_id_teile, ohne_laufwerk, relativ_zu};
use crate::auswahl::{Auswahl, AuswahlId, FotoId, OrdnerWahl};
use crate::einstellungen::Einstellungen;

/// Unter diesem Namen steht [`Stammt`] in [`OrdnerWahl::mehr`].
const STAMMT: &str = "vorgaenger";
/// Unter diesem Namen steht in [`FotoStand::mehr`](crate::auswahl::FotoStand::mehr), dass ein Foto
/// hier wieder offen ist, für das noch eine alte Entscheidung kommen könnte.
const SELBST_OFFEN: &str = "vorgaenger_offen";

/// Woher ein übernommener Ordner kommt und was davon noch fehlt. Daran erkennt ein zweites
/// Übernehmen, was schon da ist, auch wenn es dort inzwischen in einer anderen Auswahl steht.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stammt {
    /// Zielordner, zu dem die Entscheidungen dort gehören
    pub ziel: String,
    /// So hieß der Ordner dort
    pub ordner: String,
    pub fehlt: Fehlt,
    /// Hier hat jemand einen anderen Ordner dafür gewählt. Der bleibt.
    pub ersetzt: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fehlt {
    #[default]
    Nichts,
    /// Der Ordner war nicht erreichbar.
    Ordner,
    /// Die Entscheidungen ließen sich nicht lesen.
    Entscheidungen,
    /// Namen einzelner Fotos in Kleinbuchstaben
    Fotos {
        /// Das Foto war nicht da.
        weg: BTreeSet<String>,
        /// Die Entscheidung war nicht zu lesen.
        unlesbar: BTreeSet<String>,
    },
}

impl Fehlt {
    pub fn fotos(weg: BTreeSet<String>, unlesbar: BTreeSet<String>) -> Self {
        if weg.is_empty() && unlesbar.is_empty() {
            return Self::Nichts;
        }
        Self::Fotos { weg, unlesbar }
    }

    pub(crate) fn alles(&self) -> bool {
        matches!(self, Self::Ordner | Self::Entscheidungen)
    }

    /// Steht die Entscheidung zu diesem Foto noch aus?
    pub(crate) fn auch(&self, name: &str) -> bool {
        match self {
            Self::Nichts => false,
            Self::Ordner | Self::Entscheidungen => true,
            Self::Fotos { weg, unlesbar } => weg.contains(name) || unlesbar.contains(name),
        }
    }
}

impl Stammt {
    pub fn von(ordner: &OrdnerWahl) -> Option<Self> {
        Self::deserialize(ordner.mehr.get(STAMMT)?).ok()
    }

    pub fn merken(&self, ordner: &mut OrdnerWahl) {
        if let Ok(wert) = serde_json::to_value(self) {
            ordner.mehr.insert(STAMMT.into(), wert);
        }
    }

    /// Derselbe Ordner für denselben Zielordner heißt immer gleich.
    pub(crate) fn schluessel(&self) -> String {
        format!(
            "{}|{}",
            vergleichbar(&self.ziel),
            vergleichbar(&self.ordner)
        )
    }
}

/// Name eines Fotos, das direkt in diesem Ordner liegt.
pub(crate) fn name_in<'a>(foto: &'a FotoId, ordner: &str) -> Option<&'a str> {
    let (pfad, _) = foto_id_teile(foto)?;
    let name = relativ_zu(pfad, &ohne_laufwerk(ordner))?;
    (!name.contains('\\')).then_some(name)
}

/// Hält fest, dass jemand dieses Foto hier wieder auf offen gestellt hat. Sonst sähe es aus wie
/// eines, zu dem die alte Entscheidung noch fehlt. Gibt zurück, ob das nötig war.
pub(crate) fn offen_festhalten(a: &mut Auswahl, foto: &FotoId) -> bool {
    let wartet = |o: &OrdnerWahl| {
        let name = o.mehr.contains_key(STAMMT).then(|| name_in(foto, &o.pfad));
        name.flatten()
            .is_some_and(|name| Stammt::von(o).is_some_and(|s| s.fehlt.auch(name)))
    };
    if !a.ordner.iter().any(wartet) {
        return false;
    }
    let stand = a.fotos.entry(foto.clone()).or_default();
    stand.mehr.insert(SELBST_OFFEN.into(), true.into());
    true
}

/// Was in den übernommenen Auswahlen noch fehlt, in Worten.
pub fn fehlt_noch<'a>(auswahlen: impl IntoIterator<Item = &'a Auswahl>) -> Vec<String> {
    let (mut weg, mut ersetzt) = (BTreeSet::new(), BTreeSet::new());
    let mut fotos = BTreeMap::new();
    for ordner in auswahlen.into_iter().flat_map(|a| &a.ordner) {
        let Some(stammt) = Stammt::von(ordner) else {
            continue;
        };
        match stammt.fehlt {
            Fehlt::Ordner if stammt.ersetzt => {
                ersetzt.insert((&ordner.pfad, stammt.ordner));
            }
            Fehlt::Ordner => {
                weg.insert(stammt.ordner);
            }
            Fehlt::Fotos { weg, .. } if !weg.is_empty() => {
                fotos.insert(&ordner.pfad, weg.len());
            }
            // Dass sie unlesbar sind, steht schon im Rest.
            _ => {}
        }
    }
    let mut saetze = Vec::new();
    if !weg.is_empty() {
        let pfade: Vec<_> = weg.into_iter().collect();
        saetze.push(format!(
            "Nicht erreichbar: {}. Schließ das Laufwerk an und übernimm noch einmal.",
            pfade.join(", ")
        ));
    }
    saetze.extend(ersetzt.into_iter().map(|(hier, dort)| {
        format!(
            "Für {hier} fehlen noch die Entscheidungen aus {dort}. Ist der Ordner wieder da, \
             übernimm noch einmal."
        )
    }));
    saetze.extend(fotos.into_iter().map(|(ordner, anzahl)| match anzahl {
        1 => format!("In {ordner} fehlt 1 entschiedenes Foto. Es ist verschoben oder gelöscht."),
        n => {
            format!("In {ordner} fehlen {n} entschiedene Fotos. Sie sind verschoben oder gelöscht.")
        }
    }));
    saetze
}

/// Was der Bilderrahmen-Swiper gespeichert hat, gezählt für die Karte auf der Startseite.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fund {
    pub auswahlen: usize,
    pub ja: usize,
    pub nein: usize,
    /// behaltene Fotos, an denen etwas verändert ist
    pub bearbeitet: usize,
    pub orte: usize,
    pub stile: usize,
    pub vorlagen: usize,
    pub tasten: usize,
    /// Dateien und Angaben, die sich nicht lesen ließen, in Worten
    pub unlesbar: Vec<String>,
}

impl Fund {
    /// Gibt es überhaupt etwas zu übernehmen oder zu melden?
    pub fn ist_leer(&self) -> bool {
        *self == Self::default()
    }
}

/// Alles Übernommene, fertig übersetzt.
#[derive(Clone, Debug, PartialEq)]
pub struct Uebernahme {
    /// zuletzt benutzte zuerst
    pub auswahlen: Vec<Auswahl>,
    /// Übernommen wird daraus nur, was im neuen Programm noch nicht eingestellt ist.
    pub einstellungen: Einstellungen,
    /// Alle Einstellungen ließen sich lesen. Beim nächsten Mal kommen sie nicht noch einmal.
    pub einstellungen_ganz: bool,
    /// Was sich nicht übernehmen ließ, in Worten. Was in den Auswahlen fehlt, sagt [`fehlt_noch`].
    pub rest: Vec<String>,
}

/// Wie weit die Übernahme ist. Steht in den Einstellungen und übersteht so den Neustart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Merker {
    /// Diese Kennungen sind vergeben, auch wenn es die Auswahl nicht mehr gibt.
    pub auswahlen: BTreeSet<AuswahlId>,
    /// Diese Ordner kamen schon herüber, siehe [`Stammt`]. Wer einen davon oder seine Auswahl
    /// entfernt, bekommt ihn nicht wieder.
    pub ordner: BTreeSet<String>,
    /// Die Einstellungen kamen vollständig herüber.
    pub einstellungen: bool,
    /// mindestens einmal übernommen
    pub uebernommen: bool,
    /// Was beim letzten Mal übrig blieb
    pub rest: Vec<String>,
    /// Die Karte ist weg: Alles ist da, oder jemand will es nicht.
    pub fertig: bool,
}

impl Merker {
    pub(crate) fn ist_leer(&self) -> bool {
        *self == Self::default()
    }
}

/// Der Vorgänger auf der Startseite. Gibt es nur, solange die Karte zu sehen ist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vorgaenger {
    pub fund: Fund,
    /// wird gerade übernommen
    pub laeuft: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auswahl::Entscheidung;
    use crate::verlauf::{Schritt, rueckgaengig, setzen};
    use chrono::NaiveDate;

    /// Solange noch etwas nachkommen kann, sieht „hier zurückgenommen“ anders aus als „noch nie
    /// gesehen“. Danach bleibt der Stand so klein wie sonst.
    #[test]
    fn wieder_offen_bleibt_unterscheidbar() {
        let tag = NaiveDate::from_ymd_opt(2025, 7, 1).unwrap();
        let foto = FotoId::neu("D:\\Meer\\IMG_1.jpg", 1, 1);
        for (fehlt, bleibt) in [
            (Fehlt::Entscheidungen, true),
            (Fehlt::fotos(["img_1.jpg".into()].into(), [].into()), true),
            (Fehlt::fotos(["img_2.jpg".into()].into(), [].into()), false),
            (Fehlt::Nichts, false),
        ] {
            let uhr = tag.and_hms_opt(12, 0, 0).unwrap();
            let mut a = Auswahl::neu(AuswahlId("a".into()), uhr);
            a.ordner = vec![OrdnerWahl::neu("D:\\Meer")];
            let stammt = Stammt {
                ordner: "D:\\Meer".into(),
                fehlt,
                ..Default::default()
            };
            stammt.merken(&mut a.ordner[0]);
            let vorher = setzen(&mut a, &foto, Some(Entscheidung::Nein), false);
            let phase = a.phase;
            a.verlauf.push(Schritt::Entschieden { vorher, phase });
            rueckgaengig(&mut a);
            assert_eq!(a.entscheidung(&foto), None);
            assert_eq!(a.fotos.contains_key(&foto), bleibt, "{stammt:?}");
        }
    }
}
