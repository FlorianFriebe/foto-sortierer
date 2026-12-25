//! Letzte Kontrolle (N13): sucht zusammen, welche fertigen Bilder einen Hinweis haben und warum.
//!
//! Was ein Hinweis ist, entscheidet [`kern::kontrolle`]. Hier kommt dazu, was `kern` nicht weiß: wo
//! Gesichter sind und ob ein Text zu lang ist.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use bild::text::{Angaben, fuer_foto};
use eframe::egui::Context;
use kern::auswahl::{Auswahl, Bearbeitung, Entscheidung, FotoId, OrdnerWahl, TextEinst, TextStil};
use kern::befehl::{Befehl, Meldung};
use kern::kontrolle::{Grund, gruende};
use kern::rahmen::form;
use kern::verlauf::Schritt;
use kern::zustand::{Ansicht, Filter, FotoInfo, Zustand};

use crate::arbeiter::Arbeiter;

/// So oft wird höchstens nachgesehen (Sekunden). Die Suche geht alle behaltenen Fotos durch.
const ABSTAND: f64 = 0.25;
/// So lange dürfen Texte je Bild gesetzt werden, der Rest folgt im nächsten.
const TEXTZEIT: Duration = Duration::from_millis(8);

/// Alles, wovon abhängt, ob ein Text ins Bild passt.
#[derive(PartialEq)]
struct Text {
    einst: TextEinst,
    stil: Option<TextStil>,
    ort: String,
    notiz: String,
    foto: FotoInfo,
    form: f32,
}

impl Text {
    fn neu(a: &Auswahl, ordner: &OrdnerWahl, foto: &FotoInfo, b: &Bearbeitung) -> Self {
        let groesse = (foto.breite, foto.hoehe);
        Self {
            einst: a.text.clone(),
            stil: ordner.stil.clone(),
            ort: ordner.ort.clone(),
            notiz: b.notiz.clone(),
            foto: foto.clone(),
            form: form(groesse, b, &a.rahmen, a.volle_aufloesung),
        }
    }

    /// Wird die Schrift kleiner als eingestellt?
    fn zu_lang(&self) -> bool {
        let angaben = Angaben {
            datum: Some(self.foto.zeit.date()),
            ort: &self.ort,
            notiz: &self.notiz,
        };
        // Wo der Text steht, ändert nichts daran, ob er passt
        fuer_foto(&self.einst, self.stil.as_ref(), None, &angaben, self.form)
            .is_some_and(|satz| satz.verkleinert())
    }
}

#[derive(Default)]
pub struct Kontrolle {
    /// wann zuletzt nachgesehen wurde
    zuletzt: Option<f64>,
    texte: HashMap<FotoId, (Text, bool)>,
}

impl Kontrolle {
    /// Einmal je Bild, vor dem Zeichnen. Sagt Bescheid, wenn sich ein Hinweis geändert hat.
    pub fn vorbereiten(
        &mut self,
        ctx: &Context,
        z: &Zustand,
        arbeiter: &mut Arbeiter,
    ) -> Option<Befehl> {
        let a = z.aktiv()?;
        gleich_suchen(z, a, arbeiter);
        if !zu_sehen(z) {
            self.zuletzt = None;
            return None;
        }
        let jetzt = ctx.input(|i| i.time);
        if let Some(rest) = self.zuletzt.map(|wann| wann + ABSTAND - jetzt)
            && rest > 0.0
        {
            // Das Bild kann kommen, weil gerade ein Foto fertig ist.
            ctx.request_repaint_after(Duration::from_secs_f64(rest));
            return None;
        }
        self.zuletzt = Some(jetzt);
        let behalten = |f: &&FotoInfo| a.entscheidung(&f.id) == Some(Entscheidung::Ja);
        let fotos: Vec<_> = z.fotos(a).into_iter().filter(behalten).collect();
        arbeiter.gesichter_suchen(fotos.iter().copied());
        let mit_hinweis = self.hinweise(ctx, z, a, &fotos, arbeiter);
        (mit_hinweis != z.ansehen.mit_hinweis)
            .then_some(Befehl::Gemeldet(Meldung::BilderMitHinweis(mit_hinweis)))
    }

    fn hinweise(
        &mut self,
        ctx: &Context,
        z: &Zustand,
        a: &Auswahl,
        fotos: &[&FotoInfo],
        arbeiter: &Arbeiter,
    ) -> BTreeMap<FotoId, Vec<Grund>> {
        let ordner = ordner_je_foto(z, a);
        let beginn = Instant::now();
        let mut mit_hinweis = BTreeMap::new();
        for foto in fotos {
            let b = z.bearbeitung(a, &foto.id);
            // Ohne den schlauen Ausschnitt steht noch nicht fest, was im Bild ist
            let fest = a
                .fotos
                .get(&foto.id)
                .is_some_and(|s| s.bearbeitung.is_some())
                || !z.einstellungen.bedienung.schlauer_ausschnitt
                || foto.mitte(&a.rahmen).is_some();
            let gesichter = arbeiter.gesichter(&foto.id).filter(|_| fest);
            let zu_lang = match ordner.get(&foto.id) {
                Some(ordner) if a.text.an && foto.breite > 0 => {
                    let text = Text::neu(a, ordner, foto, &b);
                    self.zu_lang(ctx, text, beginn)
                }
                _ => false,
            };
            let gruende = gruende(a, foto, &b, gesichter.unwrap_or_default(), zu_lang);
            if !gruende.is_empty() {
                mit_hinweis.insert(foto.id.clone(), gruende);
            }
        }
        mit_hinweis
    }

    /// Merkt sich die Antwort. Reicht die Zeit nicht, gilt bis zum nächsten Bild die vorige.
    fn zu_lang(&mut self, ctx: &Context, text: Text, beginn: Instant) -> bool {
        let vorher = self.texte.get(&text.foto.id);
        let bisher = vorher.is_some_and(|(_, zu_lang)| *zu_lang);
        if vorher.is_some_and(|(fuer, _)| *fuer == text) {
            return bisher;
        }
        if beginn.elapsed() > TEXTZEIT {
            self.zuletzt = None;
            ctx.request_repaint();
            return bisher;
        }
        let zu_lang = text.zu_lang();
        self.texte.insert(text.foto.id.clone(), (text, zu_lang));
        zu_lang
    }
}

/// Auf der Schlussseite und in „Ansehen“, solange nur Bilder mit Hinweis gezeigt werden.
fn zu_sehen(z: &Zustand) -> bool {
    match z.ansicht {
        Ansicht::Aussuchen => z.aktuell().is_none(),
        Ansicht::Ansehen => z.ansehen.filter == Filter::MitHinweis,
        _ => false,
    }
}

/// Sucht schon beim Ja nach Gesichtern, damit am Ende niemand darauf wartet.
fn gleich_suchen(z: &Zustand, a: &Auswahl, arbeiter: &mut Arbeiter) {
    if let Some(Schritt::Entschieden { vorher, .. }) = a.verlauf.last()
        && a.entscheidung(&vorher.foto) == Some(Entscheidung::Ja)
        && !arbeiter.gesichter_gefragt(&vorher.foto)
    {
        arbeiter.gesichter_suchen(z.foto(&vorher.foto));
    }
}

/// Woher Ort und Stil eines Fotos kommen, genau wie beim Ablegen.
fn ordner_je_foto<'a>(z: &'a Zustand, a: &'a Auswahl) -> HashMap<&'a FotoId, &'a OrdnerWahl> {
    let mut ordner = HashMap::new();
    for o in a.ordner.iter().filter(|o| o.gewaehlt) {
        for f in z.bestand.get(&o.pfad).into_iter().flatten() {
            ordner.insert(&f.id, o);
        }
    }
    ordner
}
