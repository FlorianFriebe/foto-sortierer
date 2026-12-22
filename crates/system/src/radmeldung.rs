//! Liest Rad- und Touchpadmeldungen so, wie Windows sie schickt.
//!
//! winit gibt nicht weiter, ob Windows eine Meldung als Spreizen kennzeichnet. Die Probe
//! schreibt das deshalb mit.

use std::ffi::c_void;

/// Anfang von `MSG` aus der Windows-Schnittstelle.
#[repr(C)]
struct Meldung {
    fenster: *mut c_void,
    art: u32,
    w: usize,
    l: isize,
    zeit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radmeldung {
    pub waagerecht: bool,
    /// 120 ist eine Raste
    pub wert: i16,
    /// Windows meldet Strg, auch beim Spreizen auf dem Touchpad
    pub strg: bool,
    /// ms seit dem Start von Windows
    pub zeit: u32,
}

/// Liest eine Fenstermeldung. `None`, wenn sie nicht vom Rad kommt.
///
/// # Safety
/// `msg` zeigt auf eine gültige `MSG`, wie winit sie an `with_msg_hook` übergibt.
pub unsafe fn lesen(msg: *const c_void) -> Option<Radmeldung> {
    // SAFETY: siehe oben, `Meldung` hat dieselbe Anordnung wie `MSG`.
    let m = unsafe { &*msg.cast::<Meldung>() };
    let waagerecht = match m.art {
        0x020A => false,
        0x020E => true,
        _ => return None,
    };
    Some(Radmeldung {
        waagerecht,
        wert: (m.w >> 16) as u16 as i16,
        strg: m.w & 0x0008 != 0,
        zeit: m.zeit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meldung_wird_zerlegt() {
        let mut m = Meldung {
            fenster: std::ptr::null_mut(),
            art: 0x020A,
            w: ((-30i16 as u16 as usize) << 16) | 0x0008,
            l: 0,
            zeit: 7,
        };
        let zeiger = |m: &Meldung| std::ptr::from_ref(m).cast();
        // SAFETY: zeigt auf eine gültige Meldung
        let gelesen = unsafe { lesen(zeiger(&m)) }.unwrap();
        assert_eq!((gelesen.wert, gelesen.strg, gelesen.zeit), (-30, true, 7));
        assert!(!gelesen.waagerecht);
        m.art = 0x0200;
        // SAFETY: wie oben
        assert_eq!(unsafe { lesen(zeiger(&m)) }, None);
    }
}
