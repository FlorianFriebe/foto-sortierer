//! Bringt fertige Fotos auf die Grafikkarte, damit die Ansichten sie zeigen können (B24).
//!
//! Zuerst erscheint das Vorschaubild, dann das große. Beide liegen genau gleich, deshalb wird das
//! Foto nur schärfer. Mit Licht und Farbe rechnet ein eigener Faden, damit kein Regler ruckelt.

use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use ablage::zwischen::Vorschau;
use bild::auswerten::Urteil;
use bild::laden::Foto;
use bild::licht::schreiben;
use bild::vorschau::{belichtet, dahinter, neutral, rand};
use eframe::egui::{Color32, ColorImage, Context};
use image::RgbImage;
use kern::auswahl::{Bearbeitung, FotoId, Licht, Rahmen};
use kern::einstellungen::NaechstesFoto;
use kern::zustand::Zustand;
use oberflaeche::bilder::{Bilder, Fassung};

use super::text::Texte;
use crate::arbeiter::Arbeiter;

/// So viele Zusätze entstehen höchstens zwischen zwei Bildern, der Rest danach.
const JE_BILD: usize = 3;

fn als_bild(bild: &RgbImage) -> ColorImage {
    let groesse = [bild.width() as usize, bild.height() as usize];
    ColorImage::from_rgb(groesse, bild.as_raw())
}

pub(super) fn als_foto(v: &Vorschau) -> Option<RgbImage> {
    RgbImage::from_raw(v.breite, v.hoehe, v.rgb.clone())
}

/// Woraus ein Zusatz entstanden ist. Ändert es sich, entsteht er neu.
#[derive(Clone, Debug, PartialEq)]
enum Grundlage {
    Licht(Licht),
    Grau,
    Rand(Box<Bearbeitung>, Box<Rahmen>),
    Dahinter(NaechstesFoto, Schaerfe),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Schaerfe {
    Klein,
    Gross,
}

struct Belichten {
    foto: FotoId,
    licht: Licht,
    bild: Arc<Foto>,
}

type Belichtet = (FotoId, Licht, ColorImage);

/// „Am schärfsten“ unter den Fotos, die gerade verglichen werden.
fn schaerfstes(z: &Zustand, arbeiter: &Arbeiter) -> Option<FotoId> {
    let fotos = &z.vergleich.as_ref()?.fotos;
    let urteile = arbeiter.urteile(fotos);
    let nr = urteile.iter().position(|u| *u == Urteil::AmSchaerfsten)?;
    fotos.get(nr).cloned()
}

pub struct Anzeige {
    zusaetze: HashMap<(FotoId, Fassung), Grundlage>,
    faden: Sender<Vec<Belichten>>,
    fertig: Receiver<Belichtet>,
    /// was der Faden zuletzt rechnen sollte
    bestellt: Vec<(FotoId, Licht)>,
    texte: Texte,
}

impl Anzeige {
    pub fn starten(ctx: Context) -> io::Result<Self> {
        let (faden, bestellungen) = channel::<Vec<Belichten>>();
        let (sender, fertig) = channel();
        let texte = Texte::starten(ctx.clone())?;
        std::thread::Builder::new()
            .name("licht".into())
            .spawn(move || belichten(&bestellungen, &sender, &ctx))?;
        Ok(Self {
            zusaetze: HashMap::new(),
            faden,
            fertig,
            bestellt: Vec::new(),
            texte,
        })
    }

    /// Einmal je Bild, vor dem Zeichnen: Neues hochladen, Überholtes freigeben.
    pub fn vorbereiten(
        &mut self,
        ctx: &Context,
        z: &Zustand,
        arbeiter: &Arbeiter,
        bilder: &mut Bilder,
    ) {
        while let Ok((foto, licht, bild)) = self.fertig.try_recv() {
            // Vielleicht ist es inzwischen nicht mehr da
            if arbeiter.foto(&foto).is_some() {
                bilder.setzen(ctx, &foto, Fassung::Bearbeitet, bild);
                self.merken(foto, Fassung::Bearbeitet, Grundlage::Licht(licht));
            }
        }
        let mut hochgeladen = false;
        for (foto, ergebnis) in arbeiter.fotos() {
            let geladen = match ergebnis {
                Err(grund) => {
                    bilder.fehler_setzen(foto, grund.to_string());
                    continue;
                }
                Ok(geladen) => geladen,
            };
            // Mit Licht das Original erst danach, sonst springt die Helligkeit
            let warten = !neutral(&licht(z, foto)) && !bilder.da(foto, Fassung::Bearbeitet);
            if warten || bilder.da(foto, Fassung::Original) {
                continue;
            }
            // Höchstens ein großes je Bild, damit nichts ruckelt
            if hochgeladen {
                ctx.request_repaint();
            } else {
                bilder.setzen(ctx, foto, Fassung::Original, als_bild(&geladen.bild));
                hochgeladen = true;
            }
        }
        bilder.schaerfstes_setzen(schaerfstes(z, arbeiter));
        self.licht_bestellen(z, arbeiter);
        bilder.aufraeumen(Fassung::Original, |f| arbeiter.foto(f).is_some());
        bilder.aufraeumen(Fassung::Bearbeitet, |f| {
            arbeiter.foto(f).is_some() && !neutral(&licht(z, f))
        });
        self.vergessen(bilder);
    }

    /// Einmal je Bild, nach dem Zeichnen: Was zu sehen war, wird geladen oder gleich gezeigt.
    pub fn nachliefern(
        &mut self,
        ctx: &Context,
        z: &Zustand,
        arbeiter: &mut Arbeiter,
        bilder: &mut Bilder,
    ) {
        // Ein Regler wirkt so schon im nächsten Bild
        self.licht_bestellen(z, arbeiter);
        let gebraucht = bilder.gebraucht();
        self.texte.nachliefern(ctx, z, arbeiter, bilder, &gebraucht);
        let klein = |art: &Fassung| *art == Fassung::Klein;
        let infos: Vec<_> = gebraucht
            .iter()
            .filter(|(_, art)| klein(art))
            .filter_map(|(f, _)| z.foto(f))
            .collect();
        arbeiter.vorschaubilder_wuenschen(&infos);
        let mut uebrig = JE_BILD;
        for (foto, art) in gebraucht {
            let vorschau = match arbeiter.vorschaubild(&foto) {
                Some(Ok(vorschau)) => vorschau,
                Some(Err(grund)) => {
                    bilder.fehler_setzen(&foto, grund.to_string());
                    continue;
                }
                None => continue,
            };
            if klein(&art)
                && !bilder.da(&foto, Fassung::Klein)
                && let Some(bild) = als_foto(vorschau)
            {
                bilder.setzen(ctx, &foto, Fassung::Klein, als_bild(&bild));
                ctx.request_repaint();
            }
            // Zu jedem Vorschaubild gehört auch eines mit Licht
            let art = if klein(&art) {
                Fassung::KleinBearbeitet
            } else {
                art
            };
            let Some(grundlage) = grundlage(z, arbeiter, &foto, art) else {
                continue;
            };
            let platz = (foto, art);
            if self.zusaetze.get(&platz) == Some(&grundlage) {
                continue;
            }
            if uebrig == 0 {
                ctx.request_repaint();
                break;
            }
            uebrig -= 1;
            let (foto, art) = platz;
            if let Some(bild) = zusatz(z, arbeiter, &foto, vorschau, &grundlage) {
                bilder.setzen(ctx, &foto, art, als_bild(&bild));
                ctx.request_repaint();
            }
            self.merken(foto, art, grundlage);
        }
        for art in [
            Fassung::Klein,
            Fassung::KleinGrau,
            Fassung::Dahinter,
            Fassung::Rand,
        ] {
            bilder.aufraeumen(art, |f| arbeiter.vorschaubild(f).is_some());
        }
        bilder.aufraeumen(Fassung::KleinBearbeitet, |f| {
            arbeiter.vorschaubild(f).is_some() && !neutral(&licht(z, f))
        });
        self.vergessen(bilder);
    }

    fn merken(&mut self, foto: FotoId, art: Fassung, grundlage: Grundlage) {
        self.zusaetze.insert((foto, art), grundlage);
    }

    fn vergessen(&mut self, bilder: &Bilder) {
        self.zusaetze.retain(|(f, art), _| bilder.da(f, *art));
    }

    /// Lässt rechnen, wo das große Bild noch nicht zu Licht und Farbe passt.
    fn licht_bestellen(&mut self, z: &Zustand, arbeiter: &Arbeiter) {
        let geladen = arbeiter.fotos().filter_map(|(foto, ergebnis)| {
            let (licht, bild) = (licht(z, foto), ergebnis.as_ref().ok()?);
            (!neutral(&licht)).then(|| Belichten {
                foto: foto.clone(),
                licht,
                bild: bild.clone(),
            })
        });
        let mut liste: Vec<_> = geladen.collect();
        // Zuerst das Foto, das gerade zu sehen ist
        liste.sort_by_key(|b| z.aktuell() != Some(&b.foto));
        self.bestellen(liste);
    }

    fn bestellen(&mut self, mut liste: Vec<Belichten>) {
        liste.retain(|b| {
            let da = self.zusaetze.get(&(b.foto.clone(), Fassung::Bearbeitet));
            da != Some(&Grundlage::Licht(b.licht))
        });
        let neu: Vec<_> = liste.iter().map(|b| (b.foto.clone(), b.licht)).collect();
        if !neu.is_empty() && neu.iter().any(|n| !self.bestellt.contains(n)) {
            // Der Faden endet erst mit dem Programm
            let _ = self.faden.send(liste);
        }
        self.bestellt = neu;
    }
}

fn licht(z: &Zustand, foto: &FotoId) -> Licht {
    z.aktiv()
        .map(|a| z.bearbeitung(a, foto).licht)
        .unwrap_or_default()
}

/// Woraus dieser Zusatz jetzt entstehen müsste. `None`, wenn es ihn nicht braucht.
fn grundlage(z: &Zustand, arbeiter: &Arbeiter, foto: &FotoId, art: Fassung) -> Option<Grundlage> {
    match art {
        Fassung::KleinBearbeitet => {
            let licht = licht(z, foto);
            (!neutral(&licht)).then_some(Grundlage::Licht(licht))
        }
        Fassung::KleinGrau => Some(Grundlage::Grau),
        Fassung::Dahinter => {
            let wie = z.einstellungen.aussehen.naechstes_foto;
            let gross = matches!(arbeiter.foto(foto), Some(Ok(_)));
            let schaerfe = if gross && wie == NaechstesFoto::Deutlicher {
                Schaerfe::Gross
            } else {
                Schaerfe::Klein
            };
            (wie != NaechstesFoto::GarNicht).then_some(Grundlage::Dahinter(wie, schaerfe))
        }
        Fassung::Rand => {
            let auswahl = z.aktiv()?;
            let bearbeitung = z.bearbeitung(auswahl, foto);
            let rahmen = auswahl.rahmen.clone();
            Some(Grundlage::Rand(Box::new(bearbeitung), Box::new(rahmen)))
        }
        _ => None,
    }
}

fn zusatz(
    z: &Zustand,
    arbeiter: &Arbeiter,
    foto: &FotoId,
    vorschau: &Vorschau,
    grundlage: &Grundlage,
) -> Option<RgbImage> {
    let klein = als_foto(vorschau)?;
    match grundlage {
        Grundlage::Licht(licht) => Some(belichtet(&klein, licht)),
        Grundlage::Grau => Some(dahinter(&klein, 0.0, false)),
        Grundlage::Dahinter(NaechstesFoto::Deutlicher, schaerfe) => {
            match (schaerfe, arbeiter.foto(foto)) {
                (Schaerfe::Gross, Some(Ok(gross))) => Some(dahinter(&gross.bild, 0.7, false)),
                _ => Some(dahinter(&klein, 0.7, false)),
            }
        }
        Grundlage::Dahinter(..) => Some(dahinter(&klein, 0.35, true)),
        Grundlage::Rand(bearbeitung, rahmen) => {
            let info = z.foto(foto)?;
            let groesse = match info.breite {
                0 => klein.dimensions(),
                breite => (breite, info.hoehe),
            };
            rand(&klein, groesse, bearbeitung, rahmen)
        }
    }
}

/// Läuft im eigenen Faden. Eine neue Bestellung löst die vorige ab, auch mittendrin.
fn belichten(bestellungen: &Receiver<Vec<Belichten>>, fertig: &Sender<Belichtet>, ctx: &Context) {
    let mut naechste = bestellungen.recv().ok();
    while let Some(liste) = naechste.take() {
        for b in liste {
            naechste = bestellungen.try_iter().last();
            if naechste.is_some() {
                break;
            }
            let foto = &b.bild.bild;
            let groesse = [foto.width() as usize, foto.height() as usize];
            let mut bild = ColorImage::filled(groesse, Color32::BLACK);
            schreiben(foto, &b.licht, bild.as_raw_mut());
            if fertig.send((b.foto, b.licht, bild)).is_err() {
                return;
            }
            ctx.request_repaint();
        }
        if naechste.is_none() {
            naechste = bestellungen.recv().ok();
        }
    }
}
