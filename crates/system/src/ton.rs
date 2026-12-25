//! Der leise Ton bei Ja und Nein (B24).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ton {
    Ja,
    Nein,
    Rueckgaengig,
    /// Zielmenge erreicht
    Ziel,
    /// Werkzeug auf und zu
    Auf,
    Zu,
    /// beim Vergleichen gewählt oder abgewählt
    Wahl,
}

/// Abtastwerte je Sekunde
#[cfg(any(windows, test))]
const TAKT: u32 = 44_100;
/// Sekunden
#[cfg(any(windows, test))]
const DAUER: f32 = 0.1;

#[cfg(any(windows, test))]
impl Ton {
    const ALLE: [Self; 7] = [
        Self::Ja,
        Self::Nein,
        Self::Rueckgaengig,
        Self::Ziel,
        Self::Auf,
        Self::Zu,
        Self::Wahl,
    ];

    /// Tonhöhe in Hertz und Lautstärke von 0 bis 1.
    const fn klang(self) -> (f32, f32) {
        match self {
            Self::Ja => (620.0, 0.05),
            Self::Nein => (260.0, 0.05),
            Self::Rueckgaengig => (400.0, 0.05),
            Self::Ziel => (880.0, 0.05),
            Self::Auf => (500.0, 0.03),
            Self::Zu => (420.0, 0.03),
            Self::Wahl => (520.0, 0.03),
        }
    }

    /// Ein kurzer Klick als WAV: Dreieckston, der in 30 ms absinkt und in 90 ms verklingt.
    fn wav(self) -> Vec<u8> {
        let (hoehe, laut) = self.klang();
        let anzahl = (TAKT as f32 * DAUER) as u32;
        let mut wav = Vec::with_capacity(44 + anzahl as usize * 2);
        wav.extend(b"RIFF");
        wav.extend((36 + anzahl * 2).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes()); // unverpackt
        wav.extend(1_u16.to_le_bytes()); // ein Kanal
        wav.extend(TAKT.to_le_bytes());
        wav.extend((TAKT * 2).to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((anzahl * 2).to_le_bytes());
        let mut phase = 0.0_f32;
        for i in 0..anzahl {
            let t = i as f32 / TAKT as f32;
            let hertz = hoehe * 1.6_f32.powf(1.0 - (t / 0.03).min(1.0));
            let lautstaerke = laut * (0.0001 / laut).powf((t / 0.09).min(1.0));
            phase = (phase + hertz / TAKT as f32).fract();
            let dreieck = 1.0 - 4.0 * ((phase + 0.25).fract() - 0.5).abs();
            let wert = (dreieck * lautstaerke * f32::from(i16::MAX)) as i16;
            wav.extend(wert.to_le_bytes());
        }
        wav
    }
}

/// Spielt einen Ton, ohne zu warten. Ein neuer löst den vorigen ab.
#[cfg(windows)]
pub fn spielen(ton: Ton) {
    use std::sync::OnceLock;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    use windows::core::PCWSTR;

    // Windows liest noch daraus, wenn diese Funktion schon zu Ende ist. Deshalb bleiben sie liegen.
    static WAVS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    let wavs = WAVS.get_or_init(|| Ton::ALLE.into_iter().map(Ton::wav).collect());
    let Some(wav) = wavs.get(ton as usize) else {
        return;
    };
    let art = SND_MEMORY | SND_ASYNC | SND_NODEFAULT;
    // SAFETY: Mit SND_MEMORY zeigt der erste Wert auf eine WAV-Datei im Speicher. Sie ist
    // vollständig und bleibt bis zum Ende des Programms bestehen.
    // Ohne Lautsprecher bleibt es still, das ist kein Fehler.
    let _ = unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, art) };
}

#[cfg(not(windows))]
pub fn spielen(_: Ton) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_ist_vollstaendig_leise_und_ohne_knacken() {
        for (i, ton) in Ton::ALLE.into_iter().enumerate() {
            assert_eq!(ton as usize, i);
            let wav = ton.wav();
            assert_eq!(wav.len(), 44 + 4410 * 2);
            let zahl = |ab: usize| u32::from_le_bytes(wav[ab..ab + 4].try_into().unwrap());
            assert_eq!(zahl(4) as usize, wav.len() - 8);
            assert_eq!(zahl(40) as usize, wav.len() - 44);
            let werte: Vec<_> = wav[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|w| i16::from_le_bytes(*w).unsigned_abs())
                .collect();
            let spitze = werte.iter().max().unwrap();
            let anteil = f32::from(*spitze) / f32::from(i16::MAX) / ton.klang().1;
            assert!((0.7..=1.0).contains(&anteil), "{ton:?}: {anteil}");
            assert!(werte[0] < 300 && werte[4409] < 10);
        }
    }
}
