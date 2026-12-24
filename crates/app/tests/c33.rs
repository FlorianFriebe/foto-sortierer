//! Text verschieben und umbrechen: Was die Maus auf dem Foto einstellt, steht so in der Datei.
#![allow(clippy::unwrap_used)] // auch in Hilfsfunktionen

mod programm;

use eframe::egui::{Key, PointerButton, Rect, Vec2, pos2, vec2};
use image::RgbImage;
use kern::auswahl::{Ausrichtung, Umbruch};
use oberflaeche::ansicht::aussuchen::{karte, text::auf_dem_foto};
use programm::{Test, nah, unterschied};

const NOTIZ: &str =
    "Unser erster Tag auf der Insel. Wir sind früh los und haben am Hafen gefrühstückt.";

/// Die Textbox als Anteil des Bildes und ihre Zeilen, wie im Fenster gezeigt.
fn textbox(t: &Test) -> (Rect, usize) {
    let (_, satz) = auf_dem_foto(t.z(), t.z().aktuell().unwrap()).unwrap();
    let [x, y, breite, hoehe] = satz.kasten;
    let lage = Rect::from_min_size(pos2(x, y), vec2(breite, hoehe));
    (lage, satz.zeilen().count())
}

/// Greift die Textbox oben an der Stelle `wo` ihrer Breite, zieht sie um Punkte und lässt los.
fn ziehen(t: &mut Test, wo: f32, um: Vec2) {
    let bild = karte::lage(&t.h.ctx).unwrap().ausschnitt;
    let kasten = textbox(t).0;
    let breite = kasten.width() * bild.width();
    let mitte = bild.min + kasten.center().to_vec2() * bild.size();
    let von = mitte + vec2((wo - 0.5) * breite, 0.0);
    // Die Griffe reichen 18 Punkte nach innen.
    let von = von + vec2(8.0 * (0.5 - wo).signum() * f32::from(wo != 0.5), 0.0);
    t.ziehen(von, um);
    t.knopf(von + um, PointerButton::Primary, false);
    t.ruhen();
}

/// So viele Zeilen weißer Schrift stehen im fertigen Bild. Im Messfoto selbst ist nichts weiß.
fn weisse_zeilen(bild: &RgbImage) -> usize {
    let mut reihen = bild
        .rows()
        .map(|mut r| r.any(|p| p.0.iter().all(|f| *f > 215)));
    let mut zahl = 0;
    let mut davor = false;
    for hier in &mut reihen {
        zahl += usize::from(hier && !davor);
        davor = hier;
    }
    zahl
}

/// Der Text steht in der Datei genau in der Textbox, mit so vielen Zeilen wie in der Vorschau.
#[track_caller]
fn passt(ohne: &RgbImage, mit: &RgbImage, (kasten, zeilen): (Rect, usize)) {
    let wo = unterschied(ohne, mit);
    assert!(wo.is_positive(), "kein Text im Bild");
    assert!(kasten.expand(0.01).contains_rect(wo), "{wo} statt {kasten}");
    let mitte = wo.center() - kasten.center();
    assert!(mitte.length() < 0.06, "{wo} statt {kasten}");
    assert_eq!(weisse_zeilen(mit), zeilen);
}

#[test]
fn verschobener_text_kommt_in_die_datei_und_bleibt_bei_zurueck() {
    let mut t = Test::mit_messfotos("c33");
    let originale = t.originale();
    t.klick("Text");
    let leer = t.bearbeitung();
    let ohne = t.ja_ergibt(None);
    assert_eq!(weisse_zeilen(&ohne), 0);
    t.ja_zuruecknehmen(&leer);

    // Ein fester Platz, dann mit der Maus frei gezogen
    t.klick("chip:notiz");
    t.tippen(NOTIZ);
    t.taste(Key::Escape);
    t.klick("tp:0/0");
    assert_eq!(t.a().text.platz, [0.0, 0.0]);
    let oben = textbox(&t).0;
    ziehen(&mut t, 0.5, vec2(0.0, 120.0));
    let gezogen = textbox(&t).0;
    let bild = karte::lage(&t.h.ctx).unwrap().ausschnitt;
    nah(
        &[gezogen.left(), gezogen.top()],
        &[oben.left(), oben.top() + 120.0 / bild.height()],
        0.005,
    );
    // Der rechte Griff macht die Box schmaler, links bleibt sie stehen und bricht neu um.
    let vorher = textbox(&t);
    ziehen(&mut t, 1.0, vec2(-0.5 * bild.width(), 0.0));
    let schmal = textbox(&t);
    nah(&[schmal.0.left()], &[vorher.0.left()], 0.002);
    assert!(schmal.0.width() < vorher.0.width() - 0.4, "{schmal:?}");
    assert!(schmal.1 > vorher.1, "{schmal:?} nach {vorher:?}");
    // Rechtsbündig mit Silbentrennung
    t.klick("tal:Rechts");
    t.klick("pop:tumbr");
    t.klick("tum:Mit Silbentrennung");
    t.schuss("verschoben");
    let stil = t.a().text.stil.clone();
    assert_eq!(stil.ausrichtung, Some(Ausrichtung::Rechts));
    assert_eq!(stil.umbruch, Umbruch::MitSilbentrennung);
    assert_eq!(t.aktuell(), "IMG_1", "das Ziehen hat gewischt");
    assert_eq!(t.ja(), 0);

    let (text, bearbeitet, soll) = (t.a().text.clone(), t.bearbeitung(), textbox(&t));
    t.neu_starten();
    assert!(t.a().text == text && t.bearbeitung() == bearbeitet);
    assert_eq!(textbox(&t), soll);
    let mit = t.ja_ergibt(Some(&ohne));
    passt(&ohne, &mit, soll);

    // Zurück nimmt nur das Ja zurück. Danach geht es mit einem anderen Platz weiter.
    t.neu_starten();
    t.ja_zuruecknehmen(&bearbeitet);
    assert!(t.a().text == text);
    t.taste(Key::T);
    t.klick("tp:1/1");
    let soll = textbox(&t);
    nah(&[soll.0.right(), soll.0.bottom()], &[1.0, 1.0], 0.1);
    let unten = t.ja_ergibt(Some(&mit));
    passt(&ohne, &unten, soll);
    // Der Platz gilt für alle Fotos, die Notiz nur für das erste.
    t.geladen();
    assert_eq!(t.a().text.platz, [1.0, 1.0]);
    assert_eq!(t.bearbeitung().notiz, "");
    assert_eq!(t.originale(), originale);
}
