//! Zeichnet das Fenster ohne Bildschirm.

mod grafik;

use egui_kittest::{Harness, kittest::Queryable};
use kern::zustand::{Zeit, Zustand};
use oberflaeche::rahmen::Fenster;

#[test]
fn fenster_zeigt_den_namen_und_laesst_sich_als_bild_rechnen() {
    let uhr = chrono::NaiveDateTime::default();
    let zustand = Zustand::neu(Default::default(), Vec::new(), Zeit { ms: 0, uhr });
    let mut rahmen = Fenster::neu(false);
    let mut fenster = Harness::builder()
        .with_size([1280.0, 788.0])
        .with_context_setup(|ctx| oberflaeche::einrichten(ctx, Default::default()))
        .renderer(grafik::rechner())
        .build_ui(move |ui| {
            rahmen.zeichnen(ui, &zustand, &Default::default());
        });
    fenster.run();
    fenster.get_by_label(oberflaeche::NAME);

    let bild = fenster.render().unwrap();
    assert_eq!(bild.dimensions(), (1280, 788));
    let grund = bild.get_pixel(0, 0);
    assert!(
        bild.pixels().any(|p| p != grund),
        "das Bild ist einfarbig, es wurde nichts gezeichnet"
    );
}
