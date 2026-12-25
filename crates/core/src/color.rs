//! RGB colours with HEX parsing/formatting (`#RRGGBB`, `#RGB`).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorError(pub String);

impl fmt::Display for ColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid colour '{}'", self.0)
    }
}

impl std::error::Error for ColorError {}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Linear mix in sRGB space; `t = 0` gives `self`, `t = 1` gives `other`.
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgb::new(m(self.r, other.r), m(self.g, other.g), m(self.b, other.b))
    }
}

impl FromStr for Rgb {
    type Err = ColorError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let t = s.trim().trim_start_matches('#');
        let err = || ColorError(s.trim().to_string());
        if !t.is_ascii() {
            return Err(err());
        }
        let hex = |p: &str| u8::from_str_radix(p, 16).map_err(|_| err());
        match t.len() {
            6 => Ok(Rgb::new(hex(&t[0..2])?, hex(&t[2..4])?, hex(&t[4..6])?)),
            3 => {
                let d = |i: usize| hex(&t[i..i + 1]).map(|v| v * 17);
                Ok(Rgb::new(d(0)?, d(1)?, d(2)?))
            }
            _ => Err(err()),
        }
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl From<Rgb> for String {
    fn from(c: Rgb) -> String {
        c.to_hex()
    }
}

impl TryFrom<String> for Rgb {
    type Error = ColorError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_variants() {
        assert_eq!("#FFD700".parse::<Rgb>().unwrap(), Rgb::new(255, 215, 0));
        assert_eq!("ffd700".parse::<Rgb>().unwrap(), Rgb::new(255, 215, 0));
        assert_eq!(" #f80 ".parse::<Rgb>().unwrap(), Rgb::new(255, 136, 0));
    }

    #[test]
    fn rejects_bad_hex() {
        for s in ["", "#12", "#GGGGGG", "#1234567", "açaí", "#ÿÿÿ"] {
            assert!(s.parse::<Rgb>().is_err(), "{s}");
        }
    }

    #[test]
    fn formats_uppercase_and_roundtrips() {
        let c = Rgb::new(1, 171, 255);
        assert_eq!(c.to_hex(), "#01ABFF");
        assert_eq!(c.to_hex().parse::<Rgb>().unwrap(), c);
    }

    #[test]
    fn mix_endpoints() {
        let (a, b) = (Rgb::new(0, 0, 0), Rgb::new(200, 100, 50));
        assert_eq!(a.mix(b, 0.0), a);
        assert_eq!(a.mix(b, 1.0), b);
        assert_eq!(a.mix(b, 0.5), Rgb::new(100, 50, 25));
    }
}
