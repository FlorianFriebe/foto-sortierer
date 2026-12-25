//! Bereich „Bedienung“ (E40).

use egui::Ui;
use kern::{
    befehl::Befehl,
    einstellungen::{
        Bedienung, DiaBilder, DiaReihenfolge, DiaUebergang, Diashow, Doppeltippen, JaWeg,
        TextplatzFuer, Wischweg,
    },
};

use super::zeilen::{Reglerwerte, gruppe, regler, schalter, wahl};
use crate::{ansicht::Blatt, teile::Einheit};

/// Platz: rechts neben der Navigation, rollt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let gilt = &blatt.z.einstellungen;
    let mut neu = gilt.clone();
    let b = &mut neu.bedienung;
    entscheiden(ui, b);
    zuschneiden(ui, b);
    diashow(ui, &mut b.diashow);
    if neu != *gilt {
        blatt.befehl(Befehl::EinstellungenSetzen(Box::new(neu)));
    }
}

fn entscheiden(ui: &mut Ui, b: &mut Bedienung) {
    gruppe(ui, "Entscheiden");
    wahl(
        ui,
        "sziel",
        (
            "Wohin ein Foto bei Ja geht",
            "Es gleitet nach rechts aus dem Bild oder fliegt oben rechts zu deiner Auswahl. \
             Gemerkt wird es in beiden Fällen.",
        ),
        &[
            (JaWeg::NachRechts, "Nach rechts"),
            (JaWeg::ZurAuswahl, "Zur Auswahl"),
        ],
        &mut b.ja_weg,
    );
    wahl(
        ui,
        "ekraft",
        (
            "Wie weit du wischen musst",
            "„Leicht“ reagiert schon auf kurze Wege, „Fest“ schützt vor Versehen.",
        ),
        &[
            (Wischweg::Leicht, "Leicht"),
            (Wischweg::Normal, "Normal"),
            (Wischweg::Fest, "Fest"),
        ],
        &mut b.wischweg,
    );
    schalter(
        ui,
        "ston",
        "Ton beim Entscheiden",
        "Ein kurzer, leiser Klick, verschieden für Ja und Nein.",
        &mut b.ton,
    );
}

fn zuschneiden(ui: &mut Ui, b: &mut Bedienung) {
    gruppe(ui, "Zuschneiden und Text");
    wahl(
        ui,
        "edt",
        ("Doppeltippen auf das Foto", "Was sich dadurch öffnet."),
        &[
            (Doppeltippen::Zuschnitt, "Zuschnitt"),
            (Doppeltippen::Vollansicht, "Vollansicht"),
        ],
        &mut b.doppeltippen,
    );
    schalter(
        ui,
        "eoffen",
        "Zuschnitt offen lassen",
        "Nach Ja oder Nein kannst du das nächste Foto gleich zuschneiden.",
        &mut b.zuschnitt_offen_lassen,
    );
    wahl(
        ui,
        "etgilt",
        (
            "Platz des Textes",
            "Ob ein verschobener Text auf allen Fotos an dieselbe Stelle rückt.",
        ),
        &[
            (TextplatzFuer::AlleFotos, "Alle Fotos"),
            (TextplatzFuer::NurDieses, "Nur dieses"),
        ],
        &mut b.textplatz_fuer,
    );
    schalter(
        ui,
        "eschlau",
        "Schlauer Ausschnitt",
        "Sucht bei neuen Fotos die beste Stelle aus. Ausgeschaltet gilt die Mitte.",
        &mut b.schlauer_ausschnitt,
    );
    let schlau = b.schlauer_ausschnitt;
    let klein = if schlau {
        "Der schlaue Ausschnitt schneidet kein Gesicht an."
    } else {
        "Geht nur zusammen mit dem schlauen Ausschnitt."
    };
    ui.add_enabled_ui(schlau, |ui| {
        schalter(
            ui,
            "egesicht",
            "Gesichter schützen",
            klein,
            &mut b.gesichter_schuetzen,
        );
    });
}

fn diashow(ui: &mut Ui, dia: &mut Diashow) {
    gruppe(ui, "Diashow");
    let werte = Reglerwerte {
        bereich: 2.0..=60.0,
        schritt: 1.0,
        einheit: Einheit::Sekunden,
        ausgang: Diashow::default().dauer,
    };
    let texte = ("Dauer", "So lange ist jedes Bild zu sehen.");
    regler(ui, "ddauer", texte, werte, &mut dia.dauer);
    wahl(
        ui,
        "dweg",
        ("Übergang", "Wie das nächste Bild kommt."),
        &[
            (DiaUebergang::Ueberblenden, "Überblenden"),
            (DiaUebergang::Schieben, "Schieben"),
            (DiaUebergang::Ohne, "Ohne"),
        ],
        &mut dia.uebergang,
    );
    wahl(
        ui,
        "dfolge",
        (
            "Reihenfolge",
            "Auch bei „Zufall“ kommt jedes Bild einmal, bevor es von vorn beginnt.",
        ),
        &[
            (DiaReihenfolge::NachDatum, "Nach Datum"),
            (DiaReihenfolge::Zufall, "Zufall"),
        ],
        &mut dia.reihenfolge,
    );
    wahl(
        ui,
        "dbilder",
        (
            "Bilder",
            "Hast du beim Ansehen welche markiert, laufen genau diese.",
        ),
        &[
            (DiaBilder::Alle, "Alle"),
            (DiaBilder::Quer, "Quer"),
            (DiaBilder::Hochkant, "Hochkant"),
        ],
        &mut dia.bilder,
    );
    schalter(
        ui,
        "ddatum",
        "Datum zeigen",
        "Unten rechts steht, wann das Foto aufgenommen wurde.",
        &mut dia.datum,
    );
    schalter(
        ui,
        "dvoll",
        "Im Vollbild",
        "Die Diashow füllt den ganzen Bildschirm.",
        &mut dia.vollbild,
    );
}
