//! Womit die Arbeiter arbeiten. Tests setzen hier eine eigene Werkstatt ein.

use std::io;
use std::path::{Path, PathBuf};

use ablage::ausgabe::Bild;
use ablage::suche::Fund;
use ablage::zwischen::{Vorschau, Zwischen};
use bild::aufnahme::Kopf;
use bild::auswerten;
use bild::fingerabdruck::fingerabdruck;
use bild::laden::{Bedarf, Foto, Fremdbild, Fremdfehler, Ladefehler};
use bild::schreiben::{Packen, packen};
use bild::text::Angaben;
use image::RgbImage;
use kern::auswahl::Auswahl;
use kern::kontrolle::Gesicht;
use kern::rahmen::ausgabe;
use kern::zuschnitt::lage;
use kern::zustand::FotoInfo;

pub trait Werkstatt: Send + Sync + 'static {
    /// Foto zum Zeigen, die längere Seite hat höchstens `seite` Punkte.
    fn laden(&self, pfad: &Path, seite: u32) -> Result<Foto, Ladefehler>;
    /// Nur Aufnahmezeit und Maße, ohne das Foto zu entpacken
    fn kopf(&self, pfad: &Path) -> io::Result<Kopf>;
    /// Mitte des schlauen Ausschnitts (S32, N19)
    fn vorschlag(&self, bild: &RgbImage, verhaeltnis: f32, gesichter_schuetzen: bool) -> [f32; 2];
    fn horizont(&self, bild: &RgbImage) -> Option<f32>;
    fn vorschaubild(
        &self,
        zwischen: &Zwischen,
        foto: &FotoInfo,
    ) -> Result<(Vorschau, Option<Kopf>), Ladefehler>;
    /// Fingerabdruck aus dem Vorschaubild, dazu die Maße, wenn das Foto dafür gelesen wurde
    fn abdruck(&self, zwischen: &Zwischen, foto: &FotoInfo) -> Option<(u64, Option<Kopf>)>;
    /// Schärfe für den Vergleich ähnlicher Fotos
    fn schaerfe(&self, pfad: &Path) -> Option<f32>;
    /// Gesichter für die letzte Kontrolle (N13)
    fn gesichter(&self, _pfad: &Path) -> Vec<Gesicht> {
        Vec::new()
    }
    /// Das fertige JPEG für den Zielordner
    fn fertig(&self, auswahl: &Auswahl, bild: &Bild) -> Result<Vec<u8>, String>;
    /// Freier Platz in Bytes
    fn frei(&self, ordner: &Path) -> Option<u64>;
    /// Der Ordner selbst, bei einer Datei der darum
    fn gemeinter_ordner(&self, pfad: &Path) -> PathBuf {
        ablage::suche::gemeinter_ordner(pfad).to_owned()
    }
    /// Sucht alle Fotos in einem Ordner samt Unterordnern.
    fn ordner_lesen(
        &self,
        pfad: &Path,
        ziele: &[PathBuf],
        weiter: &mut dyn FnMut() -> bool,
    ) -> io::Result<Fund> {
        ablage::suche::ordner_lesen(pfad, ziele, weiter)
    }
}

/// Die echte Werkstatt: rechnet mit `bild` und fragt Windows, wo es nötig ist.
#[derive(Clone, Copy, Debug, Default)]
pub struct Echt;

fn fremd(daten: &[u8], hoechstens: u64) -> Result<Fremdbild, Fremdfehler> {
    use system::wic::Fehler;
    let bild = system::wic::lesen(daten, hoechstens).map_err(|e| match e {
        Fehler::KeinLeser => Fremdfehler::KeinLeser,
        Fehler::KeineEntschluesselung => Fremdfehler::KeineEntschluesselung,
        Fehler::ZuGross => Fremdfehler::ZuGross,
        Fehler::Beschaedigt(_) => Fremdfehler::Beschaedigt,
    })?;
    Ok(Fremdbild {
        breite: bild.breite,
        hoehe: bild.hoehe,
        rgb: bild.rgb,
        farbprofil: bild.farbprofil,
    })
}

fn gesichter(grau: &[u8], breite: u32, hoehe: u32) -> Option<Vec<[u32; 4]>> {
    let gefunden = system::gesichter::finden(grau, breite, hoehe).ok()?;
    let feld = |g: system::gesichter::Gesicht| [g.x, g.y, g.breite, g.hoehe];
    Some(gefunden.into_iter().map(feld).collect())
}

impl Werkstatt for Echt {
    fn laden(&self, pfad: &Path, seite: u32) -> Result<Foto, Ladefehler> {
        bild::laden::laden(pfad, Bedarf::Hoechstens(seite), &fremd)
    }

    fn kopf(&self, pfad: &Path) -> io::Result<Kopf> {
        bild::aufnahme::kopf(pfad)
    }

    fn vorschlag(&self, bild: &RgbImage, verhaeltnis: f32, gesichter_schuetzen: bool) -> [f32; 2] {
        let gesichter = if gesichter_schuetzen {
            auswerten::gesichter(bild, &gesichter)
        } else {
            Vec::new()
        };
        auswerten::ausschnitt(bild, verhaeltnis, &gesichter)
    }

    fn horizont(&self, bild: &RgbImage) -> Option<f32> {
        auswerten::horizont(bild)
    }

    fn vorschaubild(
        &self,
        zwischen: &Zwischen,
        foto: &FotoInfo,
    ) -> Result<(Vorschau, Option<Kopf>), Ladefehler> {
        zwischen.vorschau(foto, &fremd)
    }

    fn abdruck(&self, zwischen: &Zwischen, foto: &FotoInfo) -> Option<(u64, Option<Kopf>)> {
        let (klein, kopf) = zwischen.vorschau(foto, &fremd).ok()?;
        let bild = RgbImage::from_raw(klein.breite, klein.hoehe, klein.rgb)?;
        Some((fingerabdruck(&bild), kopf))
    }

    fn schaerfe(&self, pfad: &Path) -> Option<f32> {
        let foto = self.laden(pfad, auswerten::SEITE_SCHAERFE).ok()?;
        Some(auswerten::schaerfe(&foto.bild))
    }

    fn gesichter(&self, pfad: &Path) -> Vec<Gesicht> {
        let foto = self.laden(pfad, auswerten::SEITE_SCHAERFE);
        let gefunden = foto.map(|f| auswerten::gesichter(&f.bild, &gesichter));
        let feld = |g: auswerten::Gesicht| [g.x, g.y, g.breite, g.hoehe];
        // Lässt sich das Foto nicht laden, sagt das schon die Karte
        gefunden.unwrap_or_default().into_iter().map(feld).collect()
    }

    fn fertig(&self, auswahl: &Auswahl, fertig: &Bild) -> Result<Vec<u8>, String> {
        let rahmen = &auswahl.rahmen;
        let b = &fertig.bearbeitung;
        let groesse = |foto| {
            let zuschnitt = lage(foto, b, rahmen);
            let ziel = ausgabe(&zuschnitt, foto, rahmen, auswahl.volle_aufloesung);
            (zuschnitt, ziel)
        };
        let seite = |foto| {
            let (zuschnitt, ziel) = groesse(foto);
            bild::rechnen::noetige_seite(&zuschnitt, ziel)
        };
        let foto = bild::laden::laden(&fertig.info.pfad, Bedarf::Mindestens(&seite), &fremd)
            .map_err(|e| e.to_string())?;
        let (_, ziel) = groesse(foto.groesse);
        let mut gerechnet = bild::rechnen::rechnen(&foto, b, rahmen, ziel);
        let angaben = Angaben {
            datum: Some(foto.aufnahme.zeit.date()),
            ort: &fertig.ort,
            notiz: &b.notiz,
        };
        let verhaeltnis = ziel.0 as f32 / ziel.1.max(1) as f32;
        let text = bild::text::fuer_foto(
            &auswahl.text,
            fertig.stil.as_ref(),
            b.textplatz,
            &angaben,
            verhaeltnis,
        );
        if let Some(text) = text {
            text.zeichnen(&mut gerechnet);
        }
        let ablage = &auswahl.ablage;
        let wie = Packen {
            qualitaet: ablage.qualitaet,
            hoechstens: ablage
                .hoechstgroesse_an
                .then_some((f64::from(ablage.hoechstgroesse_mb) * 1e6) as u64),
            aufnahme: foto.aufnahme.zeit,
        };
        packen(&gerechnet, &wie)
            .map(|jpeg| jpeg.daten)
            .map_err(|e| e.to_string())
    }

    fn frei(&self, ordner: &Path) -> Option<u64> {
        system::platz::frei(ordner)
    }
}
