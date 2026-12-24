//! Rückgängig. Jeder Schritt merkt sich, was vorher galt.
//!
//! Neues kommt immer ans Ende, auch wenn ein Foto noch einmal entschieden wird. Rückwärts
//! gelesen führt der Verlauf deshalb genau zum Anfang zurück.

use serde::{Deserialize, Serialize};

use crate::auswahl::{Auswahl, Bearbeitung, Entscheidung, FotoId, Phase};

/// Was vor einem Schritt zu einem Foto galt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vorher {
    pub foto: FotoId,
    pub entscheidung: Option<Entscheidung>,
    #[serde(default)]
    pub zugeschnitten: bool,
    #[serde(default)]
    pub bleibt: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Schritt {
    /// Ja oder Nein zu einem Foto
    Entschieden { vorher: Vorher, phase: Phase },
    /// Mehrere zusammen, etwa nach „Ähnliche vergleichen“
    Gruppe(Vec<Schritt>),
    /// In „Ansehen“ aus der Auswahl genommen
    Entfernt { vorher: Vec<Vorher> },
    /// „Neins noch einmal zeigen“ oder „Ganz von vorn“
    OrdnerZurueck { ordner: String, vorher: Vec<Vorher> },
    /// Bearbeitung auf andere Fotos übertragen
    Uebertragen {
        vorher: Vec<(FotoId, Option<Bearbeitung>)>,
        /// Was übertragen wurde. Bei [`Bearbeitung::zuschnitt_offen`] war es nur das Licht. Fehlt in
        /// älteren Ständen.
        #[serde(default)]
        werte: Option<Box<Bearbeitung>>,
    },
    /// Horizont gerade gerichtet, gezeichnet oder von allein
    Begradigt {
        foto: FotoId,
        vorher: Option<Bearbeitung>,
        nachher: Bearbeitung,
        phase: Phase,
    },
    /// Mit 0 oder Knopf zurückgesetzt, `licht` beim Anpassen, sonst Drehung und Ausschnitt
    Zurueckgesetzt {
        foto: FotoId,
        vorher: Option<Bearbeitung>,
        nachher: Bearbeitung,
        licht: bool,
        phase: Phase,
    },
}

impl Schritt {
    /// Geht alle Fotos durch, von denen der Schritt handelt.
    pub(crate) fn kennungen(&mut self, tun: &mut dyn FnMut(&mut FotoId)) {
        match self {
            Self::Entschieden { vorher, .. } => tun(&mut vorher.foto),
            Self::Begradigt { foto, .. } | Self::Zurueckgesetzt { foto, .. } => tun(foto),
            Self::Gruppe(schritte) => schritte.iter_mut().for_each(|s| s.kennungen(tun)),
            Self::Entfernt { vorher } | Self::OrdnerZurueck { vorher, .. } => {
                vorher.iter_mut().for_each(|v| tun(&mut v.foto));
            }
            Self::Uebertragen { vorher, .. } => vorher.iter_mut().for_each(|(foto, _)| tun(foto)),
        }
    }
}

/// Setzt eine Entscheidung und gibt zurück, was vorher galt.
pub(crate) fn setzen(
    auswahl: &mut Auswahl,
    foto: &FotoId,
    entscheidung: Option<Entscheidung>,
    zugeschnitten: bool,
) -> Vorher {
    let stand = auswahl.fotos.entry(foto.clone()).or_default();
    let vorher = Vorher {
        foto: foto.clone(),
        entscheidung: stand.entscheidung,
        zugeschnitten: stand.zugeschnitten,
        bleibt: stand.bleibt,
    };
    stand.entscheidung = entscheidung;
    stand.zugeschnitten = zugeschnitten;
    stand.bleibt = false;
    auswahl.aufraeumen(foto);
    vorher
}

fn herstellen(auswahl: &mut Auswahl, vorher: Vorher) {
    let stand = auswahl.fotos.entry(vorher.foto.clone()).or_default();
    stand.entscheidung = vorher.entscheidung;
    stand.zugeschnitten = vorher.zugeschnitten;
    stand.bleibt = vorher.bleibt;
    auswahl.aufraeumen(&vorher.foto);
}

/// Setzt zurück, was seit dem Übertragen unverändert ist. Notizen und alles, was danach noch
/// eingestellt wurde, bleiben. Der Ausschnitt zählt als Ganzes.
fn ohne_uebertragenes(
    mut b: Bearbeitung,
    alt: Option<Bearbeitung>,
    werte: Option<&Bearbeitung>,
) -> Option<Bearbeitung> {
    let unberuehrt = Bearbeitung {
        zuschnitt_offen: true,
        ..Bearbeitung::default()
    };
    let war_leer = alt.is_none();
    let alt = alt.unwrap_or_else(|| unberuehrt.clone());
    let werte = werte.cloned().unwrap_or_else(|| b.clone());
    if b.licht.automatisch == werte.licht.automatisch {
        b.licht.automatisch = alt.licht.automatisch;
    }
    for (jetzt, uebertragen, vorher) in [
        (&mut b.licht.hell, werte.licht.hell, alt.licht.hell),
        (
            &mut b.licht.kontrast,
            werte.licht.kontrast,
            alt.licht.kontrast,
        ),
        (&mut b.licht.waerme, werte.licht.waerme, alt.licht.waerme),
        (
            &mut b.licht.saettigung,
            werte.licht.saettigung,
            alt.licht.saettigung,
        ),
    ] {
        if *jetzt == uebertragen {
            *jetzt = vorher;
        }
    }
    if !werte.zuschnitt_offen && !b.zuschnitt_offen && b.zuschnitt() == werte.zuschnitt() {
        b.zuschnitt_von(&alt);
    }
    (!war_leer || b != unberuehrt).then_some(b)
}

/// Stellt her, was das Zurücksetzen genommen hat. Alles andere bleibt, wie es inzwischen ist.
fn ohne_zuruecksetzen(b: &mut Bearbeitung, alt: Option<Bearbeitung>, licht: bool) {
    let alt = alt.unwrap_or_else(|| Bearbeitung {
        zuschnitt_offen: true,
        ..Bearbeitung::default()
    });
    if licht {
        b.licht = alt.licht;
        return;
    }
    // Der Rand gehört nicht dazu. Gilt gerade der Vorschlag, steht dort nur ein Platzhalter.
    let rand = if b.zuschnitt_offen { alt.rand } else { b.rand };
    b.drehung = alt.drehung;
    b.zuschnitt_von(&alt);
    b.rand = rand;
}

/// Nimmt einen Schritt zurück. Liefert das Foto, das danach zu zeigen ist.
fn zuruecknehmen(auswahl: &mut Auswahl, schritt: Schritt) -> Option<FotoId> {
    match schritt {
        Schritt::Entschieden { vorher, phase } => {
            let foto = vorher.foto.clone();
            herstellen(auswahl, vorher);
            auswahl.phase = phase;
            Some(foto)
        }
        // von hinten nach vorn, gezeigt wird das erste Foto der Gruppe
        Schritt::Gruppe(schritte) => schritte
            .into_iter()
            .rev()
            .filter_map(|schritt| zuruecknehmen(auswahl, schritt))
            .last(),
        Schritt::Entfernt { vorher } | Schritt::OrdnerZurueck { vorher, .. } => {
            let erstes = vorher.first().map(|v| v.foto.clone());
            for vorher in vorher.into_iter().rev() {
                herstellen(auswahl, vorher);
            }
            erstes
        }
        Schritt::Uebertragen { vorher, werte } => {
            for (foto, alt) in vorher {
                let stand = auswahl.fotos.entry(foto.clone()).or_default();
                stand.bearbeitung = match stand.bearbeitung.take() {
                    Some(jetzt) => ohne_uebertragenes(jetzt, alt, werte.as_deref()),
                    None => alt,
                };
                auswahl.aufraeumen(&foto);
            }
            None
        }
        Schritt::Begradigt {
            foto,
            vorher,
            nachher,
            phase,
        } => {
            let stand = auswahl.fotos.entry(foto.clone()).or_default();
            match &mut stand.bearbeitung {
                // Was seitdem noch geändert wurde, bleibt
                Some(b) if *b != nachher => {
                    b.begradigen = vorher.map_or(0.0, |v| v.begradigen);
                }
                b => *b = vorher,
            }
            auswahl.aufraeumen(&foto);
            auswahl.phase = phase;
            Some(foto)
        }
        Schritt::Zurueckgesetzt {
            foto,
            vorher,
            nachher,
            licht,
            phase,
        } => {
            let stand = auswahl.fotos.entry(foto.clone()).or_default();
            match &mut stand.bearbeitung {
                Some(b) if *b != nachher => ohne_zuruecksetzen(b, vorher, licht),
                b => *b = vorher,
            }
            auswahl.aufraeumen(&foto);
            auswahl.phase = phase;
            Some(foto)
        }
    }
}

/// Nimmt den letzten Schritt zurück. `None`, wenn es keinen gibt.
pub(crate) fn rueckgaengig(auswahl: &mut Auswahl) -> Option<Option<FotoId>> {
    let schritt = auswahl.verlauf.pop()?;
    Some(zuruecknehmen(auswahl, schritt))
}
