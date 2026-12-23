//! Der Text auf den Fotos, die gerade zu sehen sind (B24). Er entsteht in einem eigenen Faden.
//!
//! Gesetzt wird er wie in der fertigen Datei, nur kleiner. Bis ein neuer da ist, bleibt der alte
//! stehen, damit beim Tippen und Ziehen nichts flackert.

use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use bild::laden::Foto;
use bild::rechnen::rechnen_aus;
use bild::text::{Angaben, fuer_foto, inhalt};
use chrono::NaiveDate;
use eframe::egui::{ColorImage, Context};
use image::RgbImage;
use kern::auswahl::{Bearbeitung, FotoId, Hintergrund, Rahmen, TextEinst, TextStil};
use kern::zuschnitt::lage;
use kern::zustand::Zustand;
use oberflaeche::bilder::{Bilder, Fassung};

use super::foto::als_foto;
use crate::arbeiter::Arbeiter;

/// Längere Seite, solange nur das Vorschaubild da ist
const KLEIN: u32 = 360;
/// Längere Seite zum großen Foto
const GROSS: u32 = 2048;

/// Alles, wovon der Text eines Fotos abhängt. Ändert sich etwas, entsteht er neu.
#[derive(Clone, Debug, PartialEq)]
struct Grundlage {
    einst: TextEinst,
    stil: Option<TextStil>,
    platz: Option<[f32; 2]>,
    tag: NaiveDate,
    ort: String,
    notiz: String,
    /// Breite und Höhe der Auflage
    ziel: (u32, u32),
    /// Für die Unschärfe zählt auch das Bild darunter
    unter: Option<Box<Unter>>,
}

/// Wovon das Bild unter dem Text abhängt.
#[derive(Clone, Debug, PartialEq)]
struct Unter {
    bearbeitung: Bearbeitung,
    rahmen: Rahmen,
    groesse: (u32, u32),
}

impl Grundlage {
    fn von(z: &Zustand, arbeiter: &Arbeiter, foto: &FotoId) -> Option<Self> {
        let (auswahl, info) = z.aktiv().zip(z.foto(foto))?;
        let gross = arbeiter.foto(foto).and_then(|f| f.as_ref().ok());
        let klein = arbeiter.vorschaubild(foto).and_then(|v| v.as_ref().ok());
        let groesse = match (gross, klein) {
            (Some(gross), _) => gross.groesse,
            _ if info.breite > 0 => (info.breite, info.hoehe),
            (None, Some(klein)) => (klein.breite, klein.hoehe),
            (None, None) => return None,
        };
        let ordner = z.ordner_von(foto);
        let ordner = auswahl
            .ordner
            .iter()
            .find(|o| Some(o.pfad.as_str()) == ordner);
        let bearbeitung = z.bearbeitung(auswahl, foto);
        let verhaeltnis = lage(groesse, &bearbeitung, &auswahl.rahmen).verhaeltnis;
        let seite = if gross.is_some() { GROSS } else { KLEIN } as f32;
        let ziel = [verhaeltnis.min(1.0), 1.0 / verhaeltnis.max(1.0)];
        let [breite, hoehe] = ziel.map(|anteil| ((seite * anteil).round() as u32).max(1));
        let stil = ordner.and_then(|o| o.stil.clone());
        let gilt = stil.as_ref().unwrap_or(&auswahl.text.stil);
        let unscharf = gilt.hintergrund == Hintergrund::Unschaerfe;
        let grundlage = Self {
            einst: auswahl.text.clone(),
            platz: bearbeitung.textplatz,
            tag: info.zeit.date(),
            ort: ordner.map(|o| o.ort.clone()).unwrap_or_default(),
            notiz: bearbeitung.notiz.clone(),
            ziel: (breite, hoehe),
            unter: unscharf.then(|| {
                Box::new(Unter {
                    bearbeitung,
                    rahmen: auswahl.rahmen.clone(),
                    groesse,
                })
            }),
            stil,
        };
        let gilt = grundlage.stil.as_ref().unwrap_or(&grundlage.einst.stil);
        // Ohne Text gibt es nichts zu rechnen
        inhalt(&grundlage.einst, gilt, &grundlage.angaben())?;
        Some(grundlage)
    }

    fn angaben(&self) -> Angaben<'_> {
        Angaben {
            datum: Some(self.tag),
            ort: &self.ort,
            notiz: &self.notiz,
        }
    }

    fn rechnen(&self, quelle: Option<&Quelle>) -> Option<ColorImage> {
        let verhaeltnis = self.ziel.0 as f32 / self.ziel.1 as f32;
        let (stil, angaben) = (self.stil.as_ref(), self.angaben());
        let satz = fuer_foto(&self.einst, stil, self.platz, &angaben, verhaeltnis)?;
        let unter = match (self.unter.as_deref(), quelle) {
            (Some(u), Some(quelle)) => rechnen_aus(
                quelle.bild(),
                u.groesse,
                &u.bearbeitung,
                &u.rahmen,
                self.ziel,
            ),
            _ => RgbImage::new(self.ziel.0, self.ziel.1),
        };
        let auflage = satz.auflage(&unter);
        let groesse = [auflage.width() as usize, auflage.height() as usize];
        Some(ColorImage::from_rgba_premultiplied(groesse, &auflage))
    }
}

enum Quelle {
    Gross(Arc<Foto>),
    Klein(RgbImage),
}

impl Quelle {
    fn von(arbeiter: &Arbeiter, foto: &FotoId) -> Option<Self> {
        if let Some(Ok(gross)) = arbeiter.foto(foto) {
            return Some(Self::Gross(gross.clone()));
        }
        let klein = arbeiter.vorschaubild(foto)?.as_ref().ok()?;
        als_foto(klein).map(Self::Klein)
    }

    fn bild(&self) -> &RgbImage {
        match self {
            Self::Gross(foto) => &foto.bild,
            Self::Klein(bild) => bild,
        }
    }
}

struct Bestellung {
    foto: FotoId,
    grundlage: Grundlage,
    quelle: Option<Quelle>,
}

type Fertig = (FotoId, Grundlage, ColorImage);

pub struct Texte {
    faden: Sender<Vec<Bestellung>>,
    fertig: Receiver<Fertig>,
    /// woraus die Texte auf der Grafikkarte entstanden sind
    da: HashMap<FotoId, Grundlage>,
    /// was der Faden zuletzt rechnen sollte
    bestellt: Vec<(FotoId, Grundlage)>,
}

impl Texte {
    pub fn starten(ctx: Context) -> io::Result<Self> {
        let (faden, bestellungen) = channel();
        let (sender, fertig) = channel();
        std::thread::Builder::new()
            .name("text".into())
            .spawn(move || schreiben(&bestellungen, &sender, &ctx))?;
        Ok(Self {
            faden,
            fertig,
            da: HashMap::new(),
            bestellt: Vec::new(),
        })
    }

    /// Einmal je Bild: Fertiges hochladen, Geändertes bestellen, Überflüssiges freigeben.
    pub fn nachliefern(
        &mut self,
        ctx: &Context,
        z: &Zustand,
        arbeiter: &Arbeiter,
        bilder: &mut Bilder,
        gebraucht: &[(FotoId, Fassung)],
    ) {
        for (foto, grundlage, bild) in self.fertig.try_iter() {
            bilder.setzen(ctx, &foto, Fassung::Text, bild);
            self.da.insert(foto, grundlage);
            ctx.request_repaint();
        }
        let mut offen = Vec::new();
        for (foto, _) in gebraucht.iter().filter(|(_, art)| *art == Fassung::Text) {
            match Grundlage::von(z, arbeiter, foto) {
                Some(grundlage) if self.da.get(foto) == Some(&grundlage) => {}
                Some(grundlage) => offen.push((foto.clone(), grundlage)),
                None => drop(self.da.remove(foto)),
            }
        }
        if offen.iter().any(|neu| !self.bestellt.contains(neu)) {
            let liste = offen.iter().map(|(foto, grundlage)| Bestellung {
                foto: foto.clone(),
                grundlage: grundlage.clone(),
                quelle: (grundlage.unter.as_ref()).and_then(|_| Quelle::von(arbeiter, foto)),
            });
            // Der Faden endet erst mit dem Programm
            let _ = self.faden.send(liste.collect());
        }
        self.bestellt = offen;
        self.da.retain(|f, _| arbeiter.vorschaubild(f).is_some());
        bilder.aufraeumen(Fassung::Text, |f| self.da.contains_key(f));
    }
}

/// Läuft im eigenen Faden. Eine neue Bestellung löst die vorige ab, auch mittendrin.
fn schreiben(bestellungen: &Receiver<Vec<Bestellung>>, fertig: &Sender<Fertig>, ctx: &Context) {
    let mut naechste = bestellungen.recv().ok();
    while let Some(liste) = naechste.take() {
        for b in liste {
            naechste = bestellungen.try_iter().last();
            if naechste.is_some() {
                break;
            }
            let Some(bild) = b.grundlage.rechnen(b.quelle.as_ref()) else {
                continue;
            };
            if fertig.send((b.foto, b.grundlage, bild)).is_err() {
                return;
            }
            ctx.request_repaint();
        }
        if naechste.is_none() {
            naechste = bestellungen.recv().ok();
        }
    }
}
