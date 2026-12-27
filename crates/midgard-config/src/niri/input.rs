use serde::{Deserialize, Deserializer};

use super::raw::{boolean, number, text, whole, Table};
use super::{words, Warning, ACCEL_SPEED};

/// The `[input]` table: keyboard, touchpad and mouse. See the
/// [module docs](super) for what unset and wrong values mean.
///
/// ```toml
/// [input.keyboard]
/// repeat-rate = 40
/// xkb.layout = "us,de"
///
/// [input.touchpad]
/// tap = true
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Input {
    /// `[input.keyboard]`.
    pub keyboard: Keyboard,
    /// `[input.touchpad]`.
    pub touchpad: Touchpad,
    /// `[input.mouse]`.
    pub mouse: Mouse,
    /// The values that were left unset because they are wrong.
    pub warnings: Vec<Warning>,
}

/// `[input.keyboard]`. niri merges it key by key with the user's own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Keyboard {
    /// `xkb`: the layout.
    pub xkb: Xkb,
    /// `repeat-delay`: milliseconds until a held key repeats.
    pub repeat_delay: Option<u16>,
    /// `repeat-rate`: repeats per second. 0 turns repeating off.
    pub repeat_rate: Option<u8>,
    /// `numlock`: whether Num Lock is on at the start. `false` also turns off
    /// a `numlock` in the user's own config: write `numlock false`.
    pub numlock: Option<bool>,
}

/// `[input.keyboard.xkb]`. niri takes the block whole: with one key set, the
/// user's own `xkb` block no longer counts, not even its `model` or `file`.
///
/// niri does not check these texts. If no such layout exists, it logs that and
/// keeps the keymap it has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Xkb {
    /// `layout`: one or more layouts with commas, such as `us,de`.
    pub layout: Option<String>,
    /// `variant`: one for each layout, with commas, such as `,nodeadkeys`.
    pub variant: Option<String>,
    /// `options`: with commas, such as `compose:ralt,ctrl:nocaps`.
    pub options: Option<String>,
}

/// `[input.touchpad]`. niri takes the block whole: with one key set, the
/// user's own `touchpad` block no longer counts.
///
/// `tap`, `dwt` and `natural-scroll` can only be turned on in a niri config;
/// `tap false` is an error there. For `false`, write the block without them.
/// So `false` and unset differ only while nothing else is set in this table.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Touchpad {
    /// `tap`: a tap is a click.
    pub tap: Option<bool>,
    /// `dwt`: off while typing.
    pub dwt: Option<bool>,
    /// `natural-scroll`: the content follows the fingers.
    pub natural_scroll: Option<bool>,
    /// `accel-speed`: in [`ACCEL_SPEED`].
    pub accel_speed: Option<f64>,
    /// `accel-profile`.
    pub accel_profile: Option<AccelProfile>,
    /// `scroll-method`.
    pub scroll_method: Option<ScrollMethod>,
}

/// `[input.mouse]`. niri takes the block whole, as it does for [`Touchpad`],
/// and `natural-scroll = false` works in the same way.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Mouse {
    /// `natural-scroll`: the content follows the wheel.
    pub natural_scroll: Option<bool>,
    /// `accel-speed`: in [`ACCEL_SPEED`].
    pub accel_speed: Option<f64>,
    /// `accel-profile`.
    pub accel_profile: Option<AccelProfile>,
    /// `scroll-method`.
    pub scroll_method: Option<ScrollMethod>,
}

words! {
    /// How the speed of the hand changes the speed of the pointer.
    AccelProfile {
        /// Faster movements go further.
        Adaptive = "adaptive",
        /// Always the same.
        Flat = "flat",
    }
}

words! {
    /// What scrolls.
    ScrollMethod {
        /// Nothing.
        NoScroll = "no-scroll",
        /// Two fingers on the touchpad.
        TwoFinger = "two-finger",
        /// A finger at the edge of the touchpad.
        Edge = "edge",
        /// Moving while a button is held down.
        OnButtonDown = "on-button-down",
    }
}

impl Input {
    /// The name of the table.
    pub const TABLE: &'static str = "input";
}

impl Xkb {
    /// Whether to write no `xkb` block, so that the user's own applies.
    pub fn is_unset(&self) -> bool {
        *self == Xkb::default()
    }
}

impl Touchpad {
    /// Whether to write no `touchpad` block, so that the user's own applies.
    pub fn is_unset(&self) -> bool {
        *self == Touchpad::default()
    }
}

impl Mouse {
    /// Whether to write no `mouse` block, so that the user's own applies.
    pub fn is_unset(&self) -> bool {
        *self == Mouse::default()
    }
}

impl<'de> Deserialize<'de> for Input {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Input, D::Error> {
        let mut input = Table::top(Input::TABLE, deserializer)?;
        let mut warnings = Vec::new();
        let w = &mut warnings;

        let mut keyboard = input.table("keyboard", w);
        let mut xkb = keyboard.table("xkb", w);
        let mut touchpad = input.table("touchpad", w);
        let mut mouse = input.table("mouse", w);
        Ok(Input {
            keyboard: Keyboard {
                xkb: Xkb {
                    layout: xkb.take("layout", w, text),
                    variant: xkb.take("variant", w, text),
                    options: xkb.take("options", w, text),
                },
                repeat_delay: keyboard.take("repeat-delay", w, whole(0..=u16::MAX)),
                repeat_rate: keyboard.take("repeat-rate", w, whole(0..=u8::MAX)),
                numlock: keyboard.take("numlock", w, boolean),
            },
            touchpad: Touchpad {
                tap: touchpad.take("tap", w, boolean),
                dwt: touchpad.take("dwt", w, boolean),
                natural_scroll: touchpad.take("natural-scroll", w, boolean),
                accel_speed: touchpad.take("accel-speed", w, number(ACCEL_SPEED)),
                accel_profile: touchpad.take("accel-profile", w, AccelProfile::read),
                scroll_method: touchpad.take("scroll-method", w, ScrollMethod::read),
            },
            mouse: Mouse {
                natural_scroll: mouse.take("natural-scroll", w, boolean),
                accel_speed: mouse.take("accel-speed", w, number(ACCEL_SPEED)),
                accel_profile: mouse.take("accel-profile", w, AccelProfile::read),
                scroll_method: mouse.take("scroll-method", w, ScrollMethod::read),
            },
            warnings,
        })
    }
}
