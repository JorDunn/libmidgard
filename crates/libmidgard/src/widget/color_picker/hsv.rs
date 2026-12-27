//! A color as hue, saturation and value, for choosing by eye.

use midgard_theme::Color;

/// Every part goes from 0 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    /// `color` without its alpha. A grey has no hue and black has no saturation
    /// either: those come from `last`, so that a way back out of them does not
    /// jump to red.
    pub fn of(color: Color, last: Hsv) -> Self {
        // Many places in the picker can show one color. Stay at the last one.
        if last.color(color.a) == color {
            return last;
        }
        let [r, g, b] = [color.r, color.g, color.b].map(|c| f32::from(c) / 255.0);
        let v = r.max(g).max(b);
        let spread = v - r.min(g).min(b);
        if v == 0.0 {
            return Self { v, ..last };
        }
        if spread == 0.0 {
            return Self { s: 0.0, v, ..last };
        }
        let sixth = if v == r {
            ((g - b) / spread).rem_euclid(6.0)
        } else if v == g {
            (b - r) / spread + 2.0
        } else {
            (r - g) / spread + 4.0
        };
        Self {
            h: sixth / 6.0,
            s: spread / v,
            v,
        }
    }

    pub fn color(self, alpha: u8) -> Color {
        let channel = |n: f32| {
            let k = (n + self.h * 6.0) % 6.0;
            let dip = k.min(4.0 - k).clamp(0.0, 1.0);
            ((self.v - self.v * self.s * dip) * 255.0).round() as u8
        };
        Color::rgba(channel(5.0), channel(3.0), channel(1.0), alpha)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_comes_back_unchanged() {
        for r in (0..=255).step_by(5) {
            for g in (0..=255).step_by(3) {
                for b in (0..=255).step_by(5) {
                    let color = Color::rgba(r as u8, g as u8, b as u8, 77);
                    assert_eq!(Hsv::of(color, Hsv::default()).color(77), color);
                }
            }
        }
    }

    #[test]
    fn known_colors_have_their_hue() {
        let hue = |r, g, b| Hsv::of(Color::rgb(r, g, b), Hsv::default()).h * 360.0;
        for (got, want) in [
            (hue(255, 0, 0), 0.0),
            (hue(255, 255, 0), 60.0),
            (hue(0, 255, 0), 120.0),
            (hue(0, 0, 255), 240.0),
            (hue(255, 0, 255), 300.0),
        ] {
            assert!((got - want).abs() < 0.01, "{got} for {want}");
        }
    }

    #[test]
    fn a_color_that_shows_already_moves_nothing() {
        // A dark color has many places. None of them may jump to another.
        let dark = Hsv {
            h: 0.6,
            s: 0.43,
            v: 0.021,
        };
        assert_eq!(Hsv::of(dark.color(9), dark), dark);
    }

    #[test]
    fn greys_and_black_keep_the_last_hue() {
        let blue = Hsv {
            h: 0.6,
            s: 0.8,
            v: 0.9,
        };
        let grey = Hsv::of(Color::rgb(128, 128, 128), blue);
        assert_eq!((grey.h, grey.s), (0.6, 0.0));
        let black = Hsv::of(Color::BLACK, blue);
        assert_eq!((black.h, black.s, black.v), (0.6, 0.8, 0.0));
    }
}
