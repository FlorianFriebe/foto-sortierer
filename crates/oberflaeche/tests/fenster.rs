//! Zeichnet das Fenster ohne Bildschirm.

mod grafik;

use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn fenster_zeigt_den_namen_und_laesst_sich_als_bild_rechnen() {
    let mut fenster = Harness::builder()
        .with_size([1280.0, 788.0])
        .with_context_setup(|ctx| oberflaeche::einrichten(ctx, Default::default()))
        .renderer(grafik::rechner())
        .build_ui(oberflaeche::zeichnen);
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
