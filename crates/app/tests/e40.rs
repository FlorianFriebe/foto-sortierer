//! Einstellungen im ganzen Programm (E40): ändern, wirken sehen, neu starten, noch da. Eingestellt
//! wird nur mit der Tastatur, mit der Maus geht es in den Prüfungen der Oberfläche.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen
#![allow(clippy::disallowed_methods)] // ändert nur Dateien in einem Ordner, der danach verschwindet

mod programm;

use std::fs;

use eframe::egui::{Key, Modifiers, PointerButton, Vec2, vec2};
use kern::{
    einstellungen::{
        Akzent, Bedienung, DiaBilder, DiaReihenfolge, DiaUebergang, Diashow, Doppeltippen, Ecken,
        Einstellungen, Farbschein, JaWeg, NaechstesFoto, TextplatzFuer, Thema, Uebergaenge,
        Wischweg,
    },
    zustand::{Ansicht, Bereich, Werkzeug},
};
use oberflaeche::{Aussehen, farben::Farben, kennung};
use programm::{FOTO, Test};

const STRG: Modifiers = Modifiers::COMMAND;

trait E40 {
    fn seite(&mut self, bereich: Bereich);
    fn einst(&self) -> &Einstellungen;
    fn merkmal(&self, teil: &str) -> Option<kennung::Merkmal>;
    fn dahinter(&mut self) -> bool;
    fn gezogen(&mut self, um: Vec2);
    fn ohne_fehler(&self);
}

impl E40 for Test {
    /// Strg+Komma öffnet „Aussehen“, weiter geht es mit Tab.
    fn seite(&mut self, bereich: Bereich) {
        self.taste_mit(Key::Comma, STRG);
        assert_eq!(self.z().einstellungen_offen, Some(Bereich::Aussehen));
        if bereich == Bereich::Bedienung {
            self.tab("ek:bedien");
        }
        assert_eq!(self.z().einstellungen_offen, Some(bereich));
    }

    fn einst(&self) -> &Einstellungen {
        &self.z().einstellungen
    }

    fn merkmal(&self, teil: &str) -> Option<kennung::Merkmal> {
        let teile = kennung::aufgezeichnet(&self.h.ctx);
        teile.into_iter().find(|m| m.teil == teil)
    }

    /// Zieht das Foto ein Stück und sagt, ob dabei ein Farbschein zu sehen ist.
    fn dahinter(&mut self) -> bool {
        self.ziehen(FOTO, vec2(60.0, 0.0));
        let schein = self.merkmal("glow r").is_some();
        self.ziehen(FOTO + vec2(60.0, 0.0), vec2(-60.0, 0.0));
        self.knopf(FOTO, PointerButton::Primary, false);
        self.ruhen();
        schein
    }

    fn gezogen(&mut self, um: Vec2) {
        self.ziehen(FOTO, um);
        self.knopf(FOTO + um, PointerButton::Primary, false);
        self.ruhen();
    }

    fn ohne_fehler(&self) {
        let hinweise = &self.p().hinweise;
        let fehler = hinweise.iter().any(|h| format!("{h:?}").contains("Fehler"));
        assert!(!fehler, "{hinweise:?}");
    }
}

#[test]
fn aussehen_wirkt_und_uebersteht_den_neustart() {
    let mut t = Test::mit_messfotos("e40-aussehen");
    let originale = t.originale();
    assert!(t.dahinter(), "vorher gibt es den Schein");
    let karte = t.merkmal("karte").unwrap().lage;
    t.seite(Bereich::Aussehen);
    t.schuss_jetzt("vorher");
    for teil in [
        "sthema:Hell",
        "eakz:blau",
        "edkl",
        "eecken:Rund",
        "enah:Deutlicher",
        "eschein:Aus",
    ] {
        t.tab(teil);
    }
    t.schuss_jetzt("farben-und-foto");
    t.regler("schrift", Key::ArrowRight, 2);
    t.regler("bh", Key::ArrowRight, 10);
    for teil in ["ewort", "ekuerz", "sbew:Aus"] {
        t.tab(teil);
    }
    t.schuss_jetzt("leisten");
    t.taste(Key::Escape);
    let soll = t.einst().aussehen.clone();
    assert_eq!(
        (soll.thema, soll.akzent, soll.aussuchen_dunkel),
        (Thema::Hell, Akzent::Blau, true)
    );
    assert_eq!(
        (soll.ecken, soll.naechstes_foto, soll.farbschein),
        (Ecken::Rund, NaechstesFoto::Deutlicher, Farbschein::Aus)
    );
    assert_eq!((soll.schriftgroesse, soll.vorschau_hoehe), (120, 64.0));
    assert_eq!(
        (soll.namen, soll.tasten_zeigen, soll.uebergaenge),
        (false, false, Uebergaenge::Aus)
    );

    let wirkt = |t: &mut Test| {
        assert_eq!(t.einst().aussehen, soll);
        let da = Aussehen::von(&t.h.ctx);
        assert_eq!(da.farben, Farben::neu(true, Akzent::Blau));
        assert_eq!((da.tasten, da.takt.feder), (false, Uebergaenge::Aus));
        assert!((t.h.ctx.zoom_factor() - 1.2).abs() < 1e-3);
        let hier = t.merkmal("karte").unwrap();
        assert_eq!(hier.ecken, Some(28.0));
        assert!(hier.lage.height() < karte.height() - 15.0);
        assert!(!t.sichtbar("Zuschnitt"), "nur Symbole in der Leiste");
        assert!(!t.dahinter(), "ohne Farbschein");
    };
    wirkt(&mut t);
    t.schuss_jetzt("dahinter");
    t.neu_starten_mit(|| {});
    let hell = Aussehen::von(&t.h.ctx).farben;
    assert_eq!(
        hell,
        Farben::neu(false, Akzent::Blau),
        "Startseite ist hell"
    );
    t.bis("Ordner gelesen", |t| t.sichtbar("0 von 3 entschieden"));
    t.weitermachen("0 von 3 entschieden");
    t.geladen();
    wirkt(&mut t);

    // Schriftgröße geht auch ohne die Einstellungen
    t.taste_mit(Key::Num0, STRG);
    assert_eq!(t.h.ctx.zoom_factor(), 1.0);
    t.taste_mit(Key::Minus, STRG);
    assert_eq!(t.einst().aussehen.schriftgroesse, 90);
    // Leiste weg, Thema wieder wie Windows
    t.seite(Bereich::Aussehen);
    for teil in ["sthema:Windows", "bandzu"] {
        t.tab(teil);
    }
    t.taste(Key::Escape);
    assert!(t.merkmal("foto:0").is_none());
    t.neu_starten();
    assert!(t.merkmal("foto:0").is_none());
    let a = &t.einst().aussehen;
    assert_eq!(
        (a.schriftgroesse, a.thema, a.vorschauleiste),
        (90, Thema::Windows, false)
    );
    t.ohne_fehler();
    assert_eq!(t.originale(), originale);
}

#[test]
fn bedienung_wirkt_und_uebersteht_den_neustart() {
    let mut t = Test::mit_messfotos("e40-bedienung");
    let originale = t.originale();
    let vorschlag = |t: &Test| {
        let z = t.z();
        z.foto(z.aktuell().unwrap()).unwrap().vorschlag.clone()
    };
    assert!(vorschlag(&t).is_some());
    t.seite(Bereich::Bedienung);
    t.schuss_jetzt("vorher");
    for teil in [
        "sziel:Zur Auswahl",
        "ekraft:Fest",
        "ston",
        "edt:Vollansicht",
        "eoffen",
        "etgilt:Nur dieses",
        "egesicht",
        "eschlau",
    ] {
        t.tab(teil);
    }
    t.schuss_jetzt("geaendert");
    t.taste(Key::Escape);
    let soll = Bedienung {
        ja_weg: JaWeg::ZurAuswahl,
        wischweg: Wischweg::Fest,
        ton: true,
        doppeltippen: Doppeltippen::Vollansicht,
        zuschnitt_offen_lassen: false,
        textplatz_fuer: TextplatzFuer::NurDieses,
        schlauer_ausschnitt: false,
        gesichter_schuetzen: false,
        ..Bedienung::default()
    };
    for start in 1..=2 {
        assert_eq!(t.einst().bedienung, soll);
        t.geladen();
        assert_eq!(vorschlag(&t), None, "kein Vorschlag mehr");
        assert_eq!(t.bearbeitung().mitte, [0.5; 2]);
        // Doppelklick öffnet die Vollansicht
        t.klick_auf(FOTO);
        t.klick_auf(FOTO);
        t.ruhen();
        assert!(t.z().vollansicht && t.z().werkzeug.is_none());
        t.taste(Key::Escape);
        // Der Platz des Textes gilt nur für dieses Foto
        let platz = t.a().text.platz;
        t.taste(Key::T);
        t.klick("tp:1/0");
        t.taste(Key::Escape);
        assert_eq!(t.bearbeitung().textplatz, Some([1.0, 0.0]));
        assert_eq!(t.a().text.platz, platz);
        // Was sonst reicht, ist jetzt zu kurz
        let ja = t.ja();
        t.gezogen(vec2(140.0, 0.0));
        assert_eq!(t.ja(), ja, "Start {start}");
        // Der Zuschnitt geht mit dem Ja zu
        t.taste(Key::Z);
        assert_eq!(t.z().werkzeug, Some(Werkzeug::Zuschnitt));
        t.taste(Key::ArrowRight);
        assert_eq!((t.ja(), t.z().werkzeug), (ja + 1, None));
        t.geladen();
        if start == 1 {
            t.neu_starten();
        }
    }
    t.ohne_fehler();
    assert_eq!(t.originale(), originale);
}

#[test]
fn diashow_laeuft_wie_eingestellt_auch_nach_dem_neustart() {
    let mut t = Test::mit_messfotos("e40-diashow");
    t.seite(Bereich::Bedienung);
    t.regler("ddauer", Key::Home, 1);
    t.regler("ddauer", Key::ArrowRight, 1);
    for teil in [
        "dweg:Ohne",
        "dfolge:Zufall",
        "dbilder:Quer",
        "ddatum",
        "dvoll",
    ] {
        t.tab(teil);
    }
    t.schuss_jetzt("diashow");
    t.taste(Key::Escape);
    let soll = Diashow {
        dauer: 3.0,
        uebergang: DiaUebergang::Ohne,
        reihenfolge: DiaReihenfolge::Zufall,
        bilder: DiaBilder::Quer,
        datum: true,
        vollbild: false,
    };
    assert_eq!(t.einst().bedienung.diashow, soll);
    for _ in 0..2 {
        t.taste(Key::ArrowRight);
        t.geladen();
    }
    t.neu_starten();
    assert_eq!(t.einst().bedienung.diashow, soll);
    t.taste(Key::G);
    assert_eq!(t.z().ansicht, Ansicht::Ansehen);
    t.klick("dia");
    assert!(t.z().ansehen.diashow && !t.z().vollbild);
    assert_eq!(t.z().ansehen.reihe.len(), 2);
    t.bis("Datum", |t| t.merkmal("dia:datum").is_some());
    let erstes = t.z().ansehen.gross.clone();
    t.bis("nächstes Bild", |t| t.z().ansehen.gross != erstes);
    t.schuss_jetzt("laeuft");
    t.ohne_fehler();
}

/// Einstellungen von früher kennen vieles noch nicht. Es gilt dann die Vorgabe, der Rest bleibt.
#[test]
fn alte_einstellungen_laden_weiter() {
    let mut t = Test::mit_messfotos("e40-alt");
    t.seite(Bereich::Aussehen);
    t.tab("eakz:kupfer");
    t.tab("eecken:Gerade");
    t.tab("ek:bedien");
    t.tab("ekraft:Leicht");
    t.tab("ddatum");
    t.taste(Key::Escape);
    let datei = t.ordner.path().join("Programm").join("einstellungen.json");
    t.neu_starten_mit(|| {
        let mut json: serde_json::Value =
            serde_json::from_slice(&fs::read(&datei).unwrap()).unwrap();
        for (gruppe, felder) in [
            ("aussehen", &["ecken", "farbschein", "naechstes_foto"][..]),
            (
                "bedienung",
                &["textplatz_fuer", "gesichter_schuetzen", "diashow"][..],
            ),
        ] {
            let gruppe = json[gruppe].as_object_mut().unwrap();
            for feld in felder {
                assert!(gruppe.remove(*feld).is_some(), "{feld}");
            }
        }
        fs::write(&datei, serde_json::to_vec(&json).unwrap()).unwrap();
    });
    let (a, b) = (&t.einst().aussehen, &t.einst().bedienung);
    assert_eq!((a.akzent, a.ecken), (Akzent::Kupfer, Ecken::Leicht));
    assert_eq!(b.wischweg, Wischweg::Leicht);
    assert_eq!(b.diashow, Diashow::default());
    assert!(b.gesichter_schuetzen);
    t.ohne_fehler();
}
