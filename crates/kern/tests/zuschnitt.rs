//! Zuschnitt gegen den Prototyp, gegen den Vorgänger und mit zufälligen Eingaben.
#![allow(clippy::unwrap_used)]

use kern::auswahl::{Bearbeitung, Lage, Rahmen};
use kern::zuschnitt::{begradigt, form_lesen, lage, neigung, zoom_an_ecke};
use serde_json::Value;

fn nah(a: f32, b: f32, grenze: f32) -> bool {
    (a - b).abs() <= grenze
}

#[test]
fn stimmt_mit_dem_prototyp_ueberein() {
    let faelle: Value = serde_json::from_str(include_str!("zuschnitt_prototyp.json")).unwrap();
    let faelle = faelle.as_array().unwrap();
    assert_eq!(faelle.len(), 40);
    let z = |v: &Value| v.as_f64().unwrap() as f32;
    for fall in faelle {
        let (foto, rahmen, ein, aus) = (&fall["foto"], &fall["rahmen"], &fall["ein"], &fall["aus"]);
        let b = Bearbeitung {
            drehung: ein["rot"].as_i64().unwrap().rem_euclid(4) as u8,
            begradigen: z(&ein["fein"]),
            lage: match ein["art"].as_str().unwrap() {
                "Quer" => Lage::Quer,
                "Hochkant" => Lage::Hochkant,
                _ => Lage::Ganz,
            },
            form: ein["form"].as_array().map(|f| [z(&f[0]), z(&f[1])]),
            zoom: z(&ein["z"]),
            mitte: [z(&ein["px"]), z(&ein["py"])],
            ..Bearbeitung::default()
        };
        let rahmen = Rahmen::neu("", z(&rahmen[0]) as u32, z(&rahmen[1]) as u32);
        let l = lage((z(&foto[0]) as u32, z(&foto[1]) as u32), &b, &rahmen);
        for (name, hier) in [
            ("a", l.foto),
            ("ca", l.verhaeltnis),
            ("cw", l.breite),
            ("ch", l.hoehe),
            ("x", l.x),
            ("y", l.y),
            ("s", l.vergroesserung),
        ] {
            assert!(nah(hier, z(&aus[name]), 0.001), "{name} = {hier} in {fall}");
        }
        assert_eq!(l.ganz, aus["ganz"].as_bool().unwrap());
    }
}

/// Kleiner Zufall mit fester Folge.
struct Zufall(u64);

impl Zufall {
    fn zwischen(&mut self, von: f32, bis: f32) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        von + (self.0 % 100_001) as f32 / 100_000.0 * (bis - von)
    }
}

#[test]
fn ausschnitt_liegt_immer_im_foto_und_hat_das_verlangte_verhaeltnis() {
    let mut zufall = Zufall(4711);
    for _ in 0..20_000 {
        let mut n = |von, bis| zufall.zwischen(von, bis);
        let foto = (n(1.0, 8000.0) as u32, n(1.0, 8000.0) as u32);
        // Panoramen über 20 : 1 gibt es nicht als Foto
        if foto.0.max(foto.1) > 20 * foto.0.min(foto.1) {
            continue;
        }
        let form = [n(1.0, 10.0), n(1.0, 10.0)];
        let b = Bearbeitung {
            drehung: n(0.0, 3.99) as u8,
            begradigen: n(-45.0, 45.0),
            lage: if n(0.0, 1.0) < 0.5 {
                Lage::Quer
            } else {
                Lage::Hochkant
            },
            form: (n(0.0, 1.0) < 0.5).then_some(form),
            zoom: n(1.0, 8.0),
            mitte: [n(0.0, 1.0), n(0.0, 1.0)],
            ..Bearbeitung::default()
        };
        let rahmen = Rahmen::neu("", n(100.0, 4000.0) as u32, n(100.0, 4000.0) as u32);
        let l = lage(foto, &b, &rahmen);

        let [fb, fh] = b
            .form
            .unwrap_or([rahmen.breite as f32, rahmen.hoehe as f32]);
        let quer = fb.max(fh) / fb.min(fh);
        let soll = if b.lage == Lage::Quer {
            quer
        } else {
            1.0 / quer
        };
        // in echten Pixeln nachgemessen, an den Seiten des gedrehten Rechtecks
        let punkt = |p: [f32; 2]| [p[0] * foto.0 as f32, p[1] * foto.1 as f32];
        let ecken = l.ecken();
        let [lo, ro, _, lu] = ecken.map(punkt);
        let seite = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
        let ist = seite(lo, ro) / seite(lo, lu);
        // die kleinste Seite auf Bruchteile eines Pixels: Rechenungenauigkeit, kein Fehler
        if seite(lo, ro).min(seite(lo, lu)) > 1.0 {
            assert!(
                nah(ist / soll, 1.0, 0.001),
                "{ist} statt {soll}: {foto:?} {b:?}"
            );
        }
        for [x, y] in ecken {
            let gut = -1e-4..=1.0001;
            assert!(
                gut.contains(&x) && gut.contains(&y),
                "Ecke {x} {y} außerhalb: {foto:?} {b:?}"
            );
        }
        // hin und zurück
        let p = [0.3, 0.8];
        let q = l.aus_foto(l.ins_foto(p));
        assert!(nah(p[0], q[0], 0.01) && nah(p[1], q[1], 0.01), "{q:?}");
    }
}

#[test]
fn drehen_geht_nach_rechts() {
    let rahmen = Rahmen::neu("", 1500, 1000);
    let mut b = Bearbeitung {
        drehung: 1,
        lage: Lage::Hochkant,
        ..Bearbeitung::default()
    };
    // nach einer Vierteldrehung ist links oben, was vorher links unten war
    let l = lage((3000, 2000), &b, &rahmen);
    let [x, y] = l.ins_foto([0.0, 0.0]);
    assert!(nah(x, 0.0, 1e-5) && nah(y, 1.0, 1e-5), "{x} {y}");
    // leicht nach rechts gedreht: rechts neben der Mitte liegt, was im Foto höher ist
    b.drehung = 0;
    b.lage = Lage::Quer;
    b.begradigen = 10.0;
    let [_, y] = lage((3000, 2000), &b, &rahmen).ins_foto([1.0, 0.5]);
    assert!(y < 0.5, "{y}");
}

#[test]
fn ganz_laesst_rand_und_schneidet_nichts_ab() {
    let b = Bearbeitung {
        lage: Lage::Ganz,
        ..Bearbeitung::default()
    };
    let l = lage((2000, 3000), &b, &Rahmen::default());
    assert_eq!((l.x, l.y, l.breite, l.hoehe), (0.0, 0.0, 1.0, 1.0));
    let [x, y, breite, hoehe] = l.foto_im_bild();
    assert_eq!((y, hoehe), (0.0, 1.0));
    assert!(nah(breite, 0.375, 1e-5) && nah(x, 0.3125, 1e-5));
}

#[test]
fn verschieben_rastet_in_der_mitte_ein_und_bleibt_im_foto() {
    let b = Bearbeitung {
        zoom: 2.0,
        ..Bearbeitung::default()
    };
    let l = lage((1600, 900), &b, &Rahmen::default());
    // halbe Breite ist frei
    assert_eq!(l.verschoben([0.4, 0.4], [0.05, 0.0]), [0.5, 0.4]);
    assert_eq!(l.verschoben([0.4, 0.0], [0.044, 9.0]), [0.5, 1.0]);
    let [x, _] = l.verschoben([0.4, 0.4], [0.03, 0.0]);
    assert!(nah(x, 0.46, 1e-5));
    // was nicht frei ist, bewegt sich nicht
    let ohne = lage((1600, 900), &Bearbeitung::default(), &Rahmen::default());
    assert_eq!(ohne.verschoben([0.3, 0.7], [0.2, 0.2]), [0.3, 0.7]);
}

#[test]
fn schritt_mit_der_taste_haelt_in_der_mitte_und_bleibt_im_foto() {
    let b = Bearbeitung {
        zoom: 2.0,
        ..Bearbeitung::default()
    };
    let l = lage((1600, 900), &b, &Rahmen::default());
    let [x, y] = l.schritt([0.5, 0.5], [0.005, 0.0]);
    assert!(nah(x, 0.51, 1e-5) && y == 0.5, "rastet nicht zurück");
    assert_eq!(l.schritt([0.48, 0.52], [0.05, -0.05]), [0.5, 0.5]);
    assert_eq!(l.schritt([0.9, 0.1], [0.2, -0.2]), [1.0, 0.0]);
    let ohne = lage((1600, 900), &Bearbeitung::default(), &Rahmen::default());
    assert_eq!(ohne.schritt([0.3, 0.7], [0.2, 0.2]), [0.3, 0.7]);
}

#[test]
fn gezoomt_ist_derselbe_ausschnitt_wie_neu_gerechnet() {
    let mit = |zoom, art| {
        let b = Bearbeitung {
            zoom,
            lage: art,
            ..Bearbeitung::default()
        };
        lage((3000, 2000), &b, &Rahmen::default())
    };
    let (ist, soll) = (mit(2.0, Lage::Quer).gezoomt(1.5), mit(3.0, Lage::Quer));
    assert!(nah(ist.breite, soll.breite, 1e-6) && nah(ist.hoehe, soll.hoehe, 1e-6));
    assert_eq!(mit(1.0, Lage::Ganz).gezoomt(2.0), mit(1.0, Lage::Ganz));
}

#[test]
fn mitte_auf_einen_punkt() {
    let b = Bearbeitung {
        zoom: 4.0,
        ..Bearbeitung::default()
    };
    let mut l = lage((1600, 900), &b, &Rahmen::default());
    let mitte = l.mitte_auf([0.3, 0.6]);
    l = lage((1600, 900), &Bearbeitung { mitte, ..b }, &Rahmen::default());
    assert!(nah(l.x + l.breite / 2.0, 0.3, 1e-5) && nah(l.y + l.hoehe / 2.0, 0.6, 1e-5));
    assert_eq!(l.mitte_auf([0.0, 1.0]), [0.0, 1.0]);
}

#[test]
fn neigung_faltet_auf_45_grad() {
    let g = |dx: f32, dy: f32| neigung([100.0, 100.0], [100.0 + dx, 100.0 + dy]);
    assert_eq!(g(23.0, 0.0), None);
    assert_eq!(g(24.0, 0.0), Some(0.0));
    assert!(nah(g(100.0, 10.0).unwrap(), 5.71, 0.01));
    // andersherum gezogen bleibt es dieselbe Linie
    assert!(nah(g(-100.0, -10.0).unwrap(), 5.71, 0.01));
    // Hauskante: fast senkrecht
    assert!(nah(g(10.0, -100.0).unwrap(), 5.71, 0.01));
    // die Linie liegt danach waagerecht
    assert_eq!(begradigt(0.0, 5.71), -5.7);
    assert_eq!(begradigt(-44.0, 5.0), -45.0);
}

#[test]
fn ecke_ziehen_zoomt() {
    assert_eq!(zoom_an_ecke(2.0, 100.0, 50.0), 4.0);
    assert_eq!(zoom_an_ecke(2.0, 100.0, 400.0), 1.0);
    assert_eq!(zoom_an_ecke(2.0, 100.0, 0.0), 8.0);
}

/// Aus dem Vorgänger: `crop_centered`.
#[test]
fn mittiger_ausschnitt_wie_im_vorgaenger() {
    let rahmen = Rahmen::neu("", 16, 9);
    let mut b = Bearbeitung::default();
    let l = lage((4000, 3000), &b, &rahmen);
    assert_eq!((l.x, l.breite), (0.0, 1.0));
    assert!(nah(l.hoehe * 3000.0, 2250.0, 0.01) && nah(l.y * 3000.0, 375.0, 0.01));
    b.mitte[1] = 0.0;
    assert_eq!(lage((4000, 3000), &b, &rahmen).y, 0.0);
}

/// Aus dem Vorgänger: `ratios`.
#[test]
fn formate_lesen_wie_im_vorgaenger() {
    let v = |t| form_lesen(t).map(|[b, h]| b / h);
    assert!(nah(v("16:9").unwrap(), 16.0 / 9.0, 1e-6));
    assert!(nah(v("1280 x 800").unwrap(), 1.6, 1e-6));
    assert!(nah(v("1280 × 800").unwrap(), 1.6, 1e-6));
    assert!(nah(v("1,5").unwrap(), 1.5, 1e-6));
    assert_eq!(v("abc"), None);
    assert_eq!(v("16:0"), None);
    assert_eq!(v("11:1"), None);
}

#[test]
fn unsinnige_werte_ergeben_trotzdem_einen_ausschnitt() {
    let b = Bearbeitung {
        drehung: 250,
        begradigen: f32::NAN,
        zoom: 0.0,
        mitte: [f32::INFINITY, -3.0],
        form: Some([0.0, 0.0]),
        ..Bearbeitung::default()
    };
    let l = lage((0, 0), &b, &Rahmen::neu("", 0, 0));
    assert!(l.breite > 0.0 && l.hoehe > 0.0 && l.vergroesserung >= 1.0);
    assert!(l.ecken().iter().flatten().all(|v| v.is_finite()));
}
