//! Hilfslinien im Ausschnitt, alle Arten und Lagen (C29).

use egui::{Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2, epaint::RectShape, pos2, vec2};
use kern::auswahl::LinienArt;

use super::karte;
use crate::{
    ansicht::Blatt,
    kennung::{Merkmal, melden},
};

/// Goldener Schnitt
const PHI: f32 = std::f32::consts::GOLDEN_RATIO;

/// Platz: der helle Ausschnitt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let (Some(g), Some((auswahl, foto))) =
        (karte::gezeichnet(ui.ctx()), z.aktiv().zip(z.aktuell()))
    else {
        return;
    };
    let linie = z.bearbeitung(auswahl, foto).hilfslinie;
    if z.original || !g.ausschnitt.is_positive() {
        return;
    }
    let farbe = Color32::from_white_alpha(0x73);
    let platz = g.ausschnitt;
    let gerade = |anteil: f32| {
        let weg = platz.size() * anteil;
        for linie in [
            Rect::from_min_size(platz.min + vec2(weg.x, 0.0), vec2(1.0, platz.height())),
            Rect::from_min_size(platz.min + vec2(0.0, weg.y), vec2(platz.width(), 1.0)),
        ] {
            let form = RectShape::filled(linie, 0.0, farbe.gamma_multiply(g.deckkraft));
            ui.painter().add(g.rechteck(form));
            melden(ui.ctx(), || Merkmal::neu("strichgriff", linie).grund(farbe));
        }
    };
    let zuege = match linie.art {
        LinienArt::Aus => return,
        LinienArt::Drittel => return (1..3).for_each(|i| gerade(i as f32 / 3.0)),
        LinienArt::Raster => return (1..6).for_each(|i| gerade(i as f32 / 6.0)),
        LinienArt::GoldenerSchnitt => {
            return [1.0 - 1.0 / PHI, 1.0 / PHI].into_iter().for_each(gerade);
        }
        LinienArt::Diagonale => diagonale(platz.size()),
        LinienArt::Dreieck => dreieck(platz.size()),
        LinienArt::Spirale => spirale(platz.size()),
    };
    // In beide Richtungen gespiegelt sieht das Dreieck wieder aus wie zu Beginn. So ändert jeder
    // Druck auf „Drehen“ etwas
    let lage = match linie.art {
        LinienArt::Dreieck => linie.drehung & 1,
        _ => linie.drehung,
    };
    let strich = Stroke::new(1.0, farbe.gamma_multiply(g.deckkraft));
    for zug in zuege {
        let zug = zug.into_iter().map(|p| {
            let p = gespiegelt(p, lage);
            g.ort(platz.min + p.to_vec2() * platz.size())
        });
        ui.painter().add(Shape::line(zug.collect(), strich));
    }
}

/// Ein Linienzug in Anteilen des Ausschnitts
type Zug = Vec<Pos2>;

/// Vier Lagen: wie sie ist, waagerecht, senkrecht und in beide Richtungen gespiegelt.
fn gespiegelt(p: Pos2, lage: u8) -> Pos2 {
    let um = |wert: f32, ja: bool| if ja { 1.0 - wert } else { wert };
    pos2(um(p.x, lage & 1 != 0), um(p.y, lage & 2 != 0))
}

/// Aus jeder Ecke eine Linie mit 45 Grad.
fn diagonale(groesse: Vec2) -> Vec<Zug> {
    let weit = Vec2::splat(groesse.min_elem()) / groesse;
    let ecken = [0, 1, 2, 3];
    let zug = |ecke| [Pos2::ZERO, weit.to_pos2()].map(|p| gespiegelt(p, ecke));
    ecken.map(|ecke| zug(ecke).into()).into()
}

/// Eine Diagonale und von den beiden anderen Ecken das Lot darauf.
fn dreieck(groesse: Vec2) -> Vec<Zug> {
    let quadrat = groesse * groesse;
    let fuss = quadrat.x / (quadrat.x + quadrat.y);
    vec![
        vec![pos2(0.0, 0.0), pos2(1.0, 1.0)],
        vec![pos2(1.0, 0.0), pos2(fuss, fuss)],
        vec![pos2(0.0, 1.0), pos2(1.0 - fuss, 1.0 - fuss)],
    ]
}

/// Goldene Spirale aus Viertelkreisen, auf den Ausschnitt gestreckt.
fn spirale(groesse: Vec2) -> Vec<Zug> {
    const BOEGEN: usize = 12;
    const JE_BOGEN: usize = 16;
    let mut rest = Rect::from_min_size(Pos2::ZERO, vec2(PHI, 1.0));
    let mut zug = Vec::with_capacity(BOEGEN * JE_BOGEN + 1);
    for bogen in 0..BOEGEN {
        // Links, oben, rechts und unten geht reihum ein Quadrat ab, darin liegt ein Viertelkreis
        let s = rest.size().min_elem();
        let mitte = match bogen % 4 {
            0 => {
                rest.min.x += s;
                pos2(rest.min.x, rest.min.y + s)
            }
            1 => {
                rest.min.y += s;
                rest.min
            }
            2 => {
                rest.max.x -= s;
                pos2(rest.max.x, rest.min.y)
            }
            _ => {
                rest.max.y -= s;
                rest.max
            }
        };
        let beginn = 180.0 + 90.0 * bogen as f32;
        let ab = usize::from(bogen > 0);
        zug.extend((ab..=JE_BOGEN).map(|k| {
            let winkel = (beginn + 90.0 * k as f32 / JE_BOGEN as f32).to_radians();
            mitte + s * Vec2::angled(winkel)
        }));
    }
    let quer = groesse.x >= groesse.y;
    let anteil = |p: Pos2| {
        let lang = p.x / PHI;
        if quer {
            pos2(lang, p.y)
        } else {
            pos2(p.y, lang)
        }
    };
    vec![zug.into_iter().map(anteil).collect()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUER: Vec2 = vec2(640.0, 400.0);

    #[test]
    fn alles_bleibt_im_ausschnitt() {
        for groesse in [QUER, QUER.yx(), vec2(500.0, 500.0), vec2(1000.0, 100.0)] {
            for zuege in [diagonale(groesse), dreieck(groesse), spirale(groesse)] {
                for p in zuege.into_iter().flatten() {
                    for lage in 0..4 {
                        let p = gespiegelt(p, lage);
                        let da = -1e-4..=1.0 + 1e-4;
                        assert!(da.contains(&p.x) && da.contains(&p.y), "{groesse}: {p}");
                    }
                }
            }
        }
    }

    #[test]
    fn diagonalen_liegen_in_45_grad_und_lote_senkrecht() {
        for zug in diagonale(QUER) {
            let weg = (zug[1] - zug[0]) * QUER;
            assert!((weg.x.abs() - weg.y.abs()).abs() < 0.01, "{weg}");
        }
        let zuege = dreieck(QUER);
        let richtung = |zug: &Zug| (zug[1] - zug[0]) * QUER;
        let lang = richtung(&zuege[0]).normalized();
        for lot in &zuege[1..] {
            assert!(lang.dot(richtung(lot).normalized()).abs() < 1e-3);
        }
    }

    #[test]
    fn spirale_beginnt_in_der_ecke_und_hat_keinen_sprung() {
        let zug = &spirale(QUER)[0];
        assert!(zug[0].distance(pos2(0.0, 1.0)) < 1e-4, "{}", zug[0]);
        let schritte = zug.windows(2).map(|p| p[0].distance(p[1]));
        assert!(schritte.fold(0.0, f32::max) < 0.12);
        // Der erste Bogen endet am Goldenen Schnitt, die Spitze liegt daneben
        assert!(zug[16].distance(pos2(1.0 / PHI, 0.0)) < 1e-4, "{}", zug[16]);
        let ende = *zug.last().unwrap();
        assert!(ende.distance(pos2(0.7236, 0.7236)) < 0.01, "{ende}");
    }

    #[test]
    fn vier_lagen_sind_verschieden() {
        let ecken = [0, 1, 2, 3].map(|lage| gespiegelt(pos2(0.0, 1.0), lage));
        assert_eq!(
            ecken,
            [(0., 1.), (1., 1.), (0., 0.), (1., 0.)].map(Pos2::from)
        );
    }
}
