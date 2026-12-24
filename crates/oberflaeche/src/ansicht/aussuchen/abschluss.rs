//! Alles entschieden (D37): was geschafft ist und wie es weitergeht. Bei „Nacheinander“ ist das zuerst
//! der zweite Durchgang.

use egui::{
    Align, Align2, Id, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, epaint::RectShape, pos2, vec2,
};
use kern::{
    auswahl::{Ablauf, Auswahl, AuswahlId},
    befehl::Befehl,
    kontrolle,
    zustand::{Ansicht, Filter, Zustand},
};

use crate::{
    Aussehen,
    ansicht::Blatt,
    farben::rund,
    flug,
    kennung::{Merkmal, melden},
    schrift::{GRUND, Schnitt},
    symbole::{Symbol, symbol},
    tasten::Aktion,
    teile::{Art, Bild, Knopf, Leiste, Schrift},
};

/// Kachel mit dem großen Zeichen, etwas schräg
const KACHEL: f32 = 92.0;
const ZEICHEN: f32 = 46.0;
const SCHRAEG: f32 = -6.0;
const LUFT: f32 = 12.0;
const RAND: f32 = 14.0;
const TITEL: f32 = 38.4;
const SATZ: f32 = 20.3;
/// Knöpfe unter den Sätzen und in der unteren Leiste
const KNOPF: f32 = 40.0;
const LUECKE: f32 = 8.0;
const GROSS: f32 = 48.0;

/// Platz: alles unter der Kopfzeile.
pub fn zeichnen(ui: &mut Ui, blatt: &mut Blatt<'_>) {
    let z = blatt.z;
    let Some(auswahl) = z.aktiv() else {
        return;
    };
    if let Some(warum) = noch_nicht(z, auswahl) {
        let farben = Aussehen::von(ui.ctx()).farben;
        let leise = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
        let platz = ui.max_rect();
        leise.schreiben(ui, ui.painter(), platz, Align::Center, &warum);
        return;
    }
    let zahlen = z.zahlen(auswahl);
    let zuschneiden = match auswahl.ablauf {
        Ablauf::Nacheinander => kontrolle::noch_zuzuschneiden(z, auswahl),
        Ablauf::Zusammen => 0,
    };
    let titel = if kontrolle::alles_zugeschnitten(z, auswahl) {
        "Alles zugeschnitten"
    } else if zuschneiden > 0 {
        "Aussuchen geschafft"
    } else {
        "Alles entschieden"
    };
    let satz = format!(
        "{} Ja, {} Nein. Deine Originale sind unverändert.",
        zahlen.ja, zahlen.nein
    );
    let seit = erschienen(ui, &auswahl.id);
    let unter = mitte(ui, seit, titel, &satz, dauer(auswahl.dauer_ms).as_deref());
    // Die Kontrolle ist das Letzte, vor dem Zuschneiden kommt sie zu früh.
    let mit_hinweis = match zuschneiden {
        0 => kontrolle::mit_hinweis(z, auswahl),
        _ => 0,
    };
    dazu(ui, blatt, seit, unter, mit_hinweis);
    fuss(ui, |ui| {
        let taste = Aktion::Rueckgaengig.hinweis(&z.einstellungen);
        let mut knopf = Knopf::neu("undo", "Rückgängig").symbol(Symbol::Rueckgaengig);
        if let Some(taste) = &taste {
            knopf = knopf.taste(taste);
        }
        if ui.add_enabled(!auswahl.verlauf.is_empty(), knopf).clicked() {
            blatt.befehl(Befehl::Rueckgaengig);
        }
        // Dieselbe Kennung haben auch der Zähler und der Schritt „Ansehen“
        let ansehen =
            Knopf::neu("go:ansehen", "Bilder ansehen").id(Id::unique("abschluss::ansehen"));
        let art = if zuschneiden > 0 {
            Art::Normal
        } else {
            Art::Gross
        };
        if ui.add(ansehen.art(art)).clicked() {
            blatt.befehl(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
        }
        if zuschneiden > 0 {
            let text = format!("Jetzt {} zuschneiden", bilder(zuschneiden));
            let knopf = Knopf::neu("phase2", &text).symbol(Symbol::Zuschnitt);
            if ui.add(knopf.art(Art::Gross)).clicked() {
                blatt.befehl(Befehl::ZweiterDurchgang);
            }
        }
    });
}

fn bilder(anzahl: usize) -> String {
    match anzahl {
        1 => "1 Bild".to_owned(),
        n => format!("{n} Bilder"),
    }
}

/// Wie lange das Aussuchen gedauert hat, auf Minuten genau. `None`, solange nichts gemessen ist.
fn dauer(ms: u64) -> Option<String> {
    let wort = |zahl: u64, eins: &str, viele: &str| match zahl {
        1 => format!("einer {eins}"),
        n => format!("{n} {viele}"),
    };
    let gerundet = (ms + 30_000) / 60_000;
    let (h, m) = (gerundet / 60, gerundet % 60);
    let (stunden, minuten) = (wort(h, "Stunde", "Stunden"), wort(m, "Minute", "Minuten"));
    let zeit = match (h, m) {
        _ if ms < 1_000 => return None,
        (0, 0) => "weniger als einer Minute".to_owned(),
        (0, _) => minuten,
        (_, 0) => stunden,
        _ => format!("{stunden} und {minuten}"),
    };
    Some(format!("Geschafft in {zeit}."))
}

/// Warum gerade kein Foto da ist, obwohl nicht alles entschieden ist.
fn noch_nicht(z: &Zustand, auswahl: &Auswahl) -> Option<String> {
    let mut ungelesen = auswahl
        .ordner
        .iter()
        .filter(|o| o.gewaehlt && !z.bestand.contains_key(&o.pfad))
        .peekable();
    if ungelesen.peek().is_some() {
        let fehlt = ungelesen.find(|o| z.nicht_erreichbar.contains_key(&o.pfad));
        return Some(match fehlt {
            Some(o) => format!("„{}“ ist gerade nicht erreichbar.", o.name()),
            None => "Deine Fotos werden gelesen …".into(),
        });
    }
    let zahlen = z.zahlen(auswahl);
    (zahlen.gesamt == 0)
        .then(|| "Hier sind keine Fotos. Unter „Ordner“ wählst du andere.".to_owned())
}

/// Seit wann die Seite zu sehen ist.
fn erschienen(ui: &Ui, auswahl: &AuswahlId) -> f64 {
    let merker = Id::unique("abschluss::seit");
    let bild = ui.ctx().cumulative_pass_nr();
    let jetzt = ui.input(|i| i.time);
    ui.data_mut(|d| {
        let bisher: Option<(AuswahlId, u64, f64)> = d.get_temp(merker);
        let seit = bisher
            .filter(|(fuer, zuletzt, _)| fuer == auswahl && zuletzt + 1 >= bild)
            .map_or(jetzt, |(_, _, seit)| seit);
        d.insert_temp(merker, (auswahl.clone(), bild, seit));
        seit
    })
}

/// Lässt etwas an seinem Platz erscheinen. Es ist das `nr`-te auf der Seite.
fn erscheinen<R>(
    ui: &mut Ui,
    (seit, nr): (f64, usize),
    lage: Rect,
    inhalt: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut kind = ui.new_child(UiBuilder::new().max_rect(lage));
    flug::erscheinen_seit(&mut kind, seit, nr, inhalt)
}

/// Zeichen, Überschrift und Sätze. In der Mitte stehen sie ohne die Dauer, die kommt darunter.
/// Zurück kommt, wo die Knöpfe beginnen.
fn mitte(ui: &mut Ui, seit: f64, titel: &str, satz: &str, dauer: Option<&str>) -> f32 {
    let platz = ui.max_rect();
    let farben = Aussehen::von(ui.ctx()).farben;
    let oben = platz.center().y - (KACHEL + LUFT + TITEL + LUFT + SATZ) / 2.0;
    let kachel = Rect::from_center_size(
        pos2(platz.center().x, oben + KACHEL / 2.0),
        vec2(KACHEL, KACHEL),
    );
    erscheinen(ui, (seit, 0), kachel, |ui| {
        let winkel = SCHRAEG.to_radians();
        let maler = ui.painter();
        maler.add(RectShape::filled(kachel, rund(32.0), farben.aw).with_angle(winkel));
        let mitte = kachel.center();
        // So viel Platz nimmt ein schräges Quadrat ein
        let schraeg = |seite: f32| {
            let seite = seite * (winkel.sin().abs() + winkel.cos());
            Rect::from_center_size(mitte, vec2(seite, seite))
        };
        symbol(
            maler,
            mitte,
            ZEICHEN,
            Symbol::Haken,
            true,
            winkel,
            farben.akz,
        );
        melden(ui.ctx(), || {
            Merkmal::neu("gross-ok", schraeg(KACHEL))
                .grund(farben.aw)
                .ecken(32.0)
        });
        melden(ui.ctx(), || Merkmal::neu("symbol", schraeg(ZEICHEN)));
    });

    let gross = Schrift::neu(32.0, Schnitt::Halbfett, farben.text)
        .zeile_hoch(1.2)
        .gesperrt(-0.02);
    let leise = Schrift::neu(GRUND, Schnitt::Normal, farben.leise);
    let mut y = kachel.bottom() + LUFT;
    let zeilen = [
        Some((gross, TITEL, Role::Heading, titel, LUFT)),
        Some((leise, SATZ, Role::Label, satz, 0.0)),
        dauer.map(|dauer| (leise, SATZ, Role::Label, dauer, 0.0)),
    ];
    for (nr, zeile) in zeilen.into_iter().flatten().enumerate() {
        let (schrift, hoehe, rolle, text, danach) = zeile;
        let breite = platz.width() - 4.0 * RAND;
        let lage =
            Rect::from_center_size(pos2(platz.center().x, y + hoehe / 2.0), vec2(breite, hoehe));
        let antwort = ui.interact(lage, Id::unique(("abschluss::zeile", nr)), Sense::hover());
        antwort.widget_info(|| WidgetInfo::labeled(rolle, true, text));
        erscheinen(ui, (seit, nr + 1), lage, |ui| {
            schrift.schreiben(ui, ui.painter(), lage, Align::Center, text);
        });
        y = lage.bottom() + danach;
    }
    y + 16.0
}

/// Was es noch zu tun gibt, ab `oben`: Bilder mit Hinweis ansehen, im nächsten Ordner weitermachen.
/// Beides nur, wenn es das gibt. Passt es nicht nebeneinander, steht es untereinander.
fn dazu(ui: &mut Ui, blatt: &mut Blatt<'_>, seit: f64, oben: f32, mit_hinweis: usize) {
    let z = blatt.z;
    let kurz = format!("{} kurz ansehen", bilder(mit_hinweis));
    let kontrolle = (mit_hinweis > 0).then(|| {
        Knopf::neu("kontrolle", &kurz)
            .bild(Bild::Voll(Symbol::Warnung))
            .art(Art::Normal)
            .hinweis("Hier stimmt vielleicht etwas nicht. Der Grund steht am Bild.")
    });
    let naechster = z.aktiv().and_then(|a| kontrolle::naechster_ordner(z, a));
    let weiter = naechster.map(|(o, offen)| format!("Weiter mit „{}“, {offen} offen", o.name()));
    let ordner = weiter.as_deref().map(|text| {
        Knopf::neu("naechster", text)
            .symbol(Symbol::Ordner)
            .art(Art::Normal)
            .hinweis("Nimmt den nächsten Ordner aus deiner Liste dazu")
    });
    let breite = ui.max_rect().width() - 4.0 * RAND;
    let knoepfe: Vec<_> = [kontrolle, ordner].into_iter().flatten().collect();
    let breiten: Vec<_> = knoepfe.iter().map(|k| k.bedarf(ui).min(breite)).collect();
    let zusammen = breiten.iter().sum::<f32>() + LUECKE * breiten.len().saturating_sub(1) as f32;
    let nebeneinander = zusammen <= breite;
    let mitte = ui.max_rect().center().x;
    let mut ecke = pos2(mitte - zusammen / 2.0, oben);
    let mut gedrueckt = [false; 2];
    let stellen = [mit_hinweis > 0, weiter.is_some()];
    let stellen = (0..2).filter(|nr| stellen[*nr]);
    for (nr, ((knopf, breit), stelle)) in knoepfe.into_iter().zip(breiten).zip(stellen).enumerate()
    {
        if !nebeneinander {
            ecke.x = mitte - breit / 2.0;
        }
        let lage = Rect::from_min_size(ecke, vec2(breit, KNOPF));
        gedrueckt[stelle] = erscheinen(ui, (seit, nr + 4), lage, |ui| ui.add(knopf)).clicked();
        if nebeneinander {
            ecke.x = lage.right() + LUECKE;
        } else {
            ecke.y = lage.bottom() + LUECKE;
        }
    }
    if gedrueckt[0] {
        blatt.befehl(Befehl::AnsichtOeffnen(Ansicht::Ansehen));
        blatt.befehl(Befehl::FilterSetzen(Filter::MitHinweis));
    }
    if let Some((ordner, _)) = naechster.filter(|_| gedrueckt[1]) {
        blatt.befehl(Befehl::OrdnerUmschalten(ordner.pfad.clone()));
        blatt.befehl(Befehl::Starten);
    }
}

/// Untere Leiste, so breit wie ihre Knöpfe.
fn fuss(ui: &mut Ui, knoepfe: impl FnOnce(&mut Ui)) {
    let ctx = ui.ctx().clone();
    let merken = Id::unique("abschluss::breite");
    let ganz = ui.max_rect();
    // Wie breit sie wird, steht erst nach dem ersten Bild fest
    let breite: Option<f32> = ctx.data(|d| d.get_temp(merken));
    let platz = Align2::CENTER_BOTTOM.align_size_within_rect(
        vec2(breite.unwrap_or(ganz.width()), GROSS + 2.0 * LUECKE),
        ganz.shrink(RAND),
    );
    let mut kind = ui.new_child(UiBuilder::new().max_rect(platz));
    if breite.is_none() {
        kind.set_invisible();
    }
    // Alles in der Leiste steht auf halber Höhe des größten Knopfs
    kind.spacing_mut().interact_size.y = GROSS;
    let leiste = Leiste::neu("bar unten").innen(LUECKE).abstand(LUECKE);
    let lage = leiste.zeige(&mut kind, knoepfe).response.rect;
    if breite != Some(lage.width()) {
        ctx.data_mut(|d| d.insert_temp(merken, lage.width()));
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dauer_liest_sich_wie_gesprochen() {
        const MINUTE: u64 = 60_000;
        for (ms, satz) in [
            (999, None),
            (1_000, Some("weniger als einer Minute")),
            (29_999, Some("weniger als einer Minute")),
            (30_000, Some("einer Minute")),
            (12 * MINUTE + 5_000, Some("12 Minuten")),
            (60 * MINUTE, Some("einer Stunde")),
            (61 * MINUTE, Some("einer Stunde und einer Minute")),
            (125 * MINUTE, Some("2 Stunden und 5 Minuten")),
            (180 * MINUTE, Some("3 Stunden")),
        ] {
            let soll = satz.map(|zeit| format!("Geschafft in {zeit}."));
            assert_eq!(dauer(ms), soll, "{ms}");
        }
    }
}
