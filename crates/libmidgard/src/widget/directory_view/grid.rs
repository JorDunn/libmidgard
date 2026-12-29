//! The tiles of a [`directory_grid`](super::directory_grid).
//!
//! Lifted from `src/ui/dirview/grid.rs` of `MidgardDesktop/skidbladnir` at
//! commit `536d6cc` (`MIT OR Apache-2.0`). Later fixes there do not reach this
//! copy by themselves.

use iced::widget::{button, column, container};
use iced::{Element, Fill, Size};
use midgard_theme::{Theme, TypeRole};

use super::item::{self, Item};
use super::{DirectoryView, Part};
use crate::style;
use crate::widget::tile_cursor_ring;

/// The size of a tile with its name.
pub(super) fn tile_size(t: &Theme) -> Size {
    let sizes = &t.sizes;
    Size::new(sizes.grid_tile, sizes.grid_tile + sizes.grid_tile_label)
}

/// The tile of an entry.
pub(super) fn entry<'a, M>(view: &DirectoryView<'a, M>, item: Item<'a>) -> Element<'a, Part> {
    let (t, cx) = (view.t, view.cx);
    // Round the picture too, or it would lie over the ring and the selection.
    let edge = t.sizes.gap_tight;
    let side = t.sizes.grid_tile - 2.0 * edge;
    let picture = item::picture(view, item, side, t.sizes.icon_bare);
    let name = item::name(view, item, TypeRole::Secondary, side);
    let content = column![
        container(picture).center(side),
        container(name).center(Fill).clip(true),
    ];
    let button = button(content)
        .width(Fill)
        .height(Fill)
        .padding(edge)
        .style(style::button::selection_tile(
            t,
            cx,
            item.selected,
            item.focused,
        ))
        .on_press(Part::Item(item.place));
    tile_cursor_ring(t, cx, item.selected, item.focused, button)
}
