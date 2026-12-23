//! The color value grammar of a v2 theme file (spec section 2.2).
//!
//! A color value is `#RRGGBB`, `#RRGGBBAA`, `@name`, `@name/alpha` or
//! `none`. There is no arithmetic and no reference between roles, so a
//! value resolves in one step against the file's `[palette]`.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use crate::{Color, ColorParseError};

/// One color value as written in a theme file, before resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorValue {
    /// `#RRGGBB` or `#RRGGBBAA`.
    Hex(Color),
    /// `@name` (alpha `None`) or `@name/alpha`, with the alpha already
    /// converted to a channel value by `round(alpha × 255)`.
    Ref { name: String, alpha: Option<u8> },
    /// `none`: fully transparent.
    None,
}

/// Why a string is not a valid color value.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ValueError {
    #[error("invalid hex color: {0}")]
    Hex(#[from] ColorParseError),
    #[error("`{0}` is not a valid palette name (letters, digits, `-` and `_` only)")]
    BadName(String),
    #[error("`{0}` is not an alpha between 0 and 1")]
    BadAlpha(String),
    #[error("`@{0}` names no entry of [palette]")]
    UnknownName(String),
    #[error("expected a color (`#RRGGBB`, `#RRGGBBAA`, `@name`, `@name/alpha` or `none`)")]
    NotAColor,
}

impl FromStr for ColorValue {
    type Err = ValueError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == "none" {
            return Ok(ColorValue::None);
        }
        if s.starts_with('#') {
            return Ok(ColorValue::Hex(Color::parse_hex(s)?));
        }
        let Some(reference) = s.strip_prefix('@') else {
            return Err(ValueError::NotAColor);
        };
        let (name, alpha) = match reference.split_once('/') {
            Some((name, alpha)) => (name, Some(parse_alpha(alpha)?)),
            None => (reference, None),
        };
        if !is_palette_name(name) {
            return Err(ValueError::BadName(name.to_string()));
        }
        Ok(ColorValue::Ref {
            name: name.to_string(),
            alpha,
        })
    }
}

impl ColorValue {
    /// Resolve this value against a palette.
    pub fn resolve(&self, palette: &BTreeMap<String, Color>) -> Result<Color, ValueError> {
        match self {
            ColorValue::Hex(c) => Ok(*c),
            ColorValue::None => Ok(Color::rgba(0, 0, 0, 0)),
            ColorValue::Ref { name, alpha } => {
                let base = palette
                    .get(name)
                    .copied()
                    .ok_or_else(|| ValueError::UnknownName(name.clone()))?;
                Ok(match alpha {
                    Some(a) => base.with_alpha(*a),
                    None => base,
                })
            }
        }
    }
}

/// A palette name: non-empty, ASCII letters, digits, `-` and `_`.
pub(crate) fn is_palette_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `0` to `1` inclusive, stored as `round(alpha × 255)` (v1's rule).
fn parse_alpha(s: &str) -> Result<u8, ValueError> {
    let bad = || ValueError::BadAlpha(s.to_string());
    let alpha: f64 = s.parse().map_err(|_| bad())?;
    if !(0.0..=1.0).contains(&alpha) {
        // Also catches NaN, which `contains` never matches.
        return Err(bad());
    }
    Ok((alpha * 255.0).round() as u8)
}

impl fmt::Display for ColorValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ColorValue::Hex(c) => write!(f, "{c}"),
            ColorValue::Ref { name, alpha: None } => write!(f, "@{name}"),
            ColorValue::Ref {
                name,
                alpha: Some(a),
            } => write!(f, "@{name}/{}", f64::from(*a) / 255.0),
            ColorValue::None => f.write_str("none"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> BTreeMap<String, Color> {
        BTreeMap::from([
            ("ivory".to_string(), Color::rgb(0xFF, 0xFF, 0xF0)),
            ("night-mute".to_string(), Color::rgb(0xB3, 0xAF, 0xA8)),
            ("half".to_string(), Color::rgba(1, 2, 3, 0x80)),
        ])
    }

    fn resolve(s: &str) -> Result<Color, ValueError> {
        s.parse::<ColorValue>()?.resolve(&palette())
    }

    #[test]
    fn hex_forms_are_case_insensitive_and_keep_alpha() {
        assert_eq!(resolve("#111111"), Ok(Color::rgb(0x11, 0x11, 0x11)));
        assert_eq!(resolve("#aBcDeF"), Ok(Color::rgb(0xAB, 0xCD, 0xEF)));
        assert_eq!(resolve("#0000000A"), Ok(Color::rgba(0, 0, 0, 0x0A)));
    }

    #[test]
    fn none_is_fully_transparent() {
        assert_eq!("none".parse(), Ok(ColorValue::None));
        assert_eq!(resolve("none").unwrap().a, 0);
    }

    #[test]
    fn a_bare_reference_takes_the_palette_color_as_is() {
        assert_eq!(resolve("@night-mute"), Ok(Color::rgb(0xB3, 0xAF, 0xA8)));
        // A palette entry's own alpha survives a bare reference.
        assert_eq!(resolve("@half"), Ok(Color::rgba(1, 2, 3, 0x80)));
    }

    #[test]
    fn a_reference_with_alpha_sets_alpha_by_the_v1_rounding_rule() {
        // 0.72 × 255 = 183.6, rounds to 184 (v1's rule).
        assert_eq!(
            resolve("@ivory/0.72"),
            Ok(Color::rgba(0xFF, 0xFF, 0xF0, 184))
        );
        // The alpha replaces the entry's own alpha, it does not multiply it.
        assert_eq!(resolve("@half/1"), Ok(Color::rgba(1, 2, 3, 255)));
        assert_eq!(resolve("@ivory/0").unwrap().a, 0);
    }

    #[test]
    fn an_alpha_outside_zero_to_one_is_refused() {
        for bad in [
            "@ivory/1.2",
            "@ivory/-0.1",
            "@ivory/",
            "@ivory/x",
            "@ivory/NaN",
        ] {
            assert!(
                matches!(bad.parse::<ColorValue>(), Err(ValueError::BadAlpha(_))),
                "{bad} should be refused"
            );
        }
    }

    #[test]
    fn a_reference_to_a_missing_palette_entry_is_refused() {
        assert_eq!(
            resolve("@absent"),
            Err(ValueError::UnknownName("absent".to_string()))
        );
    }

    #[test]
    fn malformed_values_are_refused() {
        assert!(matches!(
            "#12345".parse::<ColorValue>(),
            Err(ValueError::Hex(_))
        ));
        assert!(matches!(
            "@".parse::<ColorValue>(),
            Err(ValueError::BadName(_))
        ));
        assert!(matches!(
            "@a b".parse::<ColorValue>(),
            Err(ValueError::BadName(_))
        ));
        for bad in ["", "None", "red", "rgba(0,0,0,1)"] {
            assert_eq!(
                bad.parse::<ColorValue>(),
                Err(ValueError::NotAColor),
                "{bad}"
            );
        }
    }
}
