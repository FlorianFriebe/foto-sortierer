//! Ob dieser PC ein Touchpad hat, damit die Einführung die passenden Handgriffe zeigt.

/// `false` auch, wenn Windows es nicht sagen kann. Sehr alte Touchpads melden sich als Maus.
#[cfg(windows)]
pub fn vorhanden() -> bool {
    use windows::Win32::UI::Input::{
        GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RID_DEVICE_INFO,
        RIDI_DEVICEINFO, RIM_TYPEHID,
    };

    /// So nennt sich ein Touchpad: Seite „Digitizer“, Art „Touch Pad“
    const TOUCHPAD: (u16, u16) = (0x0d, 0x05);

    let je = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut anzahl = 0;
    // SAFETY: Ohne Liste schreibt Windows nur die Anzahl.
    unsafe { GetRawInputDeviceList(None, &mut anzahl, je) };
    let mut geraete = vec![RAWINPUTDEVICELIST::default(); anzahl as usize];
    if geraete.is_empty() {
        return false;
    }
    // SAFETY: In der Liste ist Platz für `anzahl` Einträge.
    let gelesen = unsafe { GetRawInputDeviceList(Some(geraete.as_mut_ptr()), &mut anzahl, je) };
    // Kam inzwischen ein Gerät dazu, meldet Windows u32::MAX und die Liste bleibt leer.
    if gelesen == u32::MAX {
        return false;
    }
    geraete.truncate(gelesen as usize);
    geraete.iter().any(|geraet| {
        if geraet.dwType != RIM_TYPEHID {
            return false;
        }
        let mut platz = size_of::<RID_DEVICE_INFO>() as u32;
        let mut info = RID_DEVICE_INFO {
            cbSize: platz,
            ..Default::default()
        };
        // SAFETY: `info` ist so groß, wie `platz` sagt, und lebt länger als der Aufruf.
        let geschrieben = unsafe {
            GetRawInputDeviceInfoW(
                Some(geraet.hDevice),
                RIDI_DEVICEINFO,
                Some((&raw mut info).cast()),
                &mut platz,
            )
        };
        if geschrieben == 0 || geschrieben == u32::MAX {
            return false;
        }
        // SAFETY: Bei dieser Art von Gerät hat Windows den Teil `hid` ausgefüllt.
        let hid = unsafe { info.Anonymous.hid };
        (hid.usUsagePage, hid.usUsage) == TOUCHPAD
    })
}

#[cfg(not(windows))]
pub fn vorhanden() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Was angeschlossen ist, weiß der Test nicht. Zweimal gefragt kommt dasselbe heraus.
    #[test]
    fn windows_antwortet() {
        let antwort = vorhanden();
        println!("Touchpad: {antwort}");
        assert_eq!(vorhanden(), antwort);
    }
}
