//! Die Arbeiter mit echten Dateien, aber einer Werkstatt, die nur so tut, als ob.
#![allow(clippy::unwrap_used)]
#![allow(clippy::disallowed_methods)] // legt Testdateien an

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bild::aufnahme::Aufnahme;
use chrono::{NaiveDate, NaiveDateTime};
use image::RgbImage;
use kern::einstellungen::Einstellungen;

use super::*;

/// Beobachtet, was die Werkstatt tut, und bremst sie.
#[derive(Default)]
struct Probe {
    geladen: Mutex<Vec<String>>,
    ladezeit_ms: AtomicUsize,
    speicherzeit_ms: AtomicUsize,
    /// `kopf` wartet, solange das gesetzt ist
    laufwerk_haengt: AtomicBool,
    /// `ordner_lesen` für `\\offline-nas` wartet, solange das gesetzt ist
    netz_haengt: AtomicBool,
    /// `ordner_da` und `ordner_lesen` für Laufwerk `Z:` warten, solange das gesetzt ist
    laufwerk_z_haengt: AtomicBool,
    /// Virtuelle Laufwerks-Zuordnung für S59-Tests (z. B. `"F:\\Fotos\\Rom"` -> echter Temp-Pfad)
    laufwerk_orte: Mutex<HashMap<String, PathBuf>>,
    /// `ordner_lesen` meldet für diesen Pfad `PermissionDenied`
    gesperrt: Mutex<Option<PathBuf>>,
    vorschaubilder: AtomicUsize,
    abdruecke: AtomicUsize,
    schaerfen: AtomicUsize,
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
        warten(&self.0.ladezeit_ms);
        assert!(!name(pfad).contains("absturz"), "so ein Foto gibt es");
        if name(pfad).contains("kaputt") {
            return Err(Ladefehler::Beschaedigt);
        }
        Ok(Foto {
            bild: RgbImage::new(3, 2),
            groesse: (300, 200),
            aufnahme: aufnahme(pfad),
        })
    }

    fn kopf(&self, pfad: &Path) -> io::Result<Kopf> {
        while self.0.laufwerk_haengt.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let heic = name(pfad).contains("heic");
        Ok(Kopf {
            aufnahme: aufnahme(pfad),
            groesse: (!heic).then_some((300, 200)),
        })
    }

    fn vorschlag(&self, _: &RgbImage, _: f32) -> [f32; 2] {
        [0.25, 0.5]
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
        let text = pfad.to_string_lossy();
        if text.starts_with("\\\\offline-nas") {
            while self.0.netz_haengt.load(Ordering::SeqCst) {
                if !weiter() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            return Err(io::Error::new(io::ErrorKind::NotFound, "nicht erreichbar"));
        }
        if text.starts_with("Z:") || text.starts_with("z:") {
            while self.0.laufwerk_z_haengt.load(Ordering::SeqCst) {
                if !weiter() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            return Err(io::Error::new(io::ErrorKind::NotFound, "nicht erreichbar"));
        }
        if let Some(echt) = self
            .0
            .laufwerk_orte
            .lock()
            .unwrap()
            .get(text.as_ref())
            .cloned()
        {
            let mut fund = ablage::suche::ordner_lesen(&echt, ziele, weiter)?;
            fund.ordner = pfad.to_owned();
            for foto in &mut fund.fotos {
                if let Ok(rel) = foto.pfad.strip_prefix(&echt) {
                    let virtuell = pfad.join(rel);
                    let meta = fs::metadata(&foto.pfad)?;
                    let geaendert = meta
                        .modified()
                        .ok()
                        .and_then(|z| z.duration_since(std::time::UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_secs().cast_signed());
                    foto.id = FotoId::neu(&virtuell.to_string_lossy(), meta.len(), geaendert);
                    foto.pfad = virtuell;
                }
            }
            return Ok(fund);
        }
        if self.0.gesperrt.lock().unwrap().as_deref() == Some(pfad) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Zugriff verweigert",
            ));
        }
        ablage::suche::ordner_lesen(pfad, ziele, weiter)
    }

    fn ordner_da(&self, pfad: &Path) -> bool {
        let text = pfad.to_string_lossy();
        if text.starts_with("Z:") || text.starts_with("z:") {
            while self.0.laufwerk_z_haengt.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            return false;
        }
        if let Some(echt) = self
            .0
            .laufwerk_orte
            .lock()
            .unwrap()
            .get(text.as_ref())
            .cloned()
        {
            return echt.is_dir();
        }
        pfad.is_dir()
    }

    fn ist_zielkopie(&self, ziel: &Path, id: &AuswahlId) -> bool {
        let text = ziel.to_string_lossy();
        if let Some(echt) = self
            .0
            .laufwerk_orte
            .lock()
            .unwrap()
            .get(text.as_ref())
            .cloned()
        {
            return ablage::stand::ist_zielkopie(&echt, id);
        }
        ablage::stand::ist_zielkopie(ziel, id)
    }
}

struct Test {
    ordner: tempfile::TempDir,
    z: Zustand,
    arbeiter: Option<Arbeiter>,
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
        let orte = Orte::in_ordner(ordner.path().join("programm"));
        let (ablage, geladen) = Ablage::laden(orte.clone());
        assert_eq!(geladen.meldungen, [""; 0]);
        let probe = Arc::new(Probe::default());
        let arbeiter = Arbeiter::starten(&orte, ablage, Attrappe(probe.clone()), || {}).unwrap();
        let jetzt = Zeit { ms: 0, uhr: uhr() };
        Self {
            ordner,
            z: Zustand::neu(geladen.einstellungen, geladen.auswahlen, jetzt),
            arbeiter: Some(arbeiter),
            probe,
            beginn: Instant::now(),
            rest: Vec::new(),
        }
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
        self.los(Befehl::NeueAuswahl);
        let ziel = self.ziel().to_string_lossy().into_owned();
        self.los(Befehl::ZielordnerSetzen(ziel));
        let fotos = self.ordner.path().join("fotos");
        self.los(Befehl::OrdnerHinzufuegen(vec![fotos]));
        self.bis("Ordner lesen", |t| !t.z.bestand.is_empty());
        self.los(Befehl::Starten);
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
        let Ok(eintraege) = fs::read_dir(self.ziel().join("Quer")) else {
            return Vec::new();
        };
        let mut fertige: Vec<_> = eintraege
            .map(|e| e.unwrap().path())
            .map(|p| (name(&p), fs::read_to_string(&p).unwrap()))
            .collect();
        fertige.sort();
        fertige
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
    std::thread::sleep(Duration::from_millis(100));
    let danach = t.probe.vorschaubilder.load(Ordering::SeqCst);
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
    assert_eq!(t.z.foto(&foto).unwrap().vorschlag, Some([0.25, 0.5]));
    // Angaben, die später kommen, nehmen ihn nicht wieder weg.
    t.bis("Angaben", |t| {
        t.z.bestand.values().flatten().all(|f| f.aufnahme_bekannt)
    });
    t.los(Befehl::Gemeldet(Meldung::FotosAusgewertet(Vec::new())));
    assert_eq!(t.z.foto(&foto).unwrap().vorschlag, Some([0.25, 0.5]));
    let auftrag = vec![Auftrag::HorizontSuchen(foto.clone())];
    let jetzt = t.jetzt().ms;
    let arbeiter = t.arbeiter.as_mut().unwrap();
    assert!(arbeiter.verteilen(&t.z, auftrag, jetzt).is_empty());
    t.bis("Horizont", |t| {
        t.z.bearbeitung(t.a(), &foto).begradigen != 0.0
    });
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

    // Fall 1: Entfernen und sofortiges Rückgängig, noch bevor der Schreiber abgelegt hat
    t.los(Befehl::AuswahlEntfernen(id.clone()));
    t.los(Befehl::Rueckgaengig);
    t.bis("Schreiber leer nach schnellem Rückgängig", |t| {
        t.arbeiter().post.stand_leer()
    });
    assert!(orte.auswahl(&id).is_file(), "Standdatei muss bleiben");

    // Fall 2: Erst vollständig in den Papierkorb ablegen lassen, dann zurückholen
    t.los(Befehl::AuswahlEntfernen(id.clone()));
    t.bis("Stand abgelegt", |t| {
        t.arbeiter().post.stand_leer() && !orte.auswahl(&id).is_file()
    });
    assert!(
        orte.abgelegt().join(format!("{}.json", id.0)).is_file(),
        "liegt im eigenen Papierkorb"
    );
    t.los(Befehl::Rueckgaengig);
    t.bis("Stand nach Ablegen wieder gesichert", |t| {
        t.arbeiter().post.stand_leer() && orte.auswahl(&id).is_file()
    });

    // Fall 3: Erneutes Entfernen und Zurückholen, dann Neustart prüfen
    t.los(Befehl::AuswahlEntfernen(id.clone()));
    t.los(Befehl::Rueckgaengig);
    t.beenden(Duration::from_secs(5));
    let neu = Test::in_ordner(t.ordner);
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
fn fehlenden_ordner_mit_echten_dateien_ersetzen_und_falschen_ablehnen() {
    let mut t = Test::neu(&namen(3));
    let unter = t.ordner.path().join("fotos").join("Tag2");
    fs::create_dir(&unter).unwrap();
    fs::write(unter.join("bild_extra.jpg"), "extra-foto").unwrap();

    t.auswahl_starten();
    let id = t.a().id.clone();
    t.los(Befehl::ZoomSetzen(2.0));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Nein));
    let gemerktes_foto_name = t.z.foto(&t.aktuell()).unwrap().name.clone();
    t.los(Befehl::Startseite);
    t.beenden(Duration::from_secs(5));

    // Quellordner verschieben und umbenennen, daneben einen falschen Ordner anlegen
    let alt = t.ordner.path().join("fotos");
    let alt_text = alt.to_string_lossy().into_owned();
    let neu_ort = t.ordner.path().join("umgezogen");
    fs::rename(&alt, &neu_ort).unwrap();
    let falsch = t.ordner.path().join("falsch");
    fs::create_dir(&falsch).unwrap();
    fs::write(falsch.join("anderes.jpg"), "ganz-anderer-inhalt").unwrap();

    let mut t = Test::in_ordner(t.ordner);
    t.arbeiter().start_ordner_lesen(&t.z);
    t.bis("Alter Ordner als fehlend erkannt", |t| {
        t.z.nicht_erreichbar.get(&alt_text).is_some_and(|f| f.fehlt)
    });
    let stand_vorher = t.z.auswahlen[0].clone();

    // Falscher Ordner wird abgelehnt, nichts geht verloren
    t.los(Befehl::OrdnerErsetzen {
        auswahl: id.clone(),
        alt: alt_text.clone(),
        neu: falsch,
    });
    t.bis("Falscher Ordner abgelehnt", |t| {
        t.rest.iter().any(|a| {
            matches!(
                a,
                Auftrag::Hinweis(kern::befehl::Hinweis::OrdnerPasstNicht(_))
            )
        })
    });
    assert_eq!(t.z.auswahlen[0], stand_vorher);

    // Richtiger verschobener Ordner wird angenommen, Entscheidungen & Bearbeitung bleiben
    let neu_text = neu_ort.to_string_lossy().into_owned();
    t.los(Befehl::OrdnerErsetzen {
        auswahl: id.clone(),
        alt: alt_text,
        neu: neu_ort,
    });
    t.bis("Neuer Ordner übernommen", |t| {
        t.z.auswahlen[0].ordner[0].pfad == neu_text
    });
    t.los(Befehl::Weitermachen(id));
    assert_eq!(t.z.zahlen(t.a()).ja, 1);
    assert_eq!(t.z.zahlen(t.a()).nein, 1);
    assert_eq!(t.z.foto(&t.aktuell()).unwrap().name, gemerktes_foto_name);
    let ja_foto = t
        .a()
        .fotos
        .iter()
        .find(|(_, s)| s.entscheidung == Some(Entscheidung::Ja))
        .unwrap()
        .1;
    assert_eq!(ja_foto.bearbeitung.as_ref().unwrap().zoom, 2.0);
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

#[test]
fn befund_3_fertige_bilder_bleiben_nach_ganz_von_vorn_und_ordnerwechsel() {
    let mut t = Test::neu(&namen(3));
    t.auswahl_starten();
    let id = t.a().id.clone();
    let alt = t.ordner.path().join("fotos");
    let alt_text = alt.to_string_lossy().into_owned();

    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.bis("Beide fertigen Bilder abgelegt", |t| {
        t.fertige().len() == 2 && t.a().fotos.values().filter(|f| f.datei.is_some()).count() == 2
    });

    // „Ganz von vorn“: Entscheidungen offen, aber fertige Bilder bleiben (S8)
    t.los(Befehl::GanzVonVorn(alt_text.clone()));
    t.los(Befehl::Startseite);
    t.beenden(Duration::from_secs(5));

    // Ordner verschieben, dabei fehlt eines der beiden Fotos im neuen Ordner
    let neu = t.ordner.path().join("umgezogen");
    fs::rename(&alt, &neu).unwrap();
    fs::remove_file(neu.join("bild0001.jpg")).unwrap();

    let mut t = Test::in_ordner(t.ordner);
    let neu_text = neu.to_string_lossy().into_owned();
    t.los(Befehl::OrdnerErsetzen {
        auswahl: id.clone(),
        alt: alt_text,
        neu,
    });
    t.bis("Ordner ersetzt", |t| {
        t.z.auswahlen[0].ordner[0].pfad == neu_text
    });
    // Abgleich abwarten
    t.los(Befehl::Weitermachen(id.clone()));
    t.los(Befehl::Startseite);
    t.bis("Abgleich nach Ersetzen", |t| {
        t.arbeiter().post.stand_leer() && t.fertige().len() == 2
    });
    assert_eq!(
        t.fertige().len(),
        2,
        "fertige Bilder (auch nach Ganz von vorn und für fehlendes Foto) müssen im Zielordner bleiben"
    );
    let papierkorb_leer = |t: &Test| {
        let ort = t.ziel().join(".papierkorb");
        !ort.exists() || fs::read_dir(ort).unwrap().next().is_none()
    };
    assert!(
        papierkorb_leer(&t),
        "fertige Bilder dürfen beim Ersetzen nicht in den Papierkorb wandern"
    );

    // Rückgängig nach dem Ersetzen: fertige Bilder bleiben auch beim nächsten Abgleich liegen
    t.los(Befehl::Rueckgaengig);
    t.beenden(Duration::from_secs(5));
    assert_eq!(
        t.fertige().len(),
        2,
        "fertige Bilder müssen auch nach Rückgängig des Ersetzens liegen bleiben"
    );
    assert!(
        papierkorb_leer(&t),
        "fertige Bilder dürfen auch nach Rückgängig nicht in den Papierkorb wandern"
    );
}

/// Sperrt eine noch zu schreibende Datei gegen `File::create`, unter Windows per exklusivem
/// Handle, unter Unix über Schreibschutz (beim Freigeben wieder beschreibbar).
struct DateiSperre {
    #[cfg(windows)]
    _datei: fs::File,
    #[cfg(not(windows))]
    pfad: PathBuf,
}

impl DateiSperre {
    fn neu(pfad: &Path) -> Self {
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let datei = fs::OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .share_mode(0)
                .open(pfad)
                .unwrap();
            Self { _datei: datei }
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::File::create(pfad).unwrap();
            fs::set_permissions(pfad, fs::Permissions::from_mode(0o444)).unwrap();
            Self {
                pfad: pfad.to_owned(),
            }
        }
    }
}

#[cfg(not(windows))]
impl Drop for DateiSperre {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.pfad, fs::Permissions::from_mode(0o600));
    }
}

#[test]
fn befund_4_gesperrte_standdatei_beim_beenden_wird_wiederholt_und_verliert_auswahl_nicht() {
    let mut t = Test::neu(&namen(2));
    t.auswahl_starten();
    t.los(Befehl::Entscheiden(Entscheidung::Ja));
    t.los(Befehl::Startseite);
    let id = t.z.auswahlen[0].id.clone();
    let orte = Orte::in_ordner(t.ordner.path().join("programm"));
    t.bis("Stand gesichert", |_| orte.auswahl(&id).is_file());

    // Erst vollständig ablegen (liegt im Papierkorb)
    t.los(Befehl::AuswahlEntfernen(id.clone()));
    t.bis("Stand abgelegt", |t| {
        t.arbeiter().post.stand_leer() && !orte.auswahl(&id).is_file()
    });

    // Fall A: Standdatei kurz sperren (wird nach 120ms wieder frei) -> beenden() wiederholt und sichert!
    let neu_pfad = orte.auswahlen().join(format!("{}.neu.json", id.0));
    let sperre = DateiSperre::neu(&neu_pfad);

    t.los(Befehl::Rueckgaengig);
    let freigeben = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        drop(sperre);
    });
    t.beenden(Duration::from_secs(3));
    freigeben.join().unwrap();
    assert!(
        !t.rest
            .iter()
            .any(|a| matches!(a, Auftrag::Hinweis(kern::befehl::Hinweis::Fehler(_)))),
        "nach erfolgreichem Wiederholen keine Fehlermeldung"
    );

    let mut wieder = Test::in_ordner(t.ordner);
    assert_eq!(
        wieder.z.auswahlen.len(),
        1,
        "zurückgeholte Auswahl darf nach kurzer Sperre beim Beenden nicht fehlen"
    );
    assert_eq!(wieder.z.auswahlen[0].id, id);

    // Fall B: Sperre hält über das Fristende von beenden() an -> Fehler wird gemeldet und
    // der abgelegte Stand bleibt beim nächsten Start über die vorhandenen Wege auffindbar.
    let orte = Orte::in_ordner(wieder.ordner.path().join("programm"));
    wieder.los(Befehl::AuswahlEntfernen(id.clone()));
    wieder.bis("Stand wieder abgelegt", |t| {
        t.arbeiter().post.stand_leer() && !orte.auswahl(&id).is_file()
    });
    let neu_pfad = orte.auswahlen().join(format!("{}.neu.json", id.0));
    let dauer_sperre = DateiSperre::neu(&neu_pfad);

    wieder.los(Befehl::Rueckgaengig);
    wieder.beenden(Duration::from_millis(250));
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
        "abgelegter Stand muss beim nächsten Start auffindbar bleiben"
    );
    assert_eq!(geladen.auswahlen[0].id, id);
    assert!(
        !geladen.meldungen.is_empty(),
        "Wiederherstellung aus der Sicherung wird gemeldet"
    );
}

#[test]
fn befund_6_laufwerkspruefung_blockiert_start_nicht_und_passt_s59_im_hintergrund_an() {
    let mut t = Test::neu(&namen(3));
    let lokal = t.ordner.path().join("fotos");
    let lokal_text = lokal.to_string_lossy().into_owned();
    let ziel_echt = t.ordner.path().join("Ziel");
    fs::create_dir(&ziel_echt).unwrap();

    // Auswahl auf USB-Laufwerk E:, das inzwischen unter F: liegt, plus hängendes Laufwerk Z:
    let mut a_usb = Auswahl::neu(AuswahlId("usb".into()), uhr());
    a_usb
        .ordner
        .push(kern::auswahl::OrdnerWahl::neu(r"E:\Fotos\Rom"));
    a_usb.ablage.ort = r"E:\Rahmen".into();
    a_usb.verlauf.push(kern::verlauf::Schritt::OrdnerZurueck {
        ordner: r"E:\Fotos\Rom".into(),
        vorher: Vec::new(),
    });
    let orte = Orte::in_ordner(t.ordner.path().join("programm"));
    let (ablage, _) = Ablage::laden(orte);
    ablage
        .kopie_sichern(&Auswahl {
            ablage: kern::auswahl::AblageEinst {
                ort: ziel_echt.to_string_lossy().into_owned(),
                ..a_usb.ablage.clone()
            },
            ..a_usb.clone()
        })
        .unwrap();

    let mut a_netz = Auswahl::neu(AuswahlId("netz".into()), uhr());
    a_netz
        .ordner
        .push(kern::auswahl::OrdnerWahl::neu(r"Z:\Fotos\Netz"));
    let mut a_lokal = Auswahl::neu(AuswahlId("lokal".into()), uhr());
    a_lokal
        .ordner
        .push(kern::auswahl::OrdnerWahl::neu(&lokal_text));

    t.z.auswahlen = vec![a_netz, a_lokal, a_usb];
    t.probe.laufwerk_z_haengt.store(true, Ordering::SeqCst);
    {
        let mut orte_map = t.probe.laufwerk_orte.lock().unwrap();
        orte_map.insert(r"F:\Fotos\Rom".into(), lokal);
        orte_map.insert(r"F:\Rahmen".into(), ziel_echt);
    }

    // Start kehrt sofort zurück, obwohl Z: hängt; lokaler Ordner wird ohne Warten eingelesen
    let beginn = Instant::now();
    t.arbeiter().start_ordner_lesen(&t.z);
    assert!(
        beginn.elapsed() < Duration::from_millis(200),
        "Laufwerksprüfung darf den Start nicht aufhalten"
    );
    t.bis("Lokaler Ordner trotz hängendem Z: gelesen", |t| {
        t.z.bestand.get(&lokal_text).is_some_and(|f| f.len() == 3)
    });

    // Sobald Z: nicht mehr hängt, greift S59 im Hintergrund und liest F:\Fotos\Rom ein
    t.probe.laufwerk_z_haengt.store(false, Ordering::SeqCst);
    t.bis("S59 im Hintergrund angewendet", |t| {
        let usb = t.z.auswahlen.iter().find(|a| a.id.0 == "usb").unwrap();
        usb.ordner[0].pfad == r"F:\Fotos\Rom"
            && usb.ablage.ort == r"F:\Rahmen"
            && t.z
                .bestand
                .get(r"F:\Fotos\Rom")
                .is_some_and(|f| f.len() == 3)
    });
    let usb = t.z.auswahlen.iter().find(|a| a.id.0 == "usb").unwrap();
    assert!(matches!(
        &usb.verlauf[0],
        kern::verlauf::Schritt::OrdnerZurueck { ordner, .. } if ordner == r"F:\Fotos\Rom"
    ));
    assert!(!t.z.nicht_erreichbar.contains_key(r"E:\Fotos\Rom"));
}
