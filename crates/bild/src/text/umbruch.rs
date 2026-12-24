//! Text messen und in Zeilen teilen. Alle Längen sind Vielfache der Schriftgröße,
//! deshalb bricht derselbe Text in jeder Bildgröße an denselben Stellen um.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::{LazyLock, Mutex, PoisonError};

use hypher::Lang;
use kern::auswahl::{Schriftart, Umbruch};
use parley::fontique::Blob;
use parley::{
    FontContext, FontData, FontFamily, FontFamilyName, FontWeight, GenericFamily, Layout,
    LayoutContext, StyleProperty,
};

/// Größe, in der gemessen wird. Danach wird alles durch sie geteilt.
const MASS: f32 = 1000.0;
/// Was der Browser im Prototyp als Trennstrich setzt.
const TRENNSTRICH: &str = "\u{2010}";
/// Darf im Text stehen und erlaubt dort eine Trennung, ist sonst unsichtbar.
const WEICH: char = '\u{ad}';
/// Kürzere Wörter trennt der Browser nicht.
const KUERZESTES: usize = 5;

struct Setzkasten {
    schriften: FontContext,
    satz: LayoutContext<()>,
}

static SETZKASTEN: LazyLock<Mutex<Setzkasten>> = LazyLock::new(|| {
    let mut schriften = FontContext::new();
    for art in [
        Schriftart::Klar,
        Schriftart::Elegant,
        Schriftart::Handschrift,
        Schriftart::Schmal,
    ] {
        let (daten, _) = schriftdatei(art);
        schriften
            .collection
            .register_fonts(Blob::from(daten.to_vec()), None);
    }
    Mutex::new(Setzkasten {
        schriften,
        satz: LayoutContext::new(),
    })
});

/// Datei mit allen Stärken und die Stärke, in der die Schrift auf dem Foto steht. Damit zeigt die
/// Liste der Schriften jede so, wie sie aussehen wird.
pub fn schriftdatei(art: Schriftart) -> (&'static [u8], f32) {
    let daten: &'static [u8] = match art {
        Schriftart::Klar => include_bytes!("../../schriften/Inter.ttf"),
        Schriftart::Elegant => include_bytes!("../../schriften/PlayfairDisplay.ttf"),
        Schriftart::Handschrift => include_bytes!("../../schriften/Caveat.ttf"),
        Schriftart::Schmal => include_bytes!("../../schriften/Oswald.ttf"),
    };
    (daten, schnitt(art).1)
}

/// Name und Stärke. Oswald gibt es im Design nur halbfett, der Browser macht es künstlich fetter.
fn schnitt(art: Schriftart) -> (&'static str, f32) {
    match art {
        Schriftart::Klar => ("Inter", 600.0),
        Schriftart::Elegant => ("Playfair Display", 600.0),
        Schriftart::Handschrift => ("Caveat", 700.0),
        Schriftart::Schmal => ("Oswald", 500.0),
    }
}

/// Zeichen mit derselben Schrift, Orte vom Anfang der Zeile aus auf der Grundlinie.
#[derive(Debug, Clone)]
pub(super) struct Lauf {
    pub schrift: FontData,
    pub achsen: Vec<i16>,
    pub fetter: bool,
    pub zeichen: Vec<Buchstabe>,
}

#[derive(Debug, Clone)]
pub(super) struct Buchstabe {
    pub nummer: u16,
    pub ort: [f32; 2],
    /// So viele Leerzeichen stehen links davon. Der Blocksatz macht sie breiter.
    pub luecken: usize,
}

#[derive(Debug, Clone)]
pub(super) struct Zeile {
    pub text: String,
    pub breite: f32,
    pub laeufe: Vec<Lauf>,
}

/// Ein Stück Text, das nicht geteilt werden kann, meistens ein Buchstabe.
struct Stueck {
    ab: usize,
    breite: f32,
    leer: bool,
    /// Ob davor eine neue Zeile beginnen darf
    davor: Option<Stelle>,
}

#[derive(Clone, Copy, PartialEq)]
enum Stelle {
    Wort,
    Silbe,
}

/// Text bis zum nächsten Zeilenwechsel.
struct Absatz {
    text: String,
    stuecke: Vec<Stueck>,
}

/// Fertig gemessener Text.
pub(super) struct Gemessen {
    absaetze: Vec<Absatz>,
    strich: f32,
    /// Länge des längsten Absatzes ohne Umbruch
    pub laengster: f32,
    /// Breite des breitesten Zeichens
    pub breitestes: f32,
    /// Von der Oberkante einer Zeile bis zur Grundlinie
    pub grundlinie: f32,
    art: Schriftart,
}

/// Zeilenhöhe als Vielfaches der Schriftgröße.
pub(super) const ZEILE: f32 = 1.3;

impl Setzkasten {
    fn gesetzt(&mut self, text: &str, art: Schriftart) -> Layout<()> {
        let (name, staerke) = schnitt(art);
        let familien = [
            FontFamilyName::named(name),
            FontFamilyName::Generic(GenericFamily::Emoji),
            FontFamilyName::Generic(GenericFamily::SansSerif),
        ];
        let mut bau = self
            .satz
            .ranged_builder(&mut self.schriften, text, 1.0, false);
        bau.push_default(StyleProperty::FontFamily(FontFamily::List(Cow::Borrowed(
            &familien,
        ))));
        bau.push_default(StyleProperty::FontSize(MASS));
        bau.push_default(StyleProperty::FontWeight(FontWeight::new(staerke)));
        bau.build(text)
    }

    fn absatz(&mut self, text: &str, art: Schriftart, umbruch: Umbruch) -> Absatz {
        let (text, mut silben) = ohne_weiche(text);
        if umbruch == Umbruch::MitSilbentrennung {
            silben.extend(getrennt(&text));
        }
        let mut satz = self.gesetzt(&text, art);
        // Bei Breite null steht jedes unteilbare Stück in einer eigenen Zeile
        satz.break_all_lines(Some(0.0));
        let mut stuecke = Vec::new();
        for zeile in satz.lines() {
            let anfang = zeile.text_range().start;
            for stueck in zeile.runs().flat_map(|lauf| lauf.clusters()) {
                let ab = stueck.text_range().start;
                let davor = if ab == anfang && ab > 0 {
                    Some(Stelle::Wort)
                } else if silben.contains(&ab) {
                    Some(Stelle::Silbe)
                } else {
                    None
                };
                stuecke.push(Stueck {
                    ab,
                    breite: stueck.advance() / MASS,
                    leer: text[stueck.text_range()].chars().all(|z| z == ' '),
                    davor,
                });
            }
        }
        stuecke.sort_by_key(|stueck| stueck.ab);
        Absatz { text, stuecke }
    }

    fn zeile(&mut self, text: String, art: Schriftart) -> Zeile {
        let mut satz = self.gesetzt(&text, art);
        satz.break_all_lines(None);
        let (mut x, mut luecken) = (0.0, 0);
        let mut laeufe = Vec::new();
        for lauf in satz.lines().flat_map(|zeile| zeile.runs()) {
            let mut zeichen = Vec::new();
            for stueck in lauf.visual_clusters() {
                let mut hier = x;
                for z in stueck.glyphs() {
                    if let Ok(nummer) = u16::try_from(z.id) {
                        zeichen.push(Buchstabe {
                            nummer,
                            ort: [(hier + z.x) / MASS, z.y / MASS],
                            luecken,
                        });
                    }
                    hier += z.advance;
                }
                x += stueck.advance();
                luecken += usize::from(&text[stueck.text_range()] == " ");
            }
            laeufe.push(Lauf {
                schrift: lauf.font().clone(),
                achsen: lauf
                    .normalized_coords()
                    .iter()
                    .map(|k| k.to_bits())
                    .collect(),
                fetter: art == Schriftart::Schmal || lauf.synthesis().embolden(),
                zeichen,
            });
        }
        Zeile {
            text,
            breite: x / MASS,
            laeufe,
        }
    }
}

impl Gemessen {
    pub fn neu(text: &str, art: Schriftart, umbruch: Umbruch) -> Self {
        let mut kasten = SETZKASTEN.lock().unwrap_or_else(PoisonError::into_inner);
        let nur_enter = umbruch == Umbruch::NurBeiEnter;
        let absaetze: Vec<_> = text
            .replace("\r\n", "\n")
            .split('\n')
            .map(|absatz| {
                if nur_enter {
                    kasten.absatz(&absatz.replace('\t', " "), art, umbruch)
                } else {
                    // Mehrere Leerzeichen zählen wie im Browser als eines
                    let woerter: Vec<_> = absatz
                        .split([' ', '\t'])
                        .filter(|w| !w.is_empty())
                        .collect();
                    kasten.absatz(&woerter.join(" "), art, umbruch)
                }
            })
            .collect();
        let mut strich = kasten.gesetzt(TRENNSTRICH, art);
        let hoehen = strich.root_span_metrics();
        let (auf, ab) = hoehen.map_or((1.0, 0.3), |h| (h.ascent / MASS, h.descent / MASS));
        strich.break_all_lines(None);
        let stuecke = || absaetze.iter().flat_map(|a| &a.stuecke);
        let laenge = |a: &Absatz| a.stuecke.iter().map(|s| s.breite).sum::<f32>();
        Self {
            strich: strich.full_width() / MASS,
            laengster: absaetze.iter().map(laenge).fold(0.0, f32::max),
            breitestes: stuecke().map(|s| s.breite).fold(0.0, f32::max),
            grundlinie: (ZEILE - auf - ab) / 2.0 + auf,
            absaetze,
            art,
        }
    }

    /// Teilt in Zeilen von höchstens `breite`. Der Merker sagt, ob ein Absatz mit der Zeile endet.
    pub fn zeilen(&self, breite: f32) -> Vec<(String, bool)> {
        let mut zeilen = Vec::new();
        for (i, absatz) in self.absaetze.iter().enumerate() {
            let letzter = i + 1 == self.absaetze.len();
            for (bereich, trennen) in absatz.geteilt(breite, self.strich, letzter) {
                let ende = bereich.end == absatz.text.len();
                let mut text = absatz.text[bereich].to_string();
                if !ende {
                    text.truncate(text.trim_end_matches(' ').len());
                }
                if trennen {
                    text.push_str(TRENNSTRICH);
                }
                zeilen.push((text, ende));
            }
        }
        zeilen
    }

    pub fn setzen(&self, zeilen: Vec<(String, bool)>) -> Vec<(Zeile, bool)> {
        let mut kasten = SETZKASTEN.lock().unwrap_or_else(PoisonError::into_inner);
        zeilen
            .into_iter()
            .map(|(text, ende)| (kasten.zeile(text, self.art), ende))
            .collect()
    }
}

impl Absatz {
    fn geteilt(&self, breite: f32, strich: f32, letzter: bool) -> Vec<(Range<usize>, bool)> {
        // Das letzte Wort des Textes kommt wie im Browser lieber ganz in die nächste Zeile
        let ganz_ab = self
            .stuecke
            .iter()
            .rposition(|stueck| stueck.davor == Some(Stelle::Wort))
            .filter(|_| letzter)
            .unwrap_or(usize::MAX);
        let grenze = breite + 1e-4;
        let mut zeilen = Vec::new();
        let (mut start, mut laenge) = (0, 0.0);
        // Letzte Stelle, an der umgebrochen werden darf
        let mut stelle: Option<(usize, Stelle)> = None;
        let mut i = 0;
        while let Some(stueck) = self.stuecke.get(i) {
            match stueck.davor {
                Some(Stelle::Wort) if i > start => stelle = Some((i, Stelle::Wort)),
                Some(Stelle::Silbe)
                    if i > start
                        && laenge + strich <= grenze
                        && !(i > ganz_ab && start < ganz_ab) =>
                {
                    stelle = Some((i, Stelle::Silbe));
                }
                _ => {}
            }
            if stueck.leer || i == start || laenge + stueck.breite <= grenze {
                laenge += stueck.breite;
                i += 1;
                continue;
            }
            let (neu, art) = stelle.unwrap_or((i, Stelle::Wort));
            zeilen.push((
                self.stuecke[start].ab..self.stuecke[neu].ab,
                art == Stelle::Silbe,
            ));
            // Ab dort neu messen, das verschobene Wort hat selbst wieder Silben
            (start, i, laenge, stelle) = (neu, neu, 0.0, None);
        }
        let ab = self.stuecke.get(start).map_or(0, |stueck| stueck.ab);
        zeilen.push((ab..self.text.len(), false));
        zeilen
    }
}

/// Weiche Trennzeichen herausnehmen und sich ihre Orte merken.
fn ohne_weiche(text: &str) -> (String, Vec<usize>) {
    let mut sauber = String::with_capacity(text.len());
    let mut stellen = Vec::new();
    for zeichen in text.chars() {
        if zeichen == WEICH {
            stellen.push(sauber.len());
        } else {
            sauber.push(zeichen);
        }
    }
    (sauber, stellen)
}

/// Orte zwischen den Silben aller Wörter nach deutschen Regeln.
fn getrennt(text: &str) -> Vec<usize> {
    let mut stellen = Vec::new();
    let mut ort = 0;
    for stueck in text.split_inclusive(|z: char| !z.is_alphabetic()) {
        let wort = stueck.trim_end_matches(|z: char| !z.is_alphabetic());
        if wort.chars().count() >= KUERZESTES {
            let mut ab = ort;
            for silbe in hypher::hyphenate_bounded(wort, Lang::German, 2, 2) {
                if ab > ort {
                    stellen.push(ab);
                }
                ab += silbe.len();
            }
        }
        ort += stueck.len();
    }
    stellen
}
