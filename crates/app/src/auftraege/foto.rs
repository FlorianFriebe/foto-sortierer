//! Bringt fertige Fotos auf die Grafikkarte, damit die Ansichten sie zeigen können.

use eframe::egui::{ColorImage, Context};
use kern::auswahl::FotoId;
use kern::zustand::Zustand;
use oberflaeche::bilder::{Bilder, Fassung};

use super::Werkzeug;
use crate::arbeiter::Arbeiter;

/// Die Bearbeitung dieses Fotos hat sich geändert.
pub fn vorschau(_foto: &FotoId, _w: &mut Werkzeug<'_>) {}

fn als_bild(breite: u32, hoehe: u32, rgb: &[u8]) -> ColorImage {
    ColorImage::from_rgb([breite as usize, hoehe as usize], rgb)
}

/// Einmal je Bild, vor dem Zeichnen: Neues hochladen, Überholtes freigeben.
pub fn nachfuehren(ctx: &Context, arbeiter: &Arbeiter, bilder: &mut Bilder) {
    let mut hochgeladen = false;
    for (foto, ergebnis) in arbeiter.fotos() {
        match ergebnis {
            Err(grund) => bilder.fehler_setzen(foto, grund.to_string()),
            Ok(_) if bilder.da(foto, Fassung::Original) => {}
            // Höchstens ein großes je Bild, damit nichts ruckelt
            Ok(_) if hochgeladen => ctx.request_repaint(),
            Ok(geladen) => {
                let b = &geladen.bild;
                let bild = als_bild(b.width(), b.height(), b.as_raw());
                bilder.setzen(ctx, foto, Fassung::Original, bild);
                hochgeladen = true;
            }
        }
    }
    bilder.aufraeumen(Fassung::Original, |f| arbeiter.foto(f).is_some());
}

/// Einmal je Bild, nach dem Zeichnen: Was zu sehen war, wird geladen oder gleich gezeigt.
pub fn vorschaubilder(ctx: &Context, z: &Zustand, arbeiter: &mut Arbeiter, bilder: &mut Bilder) {
    let gebraucht = bilder.gebraucht();
    let infos: Vec<_> = gebraucht.iter().filter_map(|f| z.foto(f)).collect();
    arbeiter.vorschaubilder_wuenschen(&infos);
    for foto in &gebraucht {
        if bilder.da(foto, Fassung::Klein) {
            continue;
        }
        match arbeiter.vorschaubild(foto) {
            Some(Ok(v)) => {
                bilder.setzen(
                    ctx,
                    foto,
                    Fassung::Klein,
                    als_bild(v.breite, v.hoehe, &v.rgb),
                );
                ctx.request_repaint();
            }
            Some(Err(grund)) => bilder.fehler_setzen(foto, grund.to_string()),
            None => {}
        }
    }
    bilder.aufraeumen(Fassung::Klein, |f| arbeiter.vorschaubild(f).is_some());
}
