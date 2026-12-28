//! Midgard-fixed layout sizes (spec section 3.3).
//!
//! Layout sizes are not theme values: every theme gets the same panel
//! heights, gaps, hit targets and row heights. Apart from later additions,
//! the field names and values are the v1 `Sizes` ones minus the four that moved into a theme's
//! geometry (`hairline` → `stroke.hairline`, `ring` → `stroke.ring`,
//! `window_border` → `stroke.window_border`, `icon_stroke` →
//! `stroke.icon`). The three scrim blurs stay here: blur is a compositor
//! concern, not a theme one.

/// One zoom step of a file view: the sizes its list and grid use at that
/// zoom level (style guide §5, "Zoom steps"). The layout sizes are logical
/// pixels. The steps are [`Sizes::zoom`], read through
/// [`Sizes::zoom_step`]. The maintainer chose the values on 2026-12-22.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomStep {
    /// Height of a row in a list view. It may be under [`Sizes::list_row`];
    /// such a row is for a pointer only, and a touch list uses
    /// [`Sizes::list_row_touch`].
    pub list_row: f32,
    /// Icon size in a list row. It may be over [`Sizes::icon_row`].
    pub list_icon: f32,
    /// Grid tile edge length.
    pub grid_tile: f32,
    /// Height of the label band under a grid tile.
    pub grid_label: f32,
    /// Gap between grid tiles.
    pub grid_gap: f32,
    /// Size in pixels of the thumbnail to request for this step. It is a
    /// request to a thumbnailer, not a layout size.
    pub thumb_px: u32,
}

/// Layout dimensions, hit targets and icon sizes, in logical pixels. The
/// one instance is [`SIZES`]; a resolved theme carries a copy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    pub panel_pill: f32,
    pub panel_bar: f32,
    /// Side margin of the islands panel from the screen edge, per style guide
    /// §5 ("Panel margins"). The ledger bar's counterpart is
    /// [`Sizes::panel_margin_ledger`]; the top margin of both panel styles is
    /// [`Sizes::panel_margin_ledger_top`] (18).
    ///
    /// Other shell surfaces (popovers, toasts, the notification centre) use
    /// [`Sizes::shell_edge_gap`] instead.
    pub panel_margin_islands: f32,
    pub panel_margin_ledger: f32,
    /// Gap between free-standing chrome surfaces: panel islands over the
    /// wallpaper, and equally an app window's outer gutter (saola-files
    /// uses it as its window gutter).
    pub island_gap: f32,
    /// Gap between an icon and its label *inside* a pill (`island_gap` is
    /// the gap between pills).
    pub pill_gap: f32,
    /// Maximum width of a text-bearing bar pill (the media "title — artist"
    /// pill) before its label truncates.
    pub pill_max_width: f32,
    /// Minimap dash geometry, for a niri column strip drawn as one dash per
    /// column (the panel draws a braid instead: see the `braid_*` sizes). A
    /// rest dash is a **round dot** (width
    /// equals `dash_height`, so `radius.indicator` closes it into a circle); the
    /// focused one keeps that height but is about twice as wide (per concept
    /// listing 2a — corrected from an earlier thin-rule geometry, Jordan's
    /// decision 2026-07-31); off-screen columns are narrower stubs at each
    /// end, reading as a dot squeezed in at the strip's edge.
    pub dash_height: f32,
    pub dash_width_rest: f32,
    pub dash_width_focused: f32,
    pub dash_width_stub: f32,
    pub dash_gap: f32,
    pub popover_top: f32,
    /// Inset of a shell surface from the screen edge it hugs — popovers,
    /// toasts and the notification centre (style guide §5). See
    /// [`Sizes::panel_margin_islands`] for the panel's own, differently-named,
    /// margin.
    pub shell_edge_gap: f32,
    pub popover_width: f32,
    /// Content padding inside a popover panel (style guide §8 "Popovers").
    pub popover_padding: f32,
    pub notification_centre_width: f32,
    /// Outer padding of the notification centre surface — the canonical
    /// centre rhythm (style guide §8), so a second consumer of the same
    /// shape (a panel indicator popover, a settings preview) composes it
    /// identically instead of reinventing the number.
    pub notification_centre_padding: f32,
    /// Gap between application groups inside the notification centre — part
    /// of the same canonical centre rhythm as
    /// [`Sizes::notification_centre_padding`].
    pub notification_centre_group_gap: f32,
    /// Height of one card/entry row inside the notification centre — part
    /// of the same canonical centre rhythm as
    /// [`Sizes::notification_centre_padding`].
    pub notification_centre_row: f32,
    /// Gap between an application group's header row and its first card,
    /// and between the cards of that group — the inside of the group, where
    /// [`Sizes::notification_centre_group_gap`] is the outside. Part of the
    /// same canonical centre rhythm as [`Sizes::notification_centre_padding`].
    pub notification_centre_card_gap: f32,
    pub launcher_width: f32,
    /// Cell edge length of one app tile in the launcher's **grid** layout
    /// (style guide §7, "Launcher (grid)"; saola-launcher). Above the 44 px
    /// touch minimum (`hit_target_touch`) on purpose: the grid layout is the
    /// tablet layout. The tile is a hit target, so the whole cell is the
    /// button (`style::button::app_tile`).
    ///
    /// The `launcher_tile*` family is deliberately separate from
    /// [`Sizes::grid_tile`] and its siblings, which size saola-files' icon
    /// grid. The two grids look alike but answer to different consumers and
    /// different input (touch versus pointer); one shared set of tokens would
    /// couple a file-manager change to the launcher.
    ///
    /// These tokens set the grid's *pitch* only. Consumers compute the column
    /// count themselves as `width / (launcher_tile + launcher_tile_gap)`.
    pub launcher_tile: f32,
    /// App-icon size inside a [`Sizes::launcher_tile`] cell. The missing-icon
    /// fallback (`style::container::icon_placeholder`) is drawn at this size
    /// too.
    pub launcher_tile_icon: f32,
    /// Height of the app-name label band under the icon in a
    /// [`Sizes::launcher_tile`] cell. `launcher_tile_icon +
    /// launcher_tile_label` must fit inside `launcher_tile`; the remainder is
    /// the cell's own padding.
    pub launcher_tile_label: f32,
    /// Gap between [`Sizes::launcher_tile`] cells, along both axes.
    pub launcher_tile_gap: f32,
    pub notification_card_width: f32,
    /// Menu/list row height (tray menus, popover lists).
    pub list_row: f32,
    /// List row height for touch layouts. [`Sizes::list_row`] (38) is under
    /// the 44 px touch minimum ([`Sizes::hit_target_touch`]), so a layout
    /// driven by a finger uses this instead — e.g. the ranked rows of the
    /// launcher's grid layout (style guide §7, "Launcher (grid)").
    pub list_row_touch: f32,
    /// Height of a bar-shaped hit target: the segmented control, and a title
    /// or header band such as the notification centre's header row (style
    /// guide §5). Two pixels taller than [`Sizes::list_row`], on purpose — it
    /// is a control band, not a list row.
    pub hit_target_bar: f32,
    pub hit_target_touch: f32,
    pub icon_bar: f32,
    pub icon_row: f32,
    pub icon_menu: f32,
    pub icon_bare: f32,
    /// Width and height of the pressable target round one
    /// [`Sizes::icon_bare`] glyph and its label in a bare-icon menu (style
    /// guide, "Bare-icon menu": the power and boot menus).
    pub bare_icon_target: f32,
    pub window_header: f32,
    /// Standard width of an app window's navigation sidebar (e.g. the file
    /// manager's places sidebar).
    pub window_sidebar: f32,
    /// Narrowest width of one tab in an app window's tab bar. A tab is
    /// [`Sizes::list_row`] tall. The maintainer chose the value on
    /// 2026-12-22.
    pub tab_min_width: f32,
    /// Widest width of one tab in an app window's tab bar; see
    /// [`Sizes::tab_min_width`] for the lower bound. A tab is
    /// [`Sizes::list_row`] tall. The maintainer chose the value on
    /// 2026-12-22.
    pub tab_max_width: f32,
    /// Width of the area that can be grabbed to move a pane divider in a
    /// split view. The visible divider is narrower: it stays a hairline
    /// (the theme's `stroke.hairline`). The maintainer chose the value on
    /// 2026-12-22.
    pub split_handle: f32,
    /// Narrowest width of one pane in a split view. The maintainer chose the
    /// value on 2026-12-22.
    pub pane_min_width: f32,
    /// Horizontal indent for each depth level of a tree row. It is one row
    /// icon ([`Sizes::icon_row`]) plus [`Sizes::gap_tight`], so a child's
    /// chevron lines up under its parent's icon. Depth shows by this indent
    /// only, never by color. The maintainer chose the value on 2026-12-22.
    pub tree_indent: f32,
    /// Default width of a side panel docked inside an app window (e.g. a
    /// file manager's info or tree panel). The `panel_side_*` and
    /// `panel_bottom_*` sizes are for docked panels only; the other
    /// `panel_*` sizes belong to the desktop's top panel. The maintainer
    /// chose the value on 2026-12-22.
    pub panel_side_default: f32,
    /// Narrowest width of a side panel docked inside an app window; below
    /// [`Sizes::panel_side_default`]. The maintainer chose the value on
    /// 2026-12-22.
    pub panel_side_min: f32,
    /// Default height of a bottom panel docked inside an app window (e.g. a
    /// file manager's terminal panel). The maintainer chose the value on
    /// 2026-12-22.
    pub panel_bottom_default: f32,
    /// Shortest height of a bottom panel docked inside an app window; below
    /// [`Sizes::panel_bottom_default`]. The maintainer chose the value on
    /// 2026-12-22.
    pub panel_bottom_min: f32,
    /// Height of the compact clock pill inside the ledger bar.
    pub panel_pill_clock: f32,
    /// Top margin of the panel from the screen edge, in both panel styles.
    /// The side margins are `panel_margin_islands` and
    /// `panel_margin_ledger`.
    pub panel_margin_ledger_top: f32,
    /// Gap between elements along the ledger bar.
    pub bar_element_gap: f32,
    /// Gap between readouts inside the bar's status cluster.
    pub bar_cluster_gap: f32,
    /// Gap between an icon and its value inside one status readout
    /// (tighter than `pill_gap`, which is the icon↔label gap in a pill).
    pub bar_icon_gap: f32,
    /// Gap between segments in a segmented control (saola-capture ×2,
    /// saola-files, and the gallery each carried it as a local 4.0). The
    /// track's own padding is a separate token, [`Sizes::track_inset`] —
    /// the two happen to share a value (4.0) today, but they are distinct
    /// roles.
    pub segment_inset: f32,
    /// The sub-`pill_gap` gap for tightly-related elements (saola-files ×6,
    /// saola-capture ×2 all used a local 4.0).
    pub gap_tight: f32,
    /// Height of a window's footer operations strip (saola-files ×2).
    pub ops_strip: f32,
    /// Grid-view tile edge length (saola-files icon grid).
    pub grid_tile: f32,
    /// Label band height under a grid tile (saola-files).
    pub grid_tile_label: f32,
    /// Gap between grid tiles (saola-files).
    pub grid_tile_gap: f32,
    /// The zoom steps of a file view (saola-files), smallest first. Only
    /// file views use them. Read one with [`Sizes::zoom_step`]. The
    /// maintainer chose the values on 2026-12-22.
    pub zoom: [ZoomStep; 5],
    /// Index of the default step in [`Sizes::zoom`]. That step equals
    /// [`Sizes::list_row`], [`Sizes::icon_row`], [`Sizes::grid_tile`],
    /// [`Sizes::grid_tile_label`] and [`Sizes::grid_tile_gap`].
    pub zoom_default: usize,
    /// Width of a context/popover *menu* (saola-files used 240 and 260;
    /// `popover_width` = 440 is a panel popover, wrong for menus).
    pub menu_width: f32,
    /// Width of a modal dialog (saola-files).
    pub dialog_width: f32,
    /// Thickness of a progress bar (saola-files).
    pub progress_girth: f32,
    /// Width of a capacity meter beside its reading, as in a status bar's
    /// end slot. The meter itself fills the width that it is given, so the
    /// app puts it in a container of this width. The maintainer chose the
    /// value on 2026-12-22.
    pub meter_width: f32,
    /// Icon tile inside a notification card (style guide §8; saola-capture's
    /// toast).
    pub icon_tile: f32,
    /// Notification card lifetime rule thickness (style guide §8;
    /// saola-capture's toast).
    pub life_rule: f32,
    /// Lock/greeter avatar circle diameter (saola-lockscreen).
    pub avatar_lock: f32,
    /// Glyph size for a placeholder avatar (`Icon::UserRound` inside the
    /// `avatar_lock` disc; the greeter's "Not listed?" tile). Sized so the
    /// glyph's visible figure carries about the same weight as two initials at
    /// `typography.size.avatar_initials`. No design mock specifies this value
    /// — it is a theme judgement, not a measurement; correct it here if a
    /// greeter mock lands.
    pub avatar_glyph: f32,
    /// Lock/greeter password field height (style guide §8 "Text fields").
    /// `62.0` is the midpoint of the v1 guide's 60–64 px range.
    /// saola-lockscreen shipped a field 68 px tall; it should adopt this
    /// token rather than keep its own constant. See
    /// `midgard::style::text_input::prompt`'s docs for the intended
    /// pairing.
    pub field_lock: f32,
    /// Height of a form field: a text field or a pick list in a form or at
    /// the end of a settings row (style guide, "Text fields"). The search
    /// field is [`Sizes::list_row`] and the password field on the lock
    /// screen [`Sizes::field_lock`].
    pub field_height: f32,
    /// Height of a toggle track (style guide, "Toggle, checkbox and radio").
    /// Give it to iced's `toggler` as its `size`; iced draws the track twice
    /// as wide as it is tall.
    pub toggle_height: f32,
    /// Diameter of the knob of a toggle that is [`Sizes::toggle_height`]
    /// tall. `midgard::style::toggles::toggler` draws it.
    pub toggle_knob: f32,
    /// Vertical gap between lock-screen stack elements (avatar, name,
    /// field) (saola-lockscreen).
    pub lock_stack_gap: f32,
    /// Vertical padding around a separator rule inside a popover
    /// (saola-panel ×2 used `island_gap / 2` = 5).
    pub popover_separator_gap: f32,
    /// Inset of a slider/scrollbar handle's travel inside its track
    /// (saola-panel used `pill_gap / 2`; quick-settings segmented track and
    /// scrollbar rail gap). Wired into `libmidgard`'s
    /// `widget::segmented_row` as the track's own padding — the
    /// "quick-settings segmented track" case, since a segmented control
    /// built from that constructor is exactly what backs saola-panel's
    /// quick settings. The slider-handle-travel and scrollbar-rail-gap
    /// cases have no style-closure hook in iced 0.14 (a slider's handle
    /// travel is computed by the widget itself; a scrollbar's rail margin
    /// is a `Scrollbar::margin(...)` builder call, not part of
    /// `scrollable::Style`) — those two intended uses are consumer-set and
    /// documented on `style::slider::rest` / `style::scrollable::rest`
    /// instead of forced into this crate.
    pub track_inset: f32,
    /// Radius of a drag handle dot (saola-capture selection chrome).
    pub handle_radius: f32,
    /// Width of the capture selection's size readout pill (saola-capture).
    pub readout_width: f32,
    /// Marching-ants selection outline: dash fill length (saola-capture).
    pub selection_dash_fill: f32,
    /// Marching-ants selection outline: gap between dashes (saola-capture).
    pub selection_dash_gap: f32,
    /// Thickness of the invisible bottom-edge gesture strip that
    /// saola-launcher owns (`design/TOUCH.md`). Thin on purpose: the strip
    /// sits on the Overlay layer above the on-screen keyboard, so a thick
    /// strip would eat the keyboard's space bar.
    pub edge_strip: f32,
    /// Minimum upward travel for a touch on the edge strip to count as a
    /// swipe (`design/TOUCH.md`). Measured within one touch grab, from the
    /// touch-down point. Must stay above [`Sizes::tap_tolerance`]; travel
    /// between the two is no action.
    pub swipe_threshold: f32,
    /// Maximum total travel for a touch on the edge strip to count as a tap
    /// (`design/TOUCH.md`). Must stay below [`Sizes::swipe_threshold`].
    pub tap_tolerance: f32,
    /// Compositor blur radius behind the launcher scrim (style guide §7
    /// "Scrims over the wallpaper"), in logical pixels. Paired with
    /// `scrim.launcher` (`Scrim::launcher`).
    ///
    /// iced 0.14 cannot blur content behind a window — there is no
    /// `backdrop-filter` equivalent in `container::Style` — so this is pure
    /// data for a consumer's own compositor effect (e.g. a layer-shell blur
    /// region), not something `libmidgard` renders itself. See
    /// [`Sizes::scrim_blur_modal`] for the fullest statement of this note.
    pub scrim_blur_launcher: f32,
    /// Compositor blur radius behind the workspace-overview scrim (style
    /// guide §7). Same
    /// out-of-scope-for-iced note as [`Sizes::scrim_blur_modal`].
    pub scrim_blur_overview: f32,
    /// Compositor blur radius behind a modal dialog's backdrop (style guide
    /// §7). Paired with `scrim.modal` (`Scrim::modal`) —
    /// `midgard::style::dialog` documents the full assembly recipe.
    ///
    /// **iced 0.14 cannot blur content behind a window**: there is no
    /// `backdrop-filter`-equivalent field anywhere in `container::Style`, so
    /// this crate can only carry the *number* the style guide specifies.
    /// Rendering the blur itself is a consumer/compositor concern (e.g. a
    /// Wayland layer-shell blur region, or a screenshot-based fake blur) —
    /// `libmidgard`'s dialog and scrim helpers only ever paint the flat
    /// `scrim.modal` color.
    ///
    /// The style guide gives the launcher and overview scrims their own
    /// blur values too (4px, 6px) rather than one shared number, so those
    /// get their own fields ([`Sizes::scrim_blur_launcher`],
    /// [`Sizes::scrim_blur_overview`]) instead of a single generic
    /// "backdrop blur" token.
    pub scrim_blur_modal: f32,
    /// Diameter of the status dot on an agent icon's corner, the `badge`
    /// look of the panel's AI island (style guide, "Agent icons"). The
    /// value is the one drawn in the mockup for issue #214. It is not
    /// [`Sizes::dash_height`], which sizes a semaphore dot that stands
    /// alone.
    pub agent_badge_dot: f32,
    /// Side of the square session tile, the `tile` look of the panel's AI
    /// island (style guide, "Agent icons"). The icon on it is
    /// [`Sizes::icon_bar`]. The value is the one drawn in the mockup for
    /// issue #214.
    pub agent_tile: f32,
    /// Height of the braid, the panel's column strip (style guide §9, "The
    /// braid"). The `braid_*` sizes are the values drawn in the mockup for
    /// issue #217; the panel draws the strands itself.
    pub braid_height: f32,
    /// Distance between the centres of the two outer strands of the braid.
    pub braid_span: f32,
    /// Line width of a braid strand.
    pub braid_strand: f32,
    /// Line width of a strand in the focused column of the `beard` braid. The
    /// other two shapes keep [`Sizes::braid_strand`] and fill the focused
    /// loop.
    pub braid_strand_focused: f32,
    /// Length of one column of the `knotwork` and `twist` braids.
    pub braid_column: f32,
    /// Length of the focused column, in all three braid shapes.
    pub braid_column_focused: f32,
    /// Length of one unfocused column of the `beard` braid.
    pub braid_column_beard: f32,
    /// Clear ground on each side of the over strand where a braid strand
    /// passes under it.
    pub braid_crossing_gap: f32,
    /// Size of the mark in the bar. Every other bar icon is
    /// [`Sizes::icon_bar`].
    pub icon_bar_mark: f32,
    /// Line width of the mark in the bar, in units of the mark's 24 by 24 view
    /// box and not in px. It is the same in every theme: `midgard::icon::heavy_mark`
    /// draws with it in place of the theme's `stroke.icon`.
    pub mark_stroke: f32,
}

impl Sizes {
    /// The zoom step at index `i`. An index past the last step gives the
    /// last step, so a consumer can count up without a bounds check.
    pub fn zoom_step(&self, i: usize) -> &ZoomStep {
        &self.zoom[i.min(self.zoom.len() - 1)]
    }
}

/// The fixed layout sizes every theme shares.
pub const SIZES: Sizes = Sizes {
    panel_pill: 40.0,
    panel_bar: 48.0,
    panel_margin_islands: 20.0,
    panel_margin_ledger: 20.0,
    island_gap: 10.0,
    pill_gap: 8.0,
    pill_max_width: 280.0,
    dash_height: 16.0,
    dash_width_rest: 16.0,
    dash_width_focused: 34.0,
    dash_width_stub: 10.0,
    dash_gap: 5.0,
    popover_top: 72.0,
    shell_edge_gap: 26.0,
    popover_width: 440.0,
    popover_padding: 20.0,
    notification_centre_width: 460.0,
    notification_centre_padding: 20.0,
    notification_centre_group_gap: 10.0,
    notification_centre_row: 38.0,
    notification_centre_card_gap: 4.0,
    launcher_width: 640.0,
    launcher_tile: 84.0,
    launcher_tile_icon: 48.0,
    launcher_tile_label: 32.0,
    launcher_tile_gap: 16.0,
    notification_card_width: 440.0,
    list_row: 38.0,
    list_row_touch: 48.0,
    hit_target_bar: 40.0,
    hit_target_touch: 44.0,
    icon_bar: 16.0,
    icon_row: 16.0,
    icon_menu: 19.0,
    icon_bare: 32.0,
    bare_icon_target: 84.0,
    window_header: 46.0,
    window_sidebar: 200.0,
    tab_min_width: 120.0,
    tab_max_width: 240.0,
    split_handle: 8.0,
    pane_min_width: 240.0,
    tree_indent: 20.0,
    panel_side_default: 240.0,
    panel_side_min: 180.0,
    panel_bottom_default: 220.0,
    panel_bottom_min: 120.0,
    panel_pill_clock: 32.0,
    panel_margin_ledger_top: 18.0,
    bar_element_gap: 14.0,
    bar_cluster_gap: 15.0,
    bar_icon_gap: 7.0,
    segment_inset: 4.0,
    gap_tight: 4.0,
    ops_strip: 56.0,
    grid_tile: 96.0,
    grid_tile_label: 34.0,
    grid_tile_gap: 12.0,
    zoom: [
        ZoomStep {
            list_row: 30.0,
            list_icon: 16.0,
            grid_tile: 72.0,
            grid_label: 34.0,
            grid_gap: 8.0,
            thumb_px: 256,
        },
        ZoomStep {
            list_row: 38.0,
            list_icon: 16.0,
            grid_tile: 96.0,
            grid_label: 34.0,
            grid_gap: 12.0,
            thumb_px: 256,
        },
        ZoomStep {
            list_row: 44.0,
            list_icon: 24.0,
            grid_tile: 128.0,
            grid_label: 34.0,
            grid_gap: 12.0,
            thumb_px: 256,
        },
        ZoomStep {
            list_row: 52.0,
            list_icon: 32.0,
            grid_tile: 160.0,
            grid_label: 34.0,
            grid_gap: 16.0,
            thumb_px: 512,
        },
        ZoomStep {
            list_row: 64.0,
            list_icon: 48.0,
            grid_tile: 224.0,
            grid_label: 34.0,
            grid_gap: 16.0,
            thumb_px: 512,
        },
    ],
    zoom_default: 1,
    menu_width: 250.0,
    dialog_width: 380.0,
    progress_girth: 6.0,
    meter_width: 96.0,
    icon_tile: 36.0,
    life_rule: 3.0,
    avatar_lock: 88.0,
    avatar_glyph: 40.0,
    field_lock: 62.0,
    field_height: 38.0,
    toggle_height: 28.0,
    toggle_knob: 22.0,
    lock_stack_gap: 20.0,
    popover_separator_gap: 5.0,
    track_inset: 4.0,
    handle_radius: 5.0,
    readout_width: 136.0,
    selection_dash_fill: 6.0,
    selection_dash_gap: 4.0,
    edge_strip: 8.0,
    swipe_threshold: 48.0,
    tap_tolerance: 10.0,
    scrim_blur_launcher: 4.0,
    scrim_blur_overview: 6.0,
    scrim_blur_modal: 7.0,
    agent_badge_dot: 8.0,
    agent_tile: 24.0,
    braid_height: 16.0,
    braid_span: 12.4,
    braid_strand: 2.2,
    braid_strand_focused: 3.1,
    braid_column: 19.0,
    braid_column_focused: 27.0,
    braid_column_beard: 18.0,
    braid_crossing_gap: 1.3,
    icon_bar_mark: 24.0,
    mark_stroke: 3.5,
};

/// The Midgard-fixed control paddings, `[vertical, horizontal]` logical
/// pixels (spec section 3.3: "`Paddings` stay fixed too"). Like [`SIZES`],
/// they are not theme values. The values are the ones v1 shipped; the
/// `paddings_are_the_fixed_constant_with_v1_values` test pins them.
pub const PADDINGS: crate::Paddings = crate::Paddings {
    pill_button: [6.0, 14.0],
    icon_button: [6.0, 12.0],
    strip: [6.0, 10.0],
    breadcrumb: [4.0, 10.0],
    dialog_button: [10.0, 16.0],
};
