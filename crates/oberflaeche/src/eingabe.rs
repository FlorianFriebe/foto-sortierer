//! Übersetzt rohe egui-Ereignisse für [`kern::gesten`].
//!
//! Gelesen werden die einzelnen `MouseWheel`-Ereignisse, nicht die geglätteten Werte von egui.

use egui::{Event, MouseWheelUnit, Pos2, TouchPhase};
use kern::gesten::{Bereich, Eingabe, PUNKTE_JE_ZEILE};

/// Kennung der Maus. Finger auf einem Touchbildschirm zählen ab 1.
const MAUS: u64 = 0;

#[derive(Clone, Debug, Default)]
pub struct Leser {
    /// Finger auf dem Bildschirm. egui meldet den ersten zusätzlich als Maus.
    finger: Vec<u64>,
    zeiger: Option<Pos2>,
}

impl Leser {
    /// `bereich` und `ecke` sagen, was unter einem Punkt liegt. Tippen außerhalb des Fotos
    /// gehört den Bauteilen dort und zählt nicht.
    pub fn lesen(
        &mut self,
        ereignis: &Event,
        bereich: impl Fn(Pos2) -> Bereich,
        ecke: impl Fn(Pos2) -> bool,
    ) -> Option<Eingabe> {
        let auf_foto = |p| bereich(p) == Bereich::Foto;
        match *ereignis {
            Event::PointerMoved(p) => {
                self.zeiger = Some(p);
                self.finger.is_empty().then_some(Eingabe::Bewegt {
                    finger: MAUS,
                    ort: p.into(),
                })
            }
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                ..
            } if self.finger.is_empty() => {
                self.zeiger = Some(pos);
                if !pressed {
                    return Some(Eingabe::Auf { finger: MAUS });
                }
                auf_foto(pos).then(|| Eingabe::Ab {
                    finger: MAUS,
                    ort: pos.into(),
                    ecke: ecke(pos),
                })
            }
            Event::PointerGone => {
                self.zeiger = None;
                None
            }
            Event::WindowFocused(false) => {
                self.finger.clear();
                Some(Eingabe::Abgebrochen { finger: MAUS })
            }
            Event::Touch { id, phase, pos, .. } => {
                let finger = id.0.wrapping_add(1).max(1);
                match phase {
                    TouchPhase::Start => {
                        self.finger.push(finger);
                        auf_foto(pos).then(|| Eingabe::Ab {
                            finger,
                            ort: pos.into(),
                            ecke: ecke(pos),
                        })
                    }
                    TouchPhase::Move => Some(Eingabe::Bewegt {
                        finger,
                        ort: pos.into(),
                    }),
                    TouchPhase::End => {
                        self.finger.retain(|f| *f != finger);
                        Some(Eingabe::Auf { finger })
                    }
                    TouchPhase::Cancel => {
                        self.finger.retain(|f| *f != finger);
                        Some(Eingabe::Abgebrochen { finger })
                    }
                }
            }
            Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } => {
                let je = match unit {
                    MouseWheelUnit::Point => 1.0,
                    MouseWheelUnit::Line => PUNKTE_JE_ZEILE,
                    MouseWheelUnit::Page => 8.0 * PUNKTE_JE_ZEILE,
                };
                // Manche Treiber schicken leere Meldungen, die sollen keine Richtung festlegen.
                (delta != egui::Vec2::ZERO).then(|| Eingabe::Rad {
                    um: (delta * je).into(),
                    strg: modifiers.ctrl,
                    bereich: self.zeiger.map_or(Bereich::Sonst, &bereich),
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, MouseWheelSource, PointerButton, TouchDeviceId, TouchId, pos2, vec2};

    fn lesen(leser: &mut Leser, e: &Event) -> Option<Eingabe> {
        let bereich = |p: Pos2| {
            if p.y < 100.0 {
                Bereich::Foto
            } else {
                Bereich::Vorschauleiste
            }
        };
        leser.lesen(e, bereich, |_| false)
    }

    fn taste(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn rad_zaehlt_in_punkten_und_kennt_seinen_bereich() {
        let mut l = Leser::default();
        let rad = Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.25, 0.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers: Modifiers::CTRL,
        };
        for (y, bereich) in [(50.0, Bereich::Foto), (150.0, Bereich::Vorschauleiste)] {
            lesen(&mut l, &Event::PointerMoved(pos2(10.0, y)));
            let soll = Eingabe::Rad {
                um: [25.0, 0.0],
                strg: true,
                bereich,
            };
            assert_eq!(lesen(&mut l, &rad), Some(soll));
        }
    }

    #[test]
    fn tippen_neben_dem_foto_zaehlt_nicht() {
        let mut l = Leser::default();
        assert_eq!(lesen(&mut l, &taste(pos2(0.0, 150.0), true)), None);
        assert!(lesen(&mut l, &taste(pos2(0.0, 50.0), true)).is_some());
    }

    #[test]
    fn finger_zaehlt_nicht_zusaetzlich_als_maus() {
        let mut l = Leser::default();
        let p = pos2(5.0, 5.0);
        let touch = |phase| Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(0),
            phase,
            pos: p,
            force: None,
        };
        let ab = lesen(&mut l, &touch(TouchPhase::Start));
        assert!(matches!(ab, Some(Eingabe::Ab { finger: 1, .. })));
        assert_eq!(lesen(&mut l, &taste(p, true)), None);
        assert_eq!(lesen(&mut l, &Event::PointerMoved(p)), None);
        assert_eq!(
            lesen(&mut l, &touch(TouchPhase::End)),
            Some(Eingabe::Auf { finger: 1 })
        );
    }
}
