//! Was aus dem Bilderrahmen-Swiper kommt (N10). Gelesen und übersetzt wird es in `ablage`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::auswahl::{Auswahl, AuswahlId};
use crate::einstellungen::Einstellungen;

/// Steht in [`OrdnerWahl::mehr`](crate::auswahl::OrdnerWahl::mehr), solange der Ordner beim
/// Übernehmen nicht erreichbar war. Seine Entscheidungen lassen sich dann noch nachholen.
pub const FEHLT: &str = "vorgaenger_fehlt";

/// Was der Bilderrahmen-Swiper gespeichert hat, gezählt für die Karte auf der Startseite.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fund {
    pub auswahlen: usize,
    pub ja: usize,
    pub nein: usize,
    /// behaltene Fotos mit gespeicherter Bearbeitung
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
    /// Was sich nicht übernehmen ließ, in Worten
    pub rest: Vec<String>,
}

/// Wie weit die Übernahme ist. Steht in den Einstellungen und übersteht so den Neustart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Merker {
    /// Diese Auswahlen kamen schon herüber. Wer eine davon entfernt, bekommt sie nicht wieder.
    pub auswahlen: BTreeSet<AuswahlId>,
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
