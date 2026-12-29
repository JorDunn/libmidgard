//! An image in a box of a given size: [`thumbnail`].

mod checker;
mod image;
#[cfg(test)]
mod tests;

use iced::keyboard::key::Named;
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, image as image_widget, stack};
use iced::{Center, ContentFit, Element, Fill, Size, Task};
use midgard_theme::{Chrome, Theme};

use self::checker::Checker;
pub use self::image::{ThumbnailError, ThumbnailImage};
use super::focus::focus_stop_at;
use super::text;
use crate::avatar::Photo;
use crate::convert::ColorExt;
use crate::fonts::read_on_a_thread;
use crate::icon::{icon, Icon};
use crate::style;
use crate::style::button::{selectable, SelectedLook};

/// What a [`thumbnail`] shows. The app keeps it in its state.
#[derive(Debug, Clone, Default)]
pub enum Thumbnail {
    /// The image is not there yet.
    #[default]
    Loading,
    /// The image.
    Ready(ThumbnailImage),
    /// The image cannot be read.
    Failed,
}

impl From<Result<ThumbnailImage, ThumbnailError>> for Thumbnail {
    fn from(image: Result<ThumbnailImage, ThumbnailError>) -> Self {
        image.map_or(Self::Failed, Self::Ready)
    }
}

impl Thumbnail {
    /// Reads and decodes an image on a thread of its own, and gives
    /// [`Ready`](Self::Ready) or [`Failed`](Self::Failed) once.
    ///
    /// `size` is the box that the image is for, in logical pixels, and
    /// `scale_factor` that of the window. `decode` runs on the thread. It gets
    /// the size to decode to ([`ThumbnailImage::pixels_for`]) and returns the
    /// size and the RGBA pixels of the image, or `None` if it cannot read it. A
    /// decoder that cannot scale may return the image at its full size, which is
    /// then scaled down here. Give it
    /// [`ThumbnailImage::MAX_DECODED_BYTES`] as its limit. Pixels that are
    /// wrong, an image over that limit and a `decode` that panics all give
    /// `Failed`. An app that wants to tell an image over the limit from one that
    /// cannot be read calls [`ThumbnailImage::new`] itself and reads the
    /// [`ThumbnailError`].
    ///
    /// There is no time limit. A `decode` that never returns leaves the
    /// thumbnail on [`Loading`](Self::Loading) and keeps its thread.
    ///
    /// Show [`Loading`](Self::Loading) until the answer comes. When the user can
    /// choose another image in the meantime, put the path in the message, as
    /// here, and drop an answer for an old one. Load again for a larger box.
    ///
    /// Each call starts a thread. For a folder with many images, use a queue of
    /// the app's own and [`ThumbnailImage::new`].
    ///
    /// ```no_run
    /// use std::path::{Path, PathBuf};
    ///
    /// use iced::{Size, Task};
    /// use midgard::widget::Thumbnail;
    ///
    /// #[derive(Debug, Clone)]
    /// enum Message {
    ///     Loaded(PathBuf, Thumbnail),
    /// }
    ///
    /// /// The app's own decoder, with a limit on the memory that it takes.
    /// fn decode(path: &Path, within: Size<u32>) -> Option<(Size<u32>, Vec<u8>)> {
    ///     # let _ = (path, within);
    ///     # None
    /// }
    ///
    /// fn load(path: PathBuf, size: Size, scale_factor: f32) -> Task<Message> {
    ///     let file = path.clone();
    ///     Thumbnail::load(size, scale_factor, move |within| decode(&file, within))
    ///         .map(move |thumbnail| Message::Loaded(path.clone(), thumbnail))
    /// }
    /// ```
    pub fn load(
        size: impl Into<Size>,
        scale_factor: f32,
        decode: impl FnOnce(Size<u32>) -> Option<(Size<u32>, Vec<u8>)> + Send + 'static,
    ) -> Task<Self> {
        Task::future(decoded(
            ThumbnailImage::pixels_for(size, scale_factor),
            decode,
        ))
    }
}

/// Runs `decode` on a thread of its own and checks what it gives.
async fn decoded(
    within: Size<u32>,
    decode: impl FnOnce(Size<u32>) -> Option<(Size<u32>, Vec<u8>)> + Send + 'static,
) -> Thumbnail {
    // The thread gives no answer when `decode` panics.
    let given = read_on_a_thread(move || {
        let (size, pixels) = decode(within)?;
        ThumbnailImage::new(size, pixels, within).ok()
    });
    let image = given.await.ok().flatten();
    image.map_or(Thumbnail::Failed, Thumbnail::Ready)
}

/// An image in a box of `size` logical pixels, with a state while it loads and
/// one when it cannot be read.
///
/// **Fitting.** All of the image is shown, in its own proportions, in the middle
/// of the box. A larger image is made smaller until it fits. A smaller one keeps
/// its size, one logical pixel for each of its pixels, because enlarging it
/// would only make it unclear. The rest of the box is `surface.sunken`. Behind an
/// image with see-through parts there is a checker of `fill.strong` on that, so
/// that a dark image shows in a dark theme too.
///
/// **Size.** The box has the same size in all three states, so nothing moves
/// when the image arrives. For a tile in a file grid take `grid_tile` of a
/// [zoom step](midgard_theme::Sizes::zoom_step). A large preview, the main image
/// of a page, is 16:9 and as wide as
/// [`pane_min_width`](midgard_theme::Sizes::pane_min_width) less the space around
/// a control, which is `sizes.gap_tight` and the room of the focus ring on each
/// side (see [`focus_stop`](super::focus_stop)). The style guide has the sum
/// (section 8, "Thumbnail"). Decode the image for the box
/// and the scale factor of the window, with [`Thumbnail::load`] or
/// [`ThumbnailImage::pixels_for`]. One that was decoded for a smaller box stays
/// at that size in a larger box. A side that is negative, infinite or
/// not a number counts as zero.
///
/// **Corners** are `radius.tile`. The GPU renderer (`wgpu`) also rounds an image
/// that reaches the corners of the box. The software renderer (`tiny-skia`)
/// draws it square.
///
/// **Loading and failed** each have an icon of their own, and words under it. A
/// box with a side shorter than the smallest `grid_tile` (72) has only the icon.
/// Nothing moves while the image loads.
///
/// **Pressing.** Without `on_press` this is a picture and no stop for the Tab
/// key. With it, in every state, the thumbnail is one stop, and a press, Enter
/// or Space sends the message. The box then has a frame of `sizes.gap_tight` on
/// each side, which shows the pointer, and the focus ring goes round that frame,
/// as in [`focus_stop`](super::focus_stop). So the whole is larger than `size`.
/// Do not wrap it in a `focus_stop`. The Tab key is up to the app, as there. It
/// has no look for the chosen one of several images: say that beside it.
///
/// ```no_run
/// use midgard::widget::{self, Thumbnail};
/// use midgard::{Chrome, Theme};
///
/// #[derive(Clone)]
/// enum Message {
///     ChooseWallpaper,
/// }
///
/// let t = Theme::default();
/// let wallpaper = Thumbnail::Loading;
/// let side = t.sizes.zoom_step(4).grid_tile;
/// let choose = Some(Message::ChooseWallpaper);
/// let _button = widget::thumbnail(&t, Chrome::Window, &wallpaper, [side, side], choose);
/// ```
pub fn thumbnail<'a, M: Clone + 'a>(
    t: &Theme,
    cx: Chrome,
    thumbnail: &Thumbnail,
    size: impl Into<Size>,
    on_press: Option<M>,
) -> Element<'a, M> {
    let Size { width, height } = size.into();
    // A side that is negative, infinite or not a number counts as zero. The
    // software renderer panics on an infinite box.
    let side = |length: f32| {
        if length.is_finite() {
            length.max(0.0)
        } else {
            0.0
        }
    };
    let size = Size::new(side(width), side(height));
    let picture = picture(t, cx, thumbnail, size);
    let Some(message) = on_press else {
        return picture;
    };
    let frame = t.sizes.gap_tight;
    let radius = t.geometry.radius.tile + frame;
    let look = SelectedLook::selection(t.ground(cx));
    let button = button(picture)
        .padding(frame)
        .style(selectable(t, cx, false, false, radius, false, look))
        .on_press(message.clone());
    let on_key = move |key| matches!(key, Named::Enter | Named::Space).then(|| message.clone());
    focus_stop_at(t, cx, button, on_key, radius)
}

/// All of the image, and never larger than it is.
const FIT: ContentFit = ContentFit::ScaleDown;

/// The box and what is in it.
fn picture<'a, M: 'a>(t: &Theme, cx: Chrome, thumbnail: &Thumbnail, size: Size) -> Element<'a, M> {
    let content = match thumbnail {
        Thumbnail::Ready(image) => {
            let photo = Element::new(Photo(
                image_widget(image.handle.clone())
                    .width(Fill)
                    .height(Fill)
                    .content_fit(FIT)
                    .border_radius(t.geometry.radius.tile),
            ));
            if image.translucent {
                stack![Element::new(Checker::new(t, cx, image.size)), photo].into()
            } else {
                photo
            }
        }
        Thumbnail::Loading => state(t, cx, size, Icon::Image, "Loading…"),
        Thumbnail::Failed => state(t, cx, size, Icon::ImageOff, "Can't read image"),
    };
    container(content)
        .center_x(size.width)
        .center_y(size.height)
        .clip(true)
        .style(style::container::tile(t, cx))
        .into()
}

/// What stands in for an image that is not there.
fn state<'a, M: 'a>(
    t: &Theme,
    cx: Chrome,
    size: Size,
    kind: Icon,
    words: &'static str,
) -> Element<'a, M> {
    let tint = t.ground(cx).text.secondary.into_iced();
    let glyph = icon(t, kind, t.sizes.icon_menu, tint);
    let room_for_words = t.sizes.zoom_step(0).grid_tile;
    if size.width.min(size.height) < room_for_words {
        return glyph.into();
    }
    let words = text::secondary(t, cx, words)
        .align_x(Center)
        .wrapping(Wrapping::WordOrGlyph);
    column![glyph, words]
        .spacing(t.sizes.gap_tight)
        .align_x(Center)
        .into()
}
