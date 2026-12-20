//! Rule (divider) style: [`rest`].
//!
//! `rule::Style` has no `Status`, like [`crate::style::container`] and
//! [`crate::style::progress`]. A rule is a hairline, so it reads the
//! ground's `rule.hairline` at full length with square ends.

use iced::widget::rule::{FillMode, Style};
use saola_tokens::resolved::Theme;
use saola_tokens::Chrome;

use crate::convert::ColorExt;

pub fn rest(t: &Theme, cx: Chrome) -> impl Fn(&iced::Theme) -> Style + Clone {
    let color = t.ground(cx).rule.hairline.into_iced();

    move |_| Style {
        color,
        radius: 0.0.into(),
        fill_mode: FillMode::Full,
        snap: true,
    }
}
