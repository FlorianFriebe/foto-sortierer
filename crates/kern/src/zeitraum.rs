//! Zeitraum einer Auswahl und die Säulen je Monat (N1).

use chrono::{Datelike, Months, NaiveDate};

use crate::auswahl::{Zeitraum, ZeitraumArt};

pub const MONATE: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

/// Ein Monat eines Jahres, geordnet nach der Zeit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Monat {
    pub jahr: i32,
    /// 1 bis 12
    pub monat: u32,
}

impl Monat {
    pub fn von(tag: NaiveDate) -> Self {
        Self {
            jahr: tag.year(),
            monat: tag.month(),
        }
    }

    fn naechster(self) -> Self {
        if self.monat >= 12 {
            Self {
                jahr: self.jahr + 1,
                monat: 1,
            }
        } else {
            Self {
                monat: self.monat + 1,
                ..self
            }
        }
    }

    pub fn erster(self) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(self.jahr, self.monat, 1)
    }

    pub fn letzter(self) -> Option<NaiveDate> {
        self.erster()?
            .checked_add_months(Months::new(1))?
            .pred_opt()
    }

    /// „Juli 2025“
    pub fn text(self) -> String {
        let name = MONATE.get(self.monat.saturating_sub(1) as usize);
        format!("{} {}", name.unwrap_or(&"?"), self.jahr)
    }
}

/// Eine Säule: Fotos des Monats und wie viele davon im Zeitraum liegen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Saeule {
    pub monat: Monat,
    pub fotos: usize,
    pub gewaehlt: usize,
}

/// Summen je Monat vom ersten bis zum letzten Foto, auch für Monate ohne Fotos.
pub fn saeulen(
    tage: impl IntoIterator<Item = NaiveDate>,
    zeitraum: &Zeitraum,
    heute: NaiveDate,
) -> Vec<Saeule> {
    let mut summen = std::collections::BTreeMap::new();
    for tag in tage {
        let (fotos, gewaehlt) = summen.entry(Monat::von(tag)).or_insert((0, 0));
        *fotos += 1;
        *gewaehlt += usize::from(zeitraum.enthaelt(tag, heute));
    }
    let (Some((&erster, _)), Some((&letzter, _))) =
        (summen.first_key_value(), summen.last_key_value())
    else {
        return Vec::new();
    };
    std::iter::successors(Some(erster), |m| Some(m.naechster()))
        .take_while(|m| *m <= letzter)
        .map(|monat| {
            let (fotos, gewaehlt) = summen.get(&monat).copied().unwrap_or_default();
            Saeule {
                monat,
                fotos,
                gewaehlt,
            }
        })
        .collect()
}

impl Zeitraum {
    /// Einen Monat antippen oder über mehrere ziehen, in beiden Richtungen.
    pub fn aus_monaten(self, von: Monat, bis: Monat) -> Self {
        let (von, bis) = (von.min(bis), von.max(bis));
        if von == bis {
            Self {
                art: ZeitraumArt::Monat,
                jahr: von.jahr,
                monat: von.monat,
                ..self
            }
        } else {
            Self {
                art: ZeitraumArt::Eigener,
                von: von.erster(),
                bis: bis.letzter(),
                ..self
            }
        }
    }

    /// Setzt „Von“. Liegt es nach „Bis“, zieht „Bis“ mit.
    pub fn mit_von(mut self, von: Option<NaiveDate>) -> Self {
        self.von = von;
        if von.zip(self.bis).is_some_and(|(von, bis)| von > bis) {
            self.bis = von;
        }
        self
    }

    /// Setzt „Bis“. Liegt es vor „Von“, zieht „Von“ mit.
    pub fn mit_bis(mut self, bis: Option<NaiveDate>) -> Self {
        self.bis = bis;
        if self.von.zip(bis).is_some_and(|(von, bis)| von > bis) {
            self.von = bis;
        }
        self
    }
}

/// „Juli 2025“ oder „Juli 2025 bis März 2026“, leer ohne Fotos.
pub fn spanne(tage: impl IntoIterator<Item = NaiveDate>) -> String {
    let mut monate = tage.into_iter().map(Monat::von);
    let Some(erster) = monate.next() else {
        return String::new();
    };
    let (von, bis) = monate.fold((erster, erster), |(a, b), m| (a.min(m), b.max(m)));
    if von == bis {
        von.text()
    } else {
        format!("{} bis {}", von.text(), bis.text())
    }
}
