//! Stile merken, umbenennen, löschen, je Ordner, und die Datei `.textstil` (S42).
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

use chrono::NaiveDate;
use kern::{
    anwenden,
    auswahl::{Auswahl, AuswahlId, FotoId, Hintergrund, OrdnerWahl, Schriftart, TextStil, Umbruch},
    befehl::{Auftrag, Befehl, Hinweis, Meldung},
    einstellungen::{BenannterStil, Einstellungen, mitgelieferte_stile},
    textstil::{lesen, schreiben},
    zustand::{Ansicht, FotoInfo, Zeit, Zustand},
};

const BERGE: &str = "D:\\Fotos\\Berge";
const MEER: &str = "D:\\Fotos\\Meer";

fn zustand() -> Zustand {
    let uhr = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
    let uhr = uhr.and_hms_opt(12, 0, 0).unwrap();
    let foto = |ordner: &str| {
        let pfad = format!("{ordner}\\1.jpg");
        FotoInfo {
            id: FotoId::neu(&pfad, 1, 0),
            pfad: pfad.into(),
            name: "1".into(),
            breite: 3000,
            hoehe: 2000,
            zeit: uhr,
            aufnahme_bekannt: true,
            geaendert: 0,
            aehnlich: None,
            verwackelt: false,
            vorschlag: None,
        }
    };
    let id = AuswahlId("a".into());
    let mut auswahl = Auswahl::neu(id.clone(), uhr);
    auswahl.ordner = [BERGE, MEER].map(OrdnerWahl::neu).into();
    auswahl.aktuell = Some(foto(BERGE).id);
    let mut z = Zustand::neu(Einstellungen::default(), vec![auswahl], Zeit { ms: 0, uhr });
    for ordner in [BERGE, MEER] {
        z.bestand.insert(ordner.into(), vec![foto(ordner)]);
    }
    z.offen = Some(id);
    z.ansicht = Ansicht::Aussuchen;
    z
}

fn tun(z: &mut Zustand, befehl: Befehl) -> Vec<Hinweis> {
    let zeit = z.jetzt;
    let auftraege = anwenden(z, befehl, zeit).into_iter();
    auftraege
        .filter_map(|a| match a {
            Auftrag::Hinweis(hinweis) => Some(hinweis),
            _ => None,
        })
        .collect()
}

fn namen(z: &Zustand) -> Vec<&str> {
    let stile = z.einstellungen.stile.iter();
    stile.map(|s| s.name.as_str()).collect()
}

fn kasten() -> TextStil {
    TextStil {
        hintergrund: Hintergrund::Kasten,
        ..TextStil::default()
    }
}

#[test]
fn merken_umbenennen_loeschen() {
    let mut z = zustand();
    tun(&mut z, Befehl::StilSetzen(kasten()));
    let gemerkt = |name: &str| [Hinweis::Gemerkt(name.into())];
    for name in ["", " Feier ", ""] {
        tun(&mut z, Befehl::StilMerken(name.into()));
    }
    assert_eq!(namen(&z), ["Mein Stil 1", "Feier", "Mein Stil 3"]);
    assert_eq!(z.einstellungen.stile[1].stil, kasten());

    // Ohne Namen wird nie ein vorhandener ersetzt
    let weg = tun(&mut z, Befehl::StilEntfernen(0));
    assert_eq!(weg, [Hinweis::StilEntfernt("Mein Stil 1".into())]);
    let neu = tun(&mut z, Befehl::StilMerken(String::new()));
    assert_eq!(neu, gemerkt("Mein Stil 4"));
    assert_eq!(namen(&z), ["Feier", "Mein Stil 3", "Mein Stil 4"]);

    // Derselbe Name ersetzt den alten
    tun(&mut z, Befehl::StilSetzen(TextStil::default()));
    tun(&mut z, Befehl::StilMerken("Feier".into()));
    assert_eq!(namen(&z), ["Mein Stil 3", "Mein Stil 4", "Feier"]);
    assert_eq!(z.einstellungen.stile[2].stil, TextStil::default());

    let um = tun(&mut z, Befehl::StilUmbenennen(0, " Fest ".into()));
    assert_eq!(um, [Hinweis::StilUmbenannt("Fest".into())]);
    // Leer, gleich oder nicht da: nichts geschieht
    for (nr, name) in [(0, " "), (0, "Fest"), (9, "Neu")] {
        assert!(tun(&mut z, Befehl::StilUmbenennen(nr, name.into())).is_empty());
    }
    tun(&mut z, Befehl::StilUmbenennen(1, "Fest".into()));
    assert_eq!(namen(&z), ["Fest", "Fest 2", "Feier"]);
    assert!(tun(&mut z, Befehl::StilEntfernen(9)).is_empty());
    assert_eq!(z.einstellungen.stile.len(), 3);
}

#[test]
fn stil_nur_fuer_diesen_ordner() {
    let mut z = zustand();
    let vorher = z.aktiv().unwrap().text.stil.clone();
    let an = tun(&mut z, Befehl::StilFuerOrdner(Some(kasten())));
    let hinweis = |eigener| Hinweis::OrdnerStil {
        ordner: "Berge".into(),
        eigener,
    };
    assert_eq!(an, [hinweis(true)]);
    let stile = |z: &Zustand| -> Vec<Option<TextStil>> {
        let ordner = z.aktiv().unwrap().ordner.iter();
        ordner.map(|o| o.stil.clone()).collect()
    };
    assert_eq!(stile(&z), [Some(kasten()), None]);

    // Ein Stil aus der Liste ändert danach nur diesen Ordner
    let plakat = mitgelieferte_stile().pop().unwrap();
    let hinweise = tun(&mut z, Befehl::StilAnwenden(Box::new(plakat.clone())));
    assert_eq!(hinweise, [Hinweis::StilUebernommen("Plakat".into())]);
    assert_eq!(stile(&z), [Some(plakat.stil), None]);
    assert_eq!(z.aktiv().unwrap().text.stil, vorher);

    let ab = tun(&mut z, Befehl::StilFuerOrdner(None));
    assert_eq!(ab, [hinweis(false)]);
    assert_eq!(stile(&z), [None, None]);
}

#[test]
fn eingelesenes_ersetzt_nichts() {
    let mut z = zustand();
    let stil = |name: &str, stil: TextStil| {
        let name = name.into();
        Befehl::StilEingelesen(Box::new(BenannterStil { name, stil }))
    };
    let zu_gross = TextStil {
        groesse: 9000,
        ..kasten()
    };
    tun(&mut z, stil("Fest", zu_gross));
    assert_eq!(z.einstellungen.stile[0].stil.groesse, 300);
    tun(&mut z, stil("Fest", TextStil::default()));
    tun(&mut z, stil("", TextStil::default()));
    assert_eq!(namen(&z), ["Fest", "Fest 2", "Mein Stil 3"]);
    assert_eq!(
        z.einstellungen.stile[0].stil.hintergrund,
        Hintergrund::Kasten
    );
    let aus = Befehl::Gemeldet(Meldung::StilAusgegeben("Fest".into()));
    assert_eq!(tun(&mut z, aus), [Hinweis::StilAusgegeben("Fest".into())]);
}

// ---- Datei ----

#[test]
fn ausgeben_und_einlesen_ergibt_dasselbe() {
    let mut alle = mitgelieferte_stile();
    alle.push(BenannterStil {
        name: "Mein „Fest“".into(),
        stil: TextStil {
            umbruch: Umbruch::NurBeiEnter,
            farbe: [1, 2, 3],
            breite: 45,
            ..kasten()
        },
    });
    assert_eq!(alle.len(), 8);
    for stil in alle {
        let text = schreiben(&stil).unwrap();
        assert_eq!(lesen(text.as_bytes(), "egal").unwrap(), stil);
    }
}

/// So schreibt der Bilderrahmen-Swiper 3 seine Stile (`textstyle.rs`, `export`).
fn alt(name: &str, art: u8, groesse: f64, bg: u8, deckkraft: f64, gross: bool) -> String {
    format!(
        r#"{{ "name": "{name}", "font": {art}, "size_pct": {groesse}, "margin_pct": 3.5,
        "color": [255, 246, 228], "bg": {bg}, "opacity": {deckkraft}, "pos": 7, "upper": {gross} }}"#
    )
}

#[test]
fn datei_aus_dem_vorgaenger_wird_sinngemaess_uebernommen() {
    use Hintergrund::{Ohne, Schatten, Unschaerfe, Verlauf};
    for (art, schriftart) in [
        (0, Schriftart::Klar),
        (1, Schriftart::Elegant),
        (2, Schriftart::Handschrift),
        (3, Schriftart::Schmal),
        (9, Schriftart::Schmal),
    ] {
        let stil = lesen(alt("A", art, 4.4, 0, 1.0, true).as_bytes(), "x").unwrap();
        assert_eq!(stil.name, "A");
        assert_eq!(stil.stil.schriftart, schriftart);
        assert_eq!(stil.stil.groesse, 100);
        assert_eq!(stil.stil.farbe, [255, 246, 228]);
        assert!(stil.stil.grossbuchstaben);
    }
    for (bg, deckkraft, hintergrund, staerke) in [
        (0, 0.96, Ohne, 60),
        (1, 0.96, Schatten, 60),
        (1, 0.72, Schatten, 45),
        (2, 0.96, Verlauf, 80),
        (3, 1.0, Unschaerfe, 85),
    ] {
        let stil = lesen(alt("A", 0, 2.6, bg, deckkraft, false).as_bytes(), "x").unwrap();
        assert_eq!(stil.stil.hintergrund, hintergrund);
        assert_eq!(stil.stil.staerke, staerke, "{bg} {deckkraft}");
        assert_eq!(stil.stil.groesse, 60);
        assert_eq!(stil.stil.hintergrundfarbe, [0; 3]);
    }
    // Ältere Dateien nennen nicht alles. Hinter dunkler Schrift war das Band hell.
    let stil = lesen(br#"{ "color": [16, 16, 16], "bg": 2 }"#, "Urlaub").unwrap();
    assert_eq!(stil.name, "Urlaub");
    assert_eq!(stil.stil.hintergrundfarbe, [255; 3]);
    assert_eq!(stil.stil.groesse, 75);
}

#[test]
fn kaputte_datei_wird_mit_grund_abgelehnt() {
    let ganz = schreiben(&mitgelieferte_stile()[0]).unwrap();
    for (inhalt, grund) in [
        ("", "beschädigt"),
        (&ganz[..ganz.len() / 2], "beschädigt"),
        ("\u{0}\u{1}PNG", "beschädigt"),
        ("[1, 2]", "kein Textstil"),
        ("{}", "kein Textstil"),
        (r#"{ "version": 1, "name": "Auswahl" }"#, "kein Textstil"),
        (r#"{ "version": 9, "stil": {} }"#, "neueren Version"),
        (r#"{ "stil": { "schriftart": "Fett" } }"#, "nicht gibt"),
        (r#"{ "stil": 3 }"#, "nicht gibt"),
        (r#"{ "font": "Modern" }"#, "„font“"),
        (r#"{ "font": 1, "size_pct": -2 }"#, "„size_pct“"),
        (r#"{ "color": [300, 0, 0] }"#, "„color“"),
        (r#"{ "upper": "ja" }"#, "„upper“"),
        (r#"{ "bg": 1, "name": 4 }"#, "„name“"),
    ] {
        let fehler = lesen(inhalt.as_bytes(), "x").unwrap_err();
        assert!(fehler.contains(grund), "{inhalt}: {fehler}");
        assert!(fehler.ends_with('.'));
    }
    assert!(lesen(&[0xff, 0xfe, 0x00], "x").is_err());
}
