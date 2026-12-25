//! Die Arbeiter mit echten Dateien, aber einer Werkstatt, die nur so tut, als ob.
#![allow(clippy::unwrap_used)]
#![allow(clippy::disallowed_methods)] // legt Testdateien an

mod einlesen;
mod ersetzen;
mod im_ziel;
mod schliessen;
mod vorbereitet;

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bild::aufnahme::Aufnahme;
use chrono::{NaiveDate, NaiveDateTime};
use image::RgbImage;
use kern::auswahl::Baustein;
use kern::einstellungen::Einstellungen;

use super::*;

/// Beobachtet, was die Werkstatt tut, und bremst sie.
#[derive(Default)]
struct Probe {
    geladen: Mutex<Vec<String>>,
    ladezeit_ms: AtomicUsize,
    /// `laden` wartet, solange das gesetzt ist
    laden_haengt: AtomicBool,
    speicherzeit_ms: AtomicUsize,
    /// `fertig` wartet, solange das gesetzt ist
    ausgabe_haengt: AtomicBool,
    /// So oft hat `fertig` begonnen
    ausgaben: AtomicUsize,
    /// `kopf` wartet, solange das gesetzt ist
    laufwerk_haengt: AtomicBool,
    /// `kopf` wartet bei dem Foto mit diesem Namen
    haengt_bei: Mutex<Option<String>>,
    /// so oft wurde ein Ordner durchsucht
    gelesene_ordner: AtomicUsize,
    /// `ordner_lesen` wartet nach dem Durchsuchen, solange das gesetzt ist
    lesen_haengt: AtomicBool,
    /// `gemeinter_ordner` wartet, solange das gesetzt ist
    klaeren_haengt: AtomicBool,
    /// Maße, die ein Foto statt der üblichen hat, nach Namen
    masse: Mutex<HashMap<String, (u32, u32)>>,
    /// `kopf` meldet einen Fehler, solange das gesetzt ist
    kopf_scheitert: AtomicBool,
    /// `ordner_lesen` für `\\offline-nas` wartet, solange das gesetzt ist
    netz_haengt: AtomicBool,
    /// `ordner_lesen` meldet für diesen Pfad `PermissionDenied`
    gesperrt: Mutex<Option<PathBuf>>,
    vorschaubilder: AtomicUsize,
    abdruecke: AtomicUsize,
    schaerfen: AtomicUsize,
}

impl Probe {
    fn masse(&self, pfad: &Path) -> (u32, u32) {
        let masse = self.masse.lock().unwrap();
        masse.get(&name(pfad)).copied().unwrap_or((300, 200))
    }
}

struct Attrappe(Arc<Probe>);

fn name(pfad: &Path) -> String {
    pfad.file_stem().unwrap().to_string_lossy().into_owned()
}

fn kurzwert(text: &str) -> u64 {
    let mut wert = DefaultHasher::new();
    text.hash(&mut wert);
    wert.finish()
}

fn aufnahme(pfad: &Path) -> Aufnahme {
    Aufnahme {
        zeit: uhr(),
        aus_foto: !name(pfad).contains("ohne zeit"),
    }
}

fn uhr() -> NaiveDateTime {
    let tag = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
    tag.and_hms_opt(12, 0, 0).unwrap()
}

fn warten(ms: &AtomicUsize) {
    std::thread::sleep(Duration::from_millis(ms.load(Ordering::SeqCst) as u64));
}

impl Werkstatt for Attrappe {
    fn laden(&self, pfad: &Path, _: u32) -> Result<Foto, Ladefehler> {
        self.0.geladen.lock().unwrap().push(name(pfad));
        while self.0.laden_haengt.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        warten(&self.0.ladezeit_ms);
        assert!(!name(pfad).contains("absturz"), "so ein Foto gibt es");
        if name(pfad).contains("kaputt") {
            return Err(Ladefehler::Beschaedigt);
        }
        Ok(Foto {
            bild: RgbImage::new(3, 2),
            groesse: self.0.masse(pfad),
            aufnahme: aufnahme(pfad),
        })
    }

    fn kopf(&self, pfad: &Path) -> io::Result<Kopf> {
        let hier = Some(name(pfad));
        while self.0.laufwerk_haengt.load(Ordering::SeqCst)
            || *self.0.haengt_bei.lock().unwrap() == hier
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        if self.0.kopf_scheitert.load(Ordering::SeqCst) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let heic = name(pfad).contains("heic");
        Ok(Kopf {
            aufnahme: aufnahme(pfad),
            groesse: (!heic).then(|| self.0.masse(pfad)),
        })
    }

    fn vorschlag(&self, _: &RgbImage, verhaeltnis: f32, gesichter: bool) -> [f32; 2] {
        // bei 4:3 anders als bei 16:9, ohne Schutz der Gesichter rechts statt links
        [
            if gesichter { 0.25 } else { 0.75 },
            if verhaeltnis < 1.5 { 0.75 } else { 0.5 },
        ]
    }

    fn horizont(&self, _: &RgbImage) -> Option<f32> {
        Some(1.5)
    }

    fn vorschaubild(
        &self,
        _: &Zwischen,
        _: &FotoInfo,
    ) -> Result<(Vorschau, Option<Kopf>), Ladefehler> {
        std::thread::sleep(Duration::from_millis(20));
        self.0.vorschaubilder.fetch_add(1, Ordering::SeqCst);
        let vorschau = Vorschau {
            breite: 1,
            hoehe: 1,
            rgb: vec![0; 3],
        };
        Ok((vorschau, None))
    }

    /// „abdruck7“ im Namen gibt den Fingerabdruck vor, sonst sieht jedes Foto anders aus.
    fn abdruck(&self, _: &Zwischen, foto: &FotoInfo) -> Option<(u64, Option<Kopf>)> {
        self.0.abdruecke.fetch_add(1, Ordering::SeqCst);
        let vorgabe = foto.name.split_once("abdruck");
        let abdruck = vorgabe.and_then(|(_, zahl)| zahl.parse().ok());
        Some((abdruck.unwrap_or_else(|| kurzwert(&foto.name)), None))
    }

    fn schaerfe(&self, pfad: &Path) -> Option<f32> {
        self.0.schaerfen.fetch_add(1, Ordering::SeqCst);
        Some(if name(pfad).contains("unscharf") {
            10.0
        } else {
            100.0
        })
    }

    fn fertig(&self, _: &Auswahl, bild: &Bild) -> Result<Vec<u8>, String> {
        self.0.ausgaben.fetch_add(1, Ordering::SeqCst);
        while self.0.ausgabe_haengt.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        warten(&self.0.speicherzeit_ms);
        Ok(format!("{} {}", bild.info.name, bild.bearbeitung.zoom).into_bytes())
    }

    fn frei(&self, _: &Path) -> Option<u64> {
        None
    }

    fn ordner_lesen(
        &self,
        pfad: &Path,
        ziele: &[PathBuf],
        weiter: &mut dyn FnMut() -> bool,
    ) -> io::Result<Fund> {
        if pfad.to_string_lossy().starts_with("\\\\offline-nas") {
            while self.0.netz_haengt.load(Ordering::SeqCst) {
                if !weiter() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            return Err(io::Error::new(io::ErrorKind::NotFound, "nicht erreichbar"));
        }
        if self.0.gesperrt.lock().unwrap().as_deref() == Some(pfad) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Zugriff verweigert",
            ));
        }
        self.0.gelesene_ordner.fetch_add(1, Ordering::SeqCst);
        let fund = ablage::suche::ordner_lesen(pfad, ziele, weiter);
        while self.0.lesen_haengt.load(Ordering::SeqCst) && weiter() {
            std::thread::sleep(Duration::from_millis(5));
        }
        fund
    }

    fn gemeinter_ordner(&self, pfad: &Path) -> PathBuf {
        while self.0.klaeren_haengt.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        ablage::suche::gemeinter_ordner(pfad).to_owned()
    }
}

struct Test {
    ordner: tempfile::TempDir,
    z: Zustand,
    arbeiter: Option<Arbeiter>,
    post: Arc<Post>,
    probe: Arc<Probe>,
    beginn: Instant,
    rest: Vec<Auftrag>,
}

impl Test {
    fn neu(fotos: &[String]) -> Self {
        let ordner = tempfile::tempdir().unwrap();
        fs::create_dir(ordner.path().join("fotos")).unwrap();
        for foto in fotos {
            fs::write(ordner.path().join("fotos").join(foto), foto).unwrap();
        }
        Self::in_ordner(ordner)
    }

    /// Startet das Programm, auch ein zweites Mal im selben Ordner.
    fn in_ordner(ordner: tempfile::TempDir) -> Self {
        let (t, meldungen) = Self::mit_meldungen(ordner);
        assert_eq!(meldungen, [""; 0]);
        t
    }

    /// Wie [`Self::in_ordner`], dazu alles, was beim Laden zu sagen war.
    fn mit_meldungen(ordner: tempfile::TempDir) -> (Self, Vec<String>) {
        let orte = Orte::in_ordner(ordner.path().join("programm"));
        let (ablage, geladen) = Ablage::laden(orte.clone());
        let probe = Arc::new(Probe::default());
        let attrappe = Attrappe(probe.clone());
        // `FAEDEN=3` stellt einen Rechner mit vier Kernen nach
        let mut arbeiter = match std::env::var("FAEDEN") {
            Ok(anzahl) => {
                Arbeiter::mit_faeden(anzahl.parse().unwrap(), &orte, ablage, attrappe, || {})
            }
            Err(_) => Arbeiter::starten(&orte, ablage, attrappe, || {}),
        }
        .unwrap();
        arbeiter.nachsichern(geladen.ungesichert);
        let post = arbeiter.post.clone();
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        let t = Self {
            ordner,
            z: Zustand::neu(geladen.einstellungen, geladen.auswahlen, jetzt),
            arbeiter: Some(arbeiter),
            post,
            probe,
            beginn: Instant::now(),
            rest: Vec::new(),
        };
        (t, geladen.meldungen)
    }

    fn jetzt(&self) -> Zeit {
        let ms = self.beginn.elapsed().as_millis() as u64;
        Zeit { ms, uhr: uhr() }
    }

    fn los(&mut self, befehl: Befehl) {
        let jetzt = self.jetzt();
        let arbeiter = self.arbeiter.as_mut().unwrap();
        self.rest
            .extend(arbeiter.befehl(&mut self.z, befehl, jetzt));
    }

    fn abholen(&mut self) {
        let jetzt = self.jetzt();
        let arbeiter = self.arbeiter.as_mut().unwrap();
        self.rest.extend(arbeiter.verarbeiten(&mut self.z, jetzt));
    }

    #[track_caller]
    fn bis(&mut self, was: &str, fertig: impl Fn(&Self) -> bool) {
        let beginn = Instant::now();
        loop {
            self.abholen();
            if fertig(self) {
                return;
            }
            assert!(beginn.elapsed() < Duration::from_secs(20), "{was}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn auswahl_starten(&mut self) {
        self.auswahl_vorbereiten();
        self.los(Befehl::Starten);
    }

    /// Der Ordner ist gelesen, das Aussuchen hat noch nicht begonnen.
    fn auswahl_vorbereiten(&mut self) {
        self.los(Befehl::NeueAuswahl);
        self.ziel_waehlen();
        let fotos = self.ordner.path().join("fotos");
        self.los(Befehl::OrdnerHinzufuegen(vec![fotos]));
        self.bis("Ordner lesen", |t| !t.z.bestand.is_empty());
    }

    /// Ohne Zielordner beginnt kein Aussuchen.
    fn ziel_waehlen(&mut self) {
        let ziel = self.ziel().to_string_lossy().into_owned();
        self.los(Befehl::ZielordnerSetzen(ziel));
    }

    fn ziel(&self) -> PathBuf {
        self.ordner.path().join("Ziel")
    }

    fn a(&self) -> &Auswahl {
        self.z.aktiv().unwrap()
    }

    fn aktuell(&self) -> FotoId {
        self.z.aktuell().unwrap().clone()
    }

    fn arbeiter(&self) -> &Arbeiter {
        self.arbeiter.as_ref().unwrap()
    }

    fn beenden(&mut self, frist: Duration) {
        let beginn = self.beginn;
        let uhr = || Zeit {
            ms: beginn.elapsed().as_millis() as u64,
            uhr: uhr(),
        };
        let arbeiter = self.arbeiter.take().unwrap();
        self.rest.extend(arbeiter.beenden(&mut self.z, uhr, frist));
    }

    /// Fertige Bilder mit Inhalt, nach Namen
    fn fertige(&self) -> Vec<(String, String)> {
        in_einem_durchgang(|| self.fertige_lesen())
    }

    fn fertige_lesen(&self) -> io::Result<Vec<(String, String)>> {
        let quer = self.ziel().join("Quer");
        if !quer.is_dir() {
            return Ok(Vec::new());
        }
        let mut fertige = Vec::new();
        for eintrag in fs::read_dir(quer)? {
            let pfad = eintrag?.path();
            fertige.push((name(&pfad), fs::read_to_string(&pfad)?));
        }
        fertige.sort();
        Ok(fertige)
    }
}

/// Liest Dateien, während der Arbeiter schreibt. Verschwindet dabei eine, weil er sie gerade
/// umbenennt oder wegräumt, beginnt das Lesen von vorn.
fn in_einem_durchgang<T>(lesen: impl Fn() -> io::Result<T>) -> T {
    let beginn = Instant::now();
    loop {
        match lesen() {
            Ok(gelesen) => return gelesen,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                assert!(beginn.elapsed() < Duration::from_secs(10), "{e}");
            }
            Err(e) => panic!("{e}"),
        }
    }
}

fn namen(anzahl: usize) -> Vec<String> {
    (0..anzahl).map(|n| format!("bild{n:04}.jpg")).collect()
}

#[test]
fn fuenfzig_schnelle_entscheidungen() {
    let mut t = Test::neu(&namen(60));
    t.probe.speicherzeit_ms.store(5, Ordering::SeqCst);
    t.auswahl_starten();
    let mut erwartet = Vec::new();
    for nr in 0..50 {
        let foto = t.aktuell();
        let name = t.z.foto(&foto).unwrap().name.clone();
        if nr % 3 == 0 {
            t.los(Befehl::Entscheiden(Entscheidung::Nein));
        } else {
            t.los(Befehl::Entscheiden(Entscheidung::Ja));
            erwartet.push(name);
        }
        if nr % 10 == 9 {
            t.los(Befehl::Rueckgaengig);
            let weg = t.z.foto(&t.aktuell()).unwrap().name.clone();
            erwartet.retain(|n| *n != weg);
        }
        t.abholen();
    }
    t.beenden(Duration::from_secs(20));
    let fertige = t.fertige();
    assert_eq!(fertige.len(), erwartet.len());
    // Kommt eine Aufnahmezeit früher an als die anderen, steht ihr Foto beim Aussuchen vorn.
    erwartet.sort();
    for ((datei, inhalt), name) in fertige.iter().zip(&erwartet) {
        assert!(datei.ends_with(name.as_str()), "{datei} statt {name}");
        assert_eq!(*inhalt, format!("{name} 1"));
    }
    let abgelegt = t.a().fotos.values().filter(|f| f.datei.is_some()).count();
    assert_eq!(abgelegt, erwartet.len());
    assert_eq!(
        t.rest
            .iter()
            .filter(|a| matches!(a, Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(_))))
            .count(),
        0
    );
}

#[test]
fn neustart_kennt_alles_wieder() {
    let mut t = Test::neu(&namen(6));
    t.auswahl_starten();
    t.bis("Angaben", |t| {
        t.z.bestand.values().flatten().all(|f| f.breite > 0)
    });
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    // Die Frist reicht nur für den Stand, nicht für die Bilder.
    t.probe.speicherzeit_ms.store(400, Ordering::SeqCst);
    t.beenden(Duration::from_millis(100));
    let vorher = t.a().fotos.clone();
    std::thread::sleep(Duration::from_millis(1200));

    let mut t = Test::in_ordner(t.ordner);
    assert_eq!(t.z.auswahlen.len(), 1);
    let ja = |a: &Auswahl| {
        a.fotos
            .values()
            .filter(|f| f.entscheidung.is_some())
            .count()
    };
    assert_eq!(ja(&t.z.auswahlen[0]), vorher.len());
    // Das Öffnen der Auswahl holt nach, was fehlt.
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.bis("Bilder nachholen", |t| t.fertige().len() == 2);
}

#[test]
fn sichtbares_foto_kommt_vor_zweihundert_anderen() {
    let mut t = Test::neu(&namen(260));
    t.auswahl_starten();
    t.bis("Angaben", |t| {
        t.z.bestand.values().flatten().all(|f| f.breite > 0)
    });
    let alle: Vec<_> = t.z.fotos(t.a()).into_iter().cloned().collect();
    let alle: Vec<_> = alle.iter().collect();
    t.arbeiter
        .as_mut()
        .unwrap()
        .vorschaubilder_wuenschen(&alle[..200]);
    let ziel = alle[250].id.clone();
    t.los(Befehl::FotoZeigen(ziel.clone()));
    t.bis("sichtbares Foto", |t| t.arbeiter().foto(&ziel).is_some());
    let fertig = t.probe.vorschaubilder.load(Ordering::SeqCst);
    assert!(fertig < 100, "{fertig} Vorschaubilder waren vorher dran");
    // Was nicht mehr zu sehen ist, wird nicht mehr gerechnet.
    t.arbeiter.as_mut().unwrap().vorschaubilder_wuenschen(&[]);
    t.bis("begonnene Vorschaubilder", |t| {
        !t.arbeiter().schlange.rechnet_vorschaubilder()
    });
    let danach = t.probe.vorschaubilder.load(Ordering::SeqCst);
    assert!(danach < 200, "alle {danach} Vorschaubilder gerechnet");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(t.probe.vorschaubilder.load(Ordering::SeqCst), danach);
}

#[test]
fn haengendes_laufwerk_haelt_das_foto_nicht_auf() {
    let mut t = Test::neu(&namen(5));
    t.probe.laufwerk_haengt.store(true, Ordering::SeqCst);
    t.auswahl_starten();
    let foto = t.aktuell();
    t.bis("Foto trotz Warten", |t| t.arbeiter().foto(&foto).is_some());
    t.probe.laufwerk_haengt.store(false, Ordering::SeqCst);
}

#[test]
fn nur_wenige_fotos_liegen_im_speicher() {
    let mut t = Test::neu(&namen(5000));
    t.auswahl_starten();
    for _ in 0..40 {
        let foto = t.aktuell();
        t.bis("Foto", |t| t.arbeiter().foto(&foto).is_some());
        t.los(Befehl::Entscheiden(Entscheidung::Nein));
        // eins voraus und das letzte, dazu das sichtbare
        assert!(t.arbeiter().fotos.len() <= VORAUS + 2);
    }
    // das nächste und das letzte liegen bereit
    let (vorher, hier) = {
        let arbeiter = t.arbeiter();
        (arbeiter.davor.clone().unwrap(), t.aktuell())
    };
    t.bis("alles voraus", |t| t.arbeiter().fotos.len() == VORAUS + 2);
    assert!(t.arbeiter().foto(&vorher).is_some());
    assert!(t.arbeiter().foto(&hier).is_some());
}

#[test]
fn kaputte_fotos_halten_nichts_auf() {
    let fotos = ["a absturz.jpg", "b kaputt.jpg", "c heil.jpg"].map(String::from);
    let mut t = Test::neu(&fotos);
    t.auswahl_starten();
    for erwartet in [false, false, true] {
        let foto = t.aktuell();
        t.bis("Foto", |t| t.arbeiter().foto(&foto).is_some());
        assert_eq!(t.arbeiter().foto(&foto).unwrap().is_ok(), erwartet);
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
    }
    t.bis("Speichern", |t| t.fertige().len() == 3);
}

/// Das Ja fällt vor den Angaben, und die kommen an, während das Foto noch einmal gelesen wird.
/// Bei vier Kernen bleibt neben den Angaben nur ein Faden für die Maße, deshalb erst das Zeigen.
#[test]
fn kaputtes_foto_wartet_nicht_ewig_auf_seine_masse() {
    let mut t = Test::neu(&["b kaputt.jpg".into()]);
    t.probe.laufwerk_haengt.store(true, Ordering::SeqCst);
    t.auswahl_starten();
    let foto = t.aktuell();
    t.bis("Gezeigt", |t| t.arbeiter().foto(&foto).is_some());
    assert_eq!(t.probe.geladen.lock().unwrap().len(), 1);
    t.probe.laden_haengt.store(true, Ordering::SeqCst);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Maße lesen", |t| {
        t.probe.geladen.lock().unwrap().len() == 2
    });
    assert!(t.arbeiter().ausgewertet.is_empty());
    t.probe.laufwerk_haengt.store(false, Ordering::SeqCst);
    t.bis("Angaben", |t| !t.arbeiter().ausgewertet.is_empty());
    t.probe.laden_haengt.store(false, Ordering::SeqCst);
    t.bis("Speichern", |t| t.fertige().len() == 1);
}

/// So oft wurde „a kaputt“ gelesen.
fn a_gelesen(t: &Test) -> usize {
    let geladen = t.probe.geladen.lock().unwrap();
    geladen.iter().filter(|n| *n == "a kaputt").count()
}

/// So oft steht da, dass „a kaputt“ sich nicht ablegen ließ.
fn a_gemeldet(t: &Test) -> usize {
    let grund = Ladefehler::Beschaedigt;
    let text = format!("a kaputt ließ sich nicht ablegen: {grund}");
    let hinweis = Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(text));
    t.rest.iter().filter(|a| **a == hinweis).count()
}

/// „a kaputt“ ist zu sehen und dafür einmal gelesen, dahinter kommen heile Fotos.
fn a_kaputt_gezeigt(heile: usize) -> Test {
    let mut fotos = namen(heile);
    // Zuerst angelegt, also auch zuerst zu sehen
    fotos.insert(0, "a kaputt.jpg".into());
    let mut t = Test::neu(&fotos);
    t.probe.kopf_scheitert.store(true, Ordering::SeqCst);
    // So lange ist der Ordner nicht ausgewertet
    t.probe.laufwerk_haengt.store(true, Ordering::SeqCst);
    t.auswahl_starten();
    let foto = t.aktuell();
    assert_eq!(t.z.foto(&foto).unwrap().name, "a kaputt");
    t.bis("Gezeigt", |t| t.arbeiter().foto(&foto).is_some());
    assert_eq!(a_gelesen(&t), 1);
    t
}

fn auswerten_lassen(t: &mut Test) {
    t.probe.laufwerk_haengt.store(false, Ordering::SeqCst);
    t.bis("Ausgewertet", |t| !t.arbeiter().ausgewertet.is_empty());
}

/// Ohne Maße entsteht kein Bild. Das steht einmal da, und niemand liest das Foto immer wieder:
/// einmal zum Zeigen, einmal für sein Bild und einmal je neuer Auswertung des Ordners. Wie viel
/// danach entschieden wird, ist egal.
#[test]
fn ein_ja_zu_einem_unlesbaren_foto_bleibt_nicht_still() {
    let mut t = a_kaputt_gezeigt(6);
    auswerten_lassen(&mut t);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Meldung", |t| a_gemeldet(t) == 1);
    assert_eq!(a_gelesen(&t), 2, "zum Zeigen und für das Bild");

    for fertig in 1..=4 {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.bis("die anderen Bilder", |t| t.fertige().len() == fertig);
    }
    assert_eq!(a_gelesen(&t), 2, "weitere Entscheidungen lesen es nicht");

    let ordner = t.z.bestand.keys().next().unwrap().clone();
    let jetzt = t.jetzt().ms;
    let arbeiter = t.arbeiter.as_mut().unwrap();
    arbeiter.verteilen(&t.z, vec![Auftrag::Auswerten(ordner)], jetzt);
    // Bis das Ergebnis verarbeitet ist, läse das nächste Ja noch einmal
    t.bis("neuer Versuch", |t| {
        a_gelesen(t) == 3 && !t.arbeiter().unlesbar.is_empty()
    });
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("das nächste Bild", |t| t.fertige().len() == 5);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.beenden(Duration::from_secs(20));
    assert_eq!(t.fertige().len(), 6);
    assert_eq!(a_gelesen(&t), 3);
    assert_eq!(a_gemeldet(&t), 1);
}

/// Ob die Angaben noch kommen, ist beim Lesen offen. Gemeldet wird erst, wenn sie fehlen.
#[test]
fn unlesbares_foto_wird_nach_dem_auswerten_gemeldet() {
    let mut t = a_kaputt_gezeigt(4);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("für das Bild gelesen", |t| {
        !t.arbeiter().unlesbar.is_empty()
    });
    for _ in 0..3 {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.bis("Lesen", |t| !t.arbeiter().schlange.fertige_warten());
        t.abholen();
    }
    assert_eq!((a_gelesen(&t), a_gemeldet(&t)), (2, 0));
    auswerten_lassen(&mut t);
    t.bis("Meldung", |t| a_gemeldet(t) == 1);
    assert_eq!(a_gelesen(&t), 3);
}

/// Wer das Ja zurücknimmt, bevor das Foto gelesen ist, erfährt beim nächsten Ja trotzdem davon.
#[test]
fn unlesbares_foto_wird_auch_beim_zweiten_ja_gemeldet() {
    let mut t = a_kaputt_gezeigt(1);
    auswerten_lassen(&mut t);
    t.probe.laden_haengt.store(true, Ordering::SeqCst);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Lesen beginnt", |t| a_gelesen(t) == 2);
    t.los(Befehl::Rueckgaengig);
    t.probe.laden_haengt.store(false, Ordering::SeqCst);
    t.bis("gelesen", |t| !t.arbeiter().schlange.fertige_warten());
    t.abholen();
    assert_eq!(a_gemeldet(&t), 0, "niemand will es behalten");
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Meldung", |t| a_gemeldet(t) == 1);
    assert_eq!(a_gelesen(&t), 3);
}

#[test]
fn heic_wird_erst_mit_massen_abgelegt() {
    let fotos = ["a heic.heic", "b heic.heic"].map(String::from);
    let mut t = Test::neu(&fotos);
    t.probe.ladezeit_ms.store(60, Ordering::SeqCst);
    t.auswahl_starten();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Speichern", |t| t.fertige().len() == 2);
}

#[test]
fn stoerung_wird_einmal_gemeldet_und_laesst_sich_wiederholen() {
    let mut t = Test::neu(&namen(5));
    // Am Ort des Zielordners liegt eine Datei.
    fs::write(t.ordner.path().join("Ziel"), "Datei").unwrap();
    t.auswahl_starten();
    let fehler = |t: &Test| {
        t.rest
            .iter()
            .filter(|a| matches!(a, Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(_))))
            .count()
    };
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Störung", |t| t.arbeiter().gestoert());
    assert_eq!(fehler(&t), 1);
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let beginn = Instant::now();
    t.bis("Zeit für den zweiten Versuch", |_| {
        beginn.elapsed() > Duration::from_millis(600)
    });
    assert_eq!(fehler(&t), 1);
    fs::remove_file(t.ziel()).unwrap();
    t.arbeiter.as_mut().unwrap().noch_einmal(&t.z);
    t.bis("noch einmal", |t| {
        t.fertige().len() == 2 && !t.arbeiter().gestoert()
    });
}

#[test]
fn vorschlag_und_horizont_kommen_im_zustand_an() {
    let mut t = Test::neu(&namen(2));
    t.auswahl_starten();
    let foto = t.aktuell();
    t.bis("Vorschlag", |t| t.arbeiter().foto(&foto).is_some());
    assert_eq!(
        t.z.foto(&foto).unwrap().mitte(&t.a().rahmen),
        Some([0.25, 0.5])
    );
    // Angaben, die später kommen, nehmen ihn nicht wieder weg.
    t.bis("Angaben", |t| {
        t.z.bestand.values().flatten().all(|f| f.aufnahme_bekannt)
    });
    t.los(Befehl::Gemeldet(Meldung::FotosAusgewertet(Vec::new())));
    assert_eq!(
        t.z.foto(&foto).unwrap().mitte(&t.a().rahmen),
        Some([0.25, 0.5])
    );
    let auftrag = vec![Auftrag::HorizontSuchen(foto.clone())];
    let jetzt = t.jetzt().ms;
    let arbeiter = t.arbeiter.as_mut().unwrap();
    assert!(arbeiter.verteilen(&t.z, auftrag, jetzt).is_empty());
    t.bis("Horizont", |t| {
        t.z.bearbeitung(t.a(), &foto).begradigen != 0.0
    });
}

/// Dasselbe Foto in zwei Auswahlen: Der Ausschnitt für 16:9 gilt nicht für das frühe Ja bei 4:3.
/// Dessen Bild entsteht mit dem eigenen Ausschnitt und nur einmal.
#[test]
fn fruehes_ja_bekommt_den_ausschnitt_fuer_seinen_rahmen() {
    let mut t = Test::neu(&namen(1));
    t.auswahl_starten();
    t.los(Befehl::RahmenSetzen(kern::auswahl::Rahmen::neu(
        "8 Zoll", 800, 600,
    )));
    let foto = t.aktuell();
    t.bis("Angaben", |t| {
        t.arbeiter().ausgewertet.len() == 1 && t.arbeiter().foto(&foto).is_some()
    });
    // Als wäre das Foto noch nicht geladen
    for info in t.z.bestand.values_mut().flatten() {
        (info.breite, info.hoehe, info.vorschlag) = (0, 0, None);
    }
    t.arbeiter.as_mut().unwrap().fotos.clear();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    let klein = t.a().id.clone();
    assert_eq!(t.a().fotos[&foto].bearbeitung, None);

    t.los(Befehl::Startseite);
    t.los(Befehl::NeueAuswahl);
    let ziel = t.ordner.path().join("Ziel 2");
    t.los(Befehl::ZielordnerSetzen(ziel.to_string_lossy().into()));
    let fotos = t.ordner.path().join("fotos");
    t.los(Befehl::OrdnerHinzufuegen(vec![fotos]));
    t.bis("Ordner lesen", |t| {
        t.a().id != klein && t.a().ordner.len() == 1
    });
    let gross = kern::auswahl::Rahmen::default();
    t.los(Befehl::RahmenSetzen(gross.clone()));
    t.los(Befehl::Starten);
    t.bis("Bild und Vorschlag für beide", |t| {
        let info = t.z.foto(&foto).unwrap();
        t.fertige().len() == 1 && info.mitte(&gross).is_some()
    });
    t.los(Befehl::Startseite);
    t.beenden(Duration::from_secs(20));
    t.post.warte_ende();
    let a = t.z.auswahlen.iter().find(|a| a.id == klein).unwrap();
    let bearbeitung = a.fotos[&foto].bearbeitung.as_ref().unwrap();
    assert_eq!(bearbeitung.mitte, [0.25, 0.75]);
    assert_eq!(t.probe.ausgaben.load(Ordering::SeqCst), 1);
}

/// Umgestellt wird, während die Fotos noch laden. Was mit der alten Einstellung gerechnet wurde,
/// gilt dann nicht mehr.
#[test]
fn umgestellte_vorschlaege_gelten_auch_mitten_im_laden() {
    let mut t = Test::neu(&namen(6));
    t.probe.ladezeit_ms.store(40, Ordering::SeqCst);
    t.auswahl_starten();
    let foto = t.aktuell();
    let stellen = |t: &mut Test, schlau, gesichter| {
        let mut neu = t.z.einstellungen.clone();
        neu.bedienung.schlauer_ausschnitt = schlau;
        neu.bedienung.gesichter_schuetzen = gesichter;
        t.los(Befehl::EinstellungenSetzen(Box::new(neu)));
    };
    let mitte = |t: &Test| t.z.foto(&foto).unwrap().mitte(&t.a().rahmen);
    for (gesichter, links) in [(false, 0.75), (true, 0.25), (false, 0.75)] {
        stellen(&mut t, true, gesichter);
        assert_eq!(mitte(&t), None, "der alte Vorschlag gilt nicht mehr");
        t.bis("neuer Vorschlag", |t| mitte(t).is_some());
        assert_eq!(mitte(&t).unwrap()[0], links);
    }
    // Sofort hin und her: Am Ende zählt, was zuletzt eingestellt ist
    for gesichter in [true, false, true] {
        stellen(&mut t, true, gesichter);
    }
    t.bis("neuer Vorschlag", |t| mitte(t).is_some());
    assert_eq!(mitte(&t).unwrap()[0], 0.25);
    stellen(&mut t, true, false);
    stellen(&mut t, false, false);
    let beginn = Instant::now();
    t.bis("Ruhe", |_| beginn.elapsed() > Duration::from_millis(400));
    assert_eq!(mitte(&t), None, "abgeschaltet kommt keiner mehr");
}

#[test]
fn originale_bleiben_unveraendert() {
    let mut t = Test::neu(&namen(12));
    let ordner = t.ordner.path().join("fotos");
    let liste = || {
        let mut liste: Vec<_> = fs::read_dir(&ordner)
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| {
                (
                    fs::read(&p).unwrap(),
                    fs::metadata(&p).unwrap().modified().unwrap(),
                    p,
                )
            })
            .collect();
        liste.sort();
        liste
    };
    let vorher = liste();
    t.auswahl_starten();
    for nr in 0..12 {
        let e = if nr % 4 == 3 {
            Entscheidung::Nein
        } else {
            Entscheidung::Ja
        };
        t.los(Befehl::Entscheiden(e));
        if nr % 5 == 4 {
            t.los(Befehl::Rueckgaengig);
        }
        t.abholen();
    }
    t.los(Befehl::Startseite);
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::AuswahlEntfernen(id));
    t.beenden(Duration::from_secs(20));
    assert_eq!(liste(), vorher);
}

#[test]
fn einstellungen_werden_gesichert() {
    let mut t = Test::neu(&[]);
    let mut neu = Einstellungen::clone(&t.z.einstellungen);
    neu.bedienung.schlauer_ausschnitt = false;
    t.los(Befehl::EinstellungenSetzen(Box::new(neu.clone())));
    t.beenden(Duration::from_secs(5));
    let t = Test::in_ordner(t.ordner);
    assert_eq!(t.z.einstellungen, neu);
}

#[test]
fn echte_werkstatt_macht_ein_fertiges_bild() {
    let ordner = tempfile::tempdir().unwrap();
    let pfad = ordner.path().join("foto.png");
    let foto = RgbImage::from_fn(900, 600, |x, y| image::Rgb([x as u8, y as u8, 90]));
    foto.save(&pfad).unwrap();
    let kopf = werkstatt::Echt.kopf(&pfad).unwrap();
    assert_eq!(kopf.groesse, Some((900, 600)));
    let mut auswahl = Auswahl::neu(AuswahlId("a".into()), uhr());
    auswahl.rahmen = kern::auswahl::Rahmen::neu("klein", 320, 180);
    let fund = ablage::suche::ordner_lesen(ordner.path(), &[], &mut || true).unwrap();
    let mut bild = Bild {
        info: fund.fotos[0].clone(),
        bearbeitung: kern::auswahl::Bearbeitung::default(),
        ordner: String::new(),
        ort: String::new(),
        stil: None,
    };
    let fertig = |auswahl: &Auswahl, bild: &Bild| {
        let jpeg = werkstatt::Echt.fertig(auswahl, bild).unwrap();
        let pfad = ordner.path().join("fertig.jpg");
        fs::write(&pfad, jpeg).unwrap();
        werkstatt::Echt.laden(&pfad, SEITE).unwrap()
    };
    let ohne = fertig(&auswahl, &bild);
    assert_eq!(ohne.groesse, (320, 180));

    // Mit Text: unten links steht der Ort, oben rechts ändert sich nichts
    auswahl.text.an = true;
    auswahl.text.datum = false;
    bild.ort = "Föhr".into();
    let mit = fertig(&auswahl, &bild);
    let anders = |x: std::ops::Range<u32>, y: std::ops::Range<u32>| {
        x.flat_map(|x| y.clone().map(move |y| (x, y)))
            .filter(|(x, y)| {
                let (a, b) = (ohne.bild.get_pixel(*x, *y), mit.bild.get_pixel(*x, *y));
                a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 40)
            })
            .count()
    };
    assert!(anders(0..80, 150..180) > 30);
    assert_eq!(anders(160..320, 0..90), 0);
}

#[test]
fn text_auf_dem_foto_folgt_den_angaben() {
    use crate::auftraege::text::Texte;
    use kern::auswahl::TextTeil;
    use oberflaeche::bilder::{Bilder, Fassung};

    let mut t = Test::neu(&namen(2));
    t.auswahl_starten();
    let foto = t.aktuell();
    t.bis("Foto geladen", |t| t.arbeiter().foto(&foto).is_some());
    let info = t.z.foto(&foto).unwrap().clone();
    t.arbeiter
        .as_mut()
        .unwrap()
        .vorschaubilder_wuenschen(&[&info]);
    t.bis("Vorschaubild", |t| {
        t.arbeiter().vorschaubild(&foto).is_some()
    });

    let ctx = eframe::egui::Context::default();
    let (mut texte, mut bilder) = (Texte::starten(ctx.clone()).unwrap(), Bilder::default());
    let gebraucht = [(foto.clone(), Fassung::Text)];
    let mut zeigen = |t: &Test| {
        texte.nachliefern(&ctx, &t.z, t.arbeiter(), &mut bilder, &gebraucht);
        bilder.holen(&foto, Fassung::Text).map(|bild| bild.size)
    };
    assert_eq!(zeigen(&t), None, "ohne Text gibt es keinen");
    t.los(Befehl::TextTeilTippen(TextTeil::Datum));
    assert!(t.a().text.an);
    let bis = Instant::now() + Duration::from_secs(20);
    let groesse = loop {
        if let Some(groesse) = zeigen(&t) {
            break groesse;
        }
        assert!(Instant::now() < bis, "Text fehlt");
        std::thread::sleep(Duration::from_millis(5));
    };
    let rahmen = &t.a().rahmen;
    let form = rahmen.breite as f32 / rahmen.hoehe as f32;
    assert!((groesse.x / groesse.y - form).abs() < 0.01, "{groesse:?}");
    let mut stil = t.a().text.clone();
    stil.an = false;
    t.z.auswahlen[0].text = stil;
    assert_eq!(zeigen(&t), None, "ausgeschaltet verschwindet er sofort");
}

/// Name des Fotos und ob es ähnliche hat und verwackelt ist
fn vergleich(t: &Test) -> Vec<(&str, bool, bool)> {
    let fotos = t.z.bestand.values().flatten();
    fotos
        .map(|f| (f.name.as_str(), f.aehnlich.is_some(), f.verwackelt))
        .collect()
}

#[test]
fn aehnliche_und_doppelte_werden_erkannt_und_gemerkt() {
    let fotos = [
        "serie a abdruck1.jpg",
        "serie b unscharf abdruck3.jpg",
        // Aus dem Dateidatum folgt keine Serie, nur das Bild zählt.
        "x ohne zeit abdruck4294967295.jpg",
        "y ohne zeit abdruck4294967294.jpg",
        "z ohne zeit abdruck18446744069414584320.jpg",
    ];
    let mut t = Test::neu(&fotos.map(String::from));
    t.auswahl_starten();
    let fertig = |t: &Test| {
        vergleich(t)
            == [
                ("serie a abdruck1", true, false),
                ("serie b unscharf abdruck3", true, true),
                ("x ohne zeit abdruck4294967295", true, false),
                ("y ohne zeit abdruck4294967294", true, false),
                ("z ohne zeit abdruck18446744069414584320", false, false),
            ]
    };
    // Angesehen wird das erste Foto. Seine Gruppe steht erst nach dem Weitergehen endgültig fest.
    t.bis("Merkmale", |t| {
        t.probe.schaerfen.load(Ordering::SeqCst) == 4
    });
    t.bis("Gruppen", fertig);
    let ids: Vec<_> =
        t.z.bestand
            .values()
            .flatten()
            .map(|f| f.id.clone())
            .collect();
    // Die Probe zählt, wenn eine Messung beginnt. Gemerkt wird sie erst, wenn sie auch ankommt.
    t.bis("Schärfen", |t| t.arbeiter().urteile(&ids[2..4]).len() == 2);
    use Urteil::{AmSchaerfsten, Verwackelt};
    assert_eq!(t.arbeiter().urteile(&ids[..2]), [AmSchaerfsten, Verwackelt]);
    assert!(
        t.arbeiter().urteile(&ids).is_empty(),
        "z ist nicht gemessen"
    );

    t.los(Befehl::FotoZeigen(ids[2].clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    assert_eq!(
        t.arbeiter().schon_behalten(&t.z, &ids[3]),
        Some(ids[2].clone())
    );
    assert_eq!(t.arbeiter().schon_behalten(&t.z, &ids[4]), None);
    assert_eq!(t.arbeiter().schon_behalten(&t.z, &ids[2]), None);

    // Beim nächsten Start ist alles schon bekannt.
    t.beenden(Duration::from_secs(5));
    let mut t = Test::in_ordner(t.ordner);
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.bis("Gruppen nach dem Neustart", fertig);
    assert_eq!(t.probe.abdruecke.load(Ordering::SeqCst), 0);
    assert_eq!(t.probe.schaerfen.load(Ordering::SeqCst), 0);
}

#[test]
fn entfernen_und_schnelles_zurueckholen_verliert_den_stand_nie() {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    let id = t.z.auswahlen[0].id.clone();
    let orte = Orte::in_ordner(t.ordner.path().join("programm"));
    t.bis("Stand gesichert", |_| orte.auswahl(&id).is_file());

    // Fall 1: Entfernen und sofortiges Rückgängig hält den Stand sicher auf der Platte
    t.los(Befehl::AuswahlEntfernen(id.clone()));
    t.los(Befehl::Rueckgaengig);
    t.bis("Schreiber leer nach schnellem Rückgängig", |t| {
        t.arbeiter().post.stand_leer()
    });
    assert!(orte.auswahl(&id).is_file(), "Standdatei muss bleiben");

    // Fall 2: Erneutes Entfernen und Zurückholen, dann Neustart prüfen
    t.los(Befehl::AuswahlEntfernen(id.clone()));
    t.los(Befehl::Rueckgaengig);
    t.beenden(Duration::from_secs(5));
    let mut neu = Test::in_ordner(t.ordner);
    assert_eq!(neu.z.auswahlen.len(), 1);
    assert_eq!(neu.z.auswahlen[0].id, id);
    assert_eq!(
        neu.z.auswahlen[0]
            .fotos
            .values()
            .filter(|f| f.entscheidung == Some(Entscheidung::Ja))
            .count(),
        1
    );

    // Fall 3: Absichtlich entfernt ohne Rückgängig -> nach normalem Beenden sicher im Papierkorb
    let orte = Orte::in_ordner(neu.ordner.path().join("programm"));
    neu.los(Befehl::AuswahlEntfernen(id.clone()));
    neu.beenden(Duration::from_secs(5));
    assert!(!orte.auswahl(&id).is_file());
    assert!(
        orte.abgelegt().join(format!("{}.json", id.0)).is_file(),
        "liegt nach normalem Beenden im eigenen Papierkorb"
    );
    let danach = Test::in_ordner(neu.ordner);
    assert!(
        danach.z.auswahlen.is_empty(),
        "absichtlich entfernte Auswahl bleibt nach Neustart weg"
    );
}

#[test]
fn unerreichbarer_ordner_unterscheidet_fehlt_von_anderen_fehlern() {
    let mut t = Test::neu(&namen(2));
    let fehlt_pfad = t.ordner.path().join("gibt_es_nicht");
    let fehlt_text = fehlt_pfad.to_string_lossy().into_owned();
    let gesperrt_pfad = t.ordner.path().join("fotos");
    let gesperrt_text = gesperrt_pfad.to_string_lossy().into_owned();
    *t.probe.gesperrt.lock().unwrap() = Some(gesperrt_pfad.clone());

    let mut a = Auswahl::neu(AuswahlId("test".into()), uhr());
    a.ordner.push(kern::auswahl::OrdnerWahl::neu(&fehlt_text));
    a.ordner
        .push(kern::auswahl::OrdnerWahl::neu(&gesperrt_text));
    t.z.auswahlen.push(a);

    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("Beide Fehler gemeldet", |t| {
        t.z.nicht_erreichbar.contains_key(&fehlt_text)
            && t.z.nicht_erreichbar.contains_key(&gesperrt_text)
    });
    assert!(t.z.nicht_erreichbar[&fehlt_text].fehlt);
    assert!(!t.z.nicht_erreichbar[&gesperrt_text].fehlt);
    assert!(
        t.rest
            .iter()
            .any(|a| matches!(a, Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(_)))),
        "anderer Fehler wird nicht verschwiegen"
    );

    // Zugriff wieder möglich -> Merkmal verschwindet beim erneuten Lesen
    *t.probe.gesperrt.lock().unwrap() = None;
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("Gesperrter Ordner wieder da", |t| {
        !t.z.nicht_erreichbar.contains_key(&gesperrt_text)
            && t.z.bestand.contains_key(&gesperrt_text)
    });
}

#[test]
fn programmstart_liest_ordner_im_hintergrund_ohne_durch_netzlaufwerk_zu_blockieren() {
    let mut t = Test::neu(&namen(3));
    let lokal = t.ordner.path().join("fotos").to_string_lossy().into_owned();
    let netz = "\\\\offline-nas\\share\\fotos";

    let mut a_netz = Auswahl::neu(AuswahlId("netz".into()), uhr());
    a_netz.ordner.push(kern::auswahl::OrdnerWahl::neu(netz));
    let mut a_lokal = Auswahl::neu(AuswahlId("lokal".into()), uhr());
    a_lokal.ordner.push(kern::auswahl::OrdnerWahl::neu(&lokal));
    a_lokal.ablage.ort = t.ziel().to_string_lossy().into_owned();
    t.z.auswahlen = vec![a_netz, a_lokal];
    t.probe.netz_haengt.store(true, Ordering::SeqCst);

    let beginn = Instant::now();
    t.arbeiter().start_ordner_lesen(&t.z);
    assert!(
        beginn.elapsed() < Duration::from_millis(200),
        "Start darf nicht auf Netzlaufwerk warten"
    );

    // Lokaler Ordner wird trotz hängendem Netzlaufwerk sofort eingelesen
    t.bis("Lokaler Ordner bereit", |t| {
        t.z.bestand.get(&lokal).is_some_and(|f| f.len() == 3)
    });
    assert!(!t.z.nicht_erreichbar.contains_key(netz));

    // Weitermachen auf der lokalen Auswahl funktioniert ebenfalls ohne Blockade
    t.los(Befehl::Weitermachen(AuswahlId("lokal".into())));
    let foto = t.aktuell();
    t.bis("Lokales Foto geladen", |t| {
        t.arbeiter().foto(&foto).is_some()
    });

    // Danach meldet sich das fehlende Netzlaufwerk als nicht erreichbar
    t.probe.netz_haengt.store(false, Ordering::SeqCst);
    t.bis("Netzlaufwerk als fehlend gemeldet", |t| {
        t.z.nicht_erreichbar.get(netz).is_some_and(|f| f.fehlt)
    });
}

#[test]
fn pause_sichert_sofort_ohne_zwei_sekunden_zu_warten() {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    let id = t.a().id.clone();
    let orte = Orte::in_ordner(t.ordner.path().join("programm"));

    // Nach dem Starten liegt der Stand mit 0 Entscheidungen auf Platte (Takt gemerkt)
    t.bis("Startstand auf Platte", |t| {
        t.arbeiter().post.stand_leer() && orte.auswahl(&id).is_file()
    });

    // Entscheidungen direkt danach liegen im 2-Sekunden-Takt, sind noch nicht auf Platte
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    std::thread::sleep(Duration::from_millis(20));
    t.abholen();
    let gelesen = |pfad: &Path| -> usize {
        let inhalt = fs::read(pfad).unwrap();
        let a: Auswahl = serde_json::from_slice(&inhalt).unwrap();
        a.fotos
            .values()
            .filter(|f| f.entscheidung == Some(Entscheidung::Ja))
            .count()
    };
    assert_eq!(gelesen(&orte.auswahl(&id)), 0, "noch im 2-Sekunden-Takt");

    // Pause (Startseite) sichert sofort, ohne 2 Sekunden zu warten und ohne beenden()
    let beginn = Instant::now();
    t.los(Befehl::Startseite);
    t.bis("Sofort nach Pause gesichert", |t| {
        t.arbeiter().post.stand_leer() && gelesen(&orte.auswahl(&id)) == 2
    });
    assert!(
        beginn.elapsed() < Duration::from_secs(1),
        "hat zu lange gewartet: {:?}",
        beginn.elapsed()
    );
}

/// Sperrt einen Ordner gegen das Anlegen neuer Dateien (ohne selbst eine Datei anzulegen).
struct OrdnerSperre {
    pfad: PathBuf,
}

impl OrdnerSperre {
    fn neu(pfad: &Path) -> Self {
        #[cfg(windows)]
        {
            let status = std::process::Command::new("icacls")
                .arg(pfad)
                .args(["/deny", "*S-1-1-0:(W)"])
                .output()
                .unwrap();
            assert!(status.status.success(), "icacls deny fehlgeschlagen");
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(pfad, fs::Permissions::from_mode(0o555)).unwrap();
        }
        Self {
            pfad: pfad.to_owned(),
        }
    }
}

impl Drop for OrdnerSperre {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("icacls")
                .arg(&self.pfad)
                .args(["/remove:d", "*S-1-1-0"])
                .output();
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.pfad, fs::Permissions::from_mode(0o755));
        }
    }
}

#[test]
fn befund_5_zurueckholen_ohne_schreibrecht_wird_wiederholt_gemeldet_und_verliert_auswahl_nicht() {
    let mut t = Test::neu(&namen(2));
    t.auswahl_starten();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    let id = t.z.auswahlen[0].id.clone();
    let orte = Orte::in_ordner(t.ordner.path().join("programm"));
    t.bis("Stand gesichert", |_| orte.auswahl(&id).is_file());

    // Fall A: Kurzzeitige Schreibsperre auf `auswahlen/` (120 ms) -> beenden() wiederholt und
    // sichert den neuen Namen fehlerfrei.
    t.los(Befehl::AuswahlEntfernen(id.clone()));
    t.bis("Schreiber ruhig", |t| t.arbeiter().post.stand_leer());
    let sperre = OrdnerSperre::neu(&orte.auswahlen());
    t.los(Befehl::Rueckgaengig);
    t.los(Befehl::Umbenennen(id.clone(), "Flur".into()));
    let freigeben = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        drop(sperre);
    });
    t.beenden(Duration::from_secs(3));
    freigeben.join().unwrap();
    t.post.warte_ende();
    assert!(
        !t.rest
            .iter()
            .any(|a| matches!(a, Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(_)))),
        "nach erfolgreichem Wiederholen keine Fehlermeldung"
    );

    let mut wieder = Test::in_ordner(t.ordner);
    assert_eq!(wieder.z.auswahlen.len(), 1);
    assert_eq!(wieder.z.auswahlen[0].id, id);
    assert_eq!(wieder.z.auswahlen[0].name, "Flur");

    // Fall B: Dauerhafte Schreibsperre auf `auswahlen/` bis über das Fristende von beenden()
    // hinaus (ohne selbst eine Datei anzulegen) -> Fehler wird gemeldet, und nach dem
    // Stillstand des Schreibers bleibt die zurückgeholte Auswahl beim nächsten Start erhalten.
    let orte = Orte::in_ordner(wieder.ordner.path().join("programm"));
    wieder.los(Befehl::AuswahlEntfernen(id.clone()));
    wieder.bis("Schreiber ruhig nach Entfernen", |t| {
        t.arbeiter().post.stand_leer()
    });
    let dauer_sperre = OrdnerSperre::neu(&orte.auswahlen());
    wieder.los(Befehl::Rueckgaengig);
    wieder.beenden(Duration::from_millis(250));
    // Deterministisch auf das Ende des Schreibers warten, bevor entsperrt wird
    wieder.post.warte_ende();
    drop(dauer_sperre);
    assert!(
        wieder
            .rest
            .iter()
            .any(|a| matches!(a, Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(_)))),
        "bleibt das Sichern bis zum Fristende gescheitert, muss es gemeldet werden"
    );

    let (_, geladen) = Ablage::laden(orte);
    assert_eq!(
        geladen.auswahlen.len(),
        1,
        "zurückgeholte Auswahl darf auch ohne Schreibrecht auf auswahlen nicht verschwinden"
    );
    assert_eq!(geladen.auswahlen[0].id, id);
    assert_eq!(geladen.auswahlen[0].name, "Flur");
}

#[test]
fn befund_9_entfernen_und_zurueckholen_holt_wartenden_abgleich_nach() {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    let id = t.a().id.clone();
    // Erstes Bild abwarten, damit OrdnerBereit längst durch ist
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Erstes Bild abgelegt", |t| t.fertige().len() == 1);

    // Zweites Ja, sofort Pause -> Entfernen -> Zurückholen (verwirft wartenden Abgleich)
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    t.los(Befehl::AuswahlEntfernen(id));
    t.los(Befehl::Rueckgaengig);

    let beginn = Instant::now();
    loop {
        t.abholen();
        if t.fertige().len() == 2 {
            break;
        }
        assert!(
            beginn.elapsed() < Duration::from_secs(3),
            "wartendes fertiges Bild muss nach Zurückholen abgelegt werden"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn grosse_vorschau_verwirft_ueberholtes_und_haelt_das_aussuchen_nicht_auf() {
    let mut t = Test::neu(&namen(200));
    t.auswahl_starten();
    let aktuell = t.aktuell();
    t.bis("Foto beim Aussuchen", |t| {
        t.arbeiter().foto(&aktuell).is_some()
    });
    t.los(Befehl::AnsichtOeffnen(Ansicht::Ordner));
    t.probe.ladezeit_ms.store(30, Ordering::SeqCst);
    t.probe.geladen.lock().unwrap().clear();
    let (ordner, fotos) = t.z.bestand.first_key_value().unwrap();
    let ordner = ordner.clone();
    let fotos: Vec<_> = fotos.iter().map(|f| f.id.clone()).collect();
    let zeigen = |t: &mut Test, foto: &FotoId| {
        t.los(Befehl::OrdnerFotoZeigen {
            ordner: ordner.clone(),
            foto: foto.clone(),
        });
    };
    for foto in &fotos[20..150] {
        zeigen(&mut t, foto);
        t.abholen();
        // das sichtbare, seine Nachbarn und das davor
        assert!(t.arbeiter().fotos.len() <= 4);
    }
    let letztes = &fotos[149];
    t.bis("letztes Foto", |t| t.arbeiter().foto(letztes).is_some());
    let geladen = t.probe.geladen.lock().unwrap().len();
    assert!(geladen < 60, "{geladen} von 130 geladen");
    assert_eq!(t.aktuell(), aktuell, "der Stand bleibt, wo er war");

    // Zurück beim Aussuchen ist wieder dessen Foto dran, eine späte Vorschau zählt nicht mehr
    t.los(Befehl::AnsichtOeffnen(Ansicht::Aussuchen));
    zeigen(&mut t, &fotos[100]);
    assert_eq!(t.arbeiter().sichtbar.as_ref(), Some(&aktuell));
    t.bis("wieder da", |t| t.arbeiter().foto(&aktuell).is_some());
}

/// Beim Beenden ist eine Schärfe schon gemessen, aber noch nicht abgeholt.
#[test]
fn beenden_merkt_sich_fertige_merkmale() {
    let mut t = Test::neu(&namen(1));
    t.auswahl_starten();
    let foto = t.aktuell();
    let ort = t.ordner.path().join("fotos");
    let orte = Orte::in_ordner(t.ordner.path().join("programm"));
    let gemerkt = Zwischen::neu(&orte, GRENZE);
    t.bis("Fingerabdruck", |_| {
        gemerkt.merkmale(&ort).contains_key(&foto)
    });
    let schaerfe = Ergebnis::Schaerfe(foto.clone(), Some(50.0));
    t.arbeiter().bote.senden(schaerfe);
    t.beenden(Duration::from_secs(5));
    assert_eq!(gemerkt.merkmale(&ort)[&foto].schaerfe, Some(50.0));
}

/// Nach dem Neustart ist der Ordner gelesen, die Aufnahmezeiten aber noch nicht. Wer dann schon
/// weitermacht, dessen fertige Bilder heißen trotzdem mit Datum.
fn dateiname_ohne_angaben(stoerung: fn(&Probe) -> &AtomicBool) {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    t.bis("Foto", |t| t.arbeiter().foto(&t.aktuell()).is_some());
    let erstes = t.aktuell();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Bild", |t| t.a().fotos[&erstes].datei.is_some());
    let bilder = t.fertige();
    assert_eq!(bilder[0].0, "2026-07-01_bild0000");
    t.beenden(Duration::from_secs(20));
    let orte = Orte::in_ordner(t.ordner.path().join("programm"));
    fs::remove_dir_all(orte.zwischen()).unwrap();

    let mut t = Test::in_ordner(t.ordner);
    stoerung(&t.probe).store(true, Ordering::SeqCst);
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.bis("Foto trotz Störung", |t| {
        let foto = t.z.aktuell();
        foto.is_some_and(|f| t.arbeiter().foto(f).is_some())
    });
    let zweites = t.aktuell();
    assert_ne!(zweites, erstes);
    let name = t.z.foto(&zweites).unwrap().name.clone();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("zweites Bild", |t| t.a().fotos[&zweites].datei.is_some());
    let namen = |t: &Test| -> Vec<_> { t.fertige().into_iter().map(|(n, _)| n).collect() };
    let mit_datum = ["bild0000", &name].map(|n| format!("2026-07-01_{n}"));
    assert_eq!(namen(&t), mit_datum);

    stoerung(&t.probe).store(false, Ordering::SeqCst);
    t.beenden(Duration::from_secs(20));
    assert_eq!(namen(&t), mit_datum);
}

#[test]
fn dateiname_behaelt_das_datum_vor_dem_auswerten() {
    dateiname_ohne_angaben(|p| &p.laufwerk_haengt);
}

#[test]
fn dateiname_behaelt_das_datum_wenn_die_angaben_nicht_zu_lesen_sind() {
    dateiname_ohne_angaben(|p| &p.kopf_scheitert);
}

/// Durchgezählt wird nach der Aufnahmezeit, also erst, wenn sie von allen Bildern bekannt ist.
#[test]
fn durchzaehlen_wartet_auf_die_aufnahmezeiten() {
    let mut t = Test::neu(&namen(2));
    t.auswahl_starten();
    let mut ablage = t.a().ablage.clone();
    ablage.name.teile = vec![Baustein::Nummer];
    t.los(Befehl::AblageSetzen(ablage));
    t.bis("Angaben", |t| {
        t.z.bestand.values().flatten().all(|f| f.breite > 0)
    });
    let ids: Vec<_> = t.z.fotos(t.a()).iter().map(|f| f.id.clone()).collect();
    t.los(Befehl::FotoZeigen(ids[1].clone()));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Bild", |t| t.a().fotos[&ids[1]].datei.is_some());
    // Dateinamen sind Nummern, im Inhalt steht das Foto.
    let fotos = |t: &Test| -> Vec<_> {
        let fertige = t.fertige().into_iter();
        fertige
            .map(|(_, inhalt)| inhalt.split(' ').next().unwrap().to_owned())
            .collect()
    };
    assert_eq!(fotos(&t), ["bild0001"]);
    t.beenden(Duration::from_secs(20));
    let orte = Orte::in_ordner(t.ordner.path().join("programm"));
    fs::remove_dir_all(orte.zwischen()).unwrap();

    let mut t = Test::in_ordner(t.ordner);
    t.probe.laufwerk_haengt.store(true, Ordering::SeqCst);
    let id = t.z.auswahlen[0].id.clone();
    t.los(Befehl::Weitermachen(id));
    t.bis("Ordner lesen", |t| !t.z.bestand.is_empty());
    t.los(Befehl::FotoZeigen(ids[0].clone()));
    t.bis("Foto", |t| t.arbeiter().foto(&ids[0]).is_some());
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    t.bis("zweites Bild", |t| {
        t.z.auswahlen[0].fotos[&ids[0]].datei.is_some()
    });
    assert_eq!(fotos(&t), ["bild0001", "bild0000"]);

    t.probe.laufwerk_haengt.store(false, Ordering::SeqCst);
    let erstes = t.z.auswahlen[0].fotos[&ids[0]].datei.clone();
    t.bis("Durchzählen", |t| {
        t.z.auswahlen[0].fotos[&ids[0]].datei != erstes
    });
    assert_eq!(fotos(&t), ["bild0000", "bild0001"]);
}

/// Wer schneller Ja sagt, als die Fotos laden, bekommt denselben Ausschnitt wie sonst, und jedes
/// Bild entsteht nur einmal.
#[test]
fn ja_vor_dem_laden_behaelt_den_schlauen_ausschnitt() {
    let mut t = Test::neu(&namen(12));
    t.probe.ladezeit_ms.store(100, Ordering::SeqCst);
    t.auswahl_starten();
    t.bis("Maße", |t| t.z.fotos(t.a()).iter().all(|f| f.breite > 0));
    for _ in 0..12 {
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
    }
    t.bis("fertige Bilder", |t| {
        t.a().fotos.len() == 12 && t.a().fotos.values().all(|f| f.datei.is_some())
    });
    let mitten = |t: &Test| -> Vec<_> {
        let staende = t.a().fotos.values();
        staende
            .map(|f| f.bearbeitung.as_ref().unwrap().mitte)
            .collect()
    };
    assert_eq!(mitten(&t), [[0.25, 0.5]; 12]);
    assert_eq!(t.probe.ausgaben.load(Ordering::SeqCst), 12);
}

/// Auch wer das Programm mitten im Aussuchen schließt, bekommt die Nummern nach der Aufnahmezeit.
#[test]
fn schliessen_beim_aussuchen_zaehlt_durch() {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    let mut ablage = t.a().ablage.clone();
    ablage.name.teile = vec![Baustein::Nummer];
    t.los(Befehl::AblageSetzen(ablage));
    t.bis("Ausgewertet", |t| !t.arbeiter().ausgewertet.is_empty());
    let ids: Vec<_> = t.z.fotos(t.a()).iter().map(|f| f.id.clone()).collect();
    for nr in [1, 2, 0] {
        t.los(Befehl::FotoZeigen(ids[nr].clone()));
        t.los(Befehl::Entscheiden(Entscheidung::Ja));
        t.bis("Bild", |t| t.a().fotos[&ids[nr]].datei.is_some());
    }
    t.beenden(Duration::from_secs(20));
    let fertige = t.fertige();
    let inhalt: Vec<_> = fertige.iter().map(|(_, i)| &i[..8]).collect();
    assert_eq!(inhalt, ["bild0000", "bild0001", "bild0002"]);
}
