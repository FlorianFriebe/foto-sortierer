//! Was auf der Schlussseite steht (S25) und die letzte Kontrolle (N13): welche fertigen Bilder einen
//! zweiten Blick wert sind und warum.

use std::collections::HashSet;

use crate::auswahl::{Ablauf, Auswahl, Bearbeitung, Entscheidung, FotoId, OrdnerWahl, Phase};
use crate::rahmen::deckung;
use crate::zuschnitt::{Zuschnitt, lage};
use crate::zustand::{FotoInfo, Zustand};

/// Mit weniger echten Pixeln sieht ein Bild im Rahmen unscharf aus, wie bei S24.
const GENUG: f32 = 0.75;
/// So viel vom Rand eines Gesichts darf fehlen. Genauer trifft die Suche nicht.
const RAND: f32 = 0.08;
/// Ein Gesicht gilt als angeschnitten, wenn von so vielen Punkten je Seite einige fehlen.
const RASTER: u8 = 8;

/// Warum ein fertiges Bild einen zweiten Blick wert ist, das Wichtigste zuerst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grund {
    GesichtAngeschnitten,
    Unscharf,
    ZuKlein,
    /// Die Schrift musste kleiner werden, damit der Text ins Bild passt.
    TextZuLang,
    KeinDatum,
}

/// Gesicht im aufrechten Foto als Anteil: links, oben, Breite, Höhe.
pub type Gesicht = [f32; 4];

/// Was es zu einem fertigen Bild zu sagen gibt. Leer, solange das Foto noch nicht gelesen ist.
/// Gesichter und Text kennt nur, wer rechnen darf.
pub fn gruende(
    auswahl: &Auswahl,
    foto: &FotoInfo,
    bearbeitung: &Bearbeitung,
    gesichter: &[Gesicht],
    text_zu_lang: bool,
) -> Vec<Grund> {
    if foto.lage().is_none() {
        return Vec::new();
    }
    let groesse = (foto.breite, foto.hoehe);
    let zuschnitt = lage(groesse, bearbeitung, &auswahl.rahmen);
    let klein = deckung(&zuschnitt, groesse, &auswahl.rahmen) < GENUG - 1e-3;
    [
        (
            gesichter.iter().any(|g| angeschnitten(&zuschnitt, g)),
            Grund::GesichtAngeschnitten,
        ),
        (foto.verwackelt, Grund::Unscharf),
        (klein, Grund::ZuKlein),
        (text_zu_lang, Grund::TextZuLang),
        (!foto.aufnahme_bekannt, Grund::KeinDatum),
    ]
    .into_iter()
    .filter_map(|(gilt, grund)| gilt.then_some(grund))
    .collect()
}

/// Ist von diesem Gesicht ein Teil im Bild und ein Teil nicht? Wer ganz fehlt, sollte wohl fehlen.
fn angeschnitten(zuschnitt: &Zuschnitt, [x, y, breite, hoehe]: &Gesicht) -> bool {
    let ort = |ab: f32, laenge: f32, nr: u8| {
        let anteil = f32::from(nr) / f32::from(RASTER);
        ab + laenge * (RAND + (1.0 - 2.0 * RAND) * anteil)
    };
    let punkte = (0..=RASTER).flat_map(|i| (0..=RASTER).map(move |j| (i, j)));
    let innen = |(i, j)| {
        let [u, v] = zuschnitt.aus_foto([ort(*x, *breite, i), ort(*y, *hoehe, j)]);
        (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)
    };
    let alle = (usize::from(RASTER) + 1).pow(2);
    let zu_sehen = punkte.filter(|p| innen(*p)).count();
    zu_sehen > 0 && zu_sehen < alle
}

/// Behaltene Bilder, die im zweiten Durchgang noch nicht bestätigt sind.
pub fn noch_zuzuschneiden(z: &Zustand, auswahl: &Auswahl) -> usize {
    let mut fotos = z.fotos(auswahl);
    fotos.retain(|f| {
        let stand = auswahl.fotos.get(&f.id);
        stand.is_some_and(|s| s.entscheidung == Some(Entscheidung::Ja) && !s.zugeschnitten)
    });
    fotos.len()
}

/// So viele fertige Bilder haben einen Hinweis.
pub fn mit_hinweis(z: &Zustand, auswahl: &Auswahl) -> usize {
    let mut fotos = z.fotos(auswahl);
    fotos.retain(|f| {
        auswahl.entscheidung(&f.id) == Some(Entscheidung::Ja)
            && z.ansehen.mit_hinweis.contains_key(&f.id)
    });
    fotos.len()
}

/// Ist beim Ablauf „Nacheinander“ auch der zweite Durchgang geschafft?
pub fn alles_zugeschnitten(z: &Zustand, auswahl: &Auswahl) -> bool {
    auswahl.ablauf == Ablauf::Nacheinander
        && (auswahl.phase == Phase::Zuschneiden || z.zahlen(auswahl).ja > 0)
        && noch_zuzuschneiden(z, auswahl) == 0
}

/// Der nächste Ordner aus der Liste, der gerade nicht dabei ist, und wie viele Fotos darin noch
/// offen sind. Sie passen zu Zeitraum und Lage und liegen in keinem Ordner, der schon dabei ist.
pub fn naechster_ordner<'a>(
    z: &'a Zustand,
    auswahl: &'a Auswahl,
) -> Option<(&'a OrdnerWahl, usize)> {
    let dabei: HashSet<&FotoId> = auswahl
        .ordner
        .iter()
        .filter(|o| o.gewaehlt)
        .filter_map(|o| z.bestand.get(&o.pfad))
        .flatten()
        .map(|f| &f.id)
        .collect();
    let mut andere = auswahl.ordner.iter().filter(|o| !o.gewaehlt);
    andere.find_map(|ordner| {
        let fotos = z.bestand.get(&ordner.pfad)?.iter();
        let offen = fotos
            .filter(|f| !dabei.contains(&f.id) && auswahl.entscheidung(&f.id).is_none())
            .filter(|f| z.koennte_passen(auswahl, f))
            .count();
        (offen > 0).then_some((ordner, offen))
    })
}
