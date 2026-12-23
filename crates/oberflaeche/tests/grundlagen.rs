//! Zeichnet Farben, Schrift, Symbole und Kanten in hell und dunkel.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod grafik;

use egui::{Align2, Rect, pos2, vec2};
use egui_kittest::Harness;
use oberflaeche::{
    Aussehen,
    farben::{Akzent, Farben, Tiefe, flaeche},
    schrift::{GRUND, KARTE, KLEIN, NEBEN, Schnitt, TITEL, schrift},
    symbole::{Symbol, Zeilen, kreuz, symbol, zeilen},
};

fn aussehen(dunkel: bool) -> Aussehen {
    Aussehen {
        farben: Farben::neu(dunkel, Akzent::Gruen),
        ..Default::default()
    }
}

fn tafel(ui: &mut egui::Ui) {
    let f = Aussehen::von(ui.ctx()).farben;
    let maler = ui.painter();
    maler.rect_filled(ui.clip_rect(), 0.0, f.grund);

    for (i, (groesse, schnitt)) in [
        (TITEL, Schnitt::Halbfett),
        (KARTE, Schnitt::Halbfett),
        (GRUND, Schnitt::Normal),
        (GRUND, Schnitt::Mittel),
        (GRUND, Schnitt::Halbfett),
        (NEBEN, Schnitt::Normal),
        (KLEIN, Schnitt::Mittel),
    ]
    .into_iter()
    .enumerate()
    {
        maler.text(
            pos2(24.0, 34.0 + 30.0 * i as f32),
            Align2::LEFT_CENTER,
            "Größe 1711 × 8888 „Übergänge“ · ⌫ ↵",
            schrift(groesse, schnitt),
            f.text,
        );
    }

    for (i, tiefe) in [
        Tiefe::Flach,
        Tiefe::Kante,
        Tiefe::Schwebend,
        Tiefe::Kraeftig,
        Tiefe::Vertieft,
    ]
    .into_iter()
    .enumerate()
    {
        let lage = Rect::from_min_size(pos2(470.0, 20.0 + 44.0 * i as f32), vec2(120.0, 34.0));
        let fuellung = match tiefe {
            Tiefe::Kraeftig => f.akz,
            Tiefe::Schwebend => f.flaeche,
            _ => f.hoch,
        };
        flaeche(maler, lage, 12.0, fuellung, tiefe, &f);
    }

    for (i, zeichen) in Symbol::ALLE.into_iter().enumerate() {
        let mitte = pos2(
            34.0 + 34.0 * (i % 17) as f32,
            270.0 + 74.0 * (i / 17) as f32,
        );
        symbol(maler, mitte, 20.0, zeichen, false, 0.0, f.text);
        symbol(
            maler,
            mitte + vec2(0.0, 32.0),
            20.0,
            zeichen,
            true,
            0.0,
            f.akz,
        );
    }
    kreuz(maler, pos2(34.0, 500.0), 26.0, false, f.rot);
    kreuz(maler, pos2(68.0, 500.0), 26.0, true, f.rot);
    for (i, art) in [Zeilen::Links, Zeilen::Mitte, Zeilen::Rechts, Zeilen::Block]
        .into_iter()
        .enumerate()
    {
        zeilen(
            maler,
            pos2(136.0 + 34.0 * i as f32, 500.0),
            20.0,
            art,
            f.leise,
        );
    }
    let winkel = std::f32::consts::FRAC_PI_2;
    symbol(
        maler,
        pos2(306.0, 500.0),
        20.0,
        Symbol::Format,
        false,
        winkel,
        f.text,
    );
}

fn fenster(dunkel: bool) -> Harness<'static> {
    Harness::builder()
        .with_size([612.0, 524.0])
        .with_context_setup(move |ctx| oberflaeche::einrichten(ctx, aussehen(dunkel)))
        .renderer(grafik::rechner())
        .build_ui(tafel)
}

/// Jedes Symbol muss in beiden Schriften stehen, sonst bricht die Prüfung ab.
fn als_bild(dunkel: bool) {
    let mut fenster = fenster(dunkel);
    fenster.run();
    let bild = fenster.render().unwrap();
    let farben = aussehen(dunkel).farben;
    assert_eq!(bild.get_pixel(0, 0).0, farben.grund.to_array());
    // Die Mitte einer deckenden Fläche trägt genau die Farbe der Tafel
    assert_eq!(bild.get_pixel(530, 125).0, farben.flaeche.to_array());
    // Schriften glättet jede Grafikkarte etwas anders, verglichen wird nur auf Linux
    if cfg!(target_os = "linux") {
        fenster.snapshot(if dunkel {
            "grundlagen-dunkel"
        } else {
            "grundlagen-hell"
        });
    }
}

#[test]
fn hell_als_bild() {
    als_bild(false);
}

#[test]
fn dunkel_als_bild() {
    als_bild(true);
}

/// Breiten aus der Referenz: Knopf minus Rand, Symbol und Abstand.
#[test]
fn text_laeuft_so_breit_wie_in_der_vorlage() {
    let fenster = fenster(false);
    for (text, schnitt, soll) in [
        ("Aussuchen", Schnitt::Halbfett, 76.3),
        ("Ordner", Schnitt::Mittel, 46.6),
        ("Ansehen", Schnitt::Mittel, 59.2),
    ] {
        let breite = fenster.ctx.fonts_mut(|s| {
            s.layout_no_wrap(text.into(), schrift(GRUND, schnitt), egui::Color32::BLACK)
                .size()
                .x
        });
        assert!((breite - soll).abs() < 0.5, "{text}: {breite} statt {soll}");
    }
}

#[test]
fn ziffern_sind_gleich_breit() {
    let fenster = fenster(false);
    for schnitt in [Schnitt::Normal, Schnitt::Mittel, Schnitt::Halbfett] {
        let breiten: Vec<f32> = ('0'..='9')
            .map(|z| {
                fenster
                    .ctx
                    .fonts_mut(|s| s.glyph_width(&schrift(GRUND, schnitt), z))
            })
            .collect();
        assert!(breiten.iter().all(|b| *b == breiten[0]), "{breiten:?}");
    }
}
