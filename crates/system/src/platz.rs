//! Freier Platz auf einem Datenträger.

use std::path::Path;

/// Bytes, die in diesem Ordner noch frei sind. `None`, wenn es sich nicht sagen lässt.
#[cfg(windows)]
pub fn frei(ordner: &Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::HSTRING;

    let mut frei = 0;
    // SAFETY: Pfad und Zahl leben länger als der Aufruf
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(ordner), Some(&mut frei), None, None) }.ok()?;
    Some(frei)
}

#[cfg(not(windows))]
pub fn frei(_ordner: &Path) -> Option<u64> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn freier_platz() {
        assert!(super::frei(&std::env::temp_dir()).unwrap() > 0);
        assert_eq!(super::frei(std::path::Path::new("Z:\\gibt es nicht")), None);
    }
}
