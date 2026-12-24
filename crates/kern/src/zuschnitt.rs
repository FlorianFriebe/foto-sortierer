//! Welcher Teil des Fotos ist zu sehen? Eine Rechnung für Vorschau und fertige Datei.
//!
//! Drei Flächen spielen zusammen, alle mit y nach unten und in Anteilen von 0 bis 1:
//! - das **Foto**, aufrecht nach EXIF,
//! - das **gedrehte Foto** nach den Vierteldrehungen. Begradigt wird darin so weit vergrößert,
//!   dass keine leere Ecke entsteht,
//! - der **Ausschnitt** darin, also das fertige Bild.

use crate::auswahl::{Bearbeitung, Lage, Rahmen, begrenzt};
use crate::einstellungen::form_gueltig;

/// So nah an der Mitte rastet der Ausschnitt ein.
const EINRASTEN: f32 = 0.025;
/// Kürzere Linien beim Horizontzeichnen gelten als Versehen, in Punkten.
const LINIE_MINDESTENS: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zuschnitt {
    /// Vierteldrehungen nach rechts, 0 bis 3
    pub drehung: u8,
    /// Grad nach rechts, dazu kommt die Vierteldrehung
    pub begradigen: f32,
    /// Vergrößerung beim Begradigen, mindestens 1
    pub vergroesserung: f32,
    /// Seitenverhältnis des gedrehten Fotos, Breite durch Höhe
    pub foto: f32,
    /// Seitenverhältnis des fertigen Bildes
    pub verhaeltnis: f32,
    /// Ausschnitt im gedrehten Foto. Bei „Ganz“ ist es das ganze Foto.
    pub x: f32,
    pub y: f32,
    pub breite: f32,
    pub hoehe: f32,
    /// ganzes Foto mit Rand
    pub ganz: bool,
}

/// `foto` in Pixeln, aufrecht nach EXIF.
pub fn lage(foto: (u32, u32), b: &Bearbeitung, rahmen: &Rahmen) -> Zuschnitt {
    let aufrecht = foto.0.max(1) as f32 / foto.1.max(1) as f32;
    let drehung = b.drehung % 4;
    let a = if drehung % 2 == 1 {
        1.0 / aufrecht
    } else {
        aufrecht
    };
    let [form_b, form_h] = b
        .form
        .filter(|f| form_gueltig(*f))
        .unwrap_or([rahmen.breite.max(1) as f32, rahmen.hoehe.max(1) as f32]);
    let quer = form_b.max(form_h) / form_b.min(form_h);
    let verhaeltnis = if b.lage == Lage::Hochkant {
        1.0 / quer
    } else {
        quer
    };
    let ganz = b.lage == Lage::Ganz;
    let (mut breite, mut hoehe) = (1.0, 1.0);
    if !ganz {
        if verhaeltnis > a {
            hoehe = a / verhaeltnis;
        } else {
            breite = verhaeltnis / a;
        }
        let zoom = begrenzt(b.zoom, 1.0, 8.0, 1.0);
        breite /= zoom;
        hoehe /= zoom;
    }
    let begradigen = begrenzt(b.begradigen, -45.0, 45.0, 0.0);
    let (sin, cos) = begradigen.abs().to_radians().sin_cos();
    let mitte = b.mitte.map(|v| begrenzt(v, 0.0, 1.0, 0.5));
    Zuschnitt {
        drehung,
        begradigen,
        vergroesserung: cos + sin * a.max(1.0 / a),
        foto: a,
        verhaeltnis,
        x: (1.0 - breite) * mitte[0],
        y: (1.0 - hoehe) * mitte[1],
        breite,
        hoehe,
        ganz,
    }
}

impl Zuschnitt {
    fn drehwinkel(&self) -> f32 {
        (f32::from(self.drehung) * 90.0 + self.begradigen).to_radians()
    }

    /// Seiten des aufrechten Fotos, gemessen in Höhen des gedrehten.
    fn aufrecht(&self) -> [f32; 2] {
        if self.drehung % 2 == 1 {
            [1.0, self.foto]
        } else {
            [self.foto, 1.0]
        }
    }

    /// Punkt im fertigen Bild zu seinem Ort im aufrechten Foto.
    pub fn ins_foto(&self, [u, v]: [f32; 2]) -> [f32; 2] {
        let x = (self.x + u * self.breite - 0.5) * self.foto;
        let y = self.y + v * self.hoehe - 0.5;
        let (sin, cos) = self.drehwinkel().sin_cos();
        let [b, h] = self.aufrecht();
        let s = self.vergroesserung;
        [
            (x * cos + y * sin) / s / b + 0.5,
            (y * cos - x * sin) / s / h + 0.5,
        ]
    }

    /// Punkt im aufrechten Foto zu seinem Ort im fertigen Bild.
    /// Werte außerhalb von 0 bis 1 liegen außerhalb des Ausschnitts.
    pub fn aus_foto(&self, [u, v]: [f32; 2]) -> [f32; 2] {
        let [b, h] = self.aufrecht();
        let s = self.vergroesserung;
        let (x, y) = ((u - 0.5) * b * s, (v - 0.5) * h * s);
        let (sin, cos) = self.drehwinkel().sin_cos();
        let gedreht_x = (x * cos - y * sin) / self.foto + 0.5;
        let gedreht_y = x * sin + y * cos + 0.5;
        [
            (gedreht_x - self.x) / self.breite,
            (gedreht_y - self.y) / self.hoehe,
        ]
    }

    /// Ecken des Ausschnitts im aufrechten Foto: links oben, rechts oben, rechts unten, links unten.
    pub fn ecken(&self) -> [[f32; 2]; 4] {
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].map(|p| self.ins_foto(p))
    }

    /// Wo das ganze Foto im fertigen Bild liegt: x, y, Breite, Höhe. Nur bei „Ganz“ bleibt Rand.
    pub fn foto_im_bild(&self) -> [f32; 4] {
        if !self.ganz {
            return [
                -self.x / self.breite,
                -self.y / self.hoehe,
                1.0 / self.breite,
                1.0 / self.hoehe,
            ];
        }
        let breite = (self.foto / self.verhaeltnis).min(1.0);
        let hoehe = (self.verhaeltnis / self.foto).min(1.0);
        [(1.0 - breite) / 2.0, (1.0 - hoehe) / 2.0, breite, hoehe]
    }

    /// Neue [`Bearbeitung::mitte`], wenn der Ausschnitt von `start` aus um `um` verschoben wird.
    /// `um` in Anteilen des angezeigten, gedrehten Fotos. Nahe der Mitte rastet es ein.
    pub fn verschoben(&self, start: [f32; 2], um: [f32; 2]) -> [f32; 2] {
        let achse = |start: f32, um: f32, groesse: f32| {
            let frei = 1.0 - groesse;
            if frei <= 0.001 {
                return start;
            }
            let neu = begrenzt(start + um / frei, 0.0, 1.0, start);
            if (neu - 0.5).abs() < EINRASTEN {
                0.5
            } else {
                neu
            }
        };
        [
            achse(start[0], um[0], self.breite),
            achse(start[1], um[1], self.hoehe),
        ]
    }

    /// Wie [`Self::verschoben`], für einen Schritt mit der Taste. Auch ein kleiner Schritt kommt von
    /// der Mitte weg, und wer über sie hinausginge, hält dort an.
    pub fn schritt(&self, start: [f32; 2], um: [f32; 2]) -> [f32; 2] {
        let achse = |start: f32, um: f32, groesse: f32| {
            let frei = 1.0 - groesse;
            if frei <= 0.001 {
                return start;
            }
            let neu = begrenzt(start + um / frei, 0.0, 1.0, start);
            if (start - 0.5) * (neu - 0.5) < 0.0 {
                0.5
            } else {
                neu
            }
        };
        [
            achse(start[0], um[0], self.breite),
            achse(start[1], um[1], self.hoehe),
        ]
    }

    /// Derselbe Ausschnitt, um diesen Faktor stärker vergrößert. „Ganz“ hat keinen Zoom.
    pub fn gezoomt(mut self, faktor: f32) -> Self {
        if !self.ganz && faktor.is_finite() && faktor > 0.0 {
            self.breite = (self.breite / faktor).min(1.0);
            self.hoehe = (self.hoehe / faktor).min(1.0);
        }
        self
    }

    /// [`Bearbeitung::mitte`], mit der dieser Punkt des gedrehten Fotos möglichst mittig liegt.
    pub fn mitte_auf(&self, punkt: [f32; 2]) -> [f32; 2] {
        let achse = |punkt: f32, groesse: f32| {
            let frei = 1.0 - groesse;
            if frei <= 0.001 {
                0.5
            } else {
                begrenzt((punkt - groesse / 2.0) / frei, 0.0, 1.0, 0.5)
            }
        };
        [achse(punkt[0], self.breite), achse(punkt[1], self.hoehe)]
    }
}

/// Zoom beim Ziehen an einer Ecke: Abstand von der Mitte des Ausschnitts vorher und jetzt,
/// in Punkten.
pub fn zoom_an_ecke(zoom: f32, vorher: f32, jetzt: f32) -> f32 {
    begrenzt(zoom * vorher / jetzt.max(12.0), 1.0, 8.0, zoom)
}

/// Neigung der gezogenen Linie in Grad, −45 bis 45. Steile Linien zählen als senkrecht.
/// `None` bei weniger als 24 Punkten Länge.
pub fn neigung(von: [f32; 2], bis: [f32; 2]) -> Option<f32> {
    let lang_genug = (bis[0] - von[0]).hypot(bis[1] - von[1]) >= LINIE_MINDESTENS;
    lang_genug.then(|| winkel(von, bis))
}

/// Dasselbe schon während des Ziehens, für jede Länge.
pub fn winkel(von: [f32; 2], bis: [f32; 2]) -> f32 {
    let (dx, dy) = (bis[0] - von[0], bis[1] - von[1]);
    let mut grad = dy.atan2(dx).to_degrees();
    while grad > 45.0 {
        grad -= 90.0;
    }
    while grad < -45.0 {
        grad += 90.0;
    }
    grad
}

/// Neuer Wert für „Begradigen“, nachdem eine Linie mit dieser Neigung gezogen wurde.
pub fn begradigt(bisher: f32, neigung: f32) -> f32 {
    ((bisher - neigung) * 10.0).round().clamp(-450.0, 450.0) / 10.0
}

/// Liest ein eingetipptes Format: „16:9“, „16x9“, „1280 × 800“ oder „1,5“.
pub fn form_lesen(text: &str) -> Option<[f32; 2]> {
    let text = text.trim().to_lowercase().replace(',', ".");
    let zahl = |t: &str| t.trim().parse::<f32>().ok();
    let form = match text.split_once([':', 'x', '×', '/']) {
        Some((b, h)) => [zahl(b)?, zahl(h)?],
        None => [zahl(&text)?, 1.0],
    };
    form_gueltig(form).then_some(form)
}
