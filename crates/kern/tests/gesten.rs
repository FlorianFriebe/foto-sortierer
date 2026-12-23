//! Jede Zeile der Gestentabelle im Design, knapp unter und knapp über der Grenze.
#![allow(clippy::unwrap_used)]

use kern::auswahl::Entscheidung::{Ja, Nein};
use kern::einstellungen::{Doppeltippen, Wischweg};
use kern::gesten::{Bereich, Eingabe, Geste, Gesten, PUNKTE_JE_ZEILE, Umfeld};

struct Test {
    g: Gesten,
    u: Umfeld,
    ms: f64,
    aus: Vec<Geste>,
}

impl Test {
    fn neu() -> Self {
        Self {
            g: Gesten::default(),
            u: Umfeld {
                zuschnitt_offen: false,
                zoom: 1.0,
                ganz: false,
                foto: [100.0, 100.0, 900.0, 600.0],
                ausschnitt: [100.0, 150.0, 900.0, 500.0],
                wischweg: Wischweg::Normal,
                doppeltippen: Doppeltippen::Zuschnitt,
            },
            ms: 0.0,
            aus: Vec::new(),
        }
    }

    fn zuschnitt() -> Self {
        let mut t = Self::neu();
        t.u.zuschnitt_offen = true;
        t
    }

    /// Verarbeitet ein Ereignis `pause` ms nach dem vorigen und führt die Gesten aus.
    fn los(&mut self, pause: f64, e: Eingabe) -> Vec<Geste> {
        self.ms += pause;
        let neu = self.g.eingabe(e, self.ms, &self.u);
        for geste in &neu {
            match geste {
                Geste::ZuschnittOeffnen => self.u.zuschnitt_offen = true,
                Geste::ZuschnittSchliessen => self.u.zuschnitt_offen = false,
                Geste::ZoomAuf(z) => self.u.zoom = *z,
                Geste::ZoomMal(f) => self.u.zoom = (self.u.zoom * f).clamp(1.0, 8.0),
                _ => {}
            }
        }
        self.aus.extend(&neu);
        neu
    }

    fn ab(&mut self, pause: f64, x: f32, y: f32) -> Vec<Geste> {
        self.los(
            pause,
            Eingabe::Ab {
                finger: 1,
                ort: [x, y],
                ecke: false,
            },
        )
    }

    fn nach(&mut self, pause: f64, x: f32, y: f32) -> Vec<Geste> {
        self.los(
            pause,
            Eingabe::Bewegt {
                finger: 1,
                ort: [x, y],
            },
        )
    }

    fn auf(&mut self, pause: f64) -> Vec<Geste> {
        self.los(pause, Eingabe::Auf { finger: 1 })
    }

    fn rad(&mut self, pause: f64, x: f32, y: f32) -> Vec<Geste> {
        self.rad_in(pause, x, y, false, Bereich::Foto)
    }

    fn rad_in(&mut self, pause: f64, x: f32, y: f32, strg: bool, bereich: Bereich) -> Vec<Geste> {
        self.los(
            pause,
            Eingabe::Rad {
                um: [x, y],
                strg,
                bereich,
            },
        )
    }

    fn entschieden(&self) -> Vec<Geste> {
        let mut aus = self.aus.clone();
        aus.retain(|g| matches!(g, Geste::Entscheiden(_)));
        aus
    }

    /// Zieht das Foto in `dauer` ms um `weg`.
    fn ziehen(weg: f32, dauer: f64, wischweg: Wischweg) -> Geste {
        let mut t = Self::neu();
        t.u.wischweg = wischweg;
        t.ab(0.0, 500.0, 400.0);
        t.nach(dauer / 2.0, 500.0 + weg / 2.0, 400.0);
        t.nach(dauer / 2.0, 500.0 + weg, 402.0);
        t.auf(0.0)[0]
    }
}

#[test]
fn ziehen_entscheidet_ab_110_punkten() {
    let n = Wischweg::Normal;
    assert_eq!(Test::ziehen(109.0, 1000.0, n), Geste::Zurueck);
    assert_eq!(Test::ziehen(111.0, 1000.0, n), Geste::Entscheiden(Ja));
    assert_eq!(Test::ziehen(-109.0, 1000.0, n), Geste::Zurueck);
    assert_eq!(Test::ziehen(-111.0, 1000.0, n), Geste::Entscheiden(Nein));
}

#[test]
fn schwung_entscheidet_ab_45_punkten_bei_tempo() {
    let n = Wischweg::Normal;
    assert_eq!(Test::ziehen(46.0, 60.0, n), Geste::Entscheiden(Ja));
    assert_eq!(Test::ziehen(-46.0, 60.0, n), Geste::Entscheiden(Nein));
    assert_eq!(Test::ziehen(44.0, 30.0, n), Geste::Zurueck);
    // 0,7 Punkte je ms
    assert_eq!(Test::ziehen(70.0, 101.0, n), Geste::Zurueck);
    assert_eq!(Test::ziehen(70.0, 99.0, n), Geste::Entscheiden(Ja));
}

#[test]
fn wischweg_ist_einstellbar() {
    for (weg, k) in [
        (Wischweg::Leicht, 0.6),
        (Wischweg::Normal, 1.0),
        (Wischweg::Fest, 1.5),
    ] {
        assert_eq!(Test::ziehen(108.0 * k, 2000.0, weg), Geste::Zurueck);
        assert_eq!(Test::ziehen(112.0 * k, 2000.0, weg), Geste::Entscheiden(Ja));
        let rad = |summe: f32| {
            let mut t = Test::neu();
            t.u.wischweg = weg;
            for _ in 0..10 {
                t.rad(16.0, summe / 10.0, 0.0);
            }
            t.entschieden().len()
        };
        assert_eq!((rad(188.0 * k), rad(192.0 * k)), (0, 1), "{weg:?}");
    }
}

#[test]
fn foto_folgt_dem_zeiger() {
    let mut t = Test::neu();
    t.ab(0.0, 500.0, 400.0);
    assert_eq!(t.nach(10.0, 504.0, 400.0), []);
    assert_eq!(t.nach(10.0, 480.0, 430.0), [Geste::Halten(-20.0)]);
    assert_eq!(
        t.los(10.0, Eingabe::Abgebrochen { finger: 1 }),
        [Geste::Zurueck]
    );
    assert_eq!(t.nach(10.0, 0.0, 0.0), [], "der Zug ist vorbei");
}

#[test]
fn zwei_finger_seitlich_entscheiden_ab_190_punkten() {
    let mut t = Test::neu();
    for _ in 0..9 {
        t.rad(16.0, 21.0, 2.0);
    }
    assert_eq!(t.aus.last(), Some(&Geste::Halten(189.0)));
    assert_eq!(
        t.rad(16.0, 2.0, 0.0),
        [Geste::Halten(191.0), Geste::Entscheiden(Ja)]
    );
    // auch im Zuschnitt, hier nach links
    let mut t = Test::zuschnitt();
    for _ in 0..10 {
        t.rad(16.0, -20.0, 0.0);
    }
    assert_eq!(t.entschieden(), [Geste::Entscheiden(Nein)]);
}

#[test]
fn losgelassenes_foto_gleitet_nach_130_ms_zurueck() {
    let mut t = Test::neu();
    t.rad(16.0, 100.0, 0.0);
    assert_eq!(t.g.wecken(), Some(16.0 + 130.0));
    assert_eq!(t.los(129.0, Eingabe::Zeit), []);
    assert_eq!(t.los(1.0, Eingabe::Zeit), [Geste::Zurueck]);
    assert_eq!(t.g.wecken(), None);
    // danach zählt der Weg von vorn
    t.rad(16.0, 100.0, 0.0);
    assert_eq!(t.aus.last(), Some(&Geste::Halten(100.0)));
}

/// Schwung, wie ihn ein Touchpad meldet: schnell ansteigend, dann langer Nachlauf.
fn schwung(t: &mut Test, richtung: f32, spitze: f32) {
    for n in 1..=5 {
        t.rad(8.0, richtung * spitze * n as f32 / 5.0, 0.5);
    }
    let mut x = spitze;
    while x > 0.4 {
        x *= 0.95;
        t.rad(8.0, richtung * x, 0.0);
    }
}

#[test]
fn langer_schwung_mit_nachlauf_entscheidet_genau_ein_foto() {
    for spitze in [30.0, 60.0, 120.0, 240.0] {
        let mut t = Test::neu();
        schwung(&mut t, 1.0, spitze);
        assert_eq!(t.entschieden(), [Geste::Entscheiden(Ja)], "Spitze {spitze}");
    }
}

#[test]
fn neu_angesetzt_entscheidet_auch_im_nachlauf() {
    // gleiche Richtung: nach dem Abklingen kräftig neu
    let mut t = Test::neu();
    schwung(&mut t, 1.0, 60.0);
    schwung(&mut t, 1.0, 60.0);
    assert_eq!(t.entschieden().len(), 2);
    // Gegenrichtung mitten im Nachlauf
    let mut t = Test::neu();
    for x in [50.0, 60.0, 60.0, 60.0, 50.0, 40.0, 30.0] {
        t.rad(8.0, x, 0.0);
    }
    for _ in 0..5 {
        t.rad(8.0, -50.0, 0.0);
    }
    assert_eq!(
        t.entschieden(),
        [Geste::Entscheiden(Ja), Geste::Entscheiden(Nein)]
    );
    // nach einer Pause sowieso
    let mut t = Test::neu();
    for _ in 0..2 {
        for _ in 0..10 {
            t.rad(8.0, 20.0, 0.0);
        }
        t.los(110.0, Eingabe::Zeit);
    }
    assert_eq!(t.entschieden().len(), 2);
}

#[test]
fn mausrad_zoomt_nur_im_zuschnitt() {
    let mut t = Test::neu();
    assert_eq!(t.rad(16.0, 0.0, 50.0), []);
    let mut t = Test::zuschnitt();
    let mut faktor = |y| match t.rad(16.0, 0.0, y)[..] {
        [Geste::ZoomMal(f)] => f,
        _ => panic!(),
    };
    assert!((faktor(50.0) - 0.2f32.exp()).abs() < 1e-5);
    // eine ganze Raste ist mehr als 60 und wird begrenzt
    assert!((faktor(-100.0) - (-0.24f32).exp()).abs() < 1e-5);
}

#[test]
fn spreizen_oeffnet_den_zuschnitt_und_zoomt() {
    let mut t = Test::neu();
    assert_eq!(
        t.rad_in(16.0, 0.0, 10.0, true, Bereich::Foto),
        [Geste::ZuschnittOeffnen, Geste::ZoomMal((0.015f32).exp())]
    );
    assert_eq!(
        t.rad_in(16.0, 0.0, 10.0, true, Bereich::Foto),
        [Geste::ZoomMal((0.015f32).exp())]
    );
    // zwei Finger auf einem Touchbildschirm
    let mut t = Test::neu();
    t.ab(0.0, 400.0, 400.0);
    let zweiter = |x| Eingabe::Bewegt {
        finger: 2,
        ort: [x, 400.0],
    };
    let ab = Eingabe::Ab {
        finger: 2,
        ort: [500.0, 400.0],
        ecke: false,
    };
    assert_eq!(t.los(20.0, ab), [Geste::Zurueck, Geste::ZuschnittOeffnen]);
    assert_eq!(t.los(20.0, zweiter(650.0)), [Geste::ZoomAuf(2.5)]);
    assert_eq!(t.los(20.0, zweiter(9000.0)), [Geste::ZoomAuf(8.0)]);
    // ein Finger bleibt liegen: kein Sprung, kein Tippen
    assert_eq!(t.los(20.0, Eingabe::Auf { finger: 2 }), [Geste::Greifen]);
    assert_eq!(t.nach(20.0, 404.0, 400.0), [Geste::Schieben([4.0, 0.0])]);
    assert_eq!(t.auf(20.0), []);
    assert!(t.u.zuschnitt_offen);
}

#[test]
fn doppeltippen_oeffnet_und_schliesst_in_400_ms() {
    let tippen = |t: &mut Test, pause: f64| {
        let mut aus = t.ab(pause, 500.0, 400.0);
        aus.extend(t.auf(50.0));
        aus
    };
    let mut t = Test::neu();
    tippen(&mut t, 0.0);
    assert_eq!(tippen(&mut t, 401.0), [Geste::Zurueck], "zu langsam");
    let auf = tippen(&mut t, 399.0);
    assert_eq!(auf, [Geste::ZuschnittOeffnen, Geste::Greifen]);
    // das Loslassen danach schließt nicht gleich wieder
    assert!(t.u.zuschnitt_offen);
    tippen(&mut t, 1000.0);
    tippen(&mut t, 100.0);
    assert!(!t.u.zuschnitt_offen);

    let mut t = Test::neu();
    t.u.doppeltippen = Doppeltippen::Vollansicht;
    tippen(&mut t, 0.0);
    assert_eq!(tippen(&mut t, 100.0), [Geste::VollansichtUmschalten]);
}

#[test]
fn doppeltippen_und_halten_greift_den_ausschnitt() {
    let mut t = Test::neu();
    t.ab(0.0, 500.0, 400.0);
    t.auf(40.0);
    t.ab(100.0, 500.0, 400.0);
    assert_eq!(t.nach(10.0, 503.0, 400.0), []);
    assert_eq!(
        t.nach(10.0, 520.0, 400.0),
        [Geste::ZoomAuf(1.25), Geste::Schieben([20.0, 0.0])]
    );
    assert_eq!(t.nach(10.0, 530.0, 390.0), [Geste::Schieben([30.0, -10.0])]);
    assert_eq!(t.auf(10.0), []);
    assert_eq!(t.entschieden(), []);
}

#[test]
fn aussen_an_der_ecke_aendert_doppeltippen_die_groesse() {
    let halten = |x: f32, y: f32| {
        let mut t = Test::neu();
        t.ab(0.0, x, y);
        t.auf(40.0);
        t.ab(100.0, x, y);
        // halber Weg zur Mitte (550, 400)
        t.nach(10.0, (x + 550.0) / 2.0, (y + 400.0) / 2.0);
        *t.aus.last().unwrap()
    };
    // Grenze: 30 % aus der Mitte, waagerecht 270, senkrecht 180
    let Geste::ZoomAuf(zoom) = halten(821.0, 581.0) else {
        panic!("Ecke nicht erkannt");
    };
    assert!((zoom - 2.0).abs() < 1e-4);
    assert!(matches!(halten(819.0, 581.0), Geste::Schieben(_)));
    assert!(matches!(halten(821.0, 579.0), Geste::Schieben(_)));
}

#[test]
fn griffecke_vergroessert_um_die_mitte_des_ausschnitts() {
    let mut t = Test::zuschnitt();
    t.u.zoom = 2.0;
    let ab = Eingabe::Ab {
        finger: 1,
        ort: [1000.0, 650.0],
        ecke: true,
    };
    t.los(0.0, ab);
    // Mitte des Ausschnitts ist (550, 400), doppelt so weit weg halbiert den Zoom
    let Geste::ZoomAuf(zoom) = t.nach(10.0, 1450.0, 900.0)[0] else {
        panic!();
    };
    assert!((zoom - 1.0).abs() < 1e-5);
}

#[test]
fn vorschauleiste_entscheidet_nie() {
    let mut t = Test::neu();
    assert_eq!(
        t.rad_in(0.0, 50.0, 0.0, false, Bereich::Vorschauleiste),
        [Geste::LeisteRollen(50.0)]
    );
    // Der Zeiger rutscht aufs Foto, die Geste bleibt in der Leiste
    for _ in 0..50 {
        t.rad(179.0, 60.0, 0.0);
    }
    assert_eq!(t.entschieden(), []);
    // nach 180 ms Pause beginnt eine neue
    t.rad(180.0, 60.0, 0.0);
    assert_eq!(t.aus.last(), Some(&Geste::Halten(60.0)));
    // und umgekehrt: am Foto begonnen, über Leisten weitergewischt
    let mut t = Test::neu();
    t.rad(0.0, 10.0, 0.0);
    for _ in 0..10 {
        t.rad_in(8.0, 20.0, 0.0, false, Bereich::Sonst);
    }
    assert_eq!(t.entschieden(), [Geste::Entscheiden(Ja)]);
}

#[test]
fn leichtes_schraeg_wischen_bleibt_in_seiner_richtung() {
    let mut t = Test::zuschnitt();
    // begonnen seitlich, zwischendurch mehr nach unten: es wird nicht gezoomt
    for (x, y) in [(30.0, 5.0), (20.0, 25.0), (30.0, 10.0)] {
        t.rad(16.0, x, y);
    }
    assert!(t.aus.iter().all(|g| matches!(g, Geste::Halten(_))));
    // begonnen nach unten: es wird nichts entschieden
    let mut t = Test::zuschnitt();
    t.rad(16.0, 2.0, 20.0);
    for _ in 0..20 {
        t.rad(16.0, 40.0, 5.0);
    }
    assert_eq!(t.entschieden(), []);
}

#[test]
fn unsinnige_eingaben_schaden_nicht() {
    let mut t = Test::neu();
    assert_eq!(t.rad(0.0, f32::NAN, 1.0), []);
    assert_eq!(t.auf(0.0), []);
    t.u.foto = [0.0; 4];
    t.ab(0.0, 0.0, 0.0);
    t.auf(0.0);
    t.ab(1.0, 0.0, 0.0);
    t.nach(0.0, 100.0, 0.0);
    for geste in &t.aus {
        if let Geste::ZoomAuf(z) = geste {
            assert!(z.is_finite());
        }
    }
}

/// Spielt einen Schritt der Aufzeichnung ab und gibt den Test danach zurück.
fn abspielen(schritt: &str) -> Test {
    let text = include_str!("../../../tests/gesten/touchpad-1.txt");
    let mut t = if schritt == "3" {
        Test::zuschnitt()
    } else {
        Test::neu()
    };
    t.u.foto = [160.0, 150.0, 960.0, 570.0];
    let foto = t.u.foto;
    let auf_foto =
        |ort: [f32; 2]| (0..2).all(|a| ort[a] >= foto[a] && ort[a] <= foto[a] + foto[a + 2]);
    let mut dran = false;
    for zeile in text.lines().filter(|z| !z.starts_with('#')) {
        let teile: Vec<_> = zeile.split(' ').collect();
        let zahl = |nr: usize| teile[nr].parse::<f32>().unwrap();
        let ms: f64 = teile[0].parse().unwrap();
        if teile[1] == "schritt" {
            dran = teile[2] == schritt;
            t.ms = if dran { ms } else { t.ms };
            continue;
        }
        if !dran {
            continue;
        }
        let finger = 0;
        let eingabe = match teile[1] {
            "rad" => Eingabe::Rad {
                um: [zahl(2), zahl(3)].map(|v| v / 120.0 * PUNKTE_JE_ZEILE),
                strg: teile[4] == "1",
                bereich: Bereich::Foto,
            },
            "ab" if auf_foto([zahl(2), zahl(3)]) => Eingabe::Ab {
                finger,
                ort: [zahl(2), zahl(3)],
                ecke: false,
            },
            "ab" => continue,
            "nach" => Eingabe::Bewegt {
                finger,
                ort: [zahl(2), zahl(3)],
            },
            _ => Eingabe::Auf { finger },
        };
        // wie im Programm: erst die fällige Zeit, dann das Ereignis
        while let Some(wann) = t.g.wecken().filter(|w| *w < ms) {
            t.los(wann - t.ms, Eingabe::Zeit);
        }
        t.los(ms - t.ms, eingabe);
    }
    t
}

#[test]
fn aufgezeichnetes_wischen_entscheidet_je_schwung_ein_foto() {
    let (ja, nein) = (Geste::Entscheiden(Ja), Geste::Entscheiden(Nein));
    assert_eq!(abspielen("1").entschieden(), [nein, ja, ja, ja, ja, ja, ja]);
    // drei Schwünge mit zwei Fingern, viermal mit gedrückter Taste gezogen
    assert_eq!(abspielen("2").entschieden(), [nein; 7]);
}

#[test]
fn aufgezeichnetes_spreizen_zoomt_massvoll() {
    let t = abspielen("4");
    // jede Bewegung für sich, in eine Richtung: weit gespreizt ist gut das Drei- bis Vierfache
    let mut weiten = vec![1.0f32];
    for geste in &t.aus {
        if let Geste::ZoomMal(f) = geste {
            let letzte = weiten.last_mut().unwrap();
            if (*letzte > 1.0) == (*f > 1.0) {
                *letzte *= f;
            } else {
                weiten.push(*f);
            }
        }
    }
    let weiteste = weiten.iter().copied().fold(1.0, f32::max);
    assert!((2.5..12.0).contains(&weiteste), "{weiten:?}");
}
