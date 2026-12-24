//! Alle Bilder, die gerade auf der Grafikkarte liegen. Geladen werden sie von den Arbeitern.

use std::cell::RefCell;
use std::collections::HashMap;

use egui::{Context, ImageData, TextureHandle, TextureOptions, load::SizedTexture};
use kern::auswahl::{Farbe, FotoId};

/// Welches Bild eines Fotos gemeint ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fassung {
    /// Vorschaubild, höchstens 360 Punkte lang, aufrecht und unbearbeitet
    Klein,
    /// zum Anzeigen, höchstens 2048 Punkte lang, aufrecht und unbearbeitet
    Original,
    /// wie [`Self::Original`], mit Licht und Farbe. Drehen und Zuschneiden macht erst das Zeichnen
    Bearbeitet,
    /// wie [`Self::Klein`], mit Licht und Farbe
    KleinBearbeitet,
    /// wie [`Self::Klein`], in Graustufen für abgelehnte Fotos in der Vorschauleiste
    KleinGrau,
    /// blass und weich, liegt hinter dem Foto, das gerade dran ist
    Dahinter,
    /// was bei „Ganz“ neben dem Foto zu sehen ist, in der Form des fertigen Bildes
    Rand,
    /// Text auf dem fertigen Bild, sonst durchsichtig
    Text,
}

impl Fassung {
    /// Lädt oder rechnet das Programm, sobald eine Ansicht danach fragt.
    const fn auf_anfrage(self) -> bool {
        matches!(
            self,
            Self::Klein | Self::KleinGrau | Self::Dahinter | Self::Rand | Self::Text
        )
    }
}

#[derive(Default)]
struct Eintrag {
    bilder: HashMap<Fassung, TextureHandle>,
    fehler: Option<String>,
}

/// Bilder nach Foto und Fassung. Das Programm füllt sie, die Ansichten lesen nur.
#[derive(Default)]
pub struct Bilder {
    fotos: HashMap<FotoId, Eintrag>,
    /// was beim letzten Zeichnen gebraucht wurde, auch noch Fehlendes
    gebraucht: RefCell<Vec<(FotoId, Fassung)>>,
    /// ein Foto und das schon behaltene mit demselben Motiv
    gleiches: Option<(FotoId, FotoId)>,
    /// das schärfste der Fotos, die gerade verglichen werden
    schaerfstes: Option<FotoId>,
    /// die häufigsten Farben eines Fotos
    farben: Option<(FotoId, Vec<Farbe>)>,
}

impl Bilder {
    /// `None`, solange das Bild noch geladen wird oder nicht lesbar ist. Fehlt ein Vorschaubild
    /// oder etwas, das daraus entsteht, wird es dadurch angefordert. Ein Befehl ist nicht nötig.
    pub fn holen(&self, foto: &FotoId, fassung: Fassung) -> Option<SizedTexture> {
        if fassung.auf_anfrage() {
            let mut gebraucht = self.gebraucht.borrow_mut();
            if !gebraucht
                .iter()
                .any(|(f, art)| f == foto && *art == fassung)
            {
                gebraucht.push((foto.clone(), fassung));
            }
        }
        let bild = self.fotos.get(foto)?.bilder.get(&fassung)?;
        Some(SizedTexture::from_handle(bild))
    }

    /// Das beste Bild, das schon da ist: groß vor klein, bearbeitet vor dem Original.
    pub fn bestes(&self, foto: &FotoId) -> Option<SizedTexture> {
        use Fassung::{Bearbeitet, Klein, KleinBearbeitet, Original};
        self.erstes(foto, [Bearbeitet, Original, KleinBearbeitet, Klein])
    }

    /// Das beste Bild ohne Licht und Farbe, für „Vorher“.
    pub fn unbearbeitet(&self, foto: &FotoId) -> Option<SizedTexture> {
        self.erstes(foto, [Fassung::Original, Fassung::Klein])
    }

    fn erstes<const N: usize>(&self, foto: &FotoId, arten: [Fassung; N]) -> Option<SizedTexture> {
        arten.into_iter().find_map(|art| self.holen(foto, art))
    }

    /// Was seit der letzten Frage zu sehen war und auf Anfrage entsteht, in dieser Reihenfolge.
    pub fn gebraucht(&self) -> Vec<(FotoId, Fassung)> {
        self.gebraucht.take()
    }

    pub fn da(&self, foto: &FotoId, fassung: Fassung) -> bool {
        let eintrag = self.fotos.get(foto);
        eintrag.is_some_and(|e| e.bilder.contains_key(&fassung))
    }

    /// Warum sich ein Foto nicht lesen lässt.
    pub fn fehler(&self, foto: &FotoId) -> Option<&str> {
        self.fotos.get(foto)?.fehler.as_deref()
    }

    /// Ein schon behaltenes Foto mit demselben Motiv (S23). Bekannt ist es nur für das Foto, das
    /// gerade dran ist, und erst, wenn das Programm beide verglichen hat.
    pub fn schon_behalten(&self, foto: &FotoId) -> Option<&FotoId> {
        let (hier, anderes) = self.gleiches.as_ref()?;
        (hier == foto).then_some(anderes)
    }

    pub fn schon_behalten_setzen(&mut self, foto: &FotoId, anderes: Option<FotoId>) {
        self.gleiches = anderes.map(|anderes| (foto.clone(), anderes));
    }

    /// Ob es unter den Fotos, die gerade verglichen werden, am schärfsten ist (S22).
    pub fn am_schaerfsten(&self, foto: &FotoId) -> bool {
        self.schaerfstes.as_ref() == Some(foto)
    }

    /// `None`, solange das nicht feststeht oder keins heraussticht.
    pub fn schaerfstes_setzen(&mut self, foto: Option<FotoId>) {
        self.schaerfstes = foto;
    }

    /// Die häufigsten Farben eines Fotos, für die Farbauswahl. Bekannt sind sie nur für das Foto,
    /// das gerade dran ist, und nur, solange am Text gearbeitet wird.
    pub fn farben(&self, foto: &FotoId) -> Option<&[Farbe]> {
        let (hier, farben) = self.farben.as_ref()?;
        (hier == foto).then_some(farben.as_slice())
    }

    pub fn farben_setzen(&mut self, foto: &FotoId, farben: Vec<Farbe>) {
        self.farben = Some((foto.clone(), farben));
    }

    /// Legt ein Bild ab. Ein vorhandenes wird ohne Flackern ersetzt.
    pub fn setzen(
        &mut self,
        ctx: &Context,
        foto: &FotoId,
        fassung: Fassung,
        bild: impl Into<ImageData>,
    ) {
        let eintrag = self.fotos.entry(foto.clone()).or_default();
        eintrag.fehler = None;
        match eintrag.bilder.get_mut(&fassung) {
            Some(vorhanden) => vorhanden.set(bild, TextureOptions::LINEAR),
            None => {
                let name = format!("{fassung:?} {foto:?}");
                let neu = ctx.load_texture(name, bild, TextureOptions::LINEAR);
                eintrag.bilder.insert(fassung, neu);
            }
        }
    }

    pub fn fehler_setzen(&mut self, foto: &FotoId, grund: String) {
        self.fotos.entry(foto.clone()).or_default().fehler = Some(grund);
    }

    /// Gibt den Speicher aller Bilder dieser Fassung frei, die `behalten` nicht nennt.
    pub fn aufraeumen(&mut self, fassung: Fassung, behalten: impl Fn(&FotoId) -> bool) {
        for (foto, eintrag) in &mut self.fotos {
            if !behalten(foto) {
                eintrag.bilder.remove(&fassung);
            }
        }
        self.fotos
            .retain(|_, e| !e.bilder.is_empty() || e.fehler.is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, ColorImage};

    #[test]
    fn das_beste_bild_zaehlt_und_aufraeumen_gibt_frei() {
        let ctx = Context::default();
        let foto = FotoId::neu("D:\\a.jpg", 1, 0);
        let bild = |breite| ColorImage::filled([breite, 2], Color32::RED);
        let mut bilder = Bilder::default();
        assert_eq!(bilder.bestes(&foto), None);
        for (fassung, breite) in [
            (Fassung::Klein, 3),
            (Fassung::Original, 6),
            (Fassung::Bearbeitet, 9),
        ] {
            bilder.setzen(&ctx, &foto, fassung, bild(breite));
            assert_eq!(bilder.bestes(&foto).map(|b| b.size.x), Some(breite as f32));
        }
        bilder.aufraeumen(Fassung::Bearbeitet, |_| false);
        bilder.aufraeumen(Fassung::Original, |f| *f == foto);
        assert_eq!(bilder.bestes(&foto).map(|b| b.size.x), Some(6.0));
        assert_eq!(bilder.gebraucht(), [(foto.clone(), Fassung::Klein)]);
        assert!(bilder.gebraucht().is_empty());
        bilder.fehler_setzen(&foto, "Datei fehlt".into());
        assert_eq!(bilder.fehler(&foto), Some("Datei fehlt"));
    }
}
