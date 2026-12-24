//! Sucht zu dem Foto, das gerade dran ist, ein schon behaltenes mit demselben Motiv (S23).

use std::time::Duration;

use eframe::egui::Context;
use kern::auswahl::{Entscheidung, FotoId};
use kern::zustand::{Ansicht, Zustand};
use oberflaeche::bilder::Bilder;

/// So lange gilt eine Antwort (Sekunden). Die Suche geht alle behaltenen Fotos durch.
const GILT: f64 = 0.25;

#[derive(Default)]
pub struct Gleiches {
    /// Foto, Schritte im Verlauf und wann zuletzt gesucht wurde
    zuletzt: Option<(FotoId, usize, f64)>,
}

impl Gleiches {
    /// Einmal je Bild, vor dem Zeichnen.
    pub fn vorbereiten(
        &mut self,
        ctx: &Context,
        z: &Zustand,
        bilder: &mut Bilder,
        suchen: impl FnOnce(&FotoId) -> Option<FotoId>,
    ) {
        let Some((foto, schritte)) = gefragt(z) else {
            self.zuletzt = None;
            return;
        };
        let jetzt = ctx.input(|i| i.time);
        if let Some((fuer, bei, wann)) = &self.zuletzt
            && fuer == foto
            && *bei == schritte
        {
            let rest = wann + GILT - jetzt;
            if rest > 0.0 {
                // Das Bild kann kommen, weil gerade ein Foto fertig gemessen ist. Dann hätte die
                // Suche jetzt ein anderes Ergebnis.
                ctx.request_repaint_after(Duration::from_secs_f64(rest));
                return;
            }
        }
        bilder.schon_behalten_setzen(foto, suchen(foto));
        self.zuletzt = Some((foto.clone(), schritte, jetzt));
    }
}

/// Das Foto, zu dem der Hinweis erscheinen kann, und wie viel bisher entschieden ist.
fn gefragt(z: &Zustand) -> Option<(&FotoId, usize)> {
    if z.ansicht != Ansicht::Aussuchen || z.vergleich.is_some() {
        return None;
    }
    let (auswahl, foto) = (z.aktiv()?, z.aktuell()?);
    let offen = auswahl.entscheidung(foto) != Some(Entscheidung::Ja);
    offen.then_some((foto, auswahl.verlauf.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::RawInput;
    use kern::auswahl::{Auswahl, AuswahlId};
    use kern::zustand::Zeit;

    fn foto(name: &str) -> FotoId {
        FotoId::neu(name, 1, 0)
    }

    fn zustand() -> Zustand {
        let uhr = chrono::NaiveDateTime::default();
        let mut auswahl = Auswahl::neu(AuswahlId("a".into()), uhr);
        auswahl.aktuell = Some(foto("hier"));
        let mut z = Zustand::neu(Default::default(), vec![auswahl], Zeit { ms: 0, uhr });
        z.offen = Some(AuswahlId("a".into()));
        z.ansicht = Ansicht::Aussuchen;
        z
    }

    /// Ein Bild zu dieser Zeit. Sagt, ob gesucht wurde.
    fn bild(
        g: &mut Gleiches,
        z: &Zustand,
        bilder: &mut Bilder,
        zeit: f64,
        fund: Option<&str>,
    ) -> bool {
        let mut gesucht = false;
        let eingabe = RawInput {
            time: Some(zeit),
            ..Default::default()
        };
        let ctx = Context::default();
        let mut aus = ctx.run_ui(eingabe, |ui| {
            g.vorbereiten(ui.ctx(), z, bilder, |_| {
                gesucht = true;
                fund.map(foto)
            });
        });
        aus.textures_delta.clear();
        gesucht
    }

    #[test]
    fn gesucht_wird_je_foto_und_danach_nur_ab_und_zu() {
        let (mut g, mut z, mut bilder) = (Gleiches::default(), zustand(), Bilder::default());
        assert!(bild(&mut g, &z, &mut bilder, 1.0, None));
        assert_eq!(bilder.schon_behalten(&foto("hier")), None);
        assert!(!bild(&mut g, &z, &mut bilder, 1.1, Some("dort")));
        // Erst jetzt sind beide gemessen
        assert!(bild(&mut g, &z, &mut bilder, 1.3, Some("dort")));
        assert_eq!(bilder.schon_behalten(&foto("hier")), Some(&foto("dort")));
        assert_eq!(bilder.schon_behalten(&foto("dort")), None);
        // Ein anderes Foto wartet nicht
        z.auswahlen[0].aktuell = Some(foto("neu"));
        assert!(bild(&mut g, &z, &mut bilder, 1.31, None));
        assert_eq!(bilder.schon_behalten(&foto("neu")), None);
    }

    #[test]
    fn nur_beim_aussuchen_und_nicht_zu_einem_ja() {
        let (mut g, mut z, mut bilder) = (Gleiches::default(), zustand(), Bilder::default());
        z.ansicht = Ansicht::Ansehen;
        assert!(!bild(&mut g, &z, &mut bilder, 1.0, None));
        z.ansicht = Ansicht::Aussuchen;
        let stand = z.auswahlen[0].fotos.entry(foto("hier")).or_default();
        stand.entscheidung = Some(Entscheidung::Ja);
        assert!(!bild(&mut g, &z, &mut bilder, 2.0, None));
        stand_nein(&mut z);
        assert!(bild(&mut g, &z, &mut bilder, 3.0, None));
    }

    fn stand_nein(z: &mut Zustand) {
        let stand = z.auswahlen[0].fotos.entry(foto("hier")).or_default();
        stand.entscheidung = Some(Entscheidung::Nein);
    }
}
