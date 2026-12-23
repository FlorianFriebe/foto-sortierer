//! Kennungen umstellen, wenn ein Fotoordner jetzt woanders liegt.
//!
//! Umgestellt wird immer durch Vertauschen von je zwei Kennungen. Dabei kann nichts überschrieben
//! werden: Steht unter der neuen schon etwas, kommt es unter die alte. Noch einmal vertauscht ist
//! alles wieder, wie es war.
//!
//! Der Zielordner merkt sich fertige Bilder unter der Kennung ihres Fotos. Diese Liste bleibt beim
//! Umstellen unberührt, stattdessen merkt sich [`FotoStand::im_ziel`](crate::auswahl::FotoStand),
//! wie das Foto dort heißt. So passt der Zielordner zum neuen Stand und ebenso zum alten, falls
//! sich der neue nicht sichern ließ.

use std::collections::{BTreeSet, HashMap};

use crate::auswahl::{Auswahl, FotoId};

/// Unter welchen Kennungen der Zielordner die Fotos einer Auswahl führt.
#[derive(Clone, Debug, Default)]
pub struct Zielkennungen {
    /// Nur Fotos, die dort anders heißen
    hin: HashMap<FotoId, FotoId>,
    zurueck: HashMap<FotoId, FotoId>,
}

impl Zielkennungen {
    pub fn von(auswahl: &Auswahl) -> Self {
        // Jede Kennung gilt nur für ein Foto, auch wenn in der Datei etwas anderes steht.
        let mut vergeben: HashMap<&FotoId, &FotoId> = HashMap::new();
        for (foto, stand) in &auswahl.fotos {
            if let Some(kennung) = &stand.im_ziel {
                vergeben.entry(kennung).or_insert(foto);
            }
        }
        let mut hin = HashMap::new();
        if vergeben.is_empty() {
            return Self::default();
        }
        for (foto, stand) in &auswahl.fotos {
            let eigene = stand.im_ziel.as_ref();
            let kennung = match eigene.filter(|k| vergeben.get(k) == Some(&foto)) {
                Some(kennung) => kennung,
                None => {
                    // Liegt am alten Ort wieder ein Foto, ist seine Kennung vielleicht noch für
                    // das umgezogene vergeben. Dann nimmt es, was dieses frei gelassen hat.
                    let mut frei = foto;
                    while let Some(weiter) = vergeben.get(frei) {
                        frei = weiter;
                    }
                    frei
                }
            };
            if kennung != foto {
                hin.insert(foto.clone(), kennung.clone());
            }
        }
        let zurueck = hin.iter().map(|(f, k)| (k.clone(), f.clone())).collect();
        Self { hin, zurueck }
    }

    /// Heißen alle Fotos im Zielordner wie im Stand?
    pub fn gleich(&self) -> bool {
        self.hin.is_empty()
    }

    /// Kennung, unter der der Zielordner das Foto führt.
    pub fn im_ziel<'a>(&'a self, foto: &'a FotoId) -> &'a FotoId {
        self.hin.get(foto).unwrap_or(foto)
    }

    /// Das Foto, das der Zielordner unter dieser Kennung führt. `None`, wenn es keinem mehr gehört.
    pub fn foto<'a>(&'a self, kennung: &'a FotoId) -> Option<&'a FotoId> {
        let selbst = (!self.hin.contains_key(kennung)).then_some(kennung);
        self.zurueck.get(kennung).or(selbst)
    }
}

/// Alle Kennungen, zu denen sich die Auswahl etwas merkt.
pub(crate) fn bekannte(auswahl: &Auswahl) -> BTreeSet<FotoId> {
    let mut bekannt: BTreeSet<_> = auswahl.fotos.keys().cloned().collect();
    bekannt.extend(auswahl.aktuell.clone());
    for schritt in &mut auswahl.verlauf.clone() {
        schritt.kennungen(&mut |foto| {
            bekannt.insert(foto.clone());
        });
    }
    bekannt
}

/// Vertauscht je zwei Kennungen im ganzen Stand, auch im Verlauf. Kommt eine Kennung in mehreren
/// Paaren vor, zählt nur das erste.
pub(crate) fn vertauschen(auswahl: &mut Auswahl, paare: &[(FotoId, FotoId)]) {
    let kennungen = Zielkennungen::von(auswahl);
    let mut tausch = HashMap::new();
    for (a, b) in paare {
        if a != b && !tausch.contains_key(a) && !tausch.contains_key(b) {
            tausch.insert(a.clone(), b.clone());
            tausch.insert(b.clone(), a.clone());
        }
    }
    let umstellen = |foto: &mut FotoId| {
        if let Some(neu) = tausch.get(foto) {
            foto.clone_from(neu);
        }
    };
    auswahl.fotos = std::mem::take(&mut auswahl.fotos)
        .into_iter()
        .map(|(mut foto, mut stand)| {
            let kennung = kennungen.im_ziel(&foto).clone();
            umstellen(&mut foto);
            stand.im_ziel = (kennung != foto).then_some(kennung);
            (foto, stand)
        })
        .collect();
    if let Some(aktuell) = &mut auswahl.aktuell {
        umstellen(aktuell);
    }
    for schritt in &mut auswahl.verlauf {
        schritt.kennungen(&mut |foto| umstellen(foto));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auswahl::{AuswahlId, Entscheidung, FotoStand};
    use chrono::NaiveDate;

    fn id(name: &str) -> FotoId {
        FotoId::neu(name, 1, 1)
    }

    fn auswahl(fotos: &[&str]) -> Auswahl {
        let uhr = NaiveDate::from_ymd_opt(2026, 7, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let mut a = Auswahl::neu(AuswahlId("a".into()), uhr);
        for name in fotos {
            let stand = FotoStand {
                entscheidung: Some(Entscheidung::Ja),
                datei: Some(format!("Quer/{name}.jpg")),
                ..FotoStand::default()
            };
            a.fotos.insert(id(name), stand);
        }
        a
    }

    #[test]
    fn vertauschen_verliert_nichts_und_hebt_sich_auf() {
        let mut a = auswahl(&["a", "b", "c"]);
        let vorher = a.clone();
        let paare = [(id("a"), id("b")), (id("c"), id("d")), (id("b"), id("c"))];
        vertauschen(&mut a, &paare);
        assert_eq!(a.fotos.len(), 3);
        assert_eq!(a.fotos[&id("b")].datei, vorher.fotos[&id("a")].datei);
        assert_eq!(a.fotos[&id("a")].datei, vorher.fotos[&id("b")].datei);
        assert_eq!(a.fotos[&id("d")].datei, vorher.fotos[&id("c")].datei);
        vertauschen(&mut a, &paare);
        assert_eq!(a, vorher);
    }

    /// Im Zielordner heißt jedes Foto nach jedem Umzug wie beim Ablegen, und nie zwei gleich.
    #[test]
    fn kennung_im_ziel_bleibt_auch_nach_mehreren_umzuegen() {
        let mut a = auswahl(&["a"]);
        vertauschen(&mut a, &[(id("a"), id("b"))]);
        // Am alten Ort liegt wieder ein Foto und wird neu entschieden.
        a.fotos.insert(id("a"), FotoStand::default());
        let k = Zielkennungen::von(&a);
        assert_eq!(k.im_ziel(&id("b")), &id("a"));
        assert_eq!(k.im_ziel(&id("a")), &id("b"));
        assert_eq!(k.foto(&id("a")), Some(&id("b")));

        vertauschen(&mut a, &[(id("b"), id("c"))]);
        a.fotos.insert(id("b"), FotoStand::default());
        let k = Zielkennungen::von(&a);
        assert_eq!(k.im_ziel(&id("c")), &id("a"));
        assert_eq!(k.im_ziel(&id("a")), &id("b"));
        assert_eq!(k.im_ziel(&id("b")), &id("c"));
        for foto in a.fotos.keys() {
            assert_eq!(k.foto(k.im_ziel(foto)), Some(foto));
        }

        // Ein Bild, dessen Foto keinen Eintrag mehr hat, gehört keinem anderen.
        a.fotos.remove(&id("b"));
        let k = Zielkennungen::von(&a);
        assert_eq!(k.foto(&id("c")), None);
        assert_eq!(k.foto(&id("b")), Some(&id("a")));
    }
}
