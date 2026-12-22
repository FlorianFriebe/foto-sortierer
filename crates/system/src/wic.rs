//! Liest Bilder über Windows (Windows Imaging Component), vor allem HEIC und AVIF.
//! Was davon geht, hängt an den Erweiterungen aus dem Microsoft Store.

use thiserror::Error;

#[derive(Debug, Clone)]
pub struct Bild {
    pub breite: u32,
    pub hoehe: u32,
    /// Rot, Grün, Blau hintereinander, ohne Lücken
    pub rgb: Vec<u8>,
    pub farbprofil: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Fehler {
    #[error("Windows kennt das Dateiformat nicht.")]
    KeinLeser,
    #[error("Windows fehlt die Erweiterung, um die Bildpunkte zu entpacken.")]
    KeineEntschluesselung,
    #[error("Das Bild ist zu groß.")]
    ZuGross,
    #[error("Windows kann das Bild nicht lesen: {0}")]
    Beschaedigt(String),
}

/// Außerhalb von Windows gibt es keinen Leser.
#[cfg(not(windows))]
pub fn lesen(_daten: &[u8], _hoechstens: u64) -> Result<Bild, Fehler> {
    Err(Fehler::KeinLeser)
}

#[cfg(windows)]
pub use hier::lesen;

#[cfg(windows)]
mod hier {
    use super::{Bild, Fehler};
    use windows::Win32::Foundation::{
        WINCODEC_ERR_COMPONENTINITIALIZEFAILURE, WINCODEC_ERR_COMPONENTNOTFOUND,
        WINCODEC_ERR_UNKNOWNIMAGEFORMAT,
    };
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat24bppRGB, IWICBitmapFrameDecode,
        IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
        WICColorContextProfile, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::core::{Error, HRESULT};

    /// Media Foundation findet keinen Baustein für HEVC oder AV1.
    const KEIN_CODEC: HRESULT = HRESULT(0xC00D_5212_u32 as i32);

    /// Hält COM für diesen Faden offen, solange gelesen wird.
    struct Com(bool);

    impl Com {
        fn oeffnen() -> Self {
            // Schlägt fehl, wenn der Faden COM schon anders nutzt. Das stört das Lesen nicht.
            // SAFETY: hat keine Vorbedingungen, das Gegenstück steht in `drop`
            Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: gehört zum gelungenen `CoInitializeEx` desselben Fadens
                unsafe { CoUninitialize() }
            }
        }
    }

    /// Liest das erste Bild. `hoechstens` begrenzt den Speicher für die Bildpunkte.
    pub fn lesen(daten: &[u8], hoechstens: u64) -> Result<Bild, Fehler> {
        let _com = Com::oeffnen();
        // SAFETY: COM ist offen. `daten` lebt länger als alle Objekte, die daraus lesen.
        unsafe {
            let fabrik: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(fehler)?;
            let strom = fabrik.CreateStream().map_err(fehler)?;
            if u32::try_from(daten.len()).is_err() {
                return Err(Fehler::ZuGross);
            }
            strom.InitializeFromMemory(daten).map_err(fehler)?;
            let leser = fabrik
                .CreateDecoderFromStream(&strom, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
                .map_err(fehler)?;
            let bild = leser.GetFrame(0).map_err(fehler)?;
            let (mut breite, mut hoehe) = (0, 0);
            bild.GetSize(&mut breite, &mut hoehe).map_err(fehler)?;
            let menge = u64::from(breite) * u64::from(hoehe) * 3;
            if menge > hoechstens || u32::try_from(menge).is_err() {
                return Err(Fehler::ZuGross);
            }
            let wandler = fabrik.CreateFormatConverter().map_err(fehler)?;
            wandler
                .Initialize(
                    &bild,
                    &GUID_WICPixelFormat24bppRGB,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .map_err(fehler)?;
            let mut rgb = vec![0; menge as usize];
            wandler
                .CopyPixels(std::ptr::null(), breite * 3, &mut rgb)
                .map_err(fehler)?;
            Ok(Bild {
                breite,
                hoehe,
                rgb,
                farbprofil: farbprofil(&fabrik, &bild),
            })
        }
    }

    /// Fehlt das Profil oder ist es unlesbar, gilt sRGB.
    ///
    /// # Safety
    /// COM muss auf diesem Faden offen sein.
    unsafe fn farbprofil(
        fabrik: &IWICImagingFactory,
        bild: &IWICBitmapFrameDecode,
    ) -> Option<Vec<u8>> {
        // SAFETY: Alle Puffer sind so groß, wie Windows sie vorher angibt.
        unsafe {
            let mut anzahl = 0;
            bild.GetColorContexts(&mut [], &mut anzahl).ok()?;
            let mut plaetze = (0..anzahl)
                .map(|_| fabrik.CreateColorContext().map(Some))
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            bild.GetColorContexts(&mut plaetze, &mut anzahl).ok()?;
            plaetze.into_iter().flatten().find_map(|platz| {
                if platz.GetType().ok()? != WICColorContextProfile {
                    return None;
                }
                let mut laenge = 0;
                // Der erste Aufruf fragt nur nach der Länge
                let _ = platz.GetProfileBytes(&mut [], &mut laenge);
                let mut profil = vec![0; laenge as usize];
                platz.GetProfileBytes(&mut profil, &mut laenge).ok()?;
                (!profil.is_empty()).then_some(profil)
            })
        }
    }

    fn fehler(f: Error) -> Fehler {
        match f.code() {
            WINCODEC_ERR_COMPONENTNOTFOUND | WINCODEC_ERR_UNKNOWNIMAGEFORMAT => Fehler::KeinLeser,
            WINCODEC_ERR_COMPONENTINITIALIZEFAILURE | KEIN_CODEC => Fehler::KeineEntschluesselung,
            code => Fehler::Beschaedigt(format!("{} ({:#010X})", f.message(), code.0)),
        }
    }
}
