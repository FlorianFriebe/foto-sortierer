//! Leise Töne beim Aussuchen, wenn sie eingeschaltet sind (B24).

use std::time::Duration;

use kern::auswahl::Entscheidung;
use kern::befehl::{Auftrag, Hinweis};
use kern::verlauf::Schritt;
use kern::zustand::{Werkzeug, Zustand};
use system::ton::{Ton, spielen};

use super::Rueckweg;

/// Merkt sich vor einem Befehl, was danach zu hören sein kann.
pub struct Horcher {
    an: bool,
    schritte: usize,
    werkzeug: Option<Werkzeug>,
    /// so viele sind im Vergleich gewählt
    gewaehlt: Option<usize>,
}

fn gewaehlt(z: &Zustand) -> Option<usize> {
    z.vergleich.as_ref().map(|v| v.gewaehlt.len())
}

impl Horcher {
    pub fn neu(z: &Zustand) -> Self {
        Self {
            an: z.einstellungen.bedienung.ton,
            schritte: z.aktiv().map_or(0, |a| a.verlauf.len()),
            werkzeug: z.werkzeug,
            gewaehlt: gewaehlt(z),
        }
    }

    fn ton(&self, z: &Zustand) -> Option<Ton> {
        let auswahl = z.aktiv()?;
        if auswahl.verlauf.len() < self.schritte {
            return Some(Ton::Rueckgaengig);
        }
        if auswahl.verlauf.len() > self.schritte {
            match auswahl.verlauf.last() {
                Some(Schritt::Entschieden { vorher, .. }) => {
                    return Some(match auswahl.entscheidung(&vorher.foto)? {
                        Entscheidung::Ja => Ton::Ja,
                        Entscheidung::Nein => Ton::Nein,
                    });
                }
                Some(Schritt::Gruppe(_)) => return Some(Ton::Ja),
                _ => {}
            }
        }
        if let Some((vorher, jetzt)) = self.gewaehlt.zip(gewaehlt(z))
            && vorher != jetzt
        {
            return Some(Ton::Wahl);
        }
        (z.werkzeug != self.werkzeug).then_some(if z.werkzeug.is_some() {
            Ton::Auf
        } else {
            Ton::Zu
        })
    }

    /// Nach dem Befehl.
    pub fn spielen(self, z: &Zustand, auftraege: &[Auftrag], rueckweg: &Rueckweg) {
        if !self.an {
            return;
        }
        if let Some(ton) = self.ton(z) {
            spielen(ton);
        }
        let ziel = |a: &Auftrag| matches!(a, Auftrag::Hinweis(Hinweis::ZielErreicht(_)));
        if auftraege.iter().any(ziel) {
            // erst, wenn das Foto weggeflogen ist
            rueckweg.im_hintergrund(|_| {
                std::thread::sleep(Duration::from_millis(340));
                spielen(Ton::Ziel);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use kern::einstellungen::Einstellungen;

    use super::*;

    /// Zu hören ist nur etwas, wenn der Schalter unter „Bedienung“ an ist, und das sofort.
    #[test]
    fn klingt_nur_wenn_eingeschaltet() {
        let zeit = kern::zustand::Zeit {
            ms: 0,
            uhr: chrono::NaiveDateTime::default(),
        };
        let mut z = Zustand::neu(Einstellungen::default(), vec![], zeit);
        assert!(!Horcher::neu(&z).an, "Vorgabe ist aus");
        z.einstellungen.bedienung.ton = true;
        assert!(Horcher::neu(&z).an);
    }
}
