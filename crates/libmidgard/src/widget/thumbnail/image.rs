//! The pixels of a thumbnail: checked, and never larger than a renderer can
//! take in one piece.

use std::fmt;

use iced::widget::image::Handle;
use iced::Size;

/// A decoded image that is safe to draw: its pixels match its size, and no
/// side is longer than [`MAX_SIDE`](Self::MAX_SIDE).
///
/// `libmidgard` has no image decoder. The app decodes the file, on a thread of
/// its own, and gives the pixels to [`new`](Self::new).
/// [`Thumbnail::load`](super::Thumbnail::load) does the part with the thread.
///
/// Make it once and keep it. A clone is cheap and shares the pixels, but every
/// `new` is another image for the renderer to upload.
#[derive(Debug, Clone)]
pub struct ThumbnailImage {
    pub(super) handle: Handle,
    pub(super) size: Size<u32>,
    /// Some of it is see-through.
    pub(super) translucent: bool,
}

/// Why pixels cannot be a [`ThumbnailImage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbnailError {
    /// The width or the height is zero.
    Empty,
    /// There are more or fewer bytes than the size needs, four for each pixel.
    WrongLength,
    /// The image has more than [`ThumbnailImage::MAX_DECODED_BYTES`].
    TooLarge,
}

impl fmt::Display for ThumbnailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "the image has no pixels",
            Self::WrongLength => "the pixel data does not match the size of the image",
            Self::TooLarge => "the image is too large",
        })
    }
}

impl std::error::Error for ThumbnailError {}

impl ThumbnailImage {
    /// The longest side of an image that is drawn, in pixels. iced's GPU
    /// renderer cuts a larger one into pieces of this size.
    pub const MAX_SIDE: u32 = 2048;

    /// The most bytes that an image may have before it is scaled down, at four
    /// for each pixel: 256 MiB, or 8192 by 8192 pixels. Also give this limit to
    /// the decoder, so that a larger image is not decoded at all.
    pub const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;

    /// The size in pixels to decode an image to, for a box of `size` logical
    /// pixels in a window with this scale factor. No side is longer than
    /// [`MAX_SIDE`](Self::MAX_SIDE) or shorter than one.
    pub fn pixels_for(size: impl Into<Size>, scale_factor: f32) -> Size<u32> {
        let size = size.into();
        // Not below one, where the image would be smaller than its box.
        let scale = if scale_factor.is_finite() {
            scale_factor.max(1.0)
        } else {
            1.0
        };
        // The cast gives zero for a side that is not a number.
        let side = |length: f32| ((length * scale).ceil() as u32).clamp(1, Self::MAX_SIDE);
        Size::new(side(size.width), side(size.height))
    }

    /// Checks decoded pixels and scales them down until they fit in `within`,
    /// which comes from [`pixels_for`](Self::pixels_for). The proportions stay.
    /// An image that already fits is not changed, and none is made larger.
    ///
    /// `pixels` is RGBA, row by row from the top, with one byte for each channel
    /// and the alpha not multiplied in. A `within` with a side over
    /// [`MAX_SIDE`](Self::MAX_SIDE) counts as `MAX_SIDE` there.
    ///
    /// Scaling reads every pixel, so call this on the thread that decodes.
    pub fn new(
        size: Size<u32>,
        pixels: Vec<u8>,
        within: Size<u32>,
    ) -> Result<Self, ThumbnailError> {
        let needed = (u64::from(size.width) * u64::from(size.height)).saturating_mul(4);
        if needed == 0 {
            return Err(ThumbnailError::Empty);
        }
        if needed > Self::MAX_DECODED_BYTES {
            return Err(ThumbnailError::TooLarge);
        }
        if pixels.len() as u64 != needed {
            return Err(ThumbnailError::WrongLength);
        }
        let to = fit(size, within);
        let pixels = if to == size {
            pixels
        } else {
            scale_down(size, &pixels, to)
        };
        Ok(Self {
            translucent: pixels.iter().skip(3).step_by(4).any(|alpha| *alpha < 255),
            handle: Handle::from_rgba(to.width, to.height, pixels),
            size: to,
        })
    }

    /// The size in pixels, after scaling.
    pub fn size(&self) -> Size<u32> {
        self.size
    }
}

/// The largest size with the proportions of `size` that is in `within`, in
/// [`ThumbnailImage::MAX_SIDE`] and not over `size` itself.
fn fit(size: Size<u32>, within: Size<u32>) -> Size<u32> {
    let limit = |side: u32| side.clamp(1, ThumbnailImage::MAX_SIDE);
    let (most_w, most_h) = (limit(within.width), limit(within.height));
    if size.width <= most_w && size.height <= most_h {
        return size;
    }
    // `side` times `to` over `from`, rounded.
    let scale = |side: u32, to: u32, from: u32| {
        let (side, to, from) = (u64::from(side), u64::from(to), u64::from(from));
        ((side * to + from / 2) / from).max(1) as u32
    };
    let width_decides =
        u64::from(size.width) * u64::from(most_h) >= u64::from(size.height) * u64::from(most_w);
    if width_decides {
        Size::new(most_w, scale(size.height, most_w, size.width))
    } else {
        Size::new(scale(size.width, most_h, size.height), most_h)
    }
}

/// Makes each new pixel the average of the old ones that it covers, and each of
/// those counts by how much of it is covered. Colors count by their alpha too,
/// or a see-through pixel would tint the ones beside it.
fn scale_down(from: Size<u32>, pixels: &[u8], to: Size<u32>) -> Vec<u8> {
    // Along one side, measured in parts so small that an old pixel is `to` of
    // them and a new one `from`. So every length is a whole number.
    let covered = |at: u32, from: u32, to: u32| {
        let (at, from, to) = (u64::from(at), u64::from(from), u64::from(to));
        let (start, end) = (at * from, (at + 1) * from);
        (start / to..end.div_ceil(to)).map(move |old| {
            (
                old as usize,
                ((old + 1) * to).min(end) - (old * to).max(start),
            )
        })
    };
    let row = from.width as usize * 4;
    // The weights of one new pixel add up to this.
    let whole = u64::from(from.width) * u64::from(from.height);
    let mut out = Vec::with_capacity(to.width as usize * to.height as usize * 4);
    for y in 0..to.height {
        for x in 0..to.width {
            let mut color = [0_u64; 3];
            let mut alpha = 0_u64;
            for (old_y, high) in covered(y, from.height, to.height) {
                for (old_x, wide) in covered(x, from.width, to.width) {
                    let pixel = &pixels[old_y * row + old_x * 4..][..4];
                    let a = u64::from(pixel[3]) * wide * high;
                    alpha += a;
                    for (sum, channel) in color.iter_mut().zip(pixel) {
                        *sum += u64::from(*channel) * a;
                    }
                }
            }
            let average = |sum: u64, count: u64| ((sum + count / 2) / count.max(1)) as u8;
            out.extend(color.map(|sum| average(sum, alpha)));
            out.push(average(alpha, whole));
        }
    }
    out
}
