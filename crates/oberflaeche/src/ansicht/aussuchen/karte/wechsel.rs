//! Was geschieht, wenn ein anderes Foto dran ist: Das alte fliegt weg oder kommt zurück.

use egui::{Context, Rect, pos2, vec2};
use kern::{
    auswahl::{AuswahlId, Entscheidung, FotoId},
    einstellungen::JaWeg,
    verlauf::Schritt,
    zustand::Zustand,
};

use super::{Auftritt, Lauf, Merk, Schein, decke, groesse_dahinter};
use crate::{
    Aussehen,
    ansicht::Blatt,
    bewegung::{Bewegung, Kurve},
    flug::{Ende, Weg},
};

/// Woran zu erkennen ist, was seit dem letzten Bild geschah.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stand {
    auswahl: AuswahlId,
    foto: Option<FotoId>,
    schritte: usize,
    /// das zuletzt entschiedene Foto
    letztes: Option<(FotoId, Entscheidung)>,
}

impl Stand {
    fn von(z: &Zustand) -> Option<Self> {
        let auswahl = z.aktiv()?;
        let letztes = match auswahl.verlauf.last() {
            Some(Schritt::Entschieden { vorher, .. }) => auswahl
                .entscheidung(&vorher.foto)
                .map(|e| (vorher.foto.clone(), e)),
            _ => None,
        };
        Some(Self {
            auswahl: auswahl.id.clone(),
            foto: auswahl.aktuell.clone(),
            schritte: auswahl.verlauf.len(),
            letztes,
        })
    }
}

impl Merk {
    pub(super) fn wechsel(&mut self, ctx: &Context, blatt: &mut Blatt<'_>) {
        let z = blatt.z;
        let neu = Stand::von(z);
        let alt = std::mem::replace(&mut self.stand, neu.clone());
        let (Some(alt), Some(neu)) = (alt, neu) else {
            return;
        };
        if blatt.fluege.neu() || alt.auswahl != neu.auswahl {
            *self = Self {
                stand: Some(neu),
                leser: std::mem::take(&mut self.leser),
                fluege: self.fluege,
                ..Self::default()
            };
            return;
        }
        if alt.foto == neu.foto && alt.schritte == neu.schritte {
            return;
        }
        let takt = Aussehen::von(ctx).takt;
        let jetzt = ctx.input(|i| i.time);
        let mut dahinter = self
            .dahinter
            .take_if(|(foto, _)| alt.foto != neu.foto && Some(&*foto) == neu.foto.as_ref());
        // Wer nur das Foto oder andere bearbeitet, entscheidet nichts. Dann fliegt auch nichts weg.
        let bearbeitet = matches!(
            z.aktiv().and_then(|a| a.verlauf.last()),
            Some(
                Schritt::Begradigt { .. }
                    | Schritt::Zurueckgesetzt { .. }
                    | Schritt::Uebertragen { .. }
            )
        );
        if neu.schritte > alt.schritte && !bearbeitet {
            let entscheidung = alt.foto.as_ref().and_then(|f| z.aktiv()?.entscheidung(f));
            if let Some(entscheidung) = entscheidung {
                self.abfliegen(ctx, blatt, entscheidung);
            }
        } else if neu.schritte < alt.schritte {
            dahinter = None;
            if let Some((foto, entscheidung)) = alt.letztes
                && Some(&foto) == neu.foto.as_ref()
            {
                self.zurueck = Some(self.herkunft(ctx, blatt, entscheidung));
            }
        }
        self.abflug = None;
        if alt.foto == neu.foto {
            return;
        }
        let gezogen = self.weg.wert(jetzt).abs();
        self.weg = Bewegung::bei(0.0);
        self.auftritt = Some(match dahinter {
            Some(_) => Auftritt::VonHinten {
                groesse: groesse_dahinter(gezogen),
                decke: decke(z, gezogen),
                wachsen: Lauf::neu(jetzt, 500.0, &takt),
                aufdecken: Lauf::neu(jetzt, 300.0, &takt),
            },
            None => Auftritt::Neu(Lauf::neu(jetzt, 320.0, &takt)),
        });
        if self.zurueck.is_some() {
            self.auftritt = None;
        }
    }

    fn abfliegen(&mut self, ctx: &Context, blatt: &mut Blatt<'_>, entscheidung: Entscheidung) {
        let takt = Aussehen::von(ctx).takt;
        let jetzt = ctx.input(|i| i.time);
        let ja = entscheidung == Entscheidung::Ja;
        let seite = if ja { 1.0 } else { -1.0 };
        let halten = if takt.steht() { 0.0 } else { 0.16 };
        self.schein = Schein {
            wert: if takt.steht() { 0.0 } else { seite },
            ausklang: Lauf::neu(jetzt + halten, 420.0, &takt),
        };
        let weg = self.abflug.unwrap_or_else(|| self.weg.wert(jetzt));
        let Some(alt) = self.gezeigt.take() else {
            return;
        };
        let von = alt.lage.translate(vec2(weg, 0.0));
        let beginn = Ende {
            drehung: weg / 80.0,
            deckkraft: 1.0,
            ecken: alt.ecken,
        };
        let zur_auswahl = blatt.z.einstellungen.bedienung.ja_weg == JaWeg::ZurAuswahl;
        let stapel = blatt
            .fluege
            .zuletzt("stapel")
            .filter(|_| ja && zur_auswahl && !blatt.z.vollansicht);
        let (nach, weg) = match stapel {
            Some(stapel) => (
                Rect::from_min_size(
                    stapel.min + vec2(4.0, 3.0),
                    vec2(36.0, 36.0 / alt.lage.aspect_ratio()),
                ),
                Weg {
                    dauer: 480.0,
                    warten: 0.0,
                    kurve: Kurve::Flug,
                    von: beginn,
                    nach: Ende {
                        drehung: 6.0,
                        deckkraft: 1.0,
                        ecken: 4.0,
                    },
                },
            ),
            None => (
                Rect::from_min_size(
                    von.min + vec2(seite * (von.width() * 0.8).max(420.0), 24.0),
                    von.size() * 0.94,
                ),
                Weg {
                    dauer: 340.0,
                    warten: 0.0,
                    kurve: Kurve::Weg,
                    von: beginn,
                    nach: Ende {
                        drehung: seite * 7.0,
                        deckkraft: 0.0,
                        ecken: 12.0,
                    },
                },
            ),
        };
        // Jeder Flug zählt für sich, auch wenn der vorige noch läuft
        self.fluege = self.fluege.wrapping_add(1);
        let name = format!("weg {}", self.fluege);
        blatt.fluege.holen(ctx, &name, alt.bild, von, nach, weg);
    }

    /// Woher ein Foto nach Rückgängig kommt, und wie es dabei geneigt ist.
    fn herkunft(
        &self,
        ctx: &Context,
        blatt: &Blatt<'_>,
        entscheidung: Entscheidung,
    ) -> (Rect, f32) {
        let fenster = ctx.content_rect();
        let ja = entscheidung == Entscheidung::Ja;
        let zur_auswahl = blatt.z.einstellungen.bedienung.ja_weg == JaWeg::ZurAuswahl;
        let stapel = blatt.fluege.zuletzt("stapel");
        let von = match stapel.filter(|_| ja && zur_auswahl && !blatt.z.vollansicht) {
            Some(stapel) => Rect::from_min_size(stapel.min, vec2(36.0, 24.0)),
            None => {
                let x = if ja {
                    fenster.right() + 40.0
                } else {
                    fenster.left() - 340.0
                };
                Rect::from_min_size(pos2(x, fenster.center().y - 70.0), vec2(300.0, 200.0))
            }
        };
        (von, if ja { 6.0 } else { -7.0 })
    }
}
