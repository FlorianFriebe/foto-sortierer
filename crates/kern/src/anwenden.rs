//! Die einzige Stelle, die den Zustand ändert. Ohne Dateien und ohne Uhr.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use crate::auswahl::{
    Ablauf, Auswahl, AuswahlId, Baustein, Bearbeitung, Entscheidung, FotoId, FotoStand, Lage,
    Licht, LinienArt, OrdnerWahl, Phase, TextTeil, begrenzt,
};
use crate::befehl::{Auftrag, Befehl, Hinweis, Meldung};
use crate::einstellungen::{BenannterStil, FORMATE, TextplatzFuer, Vorlage, form_gueltig};
use crate::namen::natuerlich;
use crate::verlauf::{self, Schritt, setzen};
use crate::zustand::{Ansehen, Ansicht, FotoInfo, Vergleich, Werkzeug, Zeit, Zustand, ist_offen};

/// Längere Pausen zählen nicht zur Dauer des Aussuchens.
const PAUSE_MS: u64 = 60_000;
/// So viele zuletzt genutzte Farben merkt sich die Farbauswahl.
const FARBEN: usize = 8;

/// Führt einen Befehl aus und sagt, was die Arbeiter danach zu tun haben.
pub fn anwenden(z: &mut Zustand, befehl: Befehl, jetzt: Zeit) -> Vec<Auftrag> {
    let vergangen = jetzt.ms.saturating_sub(z.jetzt.ms);
    z.jetzt = jetzt;
    if z.ansicht == Ansicht::Aussuchen
        && let Some(auswahl) = z.aktiv_mut()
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
    lauf.ausfuehren(befehl);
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
    lauf.auftraege
}

struct Lauf<'a> {
    z: &'a mut Zustand,
    auftraege: Vec<Auftrag>,
}

impl Lauf<'_> {
    fn auftrag(&mut self, auftrag: Auftrag) {
        if !self.auftraege.contains(&auftrag) {
            self.auftraege.push(auftrag);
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
        let aendern = |a: &mut Auswahl| {
            let ort = a.ablage.ort.clone();
            aendern(a);
            if a.ablage.ort != ort {
                // Im neuen Zielordner liegt noch nichts, im alten bleibt alles, wie es ist.
                a.fotos.values_mut().for_each(|f| f.datei = None);
                a.fotos.retain(|_, f| *f != FotoStand::default());
            }
        };
        if let Some(id) = self.auswahl(aendern)
            && !entwurf
        {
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
        let eintragen = |a: &mut Auswahl| {
            a.fotos.entry(foto.clone()).or_default().bearbeitung = Some(neu);
        };
        if ja {
            self.auswahl_und_bilder(eintragen);
        } else {
            self.auswahl(eintragen);
        }
    }

    fn text(&mut self, aendern: impl FnOnce(&mut Auswahl)) {
        self.auswahl_und_bilder(aendern);
        if let Some(foto) = self.aktuell() {
            self.auftrag(Auftrag::Vorschau(foto));
        }
    }

    /// Zeigt ein Foto und lädt gleich das nächste mit.
    fn zeigen(&mut self, foto: Option<FotoId>) {
        self.z.original = false;
        self.z.horizont = false;
        self.auswahl(|a| a.aktuell = foto.clone());
        match foto {
            Some(foto) => self.laden(foto),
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
        self.z.werkzeug = werkzeug;
        self.z.original = false;
        self.z.horizont = false;
    }

    fn ausfuehren(&mut self, befehl: Befehl) {
        match befehl {
            Befehl::NeueAuswahl => self.neue_auswahl(),
            Befehl::Startseite => self.startseite(),
            Befehl::Weitermachen(id) => self.weitermachen(id),
            Befehl::Umbenennen(id, name) => self.umbenennen(&id, &name),
            Befehl::AuswahlEntfernen(id) => {
                self.z.auswahlen.retain(|a| a.id != id);
                if self.z.offen.as_ref() == Some(&id) {
                    self.z.offen = None;
                    self.z.ansicht = Ansicht::Start;
                }
                self.auftrag(Auftrag::StandAblegen(id));
            }
            Befehl::AnsichtOeffnen(ansicht) => self.ansicht(ansicht),
            Befehl::VorgaengerUebernehmen => self.fehlt("Übernahme aus dem Bilderrahmen-Swiper"),

            Befehl::OrdnerSuchen => self.auftrag(Auftrag::OrdnerSuchen),
            Befehl::OrdnerHinzufuegen(pfade) => {
                let neu_fuer = self.z.aktiv().map(|a| a.id.clone());
                if neu_fuer.is_some() {
                    for pfad in pfade {
                        self.auftrag(Auftrag::OrdnerLesen {
                            pfad,
                            neu_fuer: neu_fuer.clone(),
                        });
                    }
                }
            }
            Befehl::OrdnerUmschalten(pfad) => {
                self.auswahl_und_bilder(|a| {
                    if let Some(o) = a.ordner.iter_mut().find(|o| o.pfad == pfad) {
                        o.gewaehlt = !o.gewaehlt;
                    }
                });
            }
            Befehl::NurDiesenStarten(pfad) => {
                self.auswahl_und_bilder(|a| {
                    for o in &mut a.ordner {
                        o.gewaehlt = o.pfad == pfad;
                    }
                });
                self.starten();
            }
            Befehl::OrdnerExportieren(pfad) => {
                let fotos = self.im_ordner(&pfad, Some(Entscheidung::Ja));
                self.exportieren(fotos);
            }
            Befehl::NeinsNochmal(pfad) => {
                let fotos = self.im_ordner(&pfad, Some(Entscheidung::Nein));
                let anzahl = fotos.len();
                self.zuruecksetzen(pfad, &fotos);
                self.hinweis(Hinweis::WiederOffen(anzahl));
            }
            Befehl::GanzVonVorn(pfad) => {
                let fotos = self.im_ordner(&pfad, None);
                self.zuruecksetzen(pfad.clone(), &fotos);
                self.hinweis(Hinweis::VonVorn(OrdnerWahl::neu(pfad).name().into()));
            }
            Befehl::OrdnerEntfernen(pfad) => {
                self.auswahl_und_bilder(|a| a.ordner.retain(|o| o.pfad != pfad));
                self.hinweis(Hinweis::OrdnerAusListe(OrdnerWahl::neu(pfad).name().into()));
            }
            Befehl::Starten => self.starten(),

            Befehl::NameSetzen(name) => {
                self.auswahl(|a| a.name = name);
            }
            Befehl::ZeitraumSetzen(mut zeitraum) => {
                zeitraum.begrenzen();
                self.auswahl_und_bilder(|a| a.zeitraum = zeitraum);
            }
            Befehl::SammelnSetzen(sammeln) => self.auswahl_und_bilder(|a| a.sammeln = sammeln),
            Befehl::RahmenSetzen(mut rahmen) => {
                rahmen.begrenzen();
                self.auswahl_und_bilder(|a| a.rahmen = rahmen);
            }
            Befehl::RahmenMerken(mut rahmen) => {
                rahmen.begrenzen();
                if rahmen.name.trim().is_empty() {
                    rahmen.name = format!("{} × {}", rahmen.breite, rahmen.hoehe);
                }
                let gemerkt = &mut self.z.einstellungen.rahmen;
                gemerkt.retain(|r| r.name != rahmen.name);
                gemerkt.push(rahmen.clone());
                self.einstellungen();
                self.hinweis(Hinweis::Gemerkt(rahmen.name.clone()));
                self.auswahl_und_bilder(|a| a.rahmen = rahmen);
            }
            Befehl::RahmenEntfernen(nr) => {
                if entfernen(&mut self.z.einstellungen.rahmen, nr) {
                    self.einstellungen();
                }
            }
            Befehl::VolleAufloesung(an) => self.auswahl_und_bilder(|a| a.volle_aufloesung = an),
            Befehl::ZielmengeAn(an) => {
                self.auswahl(|a| a.ziel = an.then_some(a.ziel_zuletzt));
            }
            Befehl::ZielmengeSetzen(menge) => {
                let menge = menge.clamp(1, 9999);
                self.auswahl(|a| {
                    a.ziel_zuletzt = menge;
                    a.ziel = a.ziel.map(|_| menge);
                });
            }
            Befehl::AblaufSetzen(ablauf) => {
                self.auswahl(|a| {
                    a.ablauf = ablauf;
                    if ablauf == Ablauf::Zusammen {
                        a.phase = Phase::Aussuchen;
                    }
                });
            }
            Befehl::ZielordnerSuchen => self.auftrag(Auftrag::ZielordnerSuchen),
            Befehl::ZielordnerSetzen(ort) => self.auswahl_und_bilder(|a| a.ablage.ort = ort),
            Befehl::AblageSetzen(mut ablage) => {
                ablage.begrenzen();
                self.auswahl_und_bilder(|a| a.ablage = ablage);
            }
            Befehl::VorlageMerken(name) => self.vorlage_merken(name),
            Befehl::VorlageAnwenden(nr) => {
                if let Some(vorlage) = self.z.einstellungen.vorlagen.get(nr) {
                    let vorgaben = vorlage.vorgaben.clone();
                    self.auswahl_und_bilder(|a| a.uebernehmen(vorgaben));
                }
            }
            Befehl::VorlageEntfernen(nr) => {
                if entfernen(&mut self.z.einstellungen.vorlagen, nr) {
                    self.einstellungen();
                }
            }

            Befehl::Entscheiden(entscheidung) => self.entscheiden(entscheidung),
            Befehl::Rueckgaengig => self.rueckgaengig(),
            Befehl::FotoZeigen(foto) => {
                let bekannt = self
                    .z
                    .aktiv()
                    .is_some_and(|a| self.z.fotos(a).iter().any(|f| f.id == foto));
                if bekannt && self.z.aktuell() != Some(&foto) {
                    self.z.vergleich = None;
                    self.zeigen(Some(foto));
                }
            }
            Befehl::ZuOrdnerSpringen(pfad) => self.zu_ordner(&pfad),
            Befehl::OrtSetzen { ordner, ort } => {
                let im_werkzeug = self.z.werkzeug == Some(Werkzeug::Text);
                self.text(|a| {
                    if im_werkzeug && !ort.is_empty() {
                        a.text.einschalten(TextTeil::Ort);
                    }
                    if let Some(o) = a.ordner.iter_mut().find(|o| o.pfad == ordner) {
                        o.ort = ort;
                    }
                });
            }
            Befehl::Vollansicht(an) => {
                if !an || (self.aktuell().is_some() && self.z.ansicht == Ansicht::Aussuchen) {
                    self.z.vollansicht = an;
                }
            }
            Befehl::Schliessen => self.schliessen(),

            Befehl::VergleichOeffnen => self.vergleich_oeffnen(),
            Befehl::VergleichWaehlen(foto) => {
                if let Some(v) = &mut self.z.vergleich
                    && v.fotos.contains(&foto)
                    && !v.gewaehlt.remove(&foto)
                {
                    v.gewaehlt.insert(foto);
                }
            }
            Befehl::VergleichGross(foto) => {
                if let Some(v) = &mut self.z.vergleich {
                    v.gross = foto.filter(|f| v.fotos.contains(f));
                }
            }
            Befehl::VergleichBlaettern(schritt) => {
                if let Some(v) = &mut self.z.vergleich {
                    v.gross = blaettern(&v.fotos, v.gross.as_ref(), schritt);
                }
            }
            Befehl::VergleichFertig => self.vergleich_fertig(),

            Befehl::ZweiterDurchgang => self.zweiter_durchgang(),
            Befehl::ZweiterDurchgangBeenden => self.zweiter_durchgang_beenden(),

            Befehl::WerkzeugOeffnen(w) => self.werkzeug(Some(w)),
            Befehl::WerkzeugUmschalten(w) => {
                let offen = self.z.werkzeug == Some(w);
                self.werkzeug((!offen).then_some(w));
            }
            Befehl::WerkzeugSchliessen => self.werkzeug(None),
            Befehl::Drehen(n) => {
                self.bearbeiten(|b| b.drehung = (b.drehung as i8 + n % 4).rem_euclid(4) as u8);
            }
            Befehl::LageWechseln => self.bearbeiten(|b| {
                b.lage = match b.lage {
                    Lage::Quer => Lage::Hochkant,
                    Lage::Hochkant | Lage::Ganz => Lage::Quer,
                };
            }),
            Befehl::GanzUmschalten => self.bearbeiten(|b| {
                let lage = if b.lage == Lage::Ganz {
                    Lage::Quer
                } else {
                    Lage::Ganz
                };
                lage_setzen(b, lage);
            }),
            Befehl::LageSetzen(lage) => self.bearbeiten(|b| lage_setzen(b, lage)),
            Befehl::FormSetzen(form) => self.form_setzen(form),
            Befehl::FormMerken(form) => {
                if !form_gueltig(form) {
                    return self.hinweis(Hinweis::FormUngueltig);
                }
                let eigene = &mut self.z.einstellungen.formate;
                if !FORMATE.contains(&form) && !eigene.contains(&form) {
                    eigene.push(form);
                    self.einstellungen();
                }
                let [b, h] = form;
                self.hinweis(Hinweis::Gemerkt(format!("{b}:{h}").replace('.', ",")));
            }
            Befehl::FormEntfernen(nr) => {
                if entfernen(&mut self.z.einstellungen.formate, nr) {
                    self.einstellungen();
                }
            }
            Befehl::MitteSetzen(mitte) => {
                self.bearbeiten(|b| b.mitte = mitte.map(|v| begrenzt(v, 0.0, 1.0, 0.5)));
            }
            Befehl::ZoomSetzen(zoom) => self.zoom(|_| zoom),
            Befehl::ZoomMal(faktor) => self.zoom(|zoom| zoom * faktor),
            Befehl::Zuruecksetzen => self.werte_zuruecksetzen(),
            Befehl::RandSetzen(rand) => self.bearbeiten(|b| b.rand = rand),
            Befehl::RandFuerNeue(rand) => {
                self.z.einstellungen.rand = rand;
                self.einstellungen();
            }
            Befehl::BegradigenSetzen(grad) => self.begradigen(grad),
            Befehl::HorizontFinden => {
                if let Some(foto) = self.aktuell() {
                    self.auftrag(Auftrag::HorizontSuchen(foto));
                }
            }
            Befehl::HorizontZeichnen(an) => {
                if an && self.z.werkzeug != Some(Werkzeug::Zuschnitt) {
                    self.werkzeug(Some(Werkzeug::Zuschnitt));
                }
                self.z.horizont = an && self.z.werkzeug == Some(Werkzeug::Zuschnitt);
            }
            Befehl::AutomatischUmschalten => {
                self.bearbeiten(|b| b.licht.automatisch = !b.licht.automatisch);
            }
            Befehl::LichtSetzen(mut licht) => {
                licht.begrenzen();
                self.bearbeiten(|b| b.licht = licht);
            }
            Befehl::HilfslinieSetzen(mut linie) => {
                linie.drehung %= 4;
                self.bearbeiten(|b| b.hilfslinie = linie);
            }
            Befehl::HilfslinieWechseln => self.bearbeiten(|b| {
                b.hilfslinie.art = match b.hilfslinie.art {
                    LinienArt::Aus => LinienArt::Drittel,
                    LinienArt::Drittel => LinienArt::Raster,
                    LinienArt::Raster => LinienArt::GoldenerSchnitt,
                    LinienArt::GoldenerSchnitt => LinienArt::Diagonale,
                    LinienArt::Diagonale => LinienArt::Dreieck,
                    LinienArt::Dreieck => LinienArt::Spirale,
                    LinienArt::Spirale => LinienArt::Aus,
                };
            }),
            Befehl::HilfslinieDrehen => {
                self.bearbeiten(|b| b.hilfslinie.drehung = (b.hilfslinie.drehung + 1) % 4);
            }
            Befehl::VorherZeigen(an) => {
                self.z.original = an && self.aktuell().is_some();
            }
            Befehl::AufAehnlicheUebertragen => self.auf_aehnliche(),
            Befehl::LichtAufOrdner => self.licht_auf_ordner(),

            Befehl::TextTeilTippen(teil) => self.text_teil(teil),
            Befehl::DatumsformatSetzen(format) => self.text(|a| a.text.datumsformat = format),
            Befehl::NotizSetzen(notiz) => {
                if self.aktuell().is_none() {
                    return;
                }
                if !notiz.is_empty() {
                    self.text(|a| {
                        if !(a.text.an && a.text.notiz) {
                            a.text.einschalten(TextTeil::Notiz);
                        }
                    });
                }
                self.bearbeiten(|b| b.notiz = notiz);
            }
            Befehl::StilSetzen(mut stil) => {
                stil.begrenzen();
                let ordner = self
                    .aktuell()
                    .and_then(|f| self.z.ordner_von(&f).map(str::to_owned));
                self.text(|a| {
                    // hat der Ordner einen eigenen Stil, wird dieser geändert
                    let eigener = a
                        .ordner
                        .iter_mut()
                        .find(|o| Some(&o.pfad) == ordner.as_ref() && o.stil.is_some());
                    match eigener {
                        Some(o) => o.stil = Some(stil),
                        None => a.text.stil = stil,
                    }
                });
            }
            Befehl::StilMerken(name) => self.stil_merken(name),
            Befehl::StilEntfernen(nr) => {
                if entfernen(&mut self.z.einstellungen.stile, nr) {
                    self.einstellungen();
                }
            }
            Befehl::StilFuerOrdner(mut stil) => {
                if let Some(stil) = &mut stil {
                    stil.begrenzen();
                }
                let Some(foto) = self.aktuell() else {
                    return;
                };
                let ordner = self.z.ordner_von(&foto).map(str::to_owned);
                self.text(|a| {
                    if let Some(o) = a
                        .ordner
                        .iter_mut()
                        .find(|o| Some(&o.pfad) == ordner.as_ref())
                    {
                        o.stil = stil;
                    }
                });
            }
            Befehl::StilAusgeben(_) => self.fehlt("Textstil ausgeben"),
            Befehl::StilEinlesen => self.fehlt("Textstil einlesen"),
            Befehl::TextplatzSetzen(platz) => self.textplatz(platz),
            Befehl::FarbeMerken(farbe) => {
                let farben = &mut self.z.einstellungen.farben_zuletzt;
                farben.retain(|f| *f != farbe);
                farben.insert(0, farbe);
                farben.truncate(FARBEN);
                self.einstellungen();
            }

            Befehl::FilterSetzen(filter) => {
                self.z.ansehen.filter = filter;
                self.z.ansehen.markiert.clear();
                self.z.ansehen.anker = None;
            }
            Befehl::Markieren(foto) => {
                if self.gezeigte().contains(&foto) {
                    let ansehen = &mut self.z.ansehen;
                    if !ansehen.markiert.remove(&foto) {
                        ansehen.markiert.insert(foto.clone());
                    }
                    ansehen.anker = Some(foto);
                }
            }
            Befehl::MarkierenBis(foto) => {
                let gezeigte = self.gezeigte();
                let ort = |f: &FotoId| gezeigte.iter().position(|x| x == f);
                let Some(bis) = ort(&foto) else {
                    return;
                };
                let von = self.z.ansehen.anker.as_ref().and_then(ort).unwrap_or(0);
                let bereich = von.min(bis)..=von.max(bis);
                self.z
                    .ansehen
                    .markiert
                    .extend(gezeigte[bereich].iter().cloned());
            }
            Befehl::AlleMarkieren => {
                self.z.ansehen.markiert = self.gezeigte().into_iter().collect()
            }
            Befehl::MarkierungAufheben => self.markierung_aufheben(),
            Befehl::GrossZeigen(foto) => {
                if self.gezeigte().contains(&foto) {
                    self.auftrag(Auftrag::Laden(foto.clone()));
                    self.z.ansehen.gross = Some(foto);
                }
            }
            Befehl::GrossBlaettern(schritt) => {
                let foto = blaettern(&self.gezeigte(), self.z.ansehen.gross.as_ref(), schritt);
                if self.z.ansehen.gross.is_some()
                    && let Some(foto) = foto
                {
                    self.auftrag(Auftrag::Laden(foto.clone()));
                    self.z.ansehen.gross = Some(foto);
                }
            }
            Befehl::Nachbearbeiten(foto, werkzeug) => {
                if self.gezeigte().contains(&foto) {
                    self.z.vollansicht = self.z.ansehen.gross.take().is_some();
                    self.z.ansicht = Ansicht::Aussuchen;
                    self.zeigen(Some(foto));
                    self.z.werkzeug = Some(werkzeug);
                }
            }
            Befehl::BildEntfernen(foto) => self.bilder_entfernen(vec![foto]),
            Befehl::BilderEntfernen => {
                let fotos = self.markierte_oder_alle();
                self.bilder_entfernen(fotos);
            }
            Befehl::Exportieren => {
                let fotos = self.markierte_oder_alle();
                self.exportieren(fotos);
            }
            Befehl::Diashow(an) => {
                if an {
                    let fotos = self.markierte_oder_alle();
                    let Some(erstes) = fotos.first() else {
                        return self.hinweis(Hinweis::KeineFotos);
                    };
                    self.auftrag(Auftrag::Laden(erstes.clone()));
                    self.z.ansehen.gross = Some(erstes.clone());
                } else {
                    self.z.ansehen.gross = None;
                }
                self.z.ansehen.diashow = an;
            }
            Befehl::ZielordnerOeffnen => {
                if let Some(a) = self.z.aktiv() {
                    let ort = a.ablage.ort.clone();
                    self.auftrag(Auftrag::OrdnerOeffnen(ort));
                }
            }

            Befehl::EinstellungenOeffnen(bereich) => self.z.einstellungen_offen = Some(bereich),
            Befehl::EinstellungenSetzen(neu) => {
                self.z.einstellungen = *neu;
                self.einstellungen();
            }
            Befehl::Schriftgroesse(schritte) => {
                let groesse = &mut self.z.einstellungen.aussehen.schriftgroesse;
                *groesse = match schritte {
                    0 => 100,
                    n => (i32::from(*groesse) + i32::from(n) * 10).clamp(80, 140) as u8,
                };
                self.einstellungen();
            }
            Befehl::VorschauleisteUmschalten => {
                let leiste = &mut self.z.einstellungen.aussehen.vorschauleiste;
                *leiste = !*leiste;
                self.einstellungen();
            }
            Befehl::VollbildUmschalten => {
                self.z.vollbild = !self.z.vollbild;
                self.auftrag(Auftrag::Vollbild(self.z.vollbild));
            }
            Befehl::FensterMerken(groesse) => {
                if self.z.einstellungen.fenster != groesse {
                    self.z.einstellungen.fenster = groesse;
                    self.einstellungen();
                }
            }
            Befehl::EinfuehrungZeigen(an) => {
                self.z.einstellungen.einfuehrung_gesehen = !an;
                self.einstellungen();
            }
            Befehl::VerknuepfungAnlegen => self.fehlt("Verknüpfung anlegen"),
            Befehl::UpdateSuchen | Befehl::UpdateLaden => self.fehlt("Updates"),
            Befehl::ProblemMelden => self.fehlt("Problem melden"),
            Befehl::ProtokollOeffnen => self.fehlt("Protokoll öffnen"),
            Befehl::AnCollageGeben => self.fehlt("Übergabe an Foto-Collage"),

            Befehl::Gemeldet(meldung) => self.gemeldet(meldung),
        }
    }

    fn fehlt(&mut self, was: &'static str) {
        self.hinweis(Hinweis::NochNichtGebaut(was));
    }

    // ---- Start und Ordner ----

    fn neue_auswahl(&mut self) {
        let uhr = self.z.jetzt.uhr;
        let grund = uhr.format("%Y%m%d-%H%M%S").to_string();
        let mut id = AuswahlId(grund.clone());
        let mut nr = 2;
        while self.z.auswahlen.iter().any(|a| a.id == id) {
            id = AuswahlId(format!("{grund}-{nr}"));
            nr += 1;
        }
        let mut neu = Auswahl::neu(id, uhr);
        if self.z.einstellungen.wie_zuletzt
            && let Some(letzte) = self.z.auswahlen.first()
        {
            neu.uebernehmen(letzte.vorgaben());
        }
        if neu.ablage.ort.is_empty() {
            neu.ablage.ort = self.z.einstellungen.zielordner.clone();
        }
        self.z.entwurf = Some(neu);
        self.z.ansicht = Ansicht::Ordner;
    }

    fn startseite(&mut self) {
        if self.z.entwurf.take().is_none()
            && let Some(name) = self.z.aktiv().map(|a| a.name.clone())
        {
            // auch die Lücken in den Nummern schließen, siehe Entscheidung 0008
            self.auswahl_und_bilder(|_| {});
            self.nach_vorn();
            self.hinweis(Hinweis::Pausiert(name));
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Start;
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

    fn weitermachen(&mut self, id: AuswahlId) {
        if !self.z.auswahlen.iter().any(|a| a.id == id) {
            return;
        }
        self.z.entwurf = None;
        self.z.offen = Some(id);
        self.z.ansehen.mit_hinweis.clear();
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.fehlende_ordner_lesen();
        self.foto_pruefen();
    }

    fn fehlende_ordner_lesen(&mut self) {
        let fehlende: Vec<_> = self
            .z
            .aktiv()
            .into_iter()
            .flat_map(|a| &a.ordner)
            .filter(|o| !self.z.bestand.contains_key(&o.pfad))
            .map(|o| PathBuf::from(&o.pfad))
            .collect();
        for pfad in fehlende {
            self.auftrag(Auftrag::OrdnerLesen {
                pfad,
                neu_fuer: None,
            });
        }
    }

    /// Zeigt das gemerkte Foto, wenn dort noch etwas zu entscheiden ist, sonst das erste offene.
    fn foto_pruefen(&mut self) {
        let Some(auswahl) = self.z.aktiv() else {
            return;
        };
        let fotos = self.z.fotos(auswahl);
        if fotos.is_empty() {
            // noch nicht eingelesen
            return;
        }
        let gut = auswahl
            .aktuell
            .as_ref()
            .filter(|id| ist_offen(auswahl, id) && fotos.iter().any(|f| f.id == **id))
            .cloned();
        let foto = gut.or_else(|| self.erstes_offenes());
        self.zeigen(foto);
    }

    fn umbenennen(&mut self, id: &AuswahlId, name: &str) {
        let name = name.trim();
        if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == *id)
            && !name.is_empty()
        {
            a.name = name.to_owned();
            self.auftrag(Auftrag::StandSichern(id.clone()));
        }
    }

    fn ansicht(&mut self, ansicht: Ansicht) {
        if ansicht == Ansicht::Start {
            return self.startseite();
        }
        // ein Entwurf kennt nur den ersten Schritt
        if self.z.entwurf.is_some() || self.z.aktiv().is_none() || ansicht == self.z.ansicht {
            return;
        }
        if self.z.ansicht == Ansicht::Aussuchen {
            self.auswahl_und_bilder(|_| {});
        }
        self.ansicht_leeren();
        self.z.ansicht = ansicht;
        if ansicht == Ansicht::Aussuchen {
            match self.aktuell() {
                Some(foto) => self.laden(foto),
                None => self.foto_pruefen(),
            }
        }
    }

    fn starten(&mut self) {
        let leer = self.z.aktiv().is_none_or(|a| self.z.fotos(a).is_empty());
        if leer {
            return self.hinweis(Hinweis::KeineFotos);
        }
        if let Some(mut neu) = self.z.entwurf.take() {
            neu.name = match neu.name.trim() {
                "" => "Neue Auswahl".into(),
                name => name.into(),
            };
            self.z.offen = Some(neu.id.clone());
            self.z.auswahlen.insert(0, neu);
        } else {
            self.nach_vorn();
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.auswahl_und_bilder(|_| {});
        self.foto_pruefen();
    }

    /// Fotos eines Ordners mit dieser Entscheidung, `None` nimmt alle entschiedenen.
    fn im_ordner(&self, pfad: &str, entscheidung: Option<Entscheidung>) -> Vec<FotoId> {
        let (Some(a), Some(fotos)) = (self.z.aktiv(), self.z.bestand.get(pfad)) else {
            return Vec::new();
        };
        fotos
            .iter()
            .filter(|f| match a.entscheidung(&f.id) {
                None => false,
                e => entscheidung.is_none() || e == entscheidung,
            })
            .map(|f| f.id.clone())
            .collect()
    }

    fn zuruecksetzen(&mut self, ordner: String, fotos: &[FotoId]) {
        if fotos.is_empty() {
            return;
        }
        self.auswahl_und_bilder(|a| {
            let vorher: Vec<_> = fotos.iter().map(|f| setzen(a, f, None, false)).collect();
            for v in &vorher {
                if v.entscheidung == Some(Entscheidung::Ja) {
                    a.fotos.entry(v.foto.clone()).or_default().bleibt = true;
                }
            }
            a.verlauf.push(Schritt::OrdnerZurueck { ordner, vorher });
        });
    }

    fn vorlage_merken(&mut self, name: String) {
        let Some(vorgaben) = self.z.aktiv().map(Auswahl::vorgaben) else {
            return;
        };
        let name = match name.trim() {
            "" => format!("Vorlage {}", self.z.einstellungen.vorlagen.len() + 1),
            name => name.to_owned(),
        };
        let vorlagen = &mut self.z.einstellungen.vorlagen;
        vorlagen.retain(|v| v.name != name);
        vorlagen.push(Vorlage {
            name: name.clone(),
            vorgaben,
        });
        self.einstellungen();
        self.hinweis(Hinweis::Gemerkt(name));
    }

    // ---- Aussuchen ----

    /// Hält für ein Ja fest, wie das Foto gerade gezeigt wird. Ein späterer Vorschlag oder eine
    /// andere Vorgabe für den Rand ändert dann kein Bild mehr, das schon entschieden ist.
    fn vorschlag_festhalten(&mut self, foto: &FotoId) {
        let Some(info) = self.z.foto(foto).filter(|f| f.breite > 0) else {
            return;
        };
        let vorschlag = self.z.vorschlag(Some(info));
        if let Some(a) = self.z.aktiv_mut() {
            let stand = a.fotos.entry(foto.clone()).or_default();
            stand.bearbeitung.get_or_insert(vorschlag);
        }
    }

    fn entscheiden(&mut self, entscheidung: Entscheidung) {
        if self.z.ansicht != Ansicht::Aussuchen {
            return;
        }
        let Some(foto) = self.aktuell() else {
            return;
        };
        let vorher = self.ja_zahl();
        if entscheidung == Entscheidung::Ja {
            self.vorschlag_festhalten(&foto);
        }
        let mut phase = Phase::Aussuchen;
        self.auswahl_und_bilder(|a| {
            phase = a.phase;
            let zugeschnitten = phase == Phase::Zuschneiden && entscheidung == Entscheidung::Ja;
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

    /// Geht zum nächsten offenen Foto und meldet einen neuen Ordner.
    fn weiter(&mut self, foto: &FotoId) -> Option<FotoId> {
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

    fn ja_zahl(&self) -> usize {
        self.z.aktiv().map_or(0, |a| self.z.zahlen(a).ja)
    }

    /// Meldet die Zielmenge genau dann, wenn sie gerade erreicht wurde.
    fn ziel_pruefen(&mut self, vorher: usize) {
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

    fn rueckgaengig(&mut self) {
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
        let mut foto = None;
        self.auswahl_und_bilder(|a| foto = verlauf::rueckgaengig(a).flatten());
        if let Some(anzahl) = entfernt {
            self.hinweis(Hinweis::WiederDa(anzahl));
        }
        match (self.z.ansicht, foto) {
            (Ansicht::Aussuchen, Some(foto)) => self.zeigen(Some(foto)),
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

    fn zu_ordner(&mut self, pfad: &str) {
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
            .find(|id| a.entscheidung(id).is_none())
            .or(fotos.first())
            .cloned();
        if ziel.is_some() && ziel.as_ref() != self.z.aktuell() {
            self.zeigen(ziel);
        }
    }

    fn schliessen(&mut self) {
        // im zweiten Durchgang gehört der Zuschnitt dazu, Esc beendet dort den Durchgang
        let zuschneiden =
            self.im_zweiten_durchgang() && self.z.werkzeug == Some(Werkzeug::Zuschnitt);
        if self.z.einstellungen_offen.take().is_some() {
        } else if self.z.ansehen.gross.is_some() {
            self.z.ansehen.gross = None;
            self.z.ansehen.diashow = false;
        } else if let Some(v) = &mut self.z.vergleich {
            if v.gross.take().is_none() {
                self.z.vergleich = None;
            }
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

    fn vergleich_oeffnen(&mut self) {
        if self.z.ansicht != Ansicht::Aussuchen {
            return;
        }
        let (Some(foto), Some(a)) = (self.aktuell(), self.z.aktiv()) else {
            return;
        };
        let fotos: Vec<_> = self
            .z
            .aehnliche(a, &foto)
            .into_iter()
            .filter(|f| a.entscheidung(f).is_none())
            .collect();
        if fotos.len() < 2 {
            return self.hinweis(Hinweis::KeineAehnlichen);
        }
        for foto in &fotos {
            self.auftrag(Auftrag::Laden(foto.clone()));
        }
        self.z.werkzeug = None;
        self.z.vollansicht = false;
        self.z.vergleich = Some(Vergleich {
            fotos,
            gewaehlt: BTreeSet::new(),
            gross: None,
        });
    }

    fn vergleich_fertig(&mut self) {
        let Some(v) = self.z.vergleich.take_if(|v| !v.gewaehlt.is_empty()) else {
            return;
        };
        let vorher = self.ja_zahl();
        for foto in &v.gewaehlt {
            self.vorschlag_festhalten(foto);
        }
        self.auswahl_und_bilder(|a| {
            let phase = a.phase;
            let gruppe = v
                .fotos
                .iter()
                .map(|foto| {
                    let entscheidung = if v.gewaehlt.contains(foto) {
                        Entscheidung::Ja
                    } else {
                        Entscheidung::Nein
                    };
                    let vorher = setzen(a, foto, Some(entscheidung), false);
                    Schritt::Entschieden { vorher, phase }
                })
                .collect();
            a.verlauf.push(Schritt::Gruppe(gruppe));
        });
        self.ziel_pruefen(vorher);
        if let Some(letztes) = v.fotos.last() {
            self.weiter(letztes);
        }
    }

    fn im_zweiten_durchgang(&self) -> bool {
        self.z
            .aktiv()
            .is_some_and(|a| a.phase == Phase::Zuschneiden)
    }

    fn zweiter_durchgang(&mut self) {
        if self.z.entwurf.is_some() || self.ja_zahl() == 0 {
            return self.hinweis(Hinweis::KeineFotos);
        }
        self.ansicht_leeren();
        self.z.ansicht = Ansicht::Aussuchen;
        self.auswahl(|a| {
            a.phase = Phase::Zuschneiden;
            for stand in a.fotos.values_mut() {
                stand.zugeschnitten = false;
            }
        });
        let erstes = self.erstes_offenes();
        self.zeigen(erstes);
        self.werkzeug(Some(Werkzeug::Zuschnitt));
    }

    fn zweiter_durchgang_beenden(&mut self) {
        if !self.im_zweiten_durchgang() {
            return;
        }
        self.z.werkzeug = None;
        self.auswahl(|a| a.phase = Phase::Aussuchen);
        let erstes = self.erstes_offenes();
        self.zeigen(erstes);
    }

    // ---- Bearbeiten ----

    fn form_setzen(&mut self, form: Option<[f32; 2]>) {
        if form.is_some_and(|f| !form_gueltig(f)) {
            return self.hinweis(Hinweis::FormUngueltig);
        }
        let Some(foto) = self.aktuell() else {
            return;
        };
        let lage = self.z.vorschlag(self.z.foto(&foto)).lage;
        self.bearbeiten(|b| {
            if b.lage == Lage::Ganz {
                b.lage = lage;
            }
            b.form = form;
        });
    }

    fn zoom(&mut self, neu: impl FnOnce(f32) -> f32) {
        self.bearbeiten(|b| {
            if b.lage != Lage::Ganz {
                b.zoom = begrenzt(neu(b.zoom), 1.0, 8.0, b.zoom);
            }
        });
    }

    fn begradigen(&mut self, grad: f32) {
        self.bearbeiten(|b| {
            b.begradigen = (begrenzt(grad, -45.0, 45.0, b.begradigen) * 10.0).round() / 10.0;
        });
    }

    fn werte_zuruecksetzen(&mut self) {
        if self.z.werkzeug == Some(Werkzeug::Anpassen) {
            return self.bearbeiten(|b| b.licht = Licht::default());
        }
        let Some(foto) = self.aktuell() else {
            return;
        };
        let anfang = self.z.vorschlag(self.z.foto(&foto));
        self.bearbeiten(|b| {
            b.drehung = 0;
            b.begradigen = 0.0;
            b.lage = anfang.lage;
            b.form = None;
            b.zoom = 1.0;
            b.mitte = [0.5; 2];
        });
    }

    /// Ändert andere Fotos in einem Schritt, der sich zurücknehmen lässt.
    fn uebertragen(&mut self, fotos: &[FotoId], aendern: impl Fn(&mut Bearbeitung)) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let neu: Vec<_> = fotos
            .iter()
            .map(|foto| {
                let mut b = self.z.bearbeitung(a, foto);
                aendern(&mut b);
                (foto.clone(), b)
            })
            .collect();
        self.auswahl_und_bilder(|a| {
            let vorher = neu
                .into_iter()
                .map(|(foto, b)| {
                    let stand = a.fotos.entry(foto.clone()).or_default();
                    (foto, stand.bearbeitung.replace(b))
                })
                .collect();
            a.verlauf.push(Schritt::Uebertragen { vorher });
        });
    }

    fn auf_aehnliche(&mut self) {
        let (Some(foto), Some(a)) = (self.aktuell(), self.z.aktiv()) else {
            return;
        };
        let mut fotos = self.z.aehnliche(a, &foto);
        fotos.retain(|f| *f != foto);
        if fotos.is_empty() {
            return self.hinweis(Hinweis::KeineAehnlichen);
        }
        let von = self.z.bearbeitung(a, &foto);
        self.uebertragen(&fotos, |b| {
            b.licht = von.licht;
            b.zoom = von.zoom;
            b.mitte = von.mitte;
            b.begradigen = von.begradigen;
            b.form = von.form;
            b.lage = von.lage;
        });
        self.hinweis(Hinweis::Uebertragen(fotos.len()));
    }

    fn licht_auf_ordner(&mut self) {
        let (Some(foto), Some(a)) = (self.aktuell(), self.z.aktiv()) else {
            return;
        };
        let Some(ordner) = self.z.ordner_von(&foto).map(str::to_owned) else {
            return;
        };
        let im_ordner = self.z.ids_im_ordner(&ordner);
        let fotos: Vec<_> = self
            .z
            .fotos(a)
            .into_iter()
            .map(|f| f.id.clone())
            .filter(|id| *id != foto && im_ordner.contains(id))
            .collect();
        let licht = self.z.bearbeitung(a, &foto).licht;
        if !fotos.is_empty() {
            self.uebertragen(&fotos, |b| b.licht = licht);
        }
        self.hinweis(Hinweis::LichtFuerOrdner {
            fotos: fotos.len(),
            ordner: OrdnerWahl::neu(ordner).name().into(),
        });
    }

    // ---- Text ----

    /// Im offenen Werkzeug zeigt der erste Klick auf ein eingeschaltetes Wort nur sein Feld,
    /// erst der zweite schaltet es aus.
    fn text_teil(&mut self, teil: TextTeil) {
        if self.aktuell().is_none() {
            return;
        }
        let nur_zeigen = self.z.werkzeug == Some(Werkzeug::Text) && self.z.textfeld != teil;
        self.z.textfeld = teil;
        self.text(|a| {
            let t = &mut a.text;
            if !(t.an && t.hat(teil)) {
                t.einschalten(teil);
            } else if !nur_zeigen {
                t.setzen(teil, false);
                t.an = t.datum || t.ort || t.notiz;
            }
        });
    }

    fn textplatz(&mut self, platz: [f32; 2]) {
        if self.aktuell().is_none() {
            return;
        }
        let platz = platz.map(|v| begrenzt(v, 0.0, 1.0, 0.5));
        let alle = self.z.einstellungen.bedienung.textplatz_fuer == TextplatzFuer::AlleFotos;
        self.text(|a| {
            if !a.text.an {
                a.text.an = true;
                a.text.datum = true;
            }
            if alle {
                a.text.platz = platz;
                for b in a.fotos.values_mut().filter_map(|s| s.bearbeitung.as_mut()) {
                    b.textplatz = None;
                }
            }
        });
        if !alle {
            self.bearbeiten(|b| b.textplatz = Some(platz));
        }
    }

    fn stil_merken(&mut self, name: String) {
        let ordner = self
            .aktuell()
            .and_then(|f| self.z.ordner_von(&f).map(str::to_owned));
        let Some(a) = self.z.aktiv() else {
            return;
        };
        let stil = a
            .ordner
            .iter()
            .find(|o| Some(&o.pfad) == ordner.as_ref())
            .and_then(|o| o.stil.clone())
            .unwrap_or_else(|| a.text.stil.clone());
        let stile = &mut self.z.einstellungen.stile;
        let name = match name.trim() {
            "" => format!("Mein Stil {}", stile.len() + 1),
            name => name.to_owned(),
        };
        stile.retain(|s| s.name != name);
        stile.push(BenannterStil {
            name: name.clone(),
            stil,
        });
        self.einstellungen();
        self.hinweis(Hinweis::Gemerkt(name));
    }

    // ---- Ansehen ----

    fn gezeigte(&self) -> Vec<FotoId> {
        self.z.aktiv().map_or(Vec::new(), |a| self.z.gezeigte(a))
    }

    fn markierte_oder_alle(&self) -> Vec<FotoId> {
        let mut fotos = self.gezeigte();
        let markiert = &self.z.ansehen.markiert;
        if fotos.iter().any(|f| markiert.contains(f)) {
            fotos.retain(|f| markiert.contains(f));
        }
        fotos
    }

    fn markierung_aufheben(&mut self) {
        self.z.ansehen.markiert.clear();
        self.z.ansehen.anker = None;
    }

    fn bilder_entfernen(&mut self, mut fotos: Vec<FotoId>) {
        let Some(a) = self.z.aktiv() else {
            return;
        };
        fotos.retain(|f| a.entscheidung(f) == Some(Entscheidung::Ja));
        if fotos.is_empty() {
            return;
        }
        self.auswahl_und_bilder(|a| {
            let vorher = fotos
                .iter()
                .map(|f| setzen(a, f, Some(Entscheidung::Nein), false))
                .collect();
            a.verlauf.push(Schritt::Entfernt { vorher });
        });
        self.markierung_aufheben();
        self.z.ansehen.gross.take_if(|g| fotos.contains(g));
        self.hinweis(Hinweis::Entfernt(fotos.len()));
    }

    fn exportieren(&mut self, fotos: Vec<FotoId>) {
        if fotos.is_empty() {
            self.hinweis(Hinweis::KeineFotos);
        } else {
            self.auftrag(Auftrag::Exportieren(fotos));
        }
    }

    // ---- Meldungen der Arbeiter ----

    fn gemeldet(&mut self, meldung: Meldung) {
        match meldung {
            Meldung::OrdnerGelesen {
                ordner,
                fotos,
                neu_fuer,
            } => self.ordner_gelesen(ordner, fotos, neu_fuer),
            Meldung::FotoAusgewertet(info) => self.ausgewertet(vec![info]),
            Meldung::FotosAusgewertet(infos) => self.ausgewertet(infos),
            Meldung::HorizontGefunden { foto, grad: None } => {
                if self.aktuell() == Some(foto) {
                    self.hinweis(Hinweis::KeinHorizont);
                }
            }
            Meldung::HorizontGefunden {
                foto,
                grad: Some(grad),
            } => {
                if self.aktuell() == Some(foto) {
                    self.begradigen(grad);
                }
            }
            Meldung::Abgelegt {
                auswahl,
                foto,
                datei,
            } => {
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == auswahl) {
                    a.fotos.entry(foto.clone()).or_default().datei = datei;
                    a.aufraeumen(&foto);
                    self.auftrag(Auftrag::StandSichern(auswahl));
                }
            }
            Meldung::ImZielGeloescht { auswahl, fotos } => {
                if let Some(a) = self.z.auswahlen.iter_mut().find(|a| a.id == auswahl) {
                    for foto in fotos {
                        // Kam die Meldung doppelt, ist inzwischen vielleicht neu entschieden.
                        let Some(stand) = a.fotos.get_mut(&foto).filter(|f| f.datei.is_some())
                        else {
                            continue;
                        };
                        stand.datei = None;
                        stand.bleibt = false;
                        if stand.entscheidung == Some(Entscheidung::Ja) {
                            stand.entscheidung = Some(Entscheidung::Nein);
                            stand.zugeschnitten = false;
                        }
                        a.aufraeumen(&foto);
                    }
                    self.auftrag(Auftrag::StandSichern(auswahl));
                }
            }
            Meldung::BilderMitHinweis(fotos) => {
                self.z.ansehen.mit_hinweis = fotos.into_iter().collect();
            }
            Meldung::Fehler(text) => self.hinweis(Hinweis::Fehler(text)),
        }
    }

    fn ausgewertet(&mut self, infos: Vec<FotoInfo>) {
        let infos: HashMap<_, _> = infos.into_iter().map(|i| (i.id.clone(), i)).collect();
        for fotos in self.z.bestand.values_mut() {
            let mut umsortieren = false;
            for foto in fotos.iter_mut() {
                if let Some(info) = infos.get(&foto.id) {
                    umsortieren |= foto.zeit != info.zeit;
                    foto.clone_from(info);
                }
            }
            if umsortieren {
                sortieren(fotos);
            }
        }
    }

    fn ordner_gelesen(
        &mut self,
        ordner: String,
        mut fotos: Vec<FotoInfo>,
        neu_fuer: Option<AuswahlId>,
    ) {
        let name = OrdnerWahl::neu(ordner.as_str()).name().to_owned();
        let fuer_aktive = neu_fuer.is_some() && self.z.aktiv().map(|a| &a.id) == neu_fuer.as_ref();
        if fuer_aktive && fotos.is_empty() {
            return self.hinweis(Hinweis::OrdnerOhneFotos(name));
        }
        let anzahl = fotos.len();
        sortieren(&mut fotos);
        self.z.bestand.insert(ordner.clone(), fotos);
        self.auftrag(Auftrag::Auswerten(ordner.clone()));
        if fuer_aktive {
            let schon_da = self
                .z
                .aktiv()
                .is_some_and(|a| a.ordner.iter().any(|o| o.pfad == ordner));
            if schon_da {
                return self.hinweis(Hinweis::OrdnerSchonDa(name));
            }
            self.auswahl(|a| a.ordner.push(OrdnerWahl::neu(ordner)));
            self.hinweis(Hinweis::OrdnerDabei {
                name,
                fotos: anzahl,
            });
        } else if self.z.ansicht == Ansicht::Aussuchen {
            // erst jetzt ist bekannt, welche Fotos es gibt
            let ort = self.z.aktuell().and_then(|id| self.z.ordner_von(id));
            let hier = ort == Some(ordner.as_str());
            let unbekannt = ort.is_none();
            let alle_da = self.z.aktiv().is_some_and(|a| {
                a.ordner
                    .iter()
                    .filter(|o| o.gewaehlt)
                    .all(|o| self.z.bestand.contains_key(&o.pfad))
            });
            if hier || unbekannt && alle_da {
                self.foto_pruefen();
            }
        }
    }
}

/// Fotos kommen nach Aufnahmezeit, bei gleicher Zeit nach dem Namen.
fn sortieren(fotos: &mut [FotoInfo]) {
    fotos.sort_by(|a, b| {
        a.zeit
            .cmp(&b.zeit)
            .then_with(|| natuerlich(&a.name, &b.name))
    });
}

fn lage_setzen(b: &mut Bearbeitung, lage: Lage) {
    b.lage = lage;
    if lage == Lage::Ganz {
        b.zoom = 1.0;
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
