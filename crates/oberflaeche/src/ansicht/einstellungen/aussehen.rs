//! Bereich „Aussehen“ (E40). Jede Änderung ist dahinter sofort zu sehen.

use egui::{Id, Rect, Ui, vec2};
use kern::{
    befehl::Befehl,
    einstellungen::{Aussehen as Werte, Ecken, Farbschein, NaechstesFoto, Thema, Uebergaenge},
};

use super::zeilen::{Reglerwerte, eigene, gruppe, regler, schalter, wahl};
use crate::{
    Aussehen,
    ansicht::{Blatt, aussuchen::text::farbe::Farbpunkt},
    farben::{AKZENTE, Akzent, Farben},
    teile::{self, Einheit},
};

const fn kennung(akzent: Akzent) -> &'static str {
    match akzent {
        Akzent::Gruen => "eakz:gruen",
        Akzent::Blau => "eakz:blau",
        Akzent::Violett => "eakz:violett",
        Akzent::Kupfer => "eakz:kupfer",
        Akzent::Grau => "eakz:grau",
    }
}

/// Platz: rechts neben der Navigation, rollt.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let gilt = &blatt.z.einstellungen;
    let mut neu = gilt.clone();
    let a = &mut neu.aussehen;
    farben(ui, a);
    foto(ui, a);
    leisten(ui, a);
    bewegung(ui, a);
    if neu != *gilt {
        blatt.befehl(Befehl::EinstellungenSetzen(Box::new(neu)));
    }
}

fn farben(ui: &mut Ui, a: &mut Werte) {
    gruppe(ui, "Farben");
    wahl(
        ui,
        "sthema",
        ("Hell oder dunkel", "„Windows“ richtet sich nach deinem PC."),
        &[
            (Thema::Windows, "Windows"),
            (Thema::Hell, "Hell"),
            (Thema::Dunkel, "Dunkel"),
        ],
        &mut a.thema,
    );
    eigene(
        ui,
        "Akzentfarbe",
        "Für Knöpfe, Regler und alles, was gerade gewählt ist.",
        |ui| akzente(ui, &mut a.akzent),
    );
    schalter(
        ui,
        "edkl",
        "Beim Aussuchen immer dunkel",
        "Dunkle Umgebung lässt die Farben der Fotos besser wirken.",
        &mut a.aussuchen_dunkel,
    );
}

/// Fünf Punkte, rechtsbündig in der Spalte.
fn akzente(ui: &Ui, gewaehlt: &mut Akzent) {
    const PUNKT: f32 = 30.0;
    const LUFT: f32 = 12.0;
    let platz = ui.max_rect();
    let dunkel = Aussehen::von(ui.ctx()).farben.dunkel;
    for (nr, (akzent, name)) in AKZENTE.into_iter().enumerate() {
        let nach = (AKZENTE.len() - 1 - nr) as f32 * (PUNKT + LUFT);
        let mitte = platz.right_center() - vec2(PUNKT / 2.0 + nach, 0.0);
        let [r, g, b, _] = Farben::neu(dunkel, akzent).akz.to_array();
        let teil = kennung(akzent);
        let punkt = Farbpunkt {
            teil,
            name,
            farbe: Some([r, g, b]),
            an: akzent == *gewaehlt,
        };
        let lage = Rect::from_center_size(mitte, vec2(PUNKT, PUNKT));
        let antwort = punkt.zeichnen(ui, teile::id(teil), lage);
        if antwort.on_hover_text(name).clicked() {
            *gewaehlt = akzent;
        }
    }
}

fn foto(ui: &mut Ui, a: &mut Werte) {
    gruppe(ui, "Foto");
    wahl(
        ui,
        "eecken",
        (
            "Ecken der Fotos",
            "Nur die Anzeige. Gespeichert wird immer mit geraden Ecken.",
        ),
        &[
            (Ecken::Gerade, "Gerade"),
            (Ecken::Leicht, "Leicht"),
            (Ecken::Rund, "Rund"),
        ],
        &mut a.ecken,
    );
    wahl(
        ui,
        "enah",
        (
            "Nächstes Foto dahinter",
            "Wie stark das folgende Foto durchscheint.",
        ),
        &[
            (NaechstesFoto::GarNicht, "Gar nicht"),
            (NaechstesFoto::Kaum, "Kaum"),
            (NaechstesFoto::Deutlicher, "Deutlicher"),
        ],
        &mut a.naechstes_foto,
    );
    wahl(
        ui,
        "eschein",
        (
            "Farbschein beim Wischen",
            "Grün am rechten Rand für Ja, Rot am linken für Nein.",
        ),
        &[
            (Farbschein::Aus, "Aus"),
            (Farbschein::Zart, "Zart"),
            (Farbschein::Kraeftig, "Kräftig"),
        ],
        &mut a.farbschein,
    );
}

fn leisten(ui: &mut Ui, a: &mut Werte) {
    gruppe(ui, "Leisten und Schrift");
    schriftgroesse(ui, a);
    schalter(
        ui,
        "bandzu",
        "Vorschauleiste zeigen",
        "Die kleinen Bilder über der unteren Leiste.",
        &mut a.vorschauleiste,
    );
    let hoehe = a.vorschau_hoehe.round();
    let mut wert = hoehe;
    let werte = Reglerwerte {
        bereich: 30.0..=130.0,
        schritt: 2.0,
        einheit: Einheit::Punkte,
        ausgang: Werte::default().vorschau_hoehe,
    };
    regler(ui, "bh", ("Größe der kleinen Bilder", ""), werte, &mut wert);
    if wert != hoehe {
        a.vorschau_hoehe = wert;
    }
    schalter(
        ui,
        "ewort",
        "Namen unter den Symbolen",
        "Ausgeschaltet stehen in der unteren Leiste nur die Symbole.",
        &mut a.namen,
    );
    schalter(
        ui,
        "ekuerz",
        "Tasten auf den Knöpfen",
        "Zeigt klein an, welche Taste dasselbe tut.",
        &mut a.tasten_zeigen,
    );
}

/// Beim Ziehen ändert sich erst die Zahl und mit dem Loslassen alles andere. Sonst wanderte der
/// Regler mit jeder neuen Größe unter dem Zeiger weg.
fn schriftgroesse(ui: &mut Ui, a: &mut Werte) {
    let ctx = ui.ctx().clone();
    let merker = Id::unique("einstellungen::schrift");
    let bild = ctx.cumulative_pass_nr();
    let gezogen: Option<(u64, f32)> = ctx.data(|d| d.get_temp(merker));
    let gezogen = gezogen.filter(|(zuletzt, _)| zuletzt + 1 >= bild);
    let gilt = f32::from(a.schriftgroesse);
    let mut wert = gezogen.map_or(gilt, |(_, wert)| wert);

    let gross = (ctx.zoom_factor() * 100.0).round();
    let klein = if gross < gilt {
        format!("In diesem Fenster ist nur Platz für {gross} %. Mach es größer.")
    } else {
        "Vergrößert auch Knöpfe und Abstände.".to_owned()
    };
    let werte = Reglerwerte {
        bereich: 80.0..=140.0,
        schritt: 10.0,
        einheit: Einheit::Prozent,
        ausgang: 100.0,
    };
    let antwort = regler(ui, "schrift", ("Schriftgröße", &klein), werte, &mut wert);
    if antwort.is_some_and(|a| a.is_pointer_button_down_on()) {
        ctx.data_mut(|d| d.insert_temp(merker, (bild, wert)));
    } else {
        ctx.data_mut(|d| d.remove::<(u64, f32)>(merker));
        if wert != gilt {
            a.schriftgroesse = wert as u8;
        }
    }
}

fn bewegung(ui: &mut Ui, a: &mut Werte) {
    gruppe(ui, "Bewegung");
    let klein = if Aussehen::von(ui.ctx()).takt.windows_animiert {
        "Wie Fotos und Leisten sich bewegen."
    } else {
        "In Windows sind Animationseffekte ausgeschaltet. Darum bewegt sich auch hier nichts."
    };
    wahl(
        ui,
        "sbew",
        ("Übergänge", klein),
        &[
            (Uebergaenge::Aus, "Aus"),
            (Uebergaenge::Ruhig, "Ruhig"),
            (Uebergaenge::Weich, "Weich"),
            (Uebergaenge::Lebhaft, "Lebhaft"),
        ],
        &mut a.uebergaenge,
    );
}
