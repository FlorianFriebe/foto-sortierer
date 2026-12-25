//! Die einzige Stelle, die den Zustand ändert. Ohne Dateien und ohne Uhr.

mod angaben;
mod ansehen;
mod aussuchen;
mod durchgang;
mod ersetzen;
mod im_ziel;
mod licht;
mod meldungen;
mod ordner;
mod programm;
pub(crate) mod start;
mod text;
mod uebergabe;
mod uebernahme;
mod vergleich;
mod vorlagen;
mod zuschnitt;

use crate::auswahl::{Auswahl, AuswahlId, Baustein, Bearbeitung, Entscheidung, FotoId, FotoStand};
use crate::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use crate::zustand::{
    Ansehen, Ansicht, Dabei, Nachbearbeitung, Werkzeug, Zeit, Zustand, ist_offen,
};

/// Längere Pausen zählen nicht zur Dauer des Aussuchens.
const PAUSE_MS: u64 = 60_000;

/// Führt einen Befehl aus und sagt, was die Arbeiter danach zu tun haben.
pub fn anwenden(z: &mut Zustand, befehl: Befehl, jetzt: Zeit) -> Vec<Auftrag> {
    let vergangen = jetzt.ms.saturating_sub(z.jetzt.ms);
    z.jetzt = jetzt;
    // Auf der Schlussseite ist die Arbeit getan, dort steht die Dauer.
    if z.ansicht == Ansicht::Aussuchen
        && let Some(auswahl) = z.aktiv_mut().filter(|a| a.aktuell.is_some())
    {
        auswahl.dauer_ms += vergangen.min(PAUSE_MS);
    }
    let ausgesucht = (z.ansicht == Ansicht::Aussuchen && z.entwurf.is_none())
        .then(|| z.offen.clone())
        .flatten();
    let mut lauf = Lauf {
        z,
        auftraege: Vec::new(),
    };
    let echt = !nur_buchfuehrung(lauf.z, &befehl);
    lauf.ausfuehren(befehl);
    lauf.markierung_nachfuehren();
    // Erst beim Verlassen von „Aussuchen“, vorher würden die Dateien ständig umbenannt.
    if let Some(id) = ausgesucht
        && lauf.z.ansicht != Ansicht::Aussuchen
        && lauf
            .z
            .auswahlen
            .iter()
            .any(|a| a.id == id && a.ablage.name.teile.contains(&Baustein::Nummer))
    {
        lauf.auftrag(Auftrag::Nummerieren(id));
    }
    if echt {
        lauf.folge_zaehlen();
    }
    lauf.auftraege
}

struct Lauf<'a> {
    z: &'a mut Zustand,
    auftraege: Vec<Auftrag>,
}

/// Sichert der Befehl höchstens, wo jemand gerade ist oder wo ein fertiges Bild liegt? Ein solcher
/// Stand ist nicht neuer als eine Kopie, in der mehr entschieden ist. Im Zweifel `false`.
fn nur_buchfuehrung(z: &Zustand, befehl: &Befehl) -> bool {
    match befehl {
        // Mit einem Entwurf oder noch ungelesenen Ordnern ändern diese Befehle wirklich etwas.
        Befehl::Startseite | Befehl::Weitermachen(_) | Befehl::AnsichtOeffnen(_) => {
            z.entwurf.is_none() && z.angefordert.is_empty()
        }
        Befehl::FotoZeigen(_) => true,
        Befehl::Gemeldet(Meldung::OrdnerGelesen { neu_fuer, .. }) => {
            neu_fuer.is_none() && z.angefordert.is_empty()
        }
        Befehl::Gemeldet(meldung) => matches!(
            meldung,
            Meldung::FotoAusgewertet(_)
                | Meldung::FotosAusgewertet(_)
                | Meldung::Abgelegt { .. }
                | Meldung::StandImZiel { .. }
        ),
        _ => false,
    }
}

impl Lauf<'_> {
    fn auftrag(&mut self, auftrag: Auftrag) {
        if !self.auftraege.contains(&auftrag) {
            self.auftraege.push(auftrag);
        }
    }

    /// Jeder geänderte Stand ist neuer als alle davor. Hier, damit es keine Änderung vergisst,
    /// auch nicht Umbenennen oder Zurücknehmen.
    fn folge_zaehlen(&mut self) {
        for auswahl in &mut self.z.auswahlen {
            let gesichert = self.auftraege.iter().any(|auftrag| {
                matches!(auftrag, Auftrag::StandSichern(id) | Auftrag::StandSofortSichern(id)
                    if *id == auswahl.id)
            });
            if gesichert {
                auswahl.weiterzaehlen(&self.z.lauf);
            }
        }
    }

    fn hinweis(&mut self, hinweis: Hinweis) {
        self.auftrag(Auftrag::Hinweis(hinweis));
    }

    /// Ändert die aktive Auswahl und sichert sie. Ein Entwurf wird erst beim Starten gesichert.
    fn auswahl(&mut self, aendern: impl FnOnce(&mut Auswahl)) -> Option<AuswahlId> {
        let uhr = self.z.jetzt.uhr;
        let entwurf = self.z.entwurf.is_some();
        let auswahl = self.z.aktiv_mut()?;
        aendern(auswahl);
        auswahl.geaendert = uhr;
        let id = auswahl.id.clone();
        if !entwurf {
            self.auftrag(Auftrag::StandSichern(id.clone()));
        }
        Some(id)
    }

    /// Wie [`Self::auswahl`], betrifft aber auch die fertigen Bilder.
    fn auswahl_und_bilder(&mut self, aendern: impl FnOnce(&mut Auswahl)) {
        let entwurf = self.z.entwurf.is_some();
        let mut neues_ziel = false;
        let aendern = |a: &mut Auswahl| {
            let ort = a.ablage.ort.clone();
            aendern(a);
            if a.ablage.ort != ort {
                neues_ziel = true;
                // Im neuen Zielordner liegt noch nichts, im alten bleibt alles, wie es ist.
                a.fotos.values_mut().for_each(|f| f.datei = None);
                a.fotos.retain(|_, f| *f != FotoStand::default());
            }
        };
        let Some(id) = self.auswahl(aendern) else {
            return;
        };
        if neues_ziel {
            self.z.ziel_gestoert.remove(&id);
            self.zielordner_pruefen();
        }
        if !entwurf {
            self.auftrag(Auftrag::Abgleichen(id));
        }
    }

    fn einstellungen(&mut self) {
        self.z.einstellungen.begrenzen();
        self.auftrag(Auftrag::EinstellungenSichern);
    }

    /// Das Foto, auf das Werkzeuge gerade wirken.
    fn aktuell(&self) -> Option<FotoId> {
        match self.z.ansicht {
            Ansicht::Ansehen => self.z.ansehen.gross.clone(),
            Ansicht::Aussuchen if self.z.vergleich.is_none() => self.z.aktuell().cloned(),
            _ => None,
        }
    }

    fn bearbeiten(&mut self, aendern: impl FnOnce(&mut Bearbeitung)) {
        let Some(foto) = self.aktuell() else {
            return;
        };
        self.foto_bearbeiten(&foto, aendern);
        self.auftrag(Auftrag::Vorschau(foto));
    }

    fn foto_bearbeiten(&mut self, foto: &FotoId, aendern: impl FnOnce(&mut Bearbeitung)) {
        let Some(auswahl) = self.z.aktiv() else {
            return;
        };
        let vorher = self.z.bearbeitung(auswahl, foto);
        let ja = auswahl.entscheidung(foto) == Some(Entscheidung::Ja);
        let mut neu = vorher.clone();
        aendern(&mut neu);
        if neu == vorher {
            return;
        }
        self.ausschnitt_zeigen(&vorher, &neu);
        let Some(auswahl) = self.z.aktiv() else {
            return;
        };
        // Licht, Notiz und Linien legen den Ausschnitt nicht fest, sonst bliebe vielleicht der
        // Platzhalter stehen, bis der Vorschlag da ist.
        let stand = auswahl.fotos.get(foto);
        if stand.and_then(|s| s.zugeschnitten_als()).is_none()
            && neu.drehung == vorher.drehung
            && neu.zuschnitt() == vorher.zuschnitt()
        {
            neu.zuschnitt_offen_lassen();
        }
        let eintragen = |a: &mut Auswahl| {
            a.fotos.entry(foto.clone()).or_default().bearbeitung = Some(neu);
        };
        if ja {
            self.auswahl_und_bilder(eintragen);
        } else {
            self.auswahl(eintragen);
        }
    }

    /// „Vorher“ zeigt das ganze Foto. Ändert sich dabei der Ausschnitt, endet es, sonst geschähe das
    /// ungesehen. Beim Anpassen ist der Ausschnitt auch bei „Vorher“ zu sehen.
    fn ausschnitt_zeigen(&mut self, vorher: &Bearbeitung, neu: &Bearbeitung) {
        let gleich = neu.drehung == vorher.drehung && neu.zuschnitt() == vorher.zuschnitt();
        if !gleich && self.z.werkzeug != Some(Werkzeug::Anpassen) {
            self.z.original = false;
        }
    }

    /// Zeigt ein Foto und lädt gleich das nächste mit.
    fn zeigen(&mut self, foto: Option<FotoId>) {
        let anderes = |n: &mut Nachbearbeitung| Some(&n.foto) != foto.as_ref();
        self.z.nachbearbeitung.take_if(anderes);
        self.z.original = false;
        self.z.horizont = false;
        let foto = foto.or_else(|| self.neue_fotos_aussuchen());
        self.auswahl(|a| a.aktuell = foto.clone());
        match foto {
            Some(foto) => {
                self.laden(foto);
                self.zuschnitt_bereitlegen();
            }
            None => {
                self.z.werkzeug = None;
                self.z.vollansicht = false;
            }
        }
    }

    fn laden(&mut self, foto: FotoId) {
        let naechstes = self
            .z
            .aktiv()
            .and_then(|a| self.z.naechstes(a, Some(&foto)));
        self.auftrag(Auftrag::Laden(foto));
        if let Some(naechstes) = naechstes {
            self.auftrag(Auftrag::Laden(naechstes));
        }
    }

    fn erstes_offenes(&self) -> Option<FotoId> {
        self.z.aktiv().and_then(|a| self.z.naechstes(a, None))
    }

    fn werkzeug(&mut self, werkzeug: Option<Werkzeug>) {
        if self.aktuell().is_none() || self.z.ansicht != Ansicht::Aussuchen {
            return;
        }
        if werkzeug.is_none() && self.z.werkzeug.is_some() && self.aus_gross() {
            return self.ansicht(Ansicht::Ansehen);
        }
        self.z.werkzeug = werkzeug;
        self.z.original = false;
        self.z.horizont = false;
    }

    /// Gibt eine Handlung weiter, die nur außerhalb von `kern` möglich ist.
    fn aussen(&mut self, befehl: Befehl) {
        self.auftrag(Auftrag::Aussen(Box::new(befehl)));
    }

    fn nach_vorn(&mut self) {
        if let Some(ort) = self
            .z
            .auswahlen
            .iter()
            .position(|a| Some(&a.id) == self.z.offen.as_ref())
        {
            self.z.auswahlen[..=ort].rotate_right(1);
        }
    }

    /// Schließt alles, was nur zu einer Ansicht gehört.
    fn ansicht_leeren(&mut self) {
        self.diashow_beenden();
        self.z.nachbearbeitung = None;
        self.z.vergleich = None;
        self.z.werkzeug = None;
        self.z.horizont = false;
        self.z.original = false;
        self.z.vollansicht = false;
        self.z.ansehen = Ansehen {
            mit_hinweis: std::mem::take(&mut self.z.ansehen.mit_hinweis),
            ..Ansehen::default()
        };
    }

    fn aus_gross(&self) -> bool {
        let nachbearbeitung = self.z.nachbearbeitung.as_ref();
        nachbearbeitung.is_some_and(|n| n.aus_gross)
    }

    /// Nach dem Nachbearbeiten liegt beim Aussuchen wieder da, was vorher da lag. Sonst nähme das
    /// nächste Nein das bearbeitete Bild aus den fertigen. Liefert es, wenn es aus der großen
    /// Ansicht kam.
    fn nachbearbeitung_beenden(&mut self) -> Option<FotoId> {
        let n = self.z.nachbearbeitung.take()?;
        self.auswahl(|a| a.aktuell = n.vorher);
        n.aus_gross.then_some(n.foto)
    }

    /// Darf das gemerkte Foto liegen bleiben? Im laufenden Durchgang Fertiges nur, wenn es jemand
    /// eigens zurückgeholt oder angewählt hat.
    fn bleibt_liegen(&self, auswahl: &Auswahl, foto: &FotoId) -> bool {
        ist_offen(auswahl, foto) || self.z.angewaehlt.as_ref() == Some(foto)
    }

    /// Die eine Regel für jeden Weg zum Aussuchen: das gemerkte Foto, wenn es liegen bleiben darf,
    /// sonst das nächste offene danach, sonst die Schlussseite.
    fn foto_pruefen(&mut self) {
        let Some(auswahl) = self.z.aktiv() else {
            return;
        };
        let gemerkt = auswahl.aktuell.as_ref();
        let raus = gemerkt.is_some_and(|id| self.z.dabei(auswahl, id) == Dabei::Nein);
        if !raus {
            if let Some(id) = gemerkt.filter(|id| self.bleibt_liegen(auswahl, id)) {
                // Fehlt es, lädt sein Ordner noch oder ist nicht erreichbar (S12).
                if self.z.foto(id).is_some() {
                    self.zeigen(Some(id.clone()));
                }
                return;
            }
            if self.z.fotos(auswahl).is_empty() {
                // noch nicht eingelesen
                return;
            }
        }
        let foto = self.z.naechstes(auswahl, gemerkt);
        self.zeigen(foto);
    }

    /// Das gemerkte Foto ist eingelesen.
    fn aktuelles_da(&self) -> bool {
        self.z.aktuell().is_some_and(|id| self.z.foto(id).is_some())
    }

    /// Läuft nach jeder Änderung am Bestand: Gibt es ein offenes Foto, ist auch eines aktiv, und
    /// was nicht mehr zur Auswahl gehört, bleibt nicht stehen. `war_da` ist
    /// [`Self::aktuelles_da`] von vorher.
    fn aktives_foto_sichern(&mut self, war_da: bool) {
        if self.z.ansicht != Ansicht::Aussuchen {
            return;
        }
        let Some(a) = self.z.aktiv() else {
            return;
        };
        match &a.aktuell {
            Some(id) if self.z.dabei(a, id) == Dabei::Nein => {
                self.z.vergleich = None;
                self.foto_pruefen();
            }
            Some(_) if !war_da && self.aktuelles_da() => self.foto_pruefen(),
            Some(_) => {}
            None => {
                let foto = self.erstes_offenes();
                if let Some(foto) = foto.or_else(|| self.neue_fotos_aussuchen()) {
                    self.zeigen(Some(foto));
                }
            }
        }
    }

    fn dabei(&self, foto: &FotoId) -> Dabei {
        let auswahl = self.z.aktiv();
        auswahl.map_or(Dabei::Nein, |a| self.z.dabei(a, foto))
    }

    fn ansicht(&mut self, ansicht: Ansicht) {
        if ansicht == Ansicht::Start {
            return self.startseite();
        }
        // ein Entwurf kennt nur den ersten Schritt
        if self.z.entwurf.is_some() || self.z.aktiv().is_none() || ansicht == self.z.ansicht {
            return;
        }
        if ansicht == Ansicht::Aussuchen && self.ohne_ziel() {
            return;
        }
        if self.z.ansicht == Ansicht::Aussuchen {
            self.auswahl_und_bilder(|_| {});
        }
        let zurueck = self.nachbearbeitung_beenden();
        let zurueck = zurueck.filter(|_| ansicht == Ansicht::Ansehen);
        let filter = self.z.ansehen.filter;
        self.ansicht_leeren();
        self.z.ansicht = ansicht;
        if let Some(foto) = zurueck {
            self.z.ansehen.filter = filter;
            self.gross_zeigen(foto);
        }
        if ansicht == Ansicht::Aussuchen {
            let bleibt = |f: &FotoId| {
                let auswahl = self.z.aktiv();
                self.dabei(f) != Dabei::Nein && auswahl.is_some_and(|a| self.bleibt_liegen(a, f))
            };
            match self.aktuell().filter(bleibt) {
                Some(foto) => {
                    self.laden(foto);
                    self.zuschnitt_bereitlegen();
                }
                None => self.foto_pruefen(),
            }
        }
    }

    fn schliessen(&mut self) {
        // im zweiten Durchgang gehört der Zuschnitt dazu, Esc beendet dort den Durchgang
        let zuschneiden =
            self.im_zweiten_durchgang() && self.z.werkzeug == Some(Werkzeug::Zuschnitt);
        let zuschneiden = zuschneiden && !self.aus_gross();
        if self.z.einstellungen_offen.take().is_some() {
        } else if self.z.ansehen.gross.is_some() {
            self.z.ansehen.gross = None;
            self.diashow_beenden();
        } else if let Some(v) = &mut self.z.vergleich {
            if v.gross.take().is_none() {
                self.z.vergleich = None;
            }
        } else if self.z.original {
            self.z.original = false;
        } else if self.z.horizont {
            self.z.horizont = false;
        } else if self.z.werkzeug.is_some() && !zuschneiden {
            self.werkzeug(None);
        } else if self.z.vollansicht {
            self.z.vollansicht = false;
        } else if self.z.ansicht == Ansicht::Aussuchen && self.im_zweiten_durchgang() {
            self.zweiter_durchgang_beenden();
        } else {
            self.markierung_aufheben();
        }
    }

    /// Jeder Bereich hat seine eigene Datei. Ein neuer Befehl kommt hier und in `befehl.rs` dazu.
    fn ausfuehren(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::AnsichtOeffnen(ansicht) => self.ansicht(ansicht),
            Befehl::Schliessen => self.schliessen(),
            Befehl::WerkzeugOeffnen(w) => self.werkzeug(Some(w)),
            Befehl::WerkzeugUmschalten(w) => {
                let offen = self.z.werkzeug == Some(w);
                self.werkzeug((!offen).then_some(w));
            }
            Befehl::WerkzeugSchliessen => self.werkzeug(None),
            Befehl::Gemeldet(meldung) => self.gemeldet(meldung),
            Befehl::NeueAuswahl
            | Befehl::Startseite
            | Befehl::Weitermachen(..)
            | Befehl::Umbenennen(..)
            | Befehl::AuswahlEntfernen(..) => self.befehl_start(befehl),
            Befehl::OrdnerErsetzenSuchen { .. } | Befehl::OrdnerErsetzen { .. } => {
                self.befehl_ersetzen(befehl);
            }
            Befehl::VorgaengerUebernehmen => self.befehl_uebernahme(befehl),
            Befehl::OrdnerSuchen
            | Befehl::OrdnerHinzufuegen(..)
            | Befehl::OrdnerUmschalten(..)
            | Befehl::NurDiesenStarten(..)
            | Befehl::OrdnerFotoZeigen { .. }
            | Befehl::OrdnerExportieren(..)
            | Befehl::NeinsNochmal(..)
            | Befehl::GanzVonVorn(..)
            | Befehl::OrdnerEntfernen(..)
            | Befehl::Starten => self.befehl_ordner(befehl),
            Befehl::NameSetzen(..)
            | Befehl::ZeitraumSetzen(..)
            | Befehl::SammelnSetzen(..)
            | Befehl::RahmenSetzen(..)
            | Befehl::RahmenMerken(..)
            | Befehl::RahmenEntfernen(..)
            | Befehl::VolleAufloesung(..)
            | Befehl::ZielmengeAn(..)
            | Befehl::ZielmengeSetzen(..)
            | Befehl::AblaufSetzen(..)
            | Befehl::ZielordnerSuchen
            | Befehl::ZielordnerSetzen(..)
            | Befehl::NochEinmalAblegen
            | Befehl::AblageSetzen(..) => self.befehl_angaben(befehl),
            Befehl::VorlageMerken(..)
            | Befehl::VorlageAnwenden(..)
            | Befehl::VorlageEntfernen(..) => self.befehl_vorlagen(befehl),
            Befehl::Entscheiden(..)
            | Befehl::Rueckgaengig
            | Befehl::FotoZeigen(..)
            | Befehl::VorschauFotoZeigen(..)
            | Befehl::ZuOrdnerSpringen(..)
            | Befehl::Vollansicht(..) => self.befehl_aussuchen(befehl),
            Befehl::VergleichOeffnen
            | Befehl::VergleichWaehlen(..)
            | Befehl::VergleichGross(..)
            | Befehl::VergleichBlaettern(..)
            | Befehl::VergleichFertig => self.befehl_vergleich(befehl),
            Befehl::ZweiterDurchgang | Befehl::ZweiterDurchgangBeenden => {
                self.befehl_durchgang(befehl)
            }
            Befehl::Drehen(..)
            | Befehl::LageWechseln
            | Befehl::GanzUmschalten
            | Befehl::LageSetzen(..)
            | Befehl::FormSetzen(..)
            | Befehl::FormMerken(..)
            | Befehl::FormEntfernen(..)
            | Befehl::MitteSetzen(..)
            | Befehl::ZoomSetzen(..)
            | Befehl::ZoomMal(..)
            | Befehl::Zuruecksetzen
            | Befehl::RandSetzen(..)
            | Befehl::RandFuerNeue(..)
            | Befehl::BegradigenSetzen(..)
            | Befehl::HorizontFinden
            | Befehl::HorizontZeichnen(..)
            | Befehl::HorizontGezogen(..)
            | Befehl::HilfslinieSetzen(..)
            | Befehl::HilfslinieWechseln
            | Befehl::HilfslinieDrehen => self.befehl_zuschnitt(befehl),
            Befehl::AutomatischUmschalten
            | Befehl::LichtSetzen(..)
            | Befehl::VorherZeigen(..)
            | Befehl::AufAehnlicheUebertragen
            | Befehl::LichtAufOrdner => self.befehl_licht(befehl),
            Befehl::OrtSetzen { .. }
            | Befehl::TextTeilTippen(..)
            | Befehl::DatumsformatSetzen(..)
            | Befehl::NotizSetzen(..)
            | Befehl::StilSetzen(..)
            | Befehl::StilAnwenden(..)
            | Befehl::StilMerken(..)
            | Befehl::StilUmbenennen(..)
            | Befehl::StilEntfernen(..)
            | Befehl::StilFuerOrdner(..)
            | Befehl::StilAusgeben(..)
            | Befehl::StilEinlesen
            | Befehl::StilEingelesen(..)
            | Befehl::TextplatzSetzen(..)
            | Befehl::FarbeMerken(..) => self.befehl_text(befehl),
            Befehl::FilterSetzen(..)
            | Befehl::Markieren(..)
            | Befehl::MarkierenBis(..)
            | Befehl::AlleMarkieren
            | Befehl::MarkierungAufheben
            | Befehl::GrossZeigen(..)
            | Befehl::GrossBlaettern(..)
            | Befehl::Nachbearbeiten(..)
            | Befehl::BildEntfernen(..)
            | Befehl::BilderEntfernen(..)
            | Befehl::Exportieren(..)
            | Befehl::ExportierenNach { .. }
            | Befehl::ExportAbbrechen
            | Befehl::Diashow(..)
            | Befehl::DiashowAnhalten(..)
            | Befehl::ZielordnerOeffnen => self.befehl_ansehen(befehl),
            Befehl::EinstellungenOeffnen(..)
            | Befehl::EinstellungenSetzen(..)
            | Befehl::Schriftgroesse(..)
            | Befehl::VorschauleisteUmschalten
            | Befehl::VollbildUmschalten
            | Befehl::FensterMerken(..)
            | Befehl::EinfuehrungZeigen(..)
            | Befehl::VerknuepfungAnlegen
            | Befehl::UpdateSuchen
            | Befehl::UpdateLaden
            | Befehl::ProblemMelden
            | Befehl::ProtokollOeffnen => self.befehl_programm(befehl),
            Befehl::AnCollageGeben => self.befehl_uebergabe(befehl),
        }
    }
}

/// Entfernt den Eintrag, wenn es ihn gibt.
fn entfernen<T>(liste: &mut Vec<T>, nr: usize) -> bool {
    let da = nr < liste.len();
    if da {
        liste.remove(nr);
    }
    da
}

/// Blättert im Kreis. Ohne Ausgangspunkt beginnt es beim ersten Foto.
fn blaettern(fotos: &[FotoId], von: Option<&FotoId>, schritt: i32) -> Option<FotoId> {
    if fotos.is_empty() {
        return None;
    }
    let ort = von.and_then(|von| fotos.iter().position(|f| f == von));
    let neu = ort.map_or(0, |ort| {
        (ort as i64 + i64::from(schritt)).rem_euclid(fotos.len() as i64) as usize
    });
    fotos.get(neu).cloned()
}
