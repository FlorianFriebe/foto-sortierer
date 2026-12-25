//! Aussuchen: entscheiden, zurücknehmen, springen.

use super::Lauf;
use crate::auswahl::{Entscheidung, FotoId, OrdnerWahl, Phase, Sammeln};
use crate::befehl::{Auftrag, Befehl, Hinweis};
use crate::verlauf::{self, Schritt, setzen};
use crate::zustand::{Ansicht, Dabei, Werkzeug, Zustand, ist_offen};

const LAGE_FEHLT: &str =
    "Ob dieses Foto quer oder hochkant ist, steht erst fest, wenn es geladen ist.";
const ZEIT_FEHLT: &str =
    "Wann dieses Foto aufgenommen wurde, steht erst fest, wenn es geladen ist.";

impl Lauf<'_> {
    pub(super) fn befehl_aussuchen(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::Entscheiden(entscheidung) => self.entscheiden(entscheidung),
            Befehl::Rueckgaengig => self.rueckgaengig(),
            Befehl::FotoZeigen(foto) => {
                let bekannt = self
                    .z
                    .aktiv()
                    .is_some_and(|a| self.z.fotos(a).iter().any(|f| f.id == foto));
                if bekannt && self.z.aktuell() != Some(&foto) {
                    self.z.vergleich = None;
                    self.anwaehlen(foto);
                }
            }
            Befehl::VorschauFotoZeigen(foto) => self.vorschau_foto_zeigen(foto),
            Befehl::ZuOrdnerSpringen(pfad) => self.zu_ordner(&pfad),
            Befehl::Vollansicht(an)
                if !an || (self.aktuell().is_some() && self.z.ansicht == Ansicht::Aussuchen) =>
            {
                if an && !self.z.vollansicht {
                    self.hinweis(Hinweis::Vollansicht);
                }
                self.z.vollansicht = an;
            }
            _ => {}
        }
    }

    /// Lädt ein Foto für die große Vorschau auf der Vorschauleiste (S20), ohne `aktuell` zu
    /// ändern. `None` stellt das normale Vorausladen um das aktuelle Foto wieder her.
    fn vorschau_foto_zeigen(&mut self, foto: Option<FotoId>) {
        if self.z.ansicht == Ansicht::Ansehen {
            // Seine Nachbarn liegen dort ohnehin bereit.
            let foto = foto.filter(|f| self.gezeigte().contains(f));
            foto.into_iter()
                .for_each(|f| self.auftrag(Auftrag::Laden(f)));
            return;
        }
        if self.z.ansicht != Ansicht::Aussuchen {
            return;
        }
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let fotos = self.z.fotos(a);
        let aktuell = a.aktuell.clone();
        match foto {
            Some(foto) => {
                let Some(hier) = fotos.iter().position(|f| f.id == foto) else {
                    return;
                };
                let anzahl = fotos.len();
                let mut reihe = vec![
                    fotos[hier].id.clone(),
                    fotos[(hier + 1) % anzahl].id.clone(),
                    fotos[(hier + anzahl - 1) % anzahl].id.clone(),
                ];
                if let Some(aktuell) = aktuell {
                    reihe.push(aktuell);
                }
                for id in reihe {
                    self.auftrag(Auftrag::Laden(id));
                }
            }
            None => {
                if let Some(aktuell) = aktuell {
                    self.auftrag(Auftrag::Laden(aktuell));
                }
            }
        }
    }

    /// Hält für ein Ja fest, wie das Foto gerade gezeigt wird. Ein späterer Vorschlag oder eine
    /// andere Vorgabe für den Rand ändert dann kein Bild mehr, das schon entschieden ist. War es noch
    /// gar nicht geladen, wartet das auf den Vorschlag, siehe [`Self::fruehes_ja_festhalten`].
    pub(super) fn vorschlag_festhalten(&mut self, foto: &FotoId) {
        let info = self.z.foto(foto).filter(|f| f.breite > 0);
        let (Some(info), Some(a)) = (info, self.z.aktiv()) else {
            return;
        };
        if self.z.einstellungen.bedienung.schlauer_ausschnitt && info.mitte(&a.rahmen).is_none() {
            return;
        }
        let vorschlag = self.z.vorschlag(&a.rahmen, Some(info));
        if let Some(a) = self.z.aktiv_mut() {
            let stand = a.fotos.entry(foto.clone()).or_default();
            stand.bearbeitung = Some(match stand.bearbeitung.take() {
                Some(b) => b.mit_vorschlag(&vorschlag),
                None => vorschlag,
            });
        }
    }

    pub(super) fn entscheiden(&mut self, entscheidung: Entscheidung) {
        if self.z.ansicht != Ansicht::Aussuchen {
            return;
        }
        let Some(foto) = self.aktuell() else {
            return;
        };
        if self.dabei(&foto) == Dabei::Nein {
            return self.foto_pruefen();
        }
        if self.z.foto(&foto).is_none() {
            return self.hinweis(Hinweis::FotoNichtDa);
        }
        if entscheidung == Entscheidung::Ja
            && let Some(grund) = self.kein_ja(&foto)
        {
            return self.hinweis(grund);
        }
        let vorher = self.ja_zahl();
        if entscheidung == Entscheidung::Ja {
            self.vorschlag_festhalten(&foto);
        }
        let mut phase = Phase::Aussuchen;
        self.auswahl_und_bilder(|a| {
            phase = a.phase;
            // Noch ein Ja im ersten Durchgang lässt einen fertigen Zuschnitt fertig
            let fertig = a.fotos.get(&foto).is_some_and(|f| f.zugeschnitten);
            let zugeschnitten =
                entscheidung == Entscheidung::Ja && (phase == Phase::Zuschneiden || fertig);
            let vorher = setzen(a, &foto, Some(entscheidung), zugeschnitten);
            a.verlauf.push(Schritt::Entschieden { vorher, phase });
        });
        self.ziel_pruefen(vorher);
        let naechstes = self.weiter(&foto);
        if naechstes.is_some()
            && phase == Phase::Aussuchen
            && self.z.werkzeug == Some(Werkzeug::Zuschnitt)
            && !self.z.einstellungen.bedienung.zuschnitt_offen_lassen
        {
            self.z.werkzeug = None;
        }
    }

    /// Warum es für dieses Foto noch kein Ja gibt. Jedes Ja fragt hier nach. Ein Nein geht immer,
    /// sonst käme an einem beschädigten Foto niemand vorbei.
    pub(super) fn kein_ja(&self, foto: &FotoId) -> Option<Hinweis> {
        if self.dabei(foto) == Dabei::Ja {
            return None;
        }
        let Some(info) = self.z.foto(foto) else {
            return Some(Hinweis::FotoNichtDa);
        };
        let eine_lage = self.z.aktiv().is_some_and(|a| a.sammeln != Sammeln::Beides);
        let grund = if eine_lage && info.lage().is_none() {
            LAGE_FEHLT
        } else {
            ZEIT_FEHLT
        };
        Some(Hinweis::Fehler(grund.into()))
    }

    /// Geht zum nächsten offenen Foto und meldet einen neuen Ordner.
    pub(super) fn weiter(&mut self, foto: &FotoId) -> Option<FotoId> {
        let naechstes = self.z.aktiv().and_then(|a| self.z.naechstes(a, Some(foto)));
        if let Some(naechstes) = &naechstes
            && let Some(ordner) = self.z.ordner_von(naechstes)
            && self.z.ordner_von(foto) != Some(ordner)
        {
            let name = OrdnerWahl::neu(ordner).name().to_owned();
            self.hinweis(Hinweis::WeiterMitOrdner(name));
        }
        self.zeigen(naechstes.clone());
        naechstes
    }

    pub(super) fn ja_zahl(&self) -> usize {
        self.z.aktiv().map_or(0, |a| self.z.zahlen(a).ja)
    }

    /// Meldet die Zielmenge genau dann, wenn sie gerade erreicht wurde.
    pub(super) fn ziel_pruefen(&mut self, vorher: usize) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        if let Some(ziel) = a.ziel
            && a.phase == Phase::Aussuchen
            && vorher < ziel as usize
            && self.ja_zahl() >= ziel as usize
        {
            self.hinweis(Hinweis::ZielErreicht(ziel));
        }
    }

    pub(super) fn rueckgaengig(&mut self) {
        if self.z.ansicht == Ansicht::Start {
            return self.start_rueckgaengig();
        }
        if self.z.vergleich.is_some() {
            return;
        }
        let letzter = self.z.aktiv().and_then(|a| a.verlauf.last());
        // in „Ansehen“ holt Rückgängig nur Entferntes zurück
        let erlaubt = match self.z.ansicht {
            Ansicht::Aussuchen => letzter.is_some(),
            Ansicht::Ansehen => matches!(letzter, Some(Schritt::Entfernt { .. })),
            Ansicht::Ordner => matches!(letzter, Some(Schritt::OrdnerZurueck { .. })),
            Ansicht::Start => false,
        };
        if !erlaubt {
            return self.hinweis(Hinweis::NichtsRueckgaengig);
        }
        let entfernt = match letzter {
            Some(Schritt::Entfernt { vorher }) => Some(vorher.len()),
            _ => None,
        };
        let am_foto = matches!(
            letzter,
            Some(Schritt::Begradigt { .. } | Schritt::Zurueckgesetzt { .. })
        );
        let gezeigt = |z: &Zustand| Some(z.bearbeitung(z.aktiv()?, z.aktuell()?));
        let vorher = gezeigt(self.z);
        let zweiter = self.im_zweiten_durchgang();
        let mut foto = None;
        self.auswahl_und_bilder(|a| foto = verlauf::rueckgaengig(a).flatten());
        if zweiter && !self.im_zweiten_durchgang() {
            // Zurück beim Aussuchen gehört der Zuschnitt nicht mehr dazu.
            self.z.werkzeug = None;
        }
        if let Some((vorher, neu)) = vorher.zip(gezeigt(self.z)) {
            self.ausschnitt_zeigen(&vorher, &neu);
        }
        if let Some(anzahl) = entfernt {
            self.hinweis(Hinweis::WiederDa(anzahl));
        }
        if am_foto && foto == self.aktuell() {
            // Es liegt schon da, Werkzeug und Ansicht bleiben
            foto = None;
        }
        match (self.z.ansicht, foto) {
            (Ansicht::Aussuchen, Some(foto)) if self.dabei(&foto) == Dabei::Nein => {
                self.foto_pruefen();
            }
            (Ansicht::Aussuchen, Some(foto)) => self.anwaehlen(foto),
            (Ansicht::Aussuchen, None) => {
                if let Some(foto) = self.aktuell() {
                    self.auftrag(Auftrag::Vorschau(foto));
                }
            }
            (_, foto) => {
                // ist gerade alles entschieden, geht es beim Aussuchen hier weiter
                self.auswahl(|a| {
                    if a.aktuell.is_none() {
                        a.aktuell = foto.filter(|f| ist_offen(a, f));
                    }
                });
            }
        }
    }

    /// Zeigt ein Foto, das jemand genau so haben will. Es bleibt liegen, auch nach einem Umweg.
    fn anwaehlen(&mut self, foto: FotoId) {
        self.z.angewaehlt = Some(foto.clone());
        self.zeigen(Some(foto));
    }

    pub(super) fn zu_ordner(&mut self, pfad: &str) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let im_ordner = self.z.ids_im_ordner(pfad);
        let fotos: Vec<_> = self
            .z
            .fotos(a)
            .into_iter()
            .map(|f| f.id.clone())
            .filter(|id| im_ordner.contains(id))
            .collect();
        let ziel = fotos
            .iter()
            .find(|id| ist_offen(a, id))
            .or(fotos.first())
            .cloned();
        if let Some(ziel) = ziel.filter(|f| Some(f) != self.z.aktuell()) {
            self.anwaehlen(ziel);
        }
    }
}
