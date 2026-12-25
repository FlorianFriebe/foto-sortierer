//! Die echte Werkstatt. Gesichter sucht sie außerhalb von Windows selbst, denn die Erkennung gehört
//! zu Windows. So läuft auch dort alles, was auf ein gefundenes Gesicht folgt.

use std::{io, path::Path};

use ablage::{
    ausgabe::Bild,
    zwischen::{Vorschau, Zwischen},
};
use bild::{
    aufnahme::Kopf,
    auswerten::{self, SEITE_SCHAERFE},
    laden::{Foto, Ladefehler},
};
use foto_sortierer_app::arbeiter::werkstatt::{Echt, Werkstatt};
use image::RgbImage;
use kern::{auswahl::Auswahl, zustand::FotoInfo};

/// So findet Windows das Gesicht in [`super::mit_gesicht`]: links, oben, Breite, Höhe als Anteil.
const GESICHT: [f32; 4] = [0.442, 0.068, 0.078, 0.152];
/// Hier trägt das Porträt den orangen Anzug. Kein anderes Testbild ist an der Stelle orange.
const ANZUG: [f32; 2] = [0.392, 0.375];

fn gesicht(bild: &RgbImage) -> Option<[f32; 4]> {
    if cfg!(windows) {
        return None;
    }
    let [x, y] = ANZUG;
    let (b, h) = (bild.width() as f32, bild.height() as f32);
    let [rot, gruen, blau] = bild.get_pixel((x * b) as u32, (y * h) as u32).0;
    (rot > 170 && gruen < 130 && blau < 100).then_some(GESICHT)
}

pub struct Werkbank;

impl Werkstatt for Werkbank {
    fn laden(&self, pfad: &Path, seite: u32) -> Result<Foto, Ladefehler> {
        Echt.laden(pfad, seite)
    }

    fn kopf(&self, pfad: &Path) -> io::Result<Kopf> {
        Echt.kopf(pfad)
    }

    fn vorschlag(&self, bild: &RgbImage, verhaeltnis: f32, gesichter: bool) -> [f32; 2] {
        match gesicht(bild).filter(|_| gesichter) {
            Some([x, y, breite, hoehe]) => {
                let gesicht = auswerten::Gesicht {
                    x,
                    y,
                    breite,
                    hoehe,
                };
                auswerten::ausschnitt(bild, verhaeltnis, &[gesicht])
            }
            None => Echt.vorschlag(bild, verhaeltnis, gesichter),
        }
    }

    fn horizont(&self, bild: &RgbImage) -> Option<f32> {
        Echt.horizont(bild)
    }

    fn vorschaubild(
        &self,
        zwischen: &Zwischen,
        foto: &FotoInfo,
    ) -> Result<(Vorschau, Option<Kopf>), Ladefehler> {
        Echt.vorschaubild(zwischen, foto)
    }

    fn abdruck(&self, zwischen: &Zwischen, foto: &FotoInfo) -> Option<(u64, Option<Kopf>)> {
        Echt.abdruck(zwischen, foto)
    }

    fn schaerfe(&self, pfad: &Path) -> Option<f32> {
        Echt.schaerfe(pfad)
    }

    fn gesichter(&self, pfad: &Path) -> Vec<[f32; 4]> {
        let foto = Echt.laden(pfad, SEITE_SCHAERFE).ok();
        match foto.and_then(|f| gesicht(&f.bild)) {
            Some(gesicht) => vec![gesicht],
            None => Echt.gesichter(pfad),
        }
    }

    fn fertig(&self, auswahl: &Auswahl, bild: &Bild) -> Result<Vec<u8>, String> {
        Echt.fertig(auswahl, bild)
    }

    fn frei(&self, ordner: &Path) -> Option<u64> {
        Echt.frei(ordner)
    }
}
