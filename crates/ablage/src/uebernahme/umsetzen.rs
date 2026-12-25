//! Übersetzt den Stand des Vorgängers in Auswahlen und Einstellungen.
//!
//! Dort gehören Entscheidungen zum Zielordner, hier zu einer Auswahl. Aus jeder pausierten Auswahl
//! wird deshalb eine, dazu je Zielordner eine für alles, was schon fertig ist und in keiner
//! pausierten steht.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone};
use kern::auswahl::{
    AblageEinst, Ablauf, Auswahl, AuswahlId, Bearbeitung, Datumsformat, Entscheidung, FotoId,
    FotoStand, Lage, Licht, OrdnerWahl, Phase, RAHMEN, Rahmen, Rand, TextEinst, TextStil, Vorgaben,
    Zeitraum, ZeitraumArt,
};
use kern::einstellungen::{
    BenannterStil, DiaBilder, DiaReihenfolge, DiaUebergang, Diashow, Einstellungen, Thema, Vorlage,
    form_gueltig,
};
use kern::textstil;
use kern::uebernahme::{Fehlt, Fund, Stammt, Uebernahme};
use kern::verlauf::{Schritt, Vorher};
use kern::zuschnitt;
use serde_json::{Value, json};

use super::format::{
    Ausrichtung, Bearbeitet, Eintrag, Format, Fuellung, Sitzung, Text, Zeitspanne, ordnername,
};
use super::lesen::{Stand, Ziel, fnv};
use crate::orte::umgezogen;
use crate::suche::kennung;

type Masse<'a> = &'a dyn Fn(&Path) -> Option<(u32, u32)>;

/// Eine künftige Auswahl
struct Plan<'a> {
    ziel: &'a Ziel,
    sitzung: Option<&'a Sitzung>,
    ordner: Vec<&'a Path>,
}

/// Verteilt die Ordner auf Auswahlen.
fn planen(stand: &Stand) -> Vec<Plan<'_>> {
    let mut plaene = Vec::new();
    let mut vergeben: Vec<(&Path, &Path, Option<Zeitspanne>)> = Vec::new();
    for sitzung in &stand.sitzungen {
        let ort = sitzung.settings.target.as_ref();
        let ziel = ort.and_then(|ort| stand.ziele.iter().find(|z| z.ort == *ort));
        let Some(ziel) = ziel.or(stand.ziele.first()) else {
            continue;
        };
        let zeit = sitzung.settings.date_filter;
        // Steht ein Ordner schon in einer neueren für denselben Rahmen, sind es dieselben Fotos und
        // dieselben Entscheidungen. Zweimal ausgesucht würden sie hier getrennt.
        let mut ordner: Vec<&Path> = Vec::new();
        for o in &sitzung.folders {
            let schon = vergeben
                .iter()
                .any(|(z, v, t)| *z == ziel.ort && v == o && (t.is_none() || *t == zeit));
            if !schon && !ordner.contains(&o.as_path()) {
                ordner.push(o);
            }
        }
        vergeben.extend(ordner.iter().map(|o| (ziel.ort.as_path(), *o, zeit)));
        if !ordner.is_empty() {
            plaene.push(Plan {
                ziel,
                sitzung: Some(sitzung),
                ordner,
            });
        }
    }
    for ziel in &stand.ziele {
        let ordner: BTreeSet<&Path> = ziel
            .bilder
            .keys()
            .chain(&ziel.kaputt)
            .filter_map(|foto| foto.parent())
            .filter(|o| !vergeben.iter().any(|(z, v, _)| *z == ziel.ort && v == o))
            .collect();
        if !ordner.is_empty() {
            plaene.push(Plan {
                ziel,
                sitzung: None,
                ordner: ordner.into_iter().collect(),
            });
        }
    }
    plaene
}

pub fn zaehlen(stand: &Stand) -> Fund {
    let eintraege = || stand.ziele.iter().flat_map(|z| z.bilder.values());
    let mit = |d: &str| eintraege().filter(|e| e.d == d).count();
    // Zu jedem behaltenen Foto speichert er eine Bearbeitung, auch wenn nichts verändert ist.
    let veraendert = |e: &&Eintrag| {
        let edit = e.edit.as_ref().filter(|_| e.d == "keep");
        edit.is_some_and(|edit| {
            let edit = serde_json::from_value::<Bearbeitet>(edit.clone());
            edit.is_ok_and(|edit| edit != Bearbeitet::default())
        })
    };
    Fund {
        auswahlen: planen(stand).len(),
        ja: mit("keep"),
        nein: mit("skip"),
        bearbeitet: eintraege().filter(veraendert).count(),
        orte: stand.orte.len(),
        stile: stand.stile.len(),
        vorlagen: if stand.benannt { stand.ziele.len() } else { 0 },
        tasten: tasten(stand).0.len(),
        unlesbar: stand.unlesbar.clone(),
    }
}

pub fn umsetzen(stand: Stand, masse: Masse<'_>, jetzt: NaiveDateTime) -> Uebernahme {
    let mut werk = Werk {
        stand: &stand,
        masse,
        jetzt,
        orte: HashMap::new(),
        stile: HashMap::new(),
        rest: Rest::default(),
    };
    let plaene = planen(&stand);
    let mut auswahlen: Vec<Auswahl> = plaene.iter().map(|p| werk.auswahl(p)).collect();
    auswahlen.sort_by_key(|a| std::cmp::Reverse(a.geaendert));
    let einstellungen = werk.einstellungen();

    let ordner: HashSet<&Path> = plaene
        .iter()
        .flat_map(|p| p.ordner.iter().copied())
        .collect();
    let ohne = |alle: &mut dyn Iterator<Item = &PathBuf>| {
        alle.filter(|p| !ordner.contains(p.as_path())).count()
    };
    let mut rest = stand.unlesbar.clone();
    werk.rest.saetze(&mut rest);
    let orte = ohne(&mut stand.orte.keys());
    if orte > 0 {
        rest.push(format!(
            "Orte zu Ordnern, die in keiner Auswahl vorkommen: {orte}."
        ));
    }
    let stile = ohne(&mut stand.ordnerstile.keys());
    if stile > 0 {
        rest.push(format!(
            "Textstile zu Ordnern, die in keiner Auswahl vorkommen: {stile}."
        ));
    }
    Uebernahme {
        auswahlen,
        einstellungen,
        einstellungen_ganz: stand.einstellungen_ganz,
        rest,
    }
}

/// Zählt, was sich nicht übertragen ließ.
#[derive(Default)]
struct Rest {
    unbekannt: usize,
    bearbeitung_kaputt: usize,
    ohne_masse: usize,
    ganz_anders: usize,
    stile_kaputt: BTreeSet<String>,
    tasten: Vec<String>,
}

impl Rest {
    fn saetze(&self, aus: &mut Vec<String>) {
        let mut zahl = |anzahl: usize, text: &str| {
            if anzahl > 0 {
                aus.push(format!("{text}: {anzahl}."));
            }
        };
        zahl(
            self.unbekannt,
            "Fotos mit unbekannter Entscheidung, sie sind wieder offen",
        );
        zahl(
            self.bearbeitung_kaputt,
            "Behaltene Fotos mit beschädigter Bearbeitung, für sie gilt der Vorschlag",
        );
        zahl(
            self.ohne_masse,
            "Behaltene Fotos mit unlesbaren Maßen, ihr Ausschnitt ist neu vorgeschlagen",
        );
        zahl(
            self.ganz_anders,
            "Ganze Fotos mit Rand, die hochkant, verschoben oder vergrößert waren. Hier stehen sie \
             mittig im Querformat",
        );
        for name in &self.stile_kaputt {
            aus.push(format!("Der Textstil „{name}“ ist beschädigt."));
        }
        if !self.tasten.is_empty() {
            aus.push(format!(
                "Tasten, die es hier nicht gibt: {}.",
                self.tasten.join(", ")
            ));
        }
    }
}

struct Werk<'a> {
    stand: &'a Stand,
    masse: Masse<'a>,
    jetzt: NaiveDateTime,
    /// Wo die Ordner jetzt liegen, `None`: nirgends
    orte: HashMap<&'a Path, Option<PathBuf>>,
    stile: HashMap<PathBuf, Option<(TextStil, [f32; 2])>>,
    rest: Rest,
}

impl<'a> Werk<'a> {
    fn auswahl(&mut self, plan: &Plan<'a>) -> Auswahl {
        let stand = self.stand;
        let (ziel, sitzung) = (plan.ziel, plan.sitzung);
        let mut a = Auswahl::neu(kennung_fuer(plan), self.zeitpunkt(plan));
        a.name = match sitzung {
            Some(s) => s.titel(),
            None if ziel.name.is_empty() => ordnername(&ziel.ort),
            None => ziel.name.clone(),
        };
        let format = sitzung.map_or(&ziel.format, |s| &s.settings.format);
        let masse = Masz::neu(format);
        a.uebernehmen(vorgaben(format, &masse, stand.zwei_durchgaenge));
        a.ziel = (ziel.menge > 0).then_some(ziel.menge);
        a.ziel_zuletzt = a.ziel.unwrap_or(a.ziel_zuletzt);
        if let Some(spanne) = sitzung.and_then(|s| s.settings.date_filter) {
            a.zeitraum = zeitraum(spanne, a.zeitraum);
        }
        let text = sitzung.map_or(&stand.text, |s| &s.settings.text);
        a.text = self.text(text);

        let mut kennungen: HashMap<&Path, FotoId> = HashMap::new();
        for alt in &plan.ordner {
            let fotos: Vec<(&Path, &Eintrag)> = ziel
                .bilder
                .iter()
                .filter(|(foto, _)| foto.parent() == Some(alt))
                .map(|(foto, e)| (foto.as_path(), e))
                .collect();
            let neu = self.ort(alt, &fotos);
            let mut o = OrdnerWahl::neu(neu.as_deref().unwrap_or(alt).to_string_lossy());
            // Ohne eigenen Ort stand dort der Name des Ordners.
            let ort = stand.orte.get(*alt).cloned();
            o.ort = ort.unwrap_or_else(|| ordnername(alt));
            let stil = self.ordnerstil(alt);
            // Dort gehörte der Platz zum Stil, hier zum einzelnen Foto. Deshalb gilt er auch am
            // Ordner, für alle, die noch kommen.
            let platz = stil.as_ref().map(|(_, platz)| *platz);
            o.textplatz = platz.filter(|p| *p != a.text.platz);
            o.stil = stil.map(|(stil, _)| stil);
            let mut stammt = Stammt {
                ziel: ziel.ort.to_string_lossy().into_owned(),
                ordner: alt.to_string_lossy().into_owned(),
                ..Default::default()
            };
            let Some(neu) = neu else {
                stammt.fehlt = Fehlt::Ordner;
                stammt.merken(&mut o);
                a.ordner.push(o);
                continue;
            };
            let klein = |foto: &Path| {
                let name = foto.file_name().unwrap_or_default();
                name.to_string_lossy().to_lowercase()
            };
            let hierin = ziel.kaputt.iter().filter(|f| f.parent() == Some(alt));
            let mut unlesbar: BTreeSet<String> = hierin.map(|f| klein(f)).collect();
            let mut weg = BTreeSet::new();
            for (foto, eintrag) in fotos {
                let Some(name) = foto.file_name() else {
                    continue;
                };
                let hier = neu.join(name);
                let Some(id) = kennung(&hier) else {
                    weg.insert(klein(foto));
                    continue;
                };
                let Some(mut f) = self.foto(&hier, eintrag, ziel, &masse, a.ablauf) else {
                    self.rest.unbekannt += 1;
                    unlesbar.insert(klein(foto));
                    continue;
                };
                if let (Some(b), Some(platz)) = (&mut f.bearbeitung, platz) {
                    b.textplatz = Some(platz).filter(|p| *p != a.text.platz);
                }
                kennungen.insert(foto, id.clone());
                a.fotos.insert(id, f);
            }
            stammt.fehlt = match ziel.unlesbar {
                true => Fehlt::Entscheidungen,
                false => Fehlt::fotos(weg, unlesbar),
            };
            stammt.merken(&mut o);
            a.ordner.push(o);
        }
        // Grob Ausgesuchtes wartet noch auf den zweiten Durchgang.
        let grob = |foto: &&Path| ziel.bilder.get(*foto).is_some_and(|e| e.grob);
        if a.ablauf == Ablauf::Zusammen && kennungen.keys().any(&grob) {
            a.ablauf = Ablauf::Nacheinander;
            for (foto, id) in &kennungen {
                if let Some(f) = a.fotos.get_mut(id) {
                    f.zugeschnitten = f.entscheidung == Some(Entscheidung::Ja) && !grob(foto);
                }
            }
        }
        a.verlauf = verlauf(&ziel.verlauf, &kennungen);
        a.aktuell = sitzung.and_then(|s| s.image.as_deref()).and_then(|bild| {
            let ordner = self.orte.get(bild.parent()?)?.as_ref()?;
            let id = kennung(&ordner.join(bild.file_name()?))?;
            (!a.fotos.contains_key(&id)).then_some(id)
        });
        a.begrenzen();
        a
    }

    fn zeitpunkt(&self, plan: &Plan) -> NaiveDateTime {
        let sitzung = plan.sitzung.map(|s| s.updated).filter(|s| *s > 0);
        let sitzung = sitzung.and_then(|s| Local.timestamp_opt(s, 0).single());
        let datei = plan.ziel.geaendert.map(DateTime::<Local>::from);
        let zeit = sitzung.or(datei).map(|z| z.naive_local());
        // Aus der Zukunft kommt nichts, sonst stünde es ewig ganz vorn.
        zeit.map_or(self.jetzt, |z| z.min(self.jetzt))
    }

    /// Wo der Ordner jetzt liegt. Ein Laufwerk kann inzwischen anders heißen, dann muss dort aber
    /// eines der entschiedenen Fotos liegen.
    fn ort(&mut self, alt: &'a Path, fotos: &[(&Path, &Eintrag)]) -> Option<PathBuf> {
        if let Some(bekannt) = self.orte.get(alt).filter(|o| o.is_some()) {
            return bekannt.clone();
        }
        let ort = if alt.is_dir() {
            Some(alt.to_owned())
        } else {
            let hier = |ort: &str| {
                let mut namen = fotos.iter().filter_map(|(foto, _)| foto.file_name());
                namen.any(|name| Path::new(ort).join(name).is_file())
            };
            let da = |ort: &str| Path::new(ort).is_dir();
            umgezogen(&alt.to_string_lossy(), da, hier).map(PathBuf::from)
        };
        self.orte.insert(alt, ort.clone());
        ort
    }

    /// `None`: Was entschieden ist, ist nicht bekannt.
    fn foto(
        &mut self,
        hier: &Path,
        eintrag: &Eintrag,
        ziel: &Ziel,
        masse: &Masz,
        ablauf: Ablauf,
    ) -> Option<FotoStand> {
        let nein = FotoStand {
            entscheidung: Some(Entscheidung::Nein),
            ..Default::default()
        };
        match eintrag.d.as_str() {
            "skip" => return Some(nein),
            "keep" => {}
            _ => return None,
        }
        // Wer das fertige Bild löscht, will es nicht mehr. So hält es auch der Vorgänger.
        let geloescht = |bild: &PathBuf| ziel.da && !bild.exists();
        if eintrag.out.as_ref().is_some_and(geloescht) {
            return Some(nein);
        }
        let bearbeitung = eintrag.edit.as_ref().and_then(|edit| {
            let Ok(edit) = serde_json::from_value::<Bearbeitet>(edit.clone()) else {
                self.rest.bearbeitung_kaputt += 1;
                return None;
            };
            Some(self.bearbeitung(hier, &edit, masse))
        });
        Some(FotoStand {
            entscheidung: Some(Entscheidung::Ja),
            zugeschnitten: ablauf == Ablauf::Nacheinander && !eintrag.grob,
            bearbeitung,
            ..Default::default()
        })
    }

    fn bearbeitung(&mut self, hier: &Path, e: &Bearbeitet, masse: &Masz) -> Bearbeitung {
        let mut b = Bearbeitung {
            drehung: e.rot % 4,
            begradigen: e.angle.clamp(-15.0, 15.0),
            zoom: e.zoom,
            rand: rand(e.bg.unwrap_or(self.stand.fuellung)),
            licht: Licht {
                hell: e.tone.bright,
                kontrast: e.tone.contrast,
                automatisch: e.tone.auto,
                ..Default::default()
            },
            ..Default::default()
        };
        let mitte = [e.cx, e.cy];
        let foto = (self.masse)(hier).filter(|(b, h)| *b > 0 && *h > 0);
        let hochkant = match e.orient {
            Some(lage) => Some(lage == Ausrichtung::Hochkant),
            None => foto.map(|(breite, hoehe)| match b.drehung % 2 {
                1 => breite > hoehe,
                _ => hoehe > breite,
            }),
        };
        if e.fill {
            b.lage = Lage::Ganz;
            b.zoom = 1.0;
            let mittig = mitte.iter().all(|v| (v - 0.5).abs() < 0.005);
            if hochkant != Some(false) || !mittig || (e.zoom - 1.0).abs() >= 0.005 {
                self.rest.ganz_anders += 1;
            }
            return b;
        }
        let (Some(foto), Some(hochkant)) = (foto, hochkant) else {
            self.rest.ohne_masse += 1;
            b.zuschnitt_offen = true;
            return b;
        };
        (b.lage, b.form) = if hochkant { masse.hochkant } else { masse.quer };
        // Dort steht die Mitte des Ausschnitts im Foto, hier seine Lage im freien Platz.
        b.mitte = zuschnitt::lage(foto, &b, &masse.rahmen).mitte_auf(mitte);
        b
    }

    fn text(&mut self, t: &Text) -> TextEinst {
        let (stil, platz) = match &t.look {
            Some(look) => self.stil(look, "Text aufs Bild"),
            None => self.stil(&von_frueher(t), "Text aufs Bild"),
        }
        .unwrap_or_else(|| (TextStil::default(), TextEinst::default().platz));
        TextEinst {
            an: t.enabled,
            datum: t.date_fmt != 4,
            ort: t.place,
            notiz: t.note,
            datumsformat: match t.date_fmt {
                1 => Datumsformat::Lang,
                2 => Datumsformat::Monat,
                3 => Datumsformat::Jahr,
                _ => Datumsformat::Kurz,
            },
            platz,
            stil,
            ..Default::default()
        }
    }

    /// Stil und Platz. Ein kaputter Stil steht danach im Rest.
    fn stil(&mut self, look: &Value, sonst: &str) -> Option<(TextStil, [f32; 2])> {
        let gelesen = benannter_stil(look, sonst);
        let platz = look.get("pos").and_then(Value::as_u64).unwrap_or(6).min(8);
        match gelesen {
            Ok(stil) => {
                let platz = [(platz % 3) as f32 / 2.0, (platz / 3) as f32 / 2.0];
                Some((stil.stil, platz))
            }
            Err(name) => {
                self.rest.stile_kaputt.insert(name);
                None
            }
        }
    }

    fn ordnerstil(&mut self, ordner: &Path) -> Option<(TextStil, [f32; 2])> {
        if let Some(bekannt) = self.stile.get(ordner) {
            return bekannt.clone();
        }
        let look = self.stand.ordnerstile.get(ordner)?;
        let stil = self.stil(look, &ordnername(ordner));
        self.stile.insert(ordner.to_owned(), stil.clone());
        stil
    }

    fn einstellungen(&mut self) -> Einstellungen {
        let stand = self.stand;
        let mut e = Einstellungen::default();
        e.aussehen.thema = match stand.thema {
            1 | 5 => Thema::Dunkel,
            2..=4 => Thema::Hell,
            _ => Thema::Windows,
        };
        e.aussehen.schriftgroesse =
            ((stand.schriftgroesse * 10.0).round() * 10.0).clamp(80.0, 140.0) as u8;
        e.bedienung.schlauer_ausschnitt = stand.schlau;
        let dia = &stand.diashow;
        e.bedienung.diashow = Diashow {
            dauer: dia.sekunden as f32,
            uebergang: match dia.uebergang {
                1 => DiaUebergang::Schieben,
                2 => DiaUebergang::Ohne,
                _ => DiaUebergang::Ueberblenden,
            },
            reihenfolge: match dia.zufall {
                true => DiaReihenfolge::Zufall,
                false => DiaReihenfolge::NachDatum,
            },
            bilder: match dia.bilder {
                1 => DiaBilder::Quer,
                2 => DiaBilder::Hochkant,
                _ => DiaBilder::Alle,
            },
            datum: dia.datum,
            vollbild: dia.vollbild,
        };
        e.rand = rand(stand.fuellung);
        for (nr, look) in stand.stile.iter().enumerate() {
            match benannter_stil(look, &format!("Stil {}", nr + 1)) {
                Ok(stil) => e.stile.push(stil),
                Err(name) => {
                    self.rest.stile_kaputt.insert(name);
                }
            }
        }
        for ziel in &stand.ziele {
            let masse = Masz::neu(&ziel.format);
            let eigener = !RAHMEN.iter().any(|(name, ..)| *name == masse.rahmen.name);
            if eigener && !e.rahmen.contains(&masse.rahmen) {
                e.rahmen.push(masse.rahmen.clone());
            }
            if stand.benannt {
                e.vorlagen.push(Vorlage {
                    name: match ziel.name.as_str() {
                        "" => ordnername(&ziel.ort),
                        name => name.to_owned(),
                    },
                    vorgaben: vorgaben(&ziel.format, &masse, stand.zwei_durchgaenge),
                });
            }
        }
        (e.tasten, self.rest.tasten) = tasten(stand);
        e.begrenzen();
        e
    }
}

/// Immer dieselbe für dieselbe Auswahl des Vorgängers. So entsteht beim zweiten Mal nichts doppelt.
fn kennung_fuer(plan: &Plan) -> AuswahlId {
    let ziel = plan.ziel.ort.to_string_lossy().to_lowercase();
    let teil = match plan.sitzung {
        // Nummern vergibt der Vorgänger nach dem Löschen neu, mit dem ersten Ordner passt es wieder.
        Some(s) => {
            let erster = s.folders.first().map(|o| o.to_string_lossy());
            format!("{}|{}", s.id, erster.unwrap_or_default().to_lowercase())
        }
        None => "fertig".into(),
    };
    AuswahlId(format!(
        "vorgaenger-{:016x}",
        fnv(&format!("{ziel}|{teil}"))
    ))
}

/// Rahmen und Seitenverhältnisse
struct Masz {
    rahmen: Rahmen,
    /// Ohne vorgegebene Auflösung behielten Fotos ihre volle Größe.
    voll: bool,
    /// Lage und eigene Form, je nachdem, wie ein Foto dort hieß
    quer: (Lage, Option<[f32; 2]>),
    hochkant: (Lage, Option<[f32; 2]>),
}

impl Masz {
    fn neu(f: &Format) -> Self {
        let quer = (Lage::Quer, None);
        let hochkant = (Lage::Hochkant, None);
        if let Some((breite, hoehe)) = aufloesung(&f.frame) {
            let bekannt = RAHMEN.iter().find(|(_, b, h)| (*b, *h) == (breite, hoehe));
            let name = bekannt.map_or(format!("{breite} × {hoehe}"), |(name, ..)| (*name).into());
            return Self {
                rahmen: Rahmen::neu(name, breite, hoehe),
                voll: false,
                quer,
                hochkant,
            };
        }
        let oder = |text: &str, sonst: f32| verhaeltnis(text).unwrap_or(sonst);
        let q = oder(&f.ratio_quer, 16.0 / 9.0);
        let h = oder(&f.ratio_hoch, 9.0 / 16.0);
        let lang = q.max(1.0 / q);
        let nah = |a: f32, b: f32| (a / b - 1.0).abs() < 0.004;
        let bekannt = RAHMEN
            .iter()
            .find(|(_, b, h)| nah(*b as f32 / *h as f32, lang));
        let rahmen = match bekannt {
            Some((name, b, h)) => Rahmen::neu(*name, *b, *h),
            None => Rahmen::neu(f.ratio_quer.trim(), 1920, (1920.0 / lang).round() as u32),
        };
        let lage = |v: f32| {
            let lage = if v < 1.0 { Lage::Hochkant } else { Lage::Quer };
            let form = [v.max(1.0 / v), 1.0];
            let eigene = !nah(form[0], rahmen.verhaeltnis()) && form_gueltig(form);
            (lage, eigene.then_some(form))
        };
        Self {
            voll: true,
            quer: lage(q),
            hochkant: lage(h),
            rahmen,
        }
    }
}

/// Lange Seite zuerst
fn aufloesung(text: &str) -> Option<(u32, u32)> {
    let text = text.to_lowercase().replace(['×', ' '], "x");
    let (a, b) = text.split_once('x')?;
    let zahl = |t: &str| t.trim_matches('x').parse::<u32>().ok();
    let (a, b) = (zahl(a)?, zahl(b)?);
    let geht = |v: u32| (100..=20_000).contains(&v);
    (geht(a) && geht(b)).then_some((a.max(b), a.min(b)))
}

fn verhaeltnis(text: &str) -> Option<f32> {
    let [breite, hoehe] = zuschnitt::form_lesen(text)?;
    Some(breite / hoehe)
}

fn vorgaben(f: &Format, masse: &Masz, zwei_durchgaenge: bool) -> Vorgaben {
    Vorgaben {
        rahmen: masse.rahmen.clone(),
        volle_aufloesung: masse.voll,
        ablauf: match zwei_durchgaenge {
            true => Ablauf::Nacheinander,
            false => Ablauf::Zusammen,
        },
        // Der Zielordner bleibt leer: In dem des Vorgängers wird nichts verändert.
        ablage: AblageEinst {
            hoechstgroesse_an: f.max_mb > 0.0,
            hoechstgroesse_mb: match f.max_mb {
                mb if mb > 0.0 => mb.clamp(0.1, 10.0),
                _ => AblageEinst::default().hoechstgroesse_mb,
            },
            ..Default::default()
        },
        ..Default::default()
    }
}

fn zeitraum(spanne: Zeitspanne, sonst: Zeitraum) -> Zeitraum {
    let (von, bis) = (spanne.from.min(spanne.to), spanne.from.max(spanne.to));
    let erster = |(jahr, monat): (i32, u32)| NaiveDate::from_ymd_opt(jahr, monat, 1);
    let danach = match bis {
        (jahr, 12) => (jahr + 1, 1),
        (jahr, monat) => (jahr, monat + 1),
    };
    let art = if von == bis {
        ZeitraumArt::Monat
    } else if von.0 == bis.0 && (von.1, bis.1) == (1, 12) {
        ZeitraumArt::Jahr
    } else {
        ZeitraumArt::Eigener
    };
    let (Some(erster_tag), Some(danach)) = (erster(von), erster(danach)) else {
        return sonst;
    };
    Zeitraum {
        art,
        jahr: von.0,
        monat: von.1,
        von: Some(erster_tag),
        bis: danach.pred_opt(),
    }
}

fn rand(f: Fuellung) -> Rand {
    match f.kind {
        0 => Rand::Unscharf(f.blur.min(100)),
        1 => Rand::Fotofarbe,
        2 => Rand::Schwarz,
        _ => Rand::Weiss,
    }
}

/// Was noch entschieden ist, in der Reihenfolge von damals. „Rückgängig“ reicht so bis dorthin.
fn verlauf(alt: &[PathBuf], kennungen: &HashMap<&Path, FotoId>) -> Vec<Schritt> {
    let mut gesehen = HashSet::new();
    let mut schritte: Vec<Schritt> = alt
        .iter()
        .rev()
        .filter_map(|foto| kennungen.get(foto.as_path()))
        .filter(|id| gesehen.insert(*id))
        .map(|id| Schritt::Entschieden {
            vorher: Vorher {
                foto: id.clone(),
                entscheidung: None,
                zugeschnitten: false,
                bleibt: false,
            },
            phase: Phase::Aussuchen,
        })
        .collect();
    schritte.reverse();
    schritte
}

/// Bis Version 3.2 gab es nur Platz, Größe und eine von drei Arten.
fn von_frueher(t: &Text) -> Value {
    let (bg, opacity) = match t.style {
        1 => (2, 0.96),
        2 => (1, 0.72),
        _ => (1, 0.96),
    };
    let pos = match t.pos {
        3..=5 => t.pos - 3,
        pos => 6 + pos.min(2),
    };
    let size = [2.4, 3.2, 4.2].get(t.size).copied().unwrap_or(3.2);
    json!({ "font": 0, "size_pct": size, "color": [255, 255, 255], "bg": bg,
            "opacity": opacity, "pos": pos, "upper": false })
}

/// Bei einem kaputten Stil kommt sein Name zurück.
fn benannter_stil(look: &Value, sonst: &str) -> Result<BenannterStil, String> {
    let name = look.get("name").and_then(Value::as_str);
    let name = name.filter(|n| !n.trim().is_empty()).unwrap_or(sonst);
    textstil::lesen(look.to_string().as_bytes(), sonst).map_err(|_| name.to_owned())
}

/// Aktionen des Vorgängers, wie sie hier heißen, und ihre Vorgabe dort.
const AKTIONEN: [(&str, &str, &[&str]); 16] = [
    ("keep", "ja", &["ArrowRight", "D"]),
    ("skip", "nein", &["ArrowLeft", "A"]),
    ("undo", "rueckgaengig", &["Backspace"]),
    ("rot_r", "drehen", &["R"]),
    ("rot_l", "drehen-links", &["L"]),
    ("orient", "lage", &["H"]),
    ("fill", "ganz", &["F"]),
    ("text", "text", &["T"]),
    ("burst", "aehnliche", &["S"]),
    ("zoom_in", "zoom-groesser", &["Plus", "Equals"]),
    ("zoom_out", "zoom-kleiner", &["Minus"]),
    ("reset", "zuruecksetzen", &["0"]),
    ("gallery", "ansehen", &["G"]),
    ("guide", "hilfslinien", &["O"]),
    ("straighten", "horizont-finden", &["B"]),
    ("enhance", "automatisch", &["E"]),
];

/// Geänderte Tasten unter dem neuen Namen der Aktion, dazu was es hier nicht gibt. Die Namen der
/// Tasten sind die von egui.
fn tasten(stand: &Stand) -> (BTreeMap<String, Vec<String>>, Vec<String>) {
    // Pfeile heißen beim Speichern kürzer als in der Vorgabe.
    let gleich = |taste: &str| match taste {
        "Right" => "ArrowRight".to_owned(),
        "Left" => "ArrowLeft".to_owned(),
        "Up" => "ArrowUp".to_owned(),
        "Down" => "ArrowDown".to_owned(),
        taste => taste.to_owned(),
    };
    let (mut neu, mut unbekannt) = (BTreeMap::new(), Vec::new());
    for (aktion, namen) in &stand.tasten {
        let namen: Vec<String> = namen.iter().map(|n| gleich(n)).collect();
        match AKTIONEN.iter().find(|(alt, ..)| alt == aktion) {
            Some((_, _, vorgabe)) if namen == *vorgabe => {}
            Some((_, hier, _)) => {
                neu.insert((*hier).to_owned(), namen);
            }
            None => unbekannt.push(format!("{} für „{aktion}“", namen.join(" und "))),
        }
    }
    (neu, unbekannt)
}
