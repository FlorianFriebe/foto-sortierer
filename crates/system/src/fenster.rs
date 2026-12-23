//! Fenster anderer Prozesse, für das zweite Öffnen des Programms.

/// Holt das Fenster des Prozesses nach vorn. `false`, wenn es (noch) keines gibt.
///
/// Das muss der zweite Prozess tun: Windows erlaubt es nur dem, den der Mensch gerade startet.
#[cfg(windows)]
pub fn nach_vorn(nummer: u32) -> bool {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    use windows::core::BOOL;

    struct Suche {
        nummer: u32,
        gefunden: Option<HWND>,
    }

    unsafe extern "system" fn pruefen(fenster: HWND, suche: LPARAM) -> BOOL {
        // SAFETY: `suche` zeigt auf die Suche unten, sie lebt länger als EnumWindows.
        let suche = unsafe { &mut *(suche.0 as *mut Suche) };
        let mut nummer = 0;
        // SAFETY: Abfragen zu einem Fenster, das Windows gerade gemeldet hat
        let passt = unsafe {
            GetWindowThreadProcessId(fenster, Some(&mut nummer));
            nummer == suche.nummer
                && IsWindowVisible(fenster).as_bool()
                && GetWindowTextLengthW(fenster) > 0
                && GetWindow(fenster, GW_OWNER).is_err()
        };
        if passt {
            suche.gefunden = Some(fenster);
        }
        (!passt).into()
    }

    let mut suche = Suche {
        nummer,
        gefunden: None,
    };
    // SAFETY: `pruefen` läuft nur während dieses Aufrufs. Ein Fehler heißt bloß, dass die
    // Suche nach einem Treffer endete.
    let _ = unsafe { EnumWindows(Some(pruefen), LPARAM(&raw mut suche as isize)) };
    let Some(fenster) = suche.gefunden else {
        return false;
    };
    // SAFETY: Ist das Fenster inzwischen zu, melden die Aufrufe nur einen Fehler.
    unsafe {
        if IsIconic(fenster).as_bool() {
            let _ = ShowWindow(fenster, SW_RESTORE);
        }
        let _ = SetForegroundWindow(fenster);
    }
    true
}

#[cfg(not(windows))]
pub fn nach_vorn(_: u32) -> bool {
    false
}

/// Einstellung „Animationseffekte“ von Windows.
#[cfg(windows)]
pub fn animiert() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    use windows::core::BOOL;

    let mut an = BOOL(1);
    // SAFETY: Windows schreibt einen BOOL an diese Stelle, sie lebt länger als der Aufruf.
    let gelesen = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut an).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    gelesen.is_err() || an.as_bool()
}

#[cfg(not(windows))]
pub fn animiert() -> bool {
    true
}
