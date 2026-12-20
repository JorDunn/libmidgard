//! The context axis ([`Chrome`]) and the gradient types a resolved scrim
//! uses.

use crate::Color;
use serde::{Deserialize, Serialize};

/// One stop of a [`ScrimGradient`]: a color and its position along the
/// gradient axis (`0.0` = start, `1.0` = end).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    pub color: Color,
    pub position: f32,
}

/// A linear-gradient scrim: an axis angle (CSS convention: degrees
/// clockwise from pointing up, so `180.0` runs top to bottom) and three
/// color stops.
///
/// Three stops is what the Saola design language uses today (the
/// lock/greeter at-rest scrim: heavier at both screen edges, nearly clear
/// above center where the clock sits). The fixed-size array keeps the type
/// `Copy`; it can grow to more stops later if a scrim ever needs them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrimGradient {
    pub angle_deg: f32,
    pub stops: [GradientStop; 3],
}

/// Where a control lives: shell chrome, or inside an app window.
///
/// `Chrome` picks which of a theme's two grounds a control reads
/// (`Theme::ground`). A control in **shell chrome** (panel, popovers,
/// launcher) rests as a full-opacity ivory pill (the style guide section 6
/// recipe); **inside an app window** rest recedes into the translucent fill
/// steps instead, so it never out-shouts the one terracotta control beside
/// it. Whether the two grounds differ is the theme file's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Chrome {
    /// Shell chrome — panel, popovers, launcher, lock, notification centre.
    Shell,
    /// Inside an application window (its own frame, header, and content).
    Window,
}
