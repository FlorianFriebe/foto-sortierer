//! Dateigröße vorhersagen (N8).

use crate::auswahl::Auswahl;

/// Bits je Pixel bei JPEG, gemittelt über die zwölf Fotos des Prototyps. Ab 90 % speichert
/// das Programm die Farben in voller Auflösung, daher der Sprung.
const BITS: [(f32, f32); 11] = [
    (40.0, 0.36),
    (50.0, 0.43),
    (60.0, 0.51),
    (70.0, 0.65),
    (80.0, 0.87),
    (89.0, 1.36),
    (90.0, 1.76),
    (92.0, 1.98),
    (95.0, 2.65),
    (98.0, 4.05),
    (100.0, 6.1),
];

/// Megabyte eines Bildes. Ein ruhiges Foto wird kleiner, eines mit viel Laub größer,
/// einzelne weichen bis etwa zur Hälfte ab. Über viele Bilder gleicht sich das aus.
pub fn bild_mb(breite: u32, hoehe: u32, qualitaet: u8) -> f32 {
    let q = f32::from(qualitaet.clamp(40, 100));
    let bits = BITS
        .windows(2)
        .find(|w| q <= w[1].0)
        .map_or(BITS[0].1, |w| {
            let ((q0, b0), (q1, b1)) = (w[0], w[1]);
            b0 + (b1 - b0) * (q - q0) / (q1 - q0)
        });
    breite as f32 * hoehe as f32 * bits / 8e6
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schaetzung {
    pub je_bild_mb: f32,
    pub zusammen_mb: f32,
    /// die Höchstgröße senkt die Qualität
    pub grenze_greift: bool,
}

/// Schätzt für `anzahl` Bilder. `None` bei voller Auflösung, dann hängt es vom Foto ab.
pub fn schaetzen(auswahl: &Auswahl, anzahl: usize) -> Option<Schaetzung> {
    if auswahl.volle_aufloesung {
        return None;
    }
    let ablage = &auswahl.ablage;
    let frei = bild_mb(
        auswahl.rahmen.breite,
        auswahl.rahmen.hoehe,
        ablage.qualitaet,
    );
    let grenze_greift = ablage.hoechstgroesse_an && frei > ablage.hoechstgroesse_mb;
    let je_bild_mb = if grenze_greift {
        ablage.hoechstgroesse_mb
    } else {
        frei
    };
    Some(Schaetzung {
        je_bild_mb,
        zusammen_mb: je_bild_mb * anzahl as f32,
        grenze_greift,
    })
}
