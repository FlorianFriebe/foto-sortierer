//! Versionen des Programms, wie sie in `Cargo.toml` und an den Ausgaben auf GitHub stehen.

use std::fmt;

/// Größer ist neuer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    /// Die Version, die gerade läuft
    pub fn laufende() -> Self {
        // In Cargo.toml steht immer eine gültige, das hält der Test unten fest.
        Self::lesen(env!("CARGO_PKG_VERSION")).unwrap_or(Self([0; 3]))
    }

    /// Nur genau `1.2.3`. Vorabversionen wie `1.2.3-beta` und andere Schreibweisen zählen nicht.
    pub fn lesen(text: &str) -> Option<Self> {
        let mut teile = text.split('.').map(|t| t.parse().ok());
        let version = Self([teile.next()??, teile.next()??, teile.next()??]);
        (version.to_string() == text).then_some(version)
    }

    /// Aus der Marke einer Ausgabe, etwa `v1.2.3`
    pub fn aus_marke(marke: &str) -> Option<Self> {
        Self::lesen(marke.strip_prefix('v')?)
    }

    pub fn marke(self) -> String {
        format!("v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versionen_werden_nach_zahlen_verglichen() {
        let v = |text| Version::lesen(text).unwrap();
        assert!(v("0.10.0") > v("0.9.9") && v("1.0.0") > v("0.99.99"));
        assert_eq!(v("1.2.3").to_string(), "1.2.3");
        assert_eq!(
            Version::laufende().to_string(),
            env!("CARGO_PKG_VERSION"),
            "in Cargo.toml"
        );
    }

    #[test]
    fn nur_die_eine_schreibweise_gilt() {
        assert_eq!(Version::aus_marke("v1.2.3"), Version::lesen("1.2.3"));
        for marke in [
            "1.2.3",
            "v1.2",
            "v1.2.3.4",
            "v1.2.3-beta",
            "v01.2.3",
            "v+1.2.3",
            "v1.2.x",
            "v",
            "",
            "latest",
            "v1.2.3/../..",
            "v99999999999.0.0",
        ] {
            assert_eq!(Version::aus_marke(marke), None, "{marke}");
        }
    }
}
