//! Wischen, Zoomen und Doppeltippen auf der Karte. Erkannt wird es in [`kern::gesten`].

use std::time::Duration;

use egui::{Context, CursorIcon, Pos2, Rect, Response, Ui, Vec2};
use kern::{
    befehl::Befehl,
    gesten::{Bereich, Eingabe, Geste, Umfeld},
    zuschnitt::Zuschnitt,
    zustand::{Werkzeug, Zustand},
};

use super::{Lauf, Merk, Schein, ausschnitt_in, eingepasst};
use crate::{
    Aussehen,
    ansicht::{
        Blatt,
        aussuchen::{Flaechen, zuschnitt_flaeche},
        einfuehrung,
    },
    bewegung::{Bewegung, Uebergang},
};

/// Ab hier leuchtet der Farbschein ganz.
const SCHEIN_VOLL: f32 = 170.0;
/// Danach gilt eine Änderung an Zoom oder Lage nicht mehr als Teil derselben Bewegung (Sekunden).
pub(super) const NACHWIRKEN: f64 = 0.15;

impl Merk {
    /// Führt aus, was Zeiger, Finger und Touchpad seit dem letzten Bild getan haben. Gibt zurück,
    /// wie weit dabei die Vorschauleiste gerollt wurde.
    pub(super) fn gesten(
        &mut self,
        ui: &Ui,
        blatt: &mut Blatt<'_>,
        (buehne, platz): (&Response, Rect),
        zuschnitt: &Zuschnitt,
        flaeche: Rect,
    ) -> f32 {
        let (z, ctx) = (blatt.z, ui.ctx());
        if z.einstellungen_offen.is_some() || einfuehrung::offen(ctx, z) {
            self.gesten.verwerfen();
            return 0.0;
        }
        let offen = z.werkzeug == Some(Werkzeug::Zuschnitt);
        // Auch wer den Zuschnitt erst mit dieser Geste öffnet, schiebt im ganzen Foto
        let ganzes = if offen {
            flaeche
        } else {
            let offen = Zustand {
                werkzeug: Some(Werkzeug::Zuschnitt),
                vollansicht: z.vollansicht,
                ..Zustand::neu(z.einstellungen.clone(), Vec::new(), z.jetzt)
            };
            Flaechen::neu(&offen, ctx.content_rect()).foto
        };
        let foto = eingepasst(ganzes, zuschnitt.foto);
        let ausschnitt = ausschnitt_in(foto, zuschnitt);
        let bearbeitung = z
            .aktiv()
            .zip(z.aktuell())
            .map(|(a, f)| z.bearbeitung(a, f))
            .unwrap_or_default();
        let als_flaeche = |r: Rect| [r.min.x, r.min.y, r.width(), r.height()];
        let umfeld = Umfeld {
            zuschnitt_offen: offen,
            zoom: bearbeitung.zoom,
            ganz: zuschnitt.ganz,
            foto: als_flaeche(if offen { foto } else { platz }),
            ausschnitt: als_flaeche(ausschnitt),
            wischweg: z.einstellungen.bedienung.wischweg,
            doppeltippen: z.einstellungen.bedienung.doppeltippen,
        };

        let vorschau = Flaechen::neu(z, ctx.content_rect()).vorschau;
        let kopf = if z.vollansicht {
            f32::NEG_INFINITY
        } else {
            64.0
        };
        // Ohne untere Leiste gehört auch der Rand darunter zum Foto
        let ohne_leiste = matches!(z.werkzeug, None | Some(Werkzeug::Zuschnitt));
        let ende = if z.vollansicht && ohne_leiste {
            f32::INFINITY
        } else {
            flaeche.bottom()
        };
        let ebene = ui.layer_id();
        let bereich = |ort: Pos2| {
            if ctx.layer_id_at(ort).is_some_and(|oben| oben != ebene) {
                Bereich::Sonst
            } else if vorschau.contains(ort) && z.werkzeug.is_none() && !z.vollansicht {
                Bereich::Vorschauleiste
            } else if ort.y > kopf && ort.y < ende {
                Bereich::Foto
            } else {
                Bereich::Sonst
            }
        };
        let frei = buehne.hovered() || buehne.is_pointer_button_down_on();
        // Dann gehört der Zeiger der Linie für den Horizont
        let zeichnet = z.horizont && offen;
        let ms = ctx.input(|i| i.time) * 1000.0;
        let mut gesten = self.gesten.eingabe(Eingabe::Zeit, ms, &umfeld);
        for ereignis in ctx.input(|i| i.events.clone()) {
            let griff = |ort| offen && !z.original && zuschnitt_flaeche::griff(ausschnitt, ort);
            let Some(eingabe) = self.leser.lesen(&ereignis, bereich, griff) else {
                continue;
            };
            if let Eingabe::Ab { ort, .. } = eingabe
                && (!frei || zeichnet || !platz.contains(ort.into()))
            {
                continue;
            }
            gesten.extend(self.gesten.eingabe(eingabe, ms, &umfeld));
        }
        if let Some(wann) = self.gesten.wecken() {
            let warten = ((wann - ms) / 1000.0).max(0.0);
            ctx.request_repaint_after(Duration::from_secs_f64(warten));
        }

        let mut gerollt = 0.0;
        let (mut zuschnitt, mut zoom) = (*zuschnitt, bearbeitung.zoom);
        for geste in gesten {
            // Folgt im selben Bild noch ein Schieben, rechnet es schon mit dem neuen Zoom
            if let Geste::ZoomAuf(neu) = geste {
                zuschnitt = zuschnitt.gezoomt(neu / zoom);
                zoom = neu;
            }
            self.ausfuehren(
                ctx,
                geste,
                blatt,
                &zuschnitt,
                foto.size(),
                bearbeitung.mitte,
                &mut gerollt,
            );
        }
        let gezogen = buehne.is_pointer_button_down_on();
        if gezogen || buehne.hover_pos().is_some_and(|ort| platz.contains(ort)) {
            ctx.set_cursor_icon(match () {
                () if zeichnet => CursorIcon::Crosshair,
                () if gezogen => CursorIcon::Grabbing,
                () if offen => CursorIcon::Move,
                () => CursorIcon::Grab,
            });
        }
        gerollt
    }

    #[expect(clippy::too_many_arguments, reason = "alles aus einem Bild")]
    fn ausfuehren(
        &mut self,
        ctx: &Context,
        geste: Geste,
        blatt: &mut Blatt<'_>,
        zuschnitt: &Zuschnitt,
        foto: Vec2,
        mitte: [f32; 2],
        gerollt: &mut f32,
    ) {
        let takt = Aussehen::von(ctx).takt;
        let jetzt = ctx.input(|i| i.time);
        match geste {
            Geste::Halten(weg) => {
                self.weg = Bewegung::bei(weg);
                self.schein = Schein::gehalten((weg / SCHEIN_VOLL).clamp(-1.0, 1.0));
            }
            Geste::Zurueck => {
                self.weg.nach(0.0, jetzt, Uebergang::FotoZurueck, &takt);
                self.schein = Schein {
                    wert: self.schein.jetzt(jetzt),
                    ausklang: Lauf::neu(jetzt, 260.0, &takt),
                };
            }
            Geste::Entscheiden(entscheidung) => {
                self.abflug.get_or_insert(self.weg.wert(jetzt));
                blatt.befehl(Befehl::Entscheiden(entscheidung));
            }
            Geste::ZuschnittOeffnen => blatt.befehl(Befehl::WerkzeugOeffnen(Werkzeug::Zuschnitt)),
            Geste::ZuschnittSchliessen => blatt.befehl(Befehl::WerkzeugSchliessen),
            Geste::VollansichtUmschalten => {
                blatt.befehl(Befehl::Vollansicht(!blatt.z.vollansicht));
            }
            Geste::Greifen => self.gegriffen = mitte,
            Geste::Schieben([x, y]) => {
                self.folgen_bis = jetzt + NACHWIRKEN;
                let um = [x / foto.x, y / foto.y];
                blatt.befehl(Befehl::MitteSetzen(
                    zuschnitt.verschoben(self.gegriffen, um),
                ));
            }
            Geste::ZoomAuf(zoom) => {
                self.folgen_bis = jetzt + NACHWIRKEN;
                blatt.befehl(Befehl::ZoomSetzen(zoom));
            }
            Geste::ZoomMal(faktor) => {
                self.folgen_bis = jetzt + NACHWIRKEN;
                blatt.befehl(Befehl::ZoomMal(faktor));
            }
            Geste::LeisteRollen(weg) => *gerollt += weg,
        }
        if self.weg.laeuft(jetzt) {
            ctx.request_repaint();
        }
    }
}
