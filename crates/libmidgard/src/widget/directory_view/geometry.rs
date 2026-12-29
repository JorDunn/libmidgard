//! Where the rows and tiles of a directory view are. All of it comes from
//! the place of an entry, so the ones that are not built need no layout.

use std::ops::Range;

use iced::{Point, Size};

/// The rows that are built above and below those on the screen.
const SPARE_ROWS: usize = 4;

/// The size and the spacing of the items. A list has one column, and no gap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Geometry {
    pub(super) columns: usize,
    pub(super) item: Size,
    /// The space between two items, and round them all.
    pub(super) gap: f32,
}

impl Geometry {
    pub(super) fn list(width: f32, row: f32) -> Self {
        Self {
            columns: 1,
            item: Size::new(width, row),
            gap: 0.0,
        }
    }

    /// As many tiles as fit side by side in `width`, and at least one.
    pub(super) fn grid(width: f32, tile: Size, gap: f32) -> Self {
        // The gap after each tile and one before the first.
        let columns = (width - gap) / (tile.width + gap);
        Self {
            columns: (columns as usize).max(1),
            item: tile,
            gap,
        }
    }

    /// The distance from one row to the next.
    pub(super) fn pitch(&self) -> f32 {
        self.item.height + self.gap
    }

    /// The height of `len` items.
    pub(super) fn height(&self, len: usize) -> f32 {
        len.div_ceil(self.columns) as f32 * self.pitch() + self.gap
    }

    /// The top left corner of an item.
    pub(super) fn corner(&self, place: usize) -> Point {
        let (row, column) = (place / self.columns, place % self.columns);
        Point::new(
            self.gap + column as f32 * (self.item.width + self.gap),
            self.gap + row as f32 * self.pitch(),
        )
    }

    /// The items that show, in part or in whole, in a view of this height
    /// that is scrolled down by `offset`.
    pub(super) fn on_screen(&self, offset: f32, view: f32, len: usize) -> Range<usize> {
        self.items(offset, view, len, 0)
    }

    /// [`on_screen`](Self::on_screen) with the rows to build before they show.
    pub(super) fn near_screen(&self, offset: f32, view: f32, len: usize) -> Range<usize> {
        self.items(offset, view, len, SPARE_ROWS)
    }

    fn items(&self, offset: f32, view: f32, len: usize, spare: usize) -> Range<usize> {
        let first = (offset / self.pitch()) as usize;
        let end = ((offset + view) / self.pitch()).ceil() as usize;
        let item = |row: usize| row.saturating_mul(self.columns).min(len);
        item(first.saturating_sub(spare))..item(end.saturating_add(spare))
    }

    /// The offset nearest to `offset` at which the row of `place` shows, with
    /// the gap above and below it. Of a row that does not fit, the top shows.
    pub(super) fn reveal(&self, place: usize, offset: f32, view: f32) -> f32 {
        let top = (place / self.columns) as f32 * self.pitch();
        let bottom = top + self.pitch() + self.gap;
        offset.max(bottom - view).min(top)
    }

    /// The offset at which the item that was at the top with `old` is there
    /// again.
    pub(super) fn carry(&self, old: &Self, offset: f32) -> f32 {
        if (self.columns, self.pitch()) == (old.columns, old.pitch()) {
            return offset;
        }
        let first = (offset / old.pitch()) as usize * old.columns;
        (first / self.columns) as f32 * self.pitch()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: f32 = 38.0;

    fn list() -> Geometry {
        Geometry::list(500.0, ROW)
    }

    fn grid(width: f32) -> Geometry {
        Geometry::grid(width, Size::new(96.0, 130.0), 12.0)
    }

    #[test]
    fn a_grid_has_as_many_columns_as_the_width_holds() {
        // Two tiles take 12 + 96 + 12 + 96 + 12.
        for (width, columns) in [
            (0.0, 1),
            (-50.0, 1),
            (f32::NAN, 1),
            (119.0, 1),
            (227.9, 1),
            (228.0, 2),
            (866.0, 7),
        ] {
            assert_eq!(grid(width).columns, columns, "in {width}");
        }
    }

    #[test]
    fn only_the_rows_near_the_screen_are_in_range() {
        let rows = 100_000;
        for (offset, on_screen, near) in [
            (0.0, 0..10, 0..14),
            (1.0, 0..11, 0..15),
            (50_000.0 * ROW, 50_000..50_010, 49_996..50_014),
            (99_990.0 * ROW, 99_990..100_000, 99_986..100_000),
            // Further than the end, as after a refresh.
            (200_000.0 * ROW, 100_000..100_000, 100_000..100_000),
        ] {
            assert_eq!(list().on_screen(offset, 10.0 * ROW, rows), on_screen);
            assert_eq!(list().near_screen(offset, 10.0 * ROW, rows), near);
        }
        assert_eq!(list().near_screen(0.0, 380.0, 0), 0..0);
        // Whole rows of tiles, and the last one as long as it is.
        let g = grid(866.0);
        assert_eq!(g.on_screen(0.0, 142.0, 100), 0..7);
        assert_eq!(g.on_screen(14.0 * 142.0, 142.0, 100), 98..100);
    }

    #[test]
    fn a_row_is_revealed_with_the_least_scrolling() {
        let view = 10.0 * ROW;
        for (place, offset, to) in [
            (5, 0.0, 0.0),
            (9, 0.0, 0.0),
            (10, 0.0, ROW),
            (3, 5.0 * ROW, 3.0 * ROW),
            (99_999, 0.0, 99_990.0 * ROW),
        ] {
            assert_eq!(list().reveal(place, offset, view), to, "row {place}");
        }
        // A view lower than a row shows its top.
        assert_eq!(list().reveal(7, 0.0, 10.0), 7.0 * ROW);
    }

    #[test]
    fn another_width_keeps_the_first_item_in_view() {
        let (wide, narrow) = (grid(866.0), grid(228.0));
        // The row of item 70 is number 10, and then number 35.
        assert_eq!(narrow.carry(&wide, 1420.0), 35.0 * 142.0);
        assert_eq!(wide.carry(&narrow, 35.0 * 142.0), 1420.0);
        assert_eq!(wide.carry(&wide, 33.0), 33.0);
    }
}
