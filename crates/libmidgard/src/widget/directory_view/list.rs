//! The heads of the columns and the rows of a
//! [`directory_list`](super::directory_list).
//!
//! Lifted from `src/ui/dirview/list.rs` of `MidgardDesktop/skidbladnir` at
//! commit `536d6cc` (`MIT OR Apache-2.0`). Later fixes there do not reach this
//! copy by themselves.

use iced::alignment::Horizontal;
use iced::widget::text::Wrapping;
use iced::widget::{button, container, row, text, Row};
use iced::{Center, Element, Fill, Length, Padding};
use midgard_theme::TypeRole;

use super::item::{self, Item};
use super::{format, DirectoryView, Part};
use crate::convert::{font, mono_font, ColorExt};
use crate::icon::{icon, Icon};
use crate::style;
use crate::widget::{centered, row_cursor_ring, EntryKind, SortKey};

/// The widths of the last two columns. The name takes the rest.
const SIZE_COLUMN: f32 = 100.0;
const DATE_COLUMN: f32 = 168.0;

/// The heads of the columns, `width` wide. A press on one sorts by it.
pub(super) fn head<'a, M>(view: &DirectoryView<'a, M>, width: f32) -> Element<'a, Part> {
    let gap = view.t.sizes.pill_gap;
    let cells = row![
        head_cell(view, "Name", SortKey::Name, Fill, Horizontal::Left),
        head_cell(
            view,
            "Size",
            SortKey::Size,
            SIZE_COLUMN.into(),
            Horizontal::Right
        ),
        head_cell(
            view,
            "Modified",
            SortKey::Modified,
            DATE_COLUMN.into(),
            Horizontal::Left
        ),
    ]
    .align_y(Center);
    container(cells)
        .width(width)
        .height(view.t.sizes.list_row)
        .padding([0.0, gap])
        .align_y(Center)
        .clip(true)
        .into()
}

fn head_cell<'a, M>(
    view: &DirectoryView<'a, M>,
    label: &'a str,
    key: SortKey,
    width: Length,
    align: Horizontal,
) -> Element<'a, Part> {
    let (t, cx) = (view.t, view.cx);
    let label = text(label)
        .size(t.typography.role(TypeRole::Label).size)
        .font(font(t, TypeRole::Label))
        .wrapping(Wrapping::None);
    let sort = view.directory.sort();
    let arrow = (sort.key == key).then(|| {
        let kind = if sort.descending {
            Icon::ArrowUpAZ
        } else {
            Icon::ArrowDownAZ
        };
        let tint = t.ground(cx).text.secondary.into_iced();
        icon(t, kind, t.sizes.icon_row, tint)
    });
    let content = Row::new()
        .push(label)
        .push(arrow)
        .spacing(t.sizes.gap_tight)
        .align_y(Center);
    // The text lines up with the values under it.
    let padding = Padding::from([t.sizes.gap_tight, 0.0]).right(inset(view, align));
    button(container(content).width(Fill).align_x(align))
        .width(width)
        .padding(padding)
        .style(style::button::bare(t, cx))
        .on_press(Part::Head(key))
        .into()
}

/// The space at the end of a column whose values are at its right, before
/// those of the next. Two values in the mono family need more than the space of
/// a letter between them, or they read as one.
fn inset<M>(view: &DirectoryView<'_, M>, align: Horizontal) -> f32 {
    if align == Horizontal::Right {
        3.0 * view.t.sizes.pill_gap
    } else {
        0.0
    }
}

/// The row of an entry, `width` wide.
pub(super) fn entry<'a, M>(
    view: &DirectoryView<'a, M>,
    item: Item<'a>,
    width: f32,
) -> Element<'a, Part> {
    let (t, cx) = (view.t, view.cx);
    let gap = t.sizes.pill_gap;
    let glyph = t.sizes.icon_row;
    let secondary = t.typography.role(TypeRole::Secondary).size;
    let value = |content: String, column: f32, align| {
        let content = text(content)
            .size(secondary)
            .font(mono_font(t))
            .wrapping(Wrapping::None);
        container(content)
            .width(column)
            .padding(Padding::ZERO.right(inset(view, align)))
            .align_x(align)
            .clip(true)
    };
    let size = match item.entry.kind {
        EntryKind::Directory => String::new(),
        _ => format::size(item.entry.size),
    };
    let date = item.entry.modified.map(|time| view.date(time));

    let picture = item::picture(view, item, glyph, glyph);
    let room = width - 2.0 * gap - glyph - gap - SIZE_COLUMN - DATE_COLUMN;
    let name = item::name(view, item, TypeRole::Body, room);
    let content = row![
        container(row![picture, name].spacing(gap).align_y(Center))
            .width(Fill)
            .clip(true),
        value(size, SIZE_COLUMN, Horizontal::Right),
        value(date.unwrap_or_default(), DATE_COLUMN, Horizontal::Left),
    ]
    .align_y(Center);
    let button = button(centered(content))
        .width(Fill)
        .height(Fill)
        .padding([0.0, gap])
        .style(style::button::list_row(t, cx, item.selected, item.focused))
        .on_press(Part::Item(item.place));
    row_cursor_ring(t, cx, item.selected, item.focused, button)
}
