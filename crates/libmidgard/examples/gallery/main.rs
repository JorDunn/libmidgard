//! The Midgard gallery: a live catalog of every token and style helper.
//!
//! Run with `cargo run -p libmidgard --example gallery`.
//!
//! Five pages: Widgets (every style helper and bundled composite), Colors
//! (every color token as labeled swatches), Typography (the three IBM Plex
//! families + the type roles), Spacing (radii, strokes and size
//! visualizers) and Matrix (Index and Classic, light and dark, with shell
//! and window side by side).
//!
//! The sidebar has a theme picker (the catalog), a mode picker (light, dark
//! or follow system) and a chrome toggle. A pick saves `theme.toml` in the
//! user's config directory; a mode pick then writes the system colour
//! scheme too. The window follows `theme.toml` and the system colour scheme
//! through the watcher in `midgard::live`.

// Rust directory examples resolve modules relative to this file exactly
// like a binary crate's `src/main.rs` would, so `mod pages;` here pulls in
// `pages/mod.rs`, which in turn declares the three page submodules.
mod appearance;
mod pages;

use std::path::{Path, PathBuf};
use std::time::Duration;

use iced::keyboard::{self, key::Named};
use iced::widget::{
    button, canvas, checkbox, column, combo_box, container, pane_grid, pick_list, radio, row,
    scrollable, slider, table, text, text_editor, text_input, toggler, tooltip, vertical_slider,
    Space,
};
use iced::{Element, Fill, Point, Rectangle, Size, Task};
use midgard::canvas::SelectionChrome;
use midgard::fonts::FontFamilies;
use midgard::indeterminate::indeterminate_rule;
use midgard::live::system::sync_color_scheme_change;
use midgard::marquee::marquee;
use midgard::style::container::{DashState, ScrimKind, SessionStatus};
use midgard::widget::{
    Banner, BannerStatus, Directory, DirectoryAction, DirectoryEntry, DirectoryEvent, Disclosure,
    DisclosureRow, Dock, Emphasis, EntryKind, PanelSpec, Place, PlacesRow, SelectionMode,
    SettingsGroup, SettingsRow, SidebarEntry, TabSpec, Thumbnail,
};
use midgard::{
    avatar, chrome, convert, icon, motion, style, widget, Chrome, ColorExt, Icon, Theme,
};
use midgard_config::Config;
use midgard_theme::{Catalog, Mode, Selection};
use midgard_theme::{TypeRole, BEHAVIOUR, PADDINGS};

use appearance::{EventOutcome, ModeChoice};

/// The options shown in the Widgets page's pick list demo.
const PICK_LIST_OPTIONS: &[&str] = &["Light", "Dark", "Auto"];

/// Choices with one label that no field of the specimen has room for.
const LONG_CHOICES: &[&str] = &[
    "Follow the time of day where this computer is, and change over slowly at dusk and at dawn",
    "Always the same",
];

/// Choices that a low window has no room for.
const MANY_CHOICES: &[&str] = &[
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
    "Every month",
    "Every other month",
    "Twice a year",
    "Once a year",
    "Never",
];

/// The rows of the split view specimen's two panes: glyph, name and size.
const SPLIT_LEFT: &[(Icon, &str, &str)] = &[
    (Icon::Folder, "Documents", "12 items"),
    (Icon::Folder, "Pictures", "348 items"),
    (Icon::File, "notes.md", "4 KB"),
    (Icon::File, "budget.ods", "36 KB"),
];
const SPLIT_RIGHT: &[(Icon, &str, &str)] = &[
    (Icon::Folder, "Annamites", "96 items"),
    (Icon::File, "midgard.jpg", "2.1 MB"),
    (Icon::File, "river.jpg", "3.4 MB"),
    (Icon::File, "map.svg", "88 KB"),
];

/// The rows of the tree specimen, in order: depth, name, and whether the row
/// holds the rows below it that are deeper.
const TREE: &[(u16, &str, bool)] = &[
    (0, "Home", true),
    (1, "Projects", true),
    (2, "libmidgard", false),
    (2, "notes-from-the-long-meeting-about-everything.md", false),
    (1, "Pictures", true),
    (2, "Holiday", false),
    (0, "Trash", false),
];
/// The row of [`TREE`] that shows the keyboard cursor.
const TREE_CURSOR: usize = 3;

/// The entries of the sidebar list specimen: enough to scroll, one title too
/// long for the sidebar and one entry without an icon.
const SIDEBAR_PAGES: [(&str, Option<Icon>); 12] = [
    ("Network", Some(Icon::Wifi)),
    ("Bluetooth", Some(Icon::Bluetooth)),
    ("Displays", Some(Icon::Monitor)),
    ("Sound", Some(Icon::Volume)),
    ("Power", Some(Icon::Battery)),
    ("Night light", Some(Icon::Sun)),
    ("Wallpaper", Some(Icon::Image)),
    (
        "Default applications and file types",
        Some(Icon::LayoutGrid),
    ),
    ("Storage", Some(Icon::HardDrive)),
    ("Lock screen", Some(Icon::Lock)),
    ("Services", Some(Icon::Server)),
    ("About", None),
];

/// What the segmented row of the settings specimen chooses between.
const SETTINGS_SEGMENTS: [(usize, &str); 3] = [(0, "Light"), (1, "Dark"), (2, "Automatic")];

/// The banner specimens: the status, the text, the label of the action and
/// whether it can be dismissed.
const BANNERS: [(BannerStatus, &str, Option<&str>, bool); 4] = [
    (
        BannerStatus::Info,
        "A restart of niri is needed to use the new layout.",
        None,
        true,
    ),
    (BannerStatus::Success, "Settings saved.", None, false),
    (
        BannerStatus::Warning,
        "A line is missing in /home/someone/.config/niri/config.kdl, so the \
         wallpaper has no effect until it is added.",
        Some("Add the line"),
        false,
    ),
    (
        BannerStatus::Danger,
        "The settings could not be saved.",
        Some("Try again"),
        true,
    ),
];

/// The keys of a control that is on or off, or that is pressed.
fn press_key(key: Named) -> bool {
    matches!(key, Named::Enter | Named::Space)
}

/// The keys of a control with one of `count` choices: the new choice.
fn choice_key(key: Named, now: usize, count: usize) -> Option<usize> {
    match key {
        Named::ArrowLeft | Named::ArrowUp => Some(now.saturating_sub(1)),
        Named::ArrowRight | Named::ArrowDown => Some((now + 1).min(count - 1)),
        Named::Home => Some(0),
        Named::End => Some(count - 1),
        _ => None,
    }
}

/// The docked panel specimens: the dock, the title and the rows. One title is
/// too long for its header.
const PANELS: [(Dock, &str, &[&str]); 3] = [
    (Dock::Start, "Places", &["Home", "Pictures", "Trash"]),
    (
        Dock::End,
        "Details of everything in the current selection",
        &["midgard.jpg", "2.1 MB", "Modified today"],
    ),
    (Dock::Bottom, "Transfers", &["river.jpg", "map.svg"]),
];

/// The narrowest that the content between the docked panel specimens gets.
const PANEL_CONTENT_MIN: f32 = 200.0;

/// Where a dock's panel is in [`PANELS`].
fn panel_index(dock: Dock) -> usize {
    match dock {
        Dock::Start => 0,
        Dock::End => 1,
        Dock::Bottom => 2,
    }
}

/// One `Id` per chrome specimen, so "clear" refocuses the field that was
/// clicked rather than whichever shares the id.
fn search_id(cx: Chrome) -> iced::widget::Id {
    iced::widget::Id::new(match cx {
        Chrome::Shell => "gallery-search-ink",
        Chrome::Window => "gallery-search-paper",
    })
}

/// The three looks of an agent icon, as the specimen names them.
#[derive(Debug, Clone, Copy)]
enum AgentLook {
    Tint,
    Badge,
    Tile,
}

/// One agent session in one look. `glyph` stands in for the agent's brand
/// icon, which belongs to the panel.
fn agent_look<'a>(
    t: &Theme,
    cx: Chrome,
    look: AgentLook,
    glyph: Icon,
    status: SessionStatus,
    breath: f32,
) -> Element<'a, Message> {
    let size = t.sizes.icon_bar;
    match look {
        AgentLook::Tint => {
            let color = style::agent::tint(t, cx, status, breath);
            icon::icon(t, glyph, size, color).into()
        }
        AgentLook::Badge => {
            let mark = icon::icon(t, glyph, size, style::agent::badge_icon(t, cx));
            widget::agent_badge(t, cx, status, breath, mark)
        }
        AgentLook::Tile => {
            let mark = icon::icon(t, glyph, size, style::agent::tile_icon(t, cx, status));
            widget::agent_tile(t, cx, status, breath, mark)
        }
    }
}

/// The agent icon specimen on one surface: each look in all five states,
/// then the two running states as a filmstrip of one breath (dim end,
/// middle, full). The settled states pass 1.0.
fn agent_looks<'a>(t: &Theme, cx: Chrome) -> Element<'a, Message> {
    let floor = t.motion.breathe.floor;
    let mid = floor + (1.0 - floor) / 2.0;
    let mut looks = column![].spacing(10);
    for (name, look) in [
        ("tint", AgentLook::Tint),
        ("badge", AgentLook::Badge),
        ("tile", AgentLook::Tile),
    ] {
        let states = [
            (SessionStatus::Working, Icon::Play),
            (SessionStatus::Subagents, Icon::Play),
            (SessionStatus::Attention, Icon::Play),
            (SessionStatus::Done, Icon::Monitor),
            (SessionStatus::Idle, Icon::Monitor),
        ];
        let mut line = row![container(widget::text::secondary(t, cx, name)).width(48)]
            .spacing(t.sizes.bar_element_gap)
            .align_y(iced::Center);
        for (status, glyph) in states {
            line = line.push(agent_look(t, cx, look, glyph, status, 1.0));
        }
        for status in [SessionStatus::Working, SessionStatus::Subagents] {
            let mut strip = row![].spacing(t.sizes.pill_gap).align_y(iced::Center);
            for breath in [floor, mid, 1.0] {
                strip = strip.push(agent_look(t, cx, look, Icon::Play, status, breath));
            }
            line = line.push(Space::new().width(t.sizes.pill_gap)).push(strip);
        }
        looks = looks.push(line);
    }
    let body = column![
        widget::text::secondary(
            t,
            cx,
            "Agent icons (panel AI island only): working, subagents, attention, done, idle; \
             then one breath",
        ),
        looks,
    ]
    .spacing(10);
    // One `.style(...)` call per arm, not a boxed closure.
    match cx {
        Chrome::Shell => container(body)
            .style(style::container::surface(t, cx))
            .padding(16)
            .into(),
        Chrome::Window => container(body)
            .style(style::container::window(t, cx))
            .padding(16)
            .into(),
    }
}

/// Index dark with the effective reduced-motion preference on.
fn reduced_motion_theme() -> Theme {
    let file = midgard_theme::ThemeFile::from_toml_str(midgard_theme::INDEX_TOML)
        .expect("the embedded Index theme loads");
    Theme::resolve(
        &file,
        midgard_theme::ResolveOptions {
            mode: Mode::Dark,
            reduce_motion: true,
        },
    )
    .expect("the embedded Index theme resolves")
}

fn main() -> iced::Result {
    let start = || {
        let fonts = FontFamilies::installed().map(Message::FontsFound);
        let thumbnails = PAINTINGS.iter().enumerate().map(|(i, (_, size, paint))| {
            load_painting(THUMBNAIL, *size, *paint)
                .map(move |thumbnail| Message::ThumbnailLoaded(i, thumbnail))
        });
        let (w, h) = (1600, 900);
        let preview = load_painting(large_preview(&Theme::default()), (w, h), sunset)
            .map(Message::PreviewLoaded);
        let tasks = [fonts, preview].into_iter().chain(thumbnails);
        (Gallery::new(), Task::batch(tasks))
    };
    iced::application(start, Gallery::update, Gallery::view)
        .theme(Gallery::theme)
        .title("Midgard Gallery")
        .default_font(convert::ui_font(&(THEMES[0].1)()))
        .window_size(Size::new(1360.0, 800.0))
        .subscription(Gallery::subscription)
        .run()
}

/// The box of the thumbnail specimens.
const THUMBNAIL: Size = Size::new(160.0, 100.0);

/// The box of a large preview (style guide §8, "Thumbnail"): 16:9, as wide as
/// the narrowest pane less the frame and the room of the focus ring on each side.
fn large_preview(t: &Theme) -> Size {
    let stroke = t.geometry.stroke;
    let ring_space = if stroke.ring_offset > 0.0 {
        stroke.ring_offset
    } else {
        stroke.ring
    };
    let around = t.sizes.gap_tight + ring_space + stroke.ring;
    let width = t.sizes.pane_min_width - 2.0 * around;
    Size::new(width, width * 9.0 / 16.0)
}

/// The color at a place in a painting, across and down from 0 to 1.
type Paint = fn(f32, f32) -> [u8; 4];

/// Paints an image of `w` by `h` pixels for `target`, as an app decodes a file.
fn load_painting(target: Size, (w, h): (u32, u32), paint: Paint) -> Task<Thumbnail> {
    // A fixed scale factor, sharp on most screens.
    Thumbnail::load(target, 2.0, move |_| {
        let places = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        let share = |at: u32, of: u32| at as f32 / of as f32;
        let pixels = places.flat_map(|(x, y)| paint(share(x, w), share(y, h)));
        Some((Size::new(w, h), pixels.collect()))
    })
}

/// The images of the thumbnail specimens, which stand in for decoded files: a
/// caption, the size in pixels and the painting.
const PAINTINGS: [(&str, (u32, u32), Paint); 5] = [
    ("Fills the box", (1600, 1000), sunset),
    ("Wide", (1600, 400), sunset),
    ("Tall", (400, 1000), sunset),
    ("Small", (48, 48), sunset),
    ("See-through", (400, 250), discs),
];

fn sunset(x: f32, y: f32) -> [u8; 4] {
    let sun = (x - 0.5).powi(2) + (y - 0.5).powi(2) < 0.04;
    if sun {
        [250, 220, 120, 255]
    } else {
        [(230.0 - 120.0 * y) as u8, (110.0 * x) as u8, 150, 255]
    }
}

/// A black and a white disc with nothing round them.
fn discs(x: f32, y: f32) -> [u8; 4] {
    let within = |center: f32| (1.6 * (x - center)).powi(2) + (y - 0.5).powi(2) < 0.12;
    if within(0.27) {
        [0, 0, 0, 255]
    } else if within(0.73) {
        [255; 4]
    } else {
        [0; 4]
    }
}

/// The pages of the gallery.
/// A sidebar theme entry: its caption and how to build it.
type ThemeEntry = (&'static str, fn() -> Theme);

/// The built-in themes the sidebar cycles through.
const THEMES: [ThemeEntry; 4] = [
    ("Classic light", || Theme::classic(Mode::Light)),
    ("Classic dark", || Theme::classic(Mode::Dark)),
    ("Index light", || Theme::index(Mode::Light)),
    ("Index dark", || Theme::index(Mode::Dark)),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Widgets,
    Colors,
    Typography,
    Spacing,
    /// Index and Classic, light and dark, at once.
    Matrix,
}

#[derive(Debug, Clone)]
enum Message {
    PageSelected(Page),
    /// Buttons need an `on_press` to be enabled; the demo ones do nothing.
    DemoPressed,
    TextInputChanged(String),
    /// The search-field specimens share one query; the clear button also
    /// refocuses the surface's own field via its `Id`.
    SearchChanged(String),
    SearchCleared,
    /// The text-editor specimen: every edit arrives as a
    /// `text_editor::Action` the update loop replays onto the shared
    /// `Content` (the widget owns no text of its own).
    EditorAction(text_editor::Action),
    CheckboxToggled(bool),
    TogglerToggled(bool),
    /// A color of the picker specimen, by its index.
    ColorPicked(usize, midgard_theme::Color),
    /// The installed font families, once at the start.
    FontsFound(FontFamilies),
    /// A family of the font picker specimen, by its index.
    FontPicked(usize, String),
    /// A choice in the `widget::pick_list` specimen, by row.
    ChoiceMade(usize, &'static str),
    /// One of the [`PAINTINGS`], by its index.
    ThumbnailLoaded(usize, Thumbnail),
    /// The painting of the large preview.
    PreviewLoaded(Thumbnail),
    /// Steps the thumbnail that can be pressed to its next state.
    ThumbnailPressed,
    /// The action of a banner specimen.
    BannerAction,
    BannerDismissed(BannerStatus),
    BannersRestored,
    SliderChanged(f32),
    PickListSelected(&'static str),
    /// The combo box specimen — shares `PICK_LIST_OPTIONS` with
    /// the pick list demo above it, since both are "closed-set chooser"
    /// specimens and don't need distinct option lists to make their point.
    ComboBoxSelected(&'static str),
    /// The kit's own text-input specimens share one value field
    /// (the demo is about the border/ring treatment, not distinct content).
    KitTextInputChanged(String),
    /// `true` = Ascending, `false` = Descending — the radio group's choice.
    RadioSelected(bool),
    /// Index into the segmented control's labels (Files/Folders/All).
    SegmentSelected(usize),
    /// Index into the icon view-switcher's glyphs: 0 = list, 1 = grid.
    ViewSelected(usize),
    /// Index of the open tab, shared by the tab bar specimens.
    TabSelected(usize),
    /// Index of the open page, shared by the sidebar list specimens.
    SidebarSelected(usize),
    /// The directory of the path bar and places sidebar specimens: a crumb or
    /// a place was chosen.
    DirectoryOpened(PathBuf),
    /// The text of the path field specimens.
    PathTextChanged(String),
    /// Enter in a path field specimen.
    PathSubmitted,
    /// The app's own Trash row of the places sidebar specimens.
    TrashOpened,
    /// Something done in a directory list or grid specimen.
    Files(DirectoryAction),
    /// Tab, or Shift+Tab when `true`: iced leaves both to the app.
    TabPressed(bool),
    /// A press in a pane of a split view specimen, which share one state.
    PaneFocused(pane_grid::Pane),
    /// The divider of a split view specimen moved.
    SplitResized(pane_grid::ResizeEvent),
    /// A docked panel specimen was dragged to a new size. Both chromes share
    /// the three panels.
    PanelResized(Dock, f32),
    PanelClosed(Dock),
    PanelsReopened,
    /// Flips `Gallery::surface` between `Chrome::Shell` and `Chrome::Window`.
    /// No payload: there are only two chromes, so "toggle" always means
    /// "the other one" — nothing the message needs to carry.
    SurfaceToggled,
    /// The theme picker chose a catalog id: save `theme.toml`.
    ThemePicked(String),
    /// The mode picker chose light, dark or follow system: save
    /// `theme.toml`, then write the system colour scheme.
    ModePicked(ModeChoice),
    /// The system colour-scheme write finished (text for the status line).
    SystemSynced(String),
    /// The notification-centre mock's Do Not Disturb row.
    DndToggled(bool),
    /// `theme.toml`, the active theme file or the system colour scheme
    /// changed (or was refused).
    Appearance(midgard::live::AppearanceEvent),
    /// A chevron of the tree specimen was pressed.
    TreeToggled(usize),
    /// A row of the tree specimen was pressed.
    TreeSelected(usize),
}

struct Gallery {
    theme: Theme,
    /// What `theme.toml` says (or the default when there is none). The
    /// pickers edit this and save it.
    selection: Selection,
    /// The theme ids the picker offers: built-ins and user themes.
    theme_ids: Vec<String>,
    /// The last save, system write or refusal, for the sidebar.
    status: String,
    page: Page,
    /// Which chrome context the current page renders its content in (or,
    /// for the Colors/Widgets pages that always show both, which one comes
    /// first). Flipped by `Message::SurfaceToggled` from the sidebar's
    /// toggler.
    surface: Chrome,
    text_input_value: String,
    /// The `widget::search_field` specimens' shared query.
    search_value: String,
    checkbox_checked: bool,
    toggler_toggled: bool,
    /// The colors of the picker specimen: opaque, translucent and grey.
    picked: [midgard_theme::Color; 3],
    fonts: Option<FontFamilies>,
    /// The families of the font picker specimen.
    picked_fonts: [String; 3],
    /// The [`PAINTINGS`].
    thumbnails: [Thumbnail; 5],
    /// The painting of the large preview.
    preview: Thumbnail,
    /// How often the thumbnail that can be pressed was pressed.
    thumbnail_presses: usize,
    /// The dismissed [`BANNERS`], and how often an action was pressed.
    banners_dismissed: Vec<BannerStatus>,
    banner_presses: usize,
    slider_value: f32,
    pick_list_selected: Option<&'static str>,
    /// The values of the `widget::pick_list` specimen.
    made_choices: [Option<&'static str>; 3],
    kit_text_input_value: String,
    radio_selected: bool,
    segment_selected: usize,
    /// The icon view-switcher's selection (list vs grid).
    view_selected: usize,
    /// The open tab of the tab bar specimens.
    tab_selected: usize,
    /// The open page of the sidebar list specimens.
    sidebar_selected: usize,
    /// The places of the places sidebar specimens.
    places: Vec<Place>,
    /// Where the path bar and places specimens are.
    directory: PathBuf,
    /// The text of the path field specimens.
    path_text: String,
    /// Whether the Trash row of the places specimens is where they are.
    trash_open: bool,
    /// The directory of the list and grid specimens, which all show it.
    files: Directory,
    /// What was opened in them last.
    files_opened: String,
    /// The folded and the selected rows of the tree specimens.
    tree_folded: Vec<usize>,
    tree_selected: usize,
    /// The panes of the split view specimens, and the one with the focus.
    split: pane_grid::State<&'static [(Icon, &'static str, &'static str)]>,
    split_focused: pane_grid::Pane,
    /// The size of each panel of [`PANELS`], and whether it is closed.
    panel_sizes: [f32; 3],
    panel_closed: [bool; 3],
    /// The combo box's search/filter state — owned here (not
    /// rebuilt per `view()`) because `combo_box::State` carries a `RefCell`
    /// the widget mutates as the user types, the same reason every other
    /// stateful specimen above (`text_input_value`, `pick_list_selected`…)
    /// lives on `Gallery` rather than being constructed fresh each frame.
    combo_box_state: combo_box::State<&'static str>,
    combo_box_selected: Option<&'static str>,
    /// The text editor's buffer — owned here for the same reason
    /// as `combo_box_state` above: `text_editor::Content` is the widget's
    /// stateful backing store (text, cursor, undo), so rebuilding it per
    /// `view()` would discard the user's edits every frame. Both chrome
    /// specimens borrow this one buffer, exactly as the two text-input
    /// specimens share `text_input_value`.
    editor_content: text_editor::Content,
    /// The notification-centre mock's Do Not Disturb toggle.
    dnd_toggled: bool,
    /// The four built-in theme and mode combinations, held for the "New
    /// helpers" section, which shows every specimen in all four at once
    /// (the sidebar cycles only one at a time).
    matrix: Vec<(&'static str, Theme)>,
    /// Index dark resolved with reduced motion on, for the semaphore's
    /// gentler breathing curve.
    reduced: Theme,
}

impl Gallery {
    fn new() -> Self {
        let (mut split, left) = pane_grid::State::new(SPLIT_LEFT);
        split.split(pane_grid::Axis::Vertical, left, SPLIT_RIGHT);
        let sizes = Theme::default().sizes;
        Self {
            // Start from what the system and `theme.toml` say, as an app
            // would.
            theme: (*appearance::initial_theme()).clone(),
            selection: Selection::discover().unwrap_or_default(),
            theme_ids: Catalog::discover().ids().map(str::to_owned).collect(),
            status: String::new(),
            page: Page::Widgets,
            surface: Chrome::Shell,
            text_input_value: String::new(),
            search_value: String::new(),
            checkbox_checked: true,
            toggler_toggled: true,
            picked: [
                midgard_theme::Color::rgb(40, 120, 200),
                midgard_theme::Color::rgba(200, 80, 40, 128),
                midgard_theme::Color::rgb(128, 128, 128),
            ],
            fonts: None,
            picked_fonts: ["IBM Plex Sans", "Nowhere Sans", "IBM Plex Mono"].map(String::from),
            thumbnails: Default::default(),
            preview: Thumbnail::default(),
            thumbnail_presses: 0,
            banners_dismissed: Vec::new(),
            banner_presses: 0,
            slider_value: 40.0,
            pick_list_selected: Some(PICK_LIST_OPTIONS[0]),
            made_choices: [Some(LONG_CHOICES[0]), None, Some("March")],
            kit_text_input_value: String::new(),
            radio_selected: true,
            segment_selected: 0,
            view_selected: 0,
            tab_selected: 0,
            sidebar_selected: 1,
            places: gallery_places(),
            directory: PathBuf::from(GALLERY_HOME).join("Music"),
            path_text: format!("{GALLERY_HOME}/Music"),
            trash_open: false,
            files: gallery_files(),
            files_opened: "Double-click, or press Enter".to_owned(),
            tree_folded: vec![4],
            tree_selected: 2,
            split,
            split_focused: left,
            panel_sizes: PANELS.map(|(dock, ..)| dock.default_size(&sizes)),
            panel_closed: [false; 3],
            combo_box_state: combo_box::State::new(PICK_LIST_OPTIONS.to_vec()),
            combo_box_selected: None,
            editor_content: text_editor::Content::with_text(
                "Multi-line notes live here.\nSecond line to prove the wrap.",
            ),
            dnd_toggled: false,
            matrix: THEMES
                .iter()
                .map(|(name, build)| (*name, build()))
                .collect(),
            reduced: reduced_motion_theme(),
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PageSelected(page) => self.page = page,
            Message::DemoPressed => {}
            Message::TextInputChanged(value) => self.text_input_value = value,
            Message::SearchChanged(value) => self.search_value = value,
            Message::SearchCleared => self.search_value.clear(),
            Message::EditorAction(action) => self.editor_content.perform(action),
            Message::CheckboxToggled(checked) => self.checkbox_checked = checked,
            Message::TogglerToggled(toggled) => self.toggler_toggled = toggled,
            Message::ColorPicked(index, color) => self.picked[index] = color,
            Message::FontsFound(fonts) => self.fonts = Some(fonts),
            Message::FontPicked(index, family) => self.picked_fonts[index] = family,
            Message::ChoiceMade(row, choice) => self.made_choices[row] = Some(choice),
            Message::ThumbnailLoaded(index, thumbnail) => self.thumbnails[index] = thumbnail,
            Message::PreviewLoaded(preview) => self.preview = preview,
            Message::ThumbnailPressed => self.thumbnail_presses += 1,
            Message::BannerAction => self.banner_presses += 1,
            Message::BannerDismissed(status) => self.banners_dismissed.push(status),
            Message::BannersRestored => self.banners_dismissed.clear(),
            Message::SliderChanged(value) => self.slider_value = value,
            Message::PickListSelected(selected) => self.pick_list_selected = Some(selected),
            Message::ComboBoxSelected(selected) => self.combo_box_selected = Some(selected),
            Message::KitTextInputChanged(value) => self.kit_text_input_value = value,
            Message::RadioSelected(selected) => self.radio_selected = selected,
            Message::SegmentSelected(index) => self.segment_selected = index,
            Message::ViewSelected(index) => self.view_selected = index,
            Message::TabSelected(index) => self.tab_selected = index,
            Message::SidebarSelected(index) => self.sidebar_selected = index,
            Message::DirectoryOpened(directory) => {
                self.path_text = directory.to_string_lossy().into_owned();
                self.directory = directory;
                self.trash_open = false;
            }
            Message::PathTextChanged(text) => self.path_text = text,
            Message::PathSubmitted => {
                self.directory = PathBuf::from(&self.path_text);
                self.trash_open = false;
            }
            Message::TrashOpened => self.trash_open = true,
            Message::Files(action) => {
                if self.files.perform(action) == Some(DirectoryEvent::Activated) {
                    let names = self.files.selected().map(|e| e.name.to_string_lossy());
                    self.files_opened = format!("Opened {}", names.collect::<Vec<_>>().join(", "));
                }
            }
            Message::TabPressed(back) => {
                return if back {
                    iced::widget::operation::focus_previous()
                } else {
                    iced::widget::operation::focus_next()
                };
            }
            Message::TreeToggled(index) => {
                match self.tree_folded.iter().position(|i| *i == index) {
                    Some(at) => {
                        self.tree_folded.remove(at);
                    }
                    None => self.tree_folded.push(index),
                }
            }
            Message::TreeSelected(index) => self.tree_selected = index,
            Message::PaneFocused(pane) => self.split_focused = pane,
            Message::SplitResized(event) => self.split.resize(event.split, event.ratio),
            Message::PanelResized(dock, size) => self.panel_sizes[panel_index(dock)] = size,
            Message::PanelClosed(dock) => self.panel_closed[panel_index(dock)] = true,
            Message::PanelsReopened => self.panel_closed = [false; 3],
            Message::ThemePicked(id) => {
                self.selection = appearance::with_theme(&self.selection, &id);
                self.save_and_preview();
            }
            Message::ModePicked(choice) => {
                // The mode in the file, not the last pick: a refused save
                // leaves a pick here that was never saved.
                let before = Selection::discover().unwrap_or_else(|_| self.selection.clone());
                self.selection = appearance::with_mode(&self.selection, choice);
                if self.save_and_preview() {
                    // Only a mode switch writes the system colour scheme,
                    // and only after `theme.toml` is saved (spec 5.5). A
                    // switch to `auto` clears it; the same mode again
                    // writes nothing.
                    let after = self.selection.clone();
                    return Task::perform(
                        async move {
                            match sync_color_scheme_change(&before, &after).await {
                                Ok(None) => "Same mode: system colour scheme left alone".into(),
                                Ok(Some(outcome)) => {
                                    format!("System colour scheme: {outcome:?}")
                                }
                                Err(e) => format!("System colour scheme not written: {e:?}"),
                            }
                        },
                        Message::SystemSynced,
                    );
                }
            }
            Message::SystemSynced(text) => self.status = text,
            Message::SurfaceToggled => {
                self.surface = match self.surface {
                    Chrome::Shell => Chrome::Window,
                    Chrome::Window => Chrome::Shell,
                };
            }
            Message::DndToggled(toggled) => self.dnd_toggled = toggled,
            // The watcher is the source of truth: a file change or a system
            // colour-scheme change replaces what a pick previewed. It can
            // repeat the current theme, so this is idempotent. A refused
            // file keeps the theme on screen and says why.
            Message::Appearance(event) => match appearance::handle_event(event) {
                EventOutcome::Show(theme) => {
                    self.theme = (*theme).clone();
                    if let Ok(selection) = Selection::discover() {
                        self.selection = selection;
                    }
                }
                EventOutcome::Refused(why) => self.status = format!("Theme refused: {why}"),
            },
        }
        Task::none()
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        // Only the presses that no widget took.
        let tab = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Tab),
                modifiers,
                ..
            } => Some(Message::TabPressed(modifiers.shift())),
            _ => None,
        });
        iced::Subscription::batch([appearance::subscription().map(Message::Appearance), tab])
    }

    /// Save `self.selection` as the user's `theme.toml` and preview it at
    /// once; the watcher then confirms. Returns whether the save worked.
    fn save_and_preview(&mut self) -> bool {
        self.theme = appearance::preview(&self.selection, self.theme.mode).theme;
        match appearance::save_selection(&Config::new(), &self.selection) {
            Ok(status) => {
                self.status = status;
                true
            }
            Err(status) => {
                self.status = status;
                false
            }
        }
    }

    fn theme(&self) -> iced::Theme {
        midgard::to_iced_theme(&self.theme, Chrome::Shell)
    }

    fn view(&self) -> Element<'_, Message> {
        let content = match self.page {
            Page::Widgets => self.widgets_page(),
            Page::Colors => pages::colors::view(&self.theme, self.surface),
            Page::Typography => pages::typography::view(&self.theme, self.surface),
            Page::Spacing => pages::spacing::view(&self.theme, self.surface),
            Page::Matrix => self.matrix_page(),
        };

        // The app's own outermost frame is always shell chrome, so this
        // container never reads `self.surface`. What *does* read it is each
        // page's own content above: the chrome toggle changes what's drawn
        // *inside* the shell, not the shell.
        container(row![self.sidebar(), content].spacing(24))
            .style(style::container::surface(&self.theme, Chrome::Shell))
            .padding(24)
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let nav = |label, page: Page| {
            let btn = button(text(label).size(t.typography.role(TypeRole::Body).size));
            if self.page == page {
                // The current page is "selected", so it takes `interaction.active`.
                btn.style(style::button::active(t, Chrome::Shell))
                    .on_press(Message::PageSelected(page))
            } else {
                btn.style(style::button::bare(t, Chrome::Shell))
                    .on_press(Message::PageSelected(page))
            }
        };

        let surface_caption = match self.surface {
            Chrome::Shell => "Shell chrome",
            Chrome::Window => "Window chrome",
        };

        column![
            text("Midgard")
                .font(convert::display_font(t))
                .size(t.typography.role(TypeRole::Heading).size),
            nav("Widgets", Page::Widgets),
            nav("Colors", Page::Colors),
            nav("Typography", Page::Typography),
            nav("Spacing", Page::Spacing),
            nav("Matrix", Page::Matrix),
            widget::hairline(t, Chrome::Shell),
            text("Theme")
                .size(t.typography.role(TypeRole::Label).size)
                .color(convert::ColorExt::into_iced(t.shell.text.tertiary)),
            pick_list(
                self.theme_ids.clone(),
                Some(self.selection.theme.clone()),
                Message::ThemePicked
            )
            .style(style::pick_list::field(t, Chrome::Shell))
            .menu_style(style::pick_list::menu(t, Chrome::Shell)),
            text("Mode")
                .size(t.typography.role(TypeRole::Label).size)
                .color(convert::ColorExt::into_iced(t.shell.text.tertiary)),
            widget::segmented_row(
                t,
                Chrome::Shell,
                &ModeChoice::ALL,
                &ModeChoice::from(self.selection.mode),
                Message::ModePicked,
            ),
            text(format!("Showing {} {:?}", t.name, t.mode))
                .size(t.typography.role(TypeRole::Label).size)
                .color(convert::ColorExt::into_iced(t.shell.text.secondary)),
            text(&self.status)
                .size(t.typography.role(TypeRole::Label).size)
                .color(convert::ColorExt::into_iced(t.shell.text.secondary)),
            // The chrome toggle: a labeled toggler that just flips
            // `self.surface`. It lives on the sidebar, which is always
            // drawn as shell chrome, so it's always styled `Chrome::Shell`
            // regardless of which chrome it's currently *pointing at*.
            text("Chrome")
                .size(t.typography.role(TypeRole::Label).size)
                .color(convert::ColorExt::into_iced(t.shell.text.tertiary)),
            row![
                text("Shell").size(t.typography.role(TypeRole::Label).size),
                toggler(self.surface == Chrome::Window)
                    .style(style::toggles::toggler(t, Chrome::Shell))
                    .on_toggle(|_is_paper| Message::SurfaceToggled),
                text("Window").size(t.typography.role(TypeRole::Label).size),
            ]
            .spacing(8)
            .align_y(iced::Center),
            text(surface_caption)
                .size(t.typography.role(TypeRole::Label).size)
                .color(convert::ColorExt::into_iced(t.shell.text.secondary)),
        ]
        .spacing(10)
        // A living specimen of `sizes.window_sidebar` (200 px, "standard
        // width of an app window's navigation sidebar") — this nav column
        // *is* a navigation sidebar, so it's sized from the token instead
        // of a local constant.
        .width(t.sizes.window_sidebar)
        .into()
    }

    /// `(self.surface, the other one)` — used to order the paired shell/window
    /// sections on the Widgets page so the chrome currently selected in
    /// the sidebar toggle is always the one shown first. Flipping the
    /// toggle visibly reorders this page, the same way it reorders the
    /// Colors page's role-step sections.
    fn ordered_surfaces(&self) -> (Chrome, Chrome) {
        match self.surface {
            Chrome::Shell => (Chrome::Shell, Chrome::Window),
            Chrome::Window => (Chrome::Window, Chrome::Shell),
        }
    }

    fn widgets_page(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let (primary, secondary) = self.ordered_surfaces();

        let page = scrollable(
            column![
                text("Buttons").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.button_row(primary)),
                self.labeled_surface_row(secondary, self.button_row(secondary)),
                text("Panel").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.panel_column()),
                text("Controls").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.controls_column(primary)),
                self.labeled_surface_row(secondary, self.controls_column(secondary)),
                text("Kit").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.kit_column(primary)),
                self.labeled_surface_row(secondary, self.kit_column(secondary)),
                text("Containers").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.containers_row(primary)),
                self.labeled_surface_row(secondary, self.containers_row(secondary)),
                // The application-window chrome. A shell-chrome section only
                // (see `window_chrome_row`): a window floats on the shell,
                // and both grounds are already inside the one specimen.
                text("Window chrome").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.window_chrome_row()),
                text("Rows, tiles & menus").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.rows_column(primary)),
                self.labeled_surface_row(secondary, self.rows_column(secondary)),
                text("Tree").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.tree_column(primary)),
                self.labeled_surface_row(secondary, self.tree_column(secondary)),
                text("Bar row").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.bar_row_specimen(primary)),
                self.labeled_surface_row(secondary, self.bar_row_specimen(secondary)),
                // The table specimen (the future saola-files detailed list
                // view): an app-window widget like the rows above it, so it
                // gets the paired shell/window treatment.
                text("Table").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.table_column(primary)),
                self.labeled_surface_row(secondary, self.table_column(secondary)),
                // The file-picker breadcrumb trail (style guide §8): unlike
                // the shell-only sections below, a breadcrumb renders in an
                // app window, so it gets its own paired shell/window section
                // here rather than joining the shell-only run.
                text("Breadcrumb").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.breadcrumb_row(primary)),
                self.labeled_surface_row(secondary, self.breadcrumb_row(secondary)),
                // A tab bar sits under a window's header, so it is paired
                // like the breadcrumb.
                text("Tab bar").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.tab_bar_column(primary)),
                self.labeled_surface_row(secondary, self.tab_bar_column(secondary)),
                text("Sidebar list").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.sidebar_list_specimen(primary)),
                self.labeled_surface_row(secondary, self.sidebar_list_specimen(secondary)),
                text("Path bar and places").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.files_specimen(primary)),
                self.labeled_surface_row(secondary, self.files_specimen(secondary)),
                text("Directory list and grid").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.directory_specimen(primary)),
                self.labeled_surface_row(secondary, self.directory_specimen(secondary)),
                text("Settings rows").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.settings_specimen(primary)),
                self.labeled_surface_row(secondary, self.settings_specimen(secondary)),
                text("Banners").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.banner_specimen(primary)),
                self.labeled_surface_row(secondary, self.banner_specimen(secondary)),
                text("Pick list").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.pick_list_specimen(primary)),
                self.labeled_surface_row(secondary, self.pick_list_specimen(secondary)),
                text("Color picker").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.color_picker_specimen(primary)),
                self.labeled_surface_row(secondary, self.color_picker_specimen(secondary)),
                text("Font picker").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.font_picker_specimen(primary)),
                self.labeled_surface_row(secondary, self.font_picker_specimen(secondary)),
                text("Thumbnail").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.thumbnail_specimen(primary)),
                self.labeled_surface_row(secondary, self.thumbnail_specimen(secondary)),
                text("Split view").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.split_view_specimen(primary)),
                self.labeled_surface_row(secondary, self.split_view_specimen(secondary)),
                text("Docked panel").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.docked_panel_specimen(primary)),
                self.labeled_surface_row(secondary, self.docked_panel_specimen(secondary)),
                text("Composites").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.composites_column(primary)),
                self.labeled_surface_row(secondary, self.composites_column(secondary)),
                text("Text roles").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.text_roles_column(primary)),
                self.labeled_surface_row(secondary, self.text_roles_column(secondary)),
                text("Status marks").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.status_marks_row(primary)),
                self.labeled_surface_row(secondary, self.status_marks_row(secondary)),
                text("Icons").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.icons_column(primary)),
                self.labeled_surface_row(secondary, self.icons_column(secondary)),
                text("Braid strands").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.braid_row(primary)),
                self.labeled_surface_row(secondary, self.braid_row(secondary)),
                text("Marks").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.marks_row(primary)),
                self.labeled_surface_row(secondary, self.marks_row(secondary)),
                // The remaining sections are shell chrome — scrims dim the
                // wallpaper, the marquee and avatar are lock/panel pieces,
                // and the selection chrome dims a capture surface — so like
                // the Panel section they exist only in shell chrome.
                text("Scrims").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.scrims_column()),
                text("Marquee").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.marquee_column()),
                text("Avatar").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.avatar_row()),
                text("Selection chrome").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.selection_chrome_pane()),
                // The modal dialog kit, on both grounds: the shell and apps
                // both open dialogs, and the edge differs by ground.
                text("Dialog").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(primary, self.dialog_column(primary)),
                self.labeled_surface_row(secondary, self.dialog_column(secondary)),
                // The toast internals: like Dialog above, a toast only ever
                // floats on the shell layer, so this section is
                // shell-only too.
                text("Notification toast").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.notification_column()),
                // The power/boot menu's bare-icon row (style guide §8): like
                // the toast above, it only ever floats on the shell scrim,
                // so this section is shell-only too.
                text("Bare-icon menu").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.bare_icon_menu_row()),
                text("Power icons over a wallpaper")
                    .size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.power_icons_column()),
                // The notification-centre mock: like the toast and bare-icon
                // menu above, the centre is shell chrome that never renders
                // in a window, so this section is shell-only too.
                text("Notification centre").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.notification_centre_column()),
                // The launcher's grid layout (style guide §7): opaque shell
                // chrome, so — like the toast's icon tiles — the
                // `icon_placeholder` composite is shell-only. `app_tile` on
                // both chromes is in "Rows, tiles & menus" above.
                text("Launcher grid").size(t.typography.role(TypeRole::Section).size),
                self.labeled_surface_row(Chrome::Shell, self.launcher_grid_row()),
            ]
            .spacing(16)
            .width(Fill),
        )
        .style(style::scrollable::rest(t, Chrome::Shell));
        // Tab goes through the specimens, and the page follows.
        widget::keep_focus_in_view(page)
    }

    /// The panel treatments: the columns minimap (stubs at each end, rests,
    /// one focused dash) inside an island pill, and the popover surface.
    /// Both are shell chrome, so this section only exists there.
    fn panel_column(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let dash = |state: DashState, width: f32| {
            container(Space::new())
                .style(style::container::dash(t, Chrome::Shell, state))
                .width(width)
                .height(t.sizes.dash_height)
        };
        let minimap = container(
            row![
                dash(DashState::Stub, t.sizes.dash_width_stub),
                dash(DashState::Rest, t.sizes.dash_width_rest),
                dash(DashState::Focused, t.sizes.dash_width_focused),
                dash(DashState::Rest, t.sizes.dash_width_rest),
                dash(DashState::Rest, t.sizes.dash_width_rest),
                dash(DashState::Stub, t.sizes.dash_width_stub),
            ]
            .spacing(t.sizes.dash_gap)
            .align_y(iced::Center),
        )
        .style(style::container::translucent_panel(t, Chrome::Shell))
        .height(t.sizes.panel_pill)
        .padding([0, 16])
        .align_y(iced::Center);

        let popover = container(
            column![
                text("Quick settings")
                    .font(convert::display_font(t))
                    .size(t.typography.role(TypeRole::Section).size),
                text("surface.raised · radius.popover · popover elevation")
                    .size(t.typography.role(TypeRole::Secondary).size)
                    .color(convert::ColorExt::into_iced(t.shell.text.secondary)),
            ]
            .spacing(8),
        )
        .style(style::container::popover(t, Chrome::Shell))
        .padding(22)
        .width(320);

        // The floating ledger bar: bar_pill chrome at panel_bar height, with
        // the compact inner pills at their shared `panel_pill_clock` height
        // (32 inside the 48 bar) and the bar/cluster gap tokens.
        let inner_pill = |label: &'static str| {
            container(
                text(label)
                    .font(convert::ui_font(t))
                    .size(t.typography.role(TypeRole::Bar).size),
            )
            .style(style::container::translucent_panel(t, Chrome::Shell))
            .height(t.sizes.panel_pill_clock)
            .padding([0, 14])
            .align_y(iced::Center)
        };
        let ledger = container(
            row![
                text("alacritty")
                    .font(convert::ui_font(t))
                    .size(t.typography.role(TypeRole::Bar).size),
                text("~/dev/midgard — cargo run")
                    .font(convert::ui_font_regular(t))
                    .size(t.typography.role(TypeRole::Bar).size)
                    .color(convert::ColorExt::into_iced(t.shell.text.tertiary)),
                Space::new().width(Fill),
                inner_pill("Nala Sinephro — Space 1.8"),
                inner_pill("Fri 24 Jul · 09:41"),
            ]
            .spacing(t.sizes.bar_element_gap)
            .align_y(iced::Center),
        )
        .style(style::container::bar_pill(t, Chrome::Shell))
        .height(t.sizes.panel_bar)
        .padding([0, 16])
        .align_y(iced::Center);

        // The islands trigger shape: `widget::hover_pill` owns the
        // paint-order workaround (the hover-carrying bare button lives
        // *inside* the bar pill, so its fill lands above the pill's) — hover
        // this pill to see the whole thing tint.
        let island = widget::hover_pill(
            t,
            Chrome::Shell,
            t.sizes.panel_pill,
            text("Islands trigger")
                .font(convert::ui_font(t))
                .size(t.typography.role(TypeRole::Bar).size),
            Message::DemoPressed,
        );

        column![
            minimap,
            self.session_status_column(),
            ledger,
            island,
            popover
        ]
        .spacing(16)
        .into()
    }

    /// The session-status semaphore: the five Claude Code session states as
    /// dots, plus the breathing range the two "still running" states sweep.
    ///
    /// Each state takes its own role (see `style::container::status_dot`), so
    /// the specimen states it in words as well as showing it. The dots are
    /// shell chrome only, like the rest of the panel section: they only ever
    /// sit on the bar. The agent icon looks below them show on both
    /// surfaces.
    ///
    /// The gallery is a static catalog — it doesn't run an animation clock
    /// — so the breath is shown as a filmstrip: the same dot at three
    /// points of its cycle, which is also the clearest way to check the dim
    /// end is still legible on the shell's `surface.base`.
    fn session_status_column(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let caption_color = convert::ColorExt::into_iced(t.shell.text.tertiary);

        let dot = |status: SessionStatus, breath: f32| {
            container(Space::new())
                .style(style::container::status_dot(
                    t,
                    Chrome::Shell,
                    status,
                    breath,
                ))
                .width(t.sizes.dash_height)
                .height(t.sizes.dash_height)
        };
        // A dot over its label. `move` isn't needed: `dot` and the colors
        // are borrowed for as long as this function's returned Element
        // lives, which is the lifetime of the `&self` borrow anyway.
        let labeled = |status: SessionStatus, breath: f32, label: &'static str| {
            column![
                dot(status, breath),
                text(label)
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption_color),
            ]
            .spacing(6)
            .align_x(iced::Center)
        };

        let states = row![
            labeled(SessionStatus::Working, 1.0, "working"),
            labeled(SessionStatus::Subagents, 1.0, "subagents"),
            labeled(SessionStatus::Attention, 1.0, "attention"),
            labeled(SessionStatus::Done, 1.0, "done"),
            labeled(SessionStatus::Idle, 1.0, "idle"),
        ]
        .spacing(22)
        .align_y(iced::Center);

        // Dim end, midpoint, full — the three-frame filmstrip of one breath.
        let floor = t.motion.breathe.floor;
        let mid = floor + (1.0 - floor) / 2.0;
        let filmstrip = |status: SessionStatus| {
            row![dot(status, floor), dot(status, mid), dot(status, 1.0)]
                .spacing(8)
                .align_y(iced::Center)
        };

        column![
            text("Session status — the documented exception to the three-color rule")
                .size(t.typography.role(TypeRole::Secondary).size)
                .color(caption_color),
            states,
            text(format!(
                "Breathing (working · subagents): {} ms per cycle, opacity {floor:.2} → 1.00",
                t.motion.breathe.period
            ))
            .size(t.typography.role(TypeRole::Label).size)
            .color(caption_color),
            row![
                filmstrip(SessionStatus::Working),
                filmstrip(SessionStatus::Subagents),
            ]
            .spacing(24)
            .align_y(iced::Center),
            agent_looks(t, Chrome::Shell),
            agent_looks(t, Chrome::Window),
        ]
        .spacing(10)
        .into()
    }

    /// The Matrix page: Index and Classic (rows), light and dark (columns),
    /// each cell drawn from that combination's own tokens (not the
    /// sidebar's) with shell and window side by side. The `indicator`,
    /// `section_heading`, `focus_frame` and `text::role` helpers live here,
    /// plus the semaphore under the reduced-motion breathing curve.
    fn matrix_page(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let mut grid = column![].spacing(16);
        // `THEMES` runs Classic light, Classic dark, Index light, Index
        // dark, so each pair of entries is one row.
        for pair in self.matrix.chunks(2) {
            let mut cells = row![].spacing(16);
            for (name, ct) in pair {
                // One `.style(...)` call per arm, not a boxed closure.
                let cell = |cx: Chrome| -> Element<'_, Message> {
                    let content = Self::new_helpers_cell(ct, cx);
                    match cx {
                        Chrome::Shell => container(content)
                            .style(style::container::surface(ct, cx))
                            .padding(16)
                            .width(Fill)
                            .into(),
                        Chrome::Window => container(content)
                            .style(style::container::window(ct, cx))
                            .padding(16)
                            .width(Fill)
                            .into(),
                    }
                };
                cells = cells.push(
                    column![
                        text(*name).size(t.typography.role(TypeRole::Secondary).size),
                        row![cell(Chrome::Shell), cell(Chrome::Window)].spacing(8),
                    ]
                    .spacing(6)
                    .width(Fill),
                );
            }
            grid = grid.push(cells);
        }
        let mut blocks = column![
            text("Matrix: shell | window, in four combinations")
                .size(t.typography.role(TypeRole::Section).size),
            grid,
        ]
        .spacing(16);
        let reduced = &self.reduced;
        let floor = reduced.motion.breathe.floor;
        let mid = floor + (1.0 - floor) / 2.0;
        let dot = |status: SessionStatus, breath: f32| {
            container(Space::new())
                .style(style::container::status_dot(
                    reduced,
                    Chrome::Shell,
                    status,
                    breath,
                ))
                .width(reduced.sizes.dash_height)
                .height(reduced.sizes.dash_height)
        };
        let strip = |status: SessionStatus| {
            row![dot(status, floor), dot(status, mid), dot(status, 1.0)].spacing(8)
        };
        blocks = blocks.push(
            container(
                column![
                    widget::text::secondary(
                        reduced,
                        Chrome::Shell,
                        format!(
                            "Semaphore under reduced motion: still breathing, {} ms per cycle, opacity {floor:.2} to 1.00",
                            reduced.motion.breathe.period
                        ),
                    ),
                    row![
                        strip(SessionStatus::Working),
                        strip(SessionStatus::Subagents)
                    ]
                    .spacing(24),
                ]
                .spacing(8),
            )
            .style(style::container::surface(reduced, Chrome::Shell))
            .padding(16)
            .width(Fill),
        );
        // The agent icons breathe on the same reduced curve.
        blocks = blocks.push(
            column![
                agent_looks(reduced, Chrome::Shell),
                agent_looks(reduced, Chrome::Window),
            ]
            .spacing(8),
        );
        scrollable(blocks)
            .style(style::scrollable::rest(t, Chrome::Shell))
            .into()
    }

    /// One theme's specimens on one chrome, for [`Self::matrix_page`].
    fn new_helpers_cell(t: &Theme, cx: Chrome) -> Element<'_, Message> {
        use widget::text::TextTier;
        let g = t.ground(cx);
        let caption = convert::ColorExt::into_iced(g.text.tertiary);
        let dot = |kind: style::container::Indicator| {
            container(Space::new())
                .style(style::container::indicator(t, cx, kind))
                .width(t.sizes.dash_height)
                .height(t.sizes.dash_height)
        };
        use style::container::Indicator as I;
        let indicators = row![
            dot(I::Info),
            dot(I::Success),
            dot(I::Warning),
            dot(I::Danger),
            dot(I::Category(1)),
            dot(I::Category(2)),
            dot(I::Category(3)),
        ]
        .spacing(10);
        let framed = |focused: bool, label: &'static str| {
            widget::focus_frame(
                t,
                cx,
                focused,
                button(text(label).size(t.typography.role(TypeRole::Body).size))
                    .style(style::button::rest(t, cx))
                    .padding(PADDINGS.dialog_button)
                    .on_press(Message::DemoPressed),
            )
        };
        column![
            widget::section_heading(t, cx, Some(2), "Display"),
            widget::section_heading(t, cx, None, "Sound"),
            widget::text::role(
                t,
                cx,
                TypeRole::DialogTitle,
                TextTier::Primary,
                "Dialog title"
            ),
            widget::text::role(
                t,
                cx,
                TypeRole::Body,
                TextTier::Secondary,
                "Body, secondary"
            ),
            widget::text::role(t, cx, TypeRole::Meta, TextTier::Tertiary, "Meta, tertiary"),
            indicators,
            text("info success warning danger, categories 1 to 3")
                .size(t.typography.role(TypeRole::Label).size)
                .color(caption),
            row![framed(false, "Rest"), framed(true, "Focused")].spacing(8),
            // Classic's ring is inset and belongs to the widget itself, so
            // `focus_frame` adds nothing there; the "Focused" button is
            // not broken.
            text("Focus frame: Index draws a ring around the button; Classic draws none, its ring is inset and belongs to the widget")
                .size(t.typography.role(TypeRole::Label).size)
                .color(caption),
        ]
        .spacing(10)
        .into()
    }

    /// A "Shell chrome" / "Window chrome" caption above `content`, wrapping
    /// `content` in a `container::window` card for `Chrome::Window` (matching
    /// how the desktop only ever shows window chrome as a window floating on
    /// the shell, never as the shell itself).
    fn labeled_surface_row<'a>(
        &'a self,
        surface: Chrome,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let t = &self.theme;
        let caption = match surface {
            Chrome::Shell => "Shell chrome",
            Chrome::Window => "Window chrome",
        };
        let label = text(caption)
            .size(t.typography.role(TypeRole::Secondary).size)
            .color(convert::ColorExt::into_iced(t.shell.text.secondary));
        match surface {
            Chrome::Shell => column![label, content].spacing(10).into(),
            Chrome::Window => column![
                label,
                container(content)
                    .style(style::container::window(t, Chrome::Window))
                    .padding(24)
                    .width(Fill),
            ]
            .spacing(10)
            .into(),
        }
    }

    /// One row of every button helper in the given chrome context, then the
    /// `emphasis` pair: `rest` and `active` behind one closure type.
    fn button_row(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let size = t.typography.role(TypeRole::Body).size;
        let pad = [10, 18];

        let helpers = row![
            button(text("Rest").size(size))
                .style(style::button::rest(t, s))
                .padding(pad)
                .on_press(Message::DemoPressed),
            button(text("Active").size(size))
                .style(style::button::active(t, s))
                .padding(pad)
                .on_press(Message::DemoPressed),
            button(text("Muted").size(size))
                .style(style::button::muted(t, s))
                .padding(pad)
                .on_press(Message::DemoPressed),
            button(text("Bare").size(size))
                .style(style::button::bare(t, s))
                .padding(pad)
                .on_press(Message::DemoPressed),
            // No `on_press` ⇒ iced reports `Status::Disabled`.
            button(text("Disabled").size(size))
                .style(style::button::rest(t, s))
                .padding(pad),
        ]
        .spacing(12);

        // `emphasis`: `rest` or `active` behind one closure type, picked by
        // a `bool` — the helper consumers use for a button that flips
        // between the two states without duplicating the builder chain.
        let emphasis_row = row![
            button(text("Emphasis off").size(size))
                .style(style::button::emphasis(t, s, false))
                .padding(pad)
                .on_press(Message::DemoPressed),
            button(text("Emphasis on").size(size))
                .style(style::button::emphasis(t, s, true))
                .padding(pad)
                .on_press(Message::DemoPressed),
        ]
        .spacing(12)
        .align_y(iced::Center);

        column![helpers, emphasis_row].spacing(12).into()
    }

    /// One column of the control style helpers (text input, checkbox,
    /// toggler, slider, progress bar, pick list, rule, scrollable) in the
    /// given chrome.
    fn controls_column(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let caption = t.ground(s).text.tertiary.into_iced();

        // The indeterminate rule, beside the determinate one: the gallery
        // is a static catalog with no animation clock (same device as
        // `marquee_column`'s sweep and `notification_column`'s toast), so
        // three fixed-elapsed-time frames stand in for the ping-pong. One
        // pass takes 1800 ms with ease-in-out at any width: 0 ms is the
        // near edge, 600 ms (a third of the time) is only 4/27 of the way,
        // and 1800 ms is the far edge, where it turns back.
        let indeterminate_frame = |label: &'static str, ms: u64| {
            column![
                indeterminate_rule(t, s, Duration::from_millis(ms)).width(160),
                text(label)
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight)
        };

        column![
            text_input("Type something…", &self.text_input_value)
                .style(style::text_input::rest(t, s))
                .padding([10, 14])
                .on_input(Message::TextInputChanged),
            row![
                checkbox(self.checkbox_checked)
                    .label("Checkbox")
                    .style(style::toggles::checkbox(t, s))
                    .on_toggle(Message::CheckboxToggled),
                toggler(self.toggler_toggled)
                    .size(t.sizes.toggle_height)
                    .label("Toggler")
                    .style(style::toggles::toggler(t, s))
                    .on_toggle(Message::TogglerToggled),
            ]
            .spacing(24),
            // Horizontal beside vertical: `style::slider::rest` styles both
            // — `iced::widget::vertical_slider` re-exports the horizontal
            // module's `Catalog`/`Status`/`Style` verbatim, so no second
            // helper exists or is needed (see the doc note on
            // `style::slider::rest`).
            row![
                slider(0.0..=100.0, self.slider_value, Message::SliderChanged)
                    .style(style::slider::rest(t, s)),
                vertical_slider(0.0..=100.0, self.slider_value, Message::SliderChanged)
                    .style(style::slider::rest(t, s))
                    .height(96),
            ]
            .spacing(16)
            .align_y(iced::Center),
            row![
                column![
                    text("Determinate")
                        .size(t.typography.role(TypeRole::Label).size)
                        .color(caption),
                    widget::progress_rule(t, s, self.slider_value / 100.0),
                ]
                .spacing(t.sizes.gap_tight)
                .width(Fill),
                column![
                    text("Indeterminate — ping-pong, no dwell")
                        .size(t.typography.role(TypeRole::Label).size)
                        .color(caption),
                    row![
                        indeterminate_frame("0 ms — near edge", 0),
                        indeterminate_frame("600 ms — 15% of the way", 600),
                        indeterminate_frame("1800 ms — far edge, reversing", 1800),
                    ]
                    .spacing(12),
                ]
                .spacing(t.sizes.gap_tight),
            ]
            .spacing(24)
            .align_y(iced::Center),
            pick_list(
                PICK_LIST_OPTIONS,
                self.pick_list_selected,
                Message::PickListSelected
            )
            .style(style::pick_list::field(t, s))
            .menu_style(style::pick_list::menu(t, s)),
            // The combo box: `combo_box::Catalog` forwards
            // straight to `text_input::Catalog` + `menu::Catalog` with no
            // fields of its own (see `style::combo_box`'s module docs), so
            // its field and dropdown reuse `style::text_input::rest` and
            // `style::pick_list::menu` verbatim — `style::combo_box::field`/
            // `menu` below are thin, chrome-aware names over exactly
            // those two helpers. Only the closed field renders here: the
            // dropdown is an overlay iced opens on focus, the same reason
            // `pick_list` above never shows its own menu open in this
            // static catalog either.
            combo_box::ComboBox::new(
                &self.combo_box_state,
                "Search widgets…",
                self.combo_box_selected.as_ref(),
                Message::ComboBoxSelected,
            )
            .input_style(style::combo_box::field(t, s))
            .menu_style(style::combo_box::menu(t, s)),
            // The multi-line editor: `text_input::rest`'s look at
            // the over-rounded-rectangle radius (`radius.inset`) instead of
            // the pill — see `style::text_editor`'s module docs for the two
            // deliberate deviations. Click in for the focus ring;
            // drag-select for the text highlight.
            text_editor(&self.editor_content)
                .placeholder("Notes…")
                .style(style::text_editor::rest(t, s))
                .padding([10, 14])
                .height(96)
                .on_action(Message::EditorAction),
            widget::hairline(t, s),
            container(
                scrollable(
                    column![
                        text("Scrollable content"),
                        text("Row 2"),
                        text("Row 3"),
                        text("Row 4"),
                        text("Row 5"),
                    ]
                    .spacing(6)
                )
                .style(style::scrollable::rest(t, s))
                .height(80)
            )
            .width(Fill),
        ]
        .spacing(16)
        .width(Fill)
        .into()
    }

    /// The kit: text-input `rest`/focused/`rejected` side by side,
    /// a radio group, a segmented control, the urgent card, and the
    /// keycap/badge chips — in the given chrome.
    fn kit_column(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;

        // Rest / focused / rejected: three fields sharing one style pattern
        // apart from the border. Click into the middle one to see the
        // ordinary focus ring `rest` draws only on
        // `Status::Focused`; the third field's tinted ring is always on,
        // which is the whole point of `rejected` — legible as a distinct
        // third state even before it's touched.
        let text_input_states = row![
            text_input("Rest", &self.kit_text_input_value)
                .style(style::text_input::rest(t, s))
                .padding([10, 14])
                .on_input(Message::KitTextInputChanged),
            text_input("Click to focus", &self.kit_text_input_value)
                .style(style::text_input::rest(t, s))
                .padding([10, 14])
                .on_input(Message::KitTextInputChanged),
            text_input("Rejected", &self.kit_text_input_value)
                .style(style::text_input::rejected(t, s))
                .padding([10, 14])
                .on_input(Message::KitTextInputChanged),
        ]
        .spacing(12);

        // The quiet prompt pair: `rest`/`rejected`'s exact states over a
        // translucent `fill.subtle` recess instead of the solid control
        // fill — the lock screen's password field, and any lone field on a
        // scrim. `prompt_rejected` keeps its tinted ring in every
        // interactive state, exactly like `rejected` above.
        let prompt_states = row![
            text_input("Prompt", &self.kit_text_input_value)
                .style(style::text_input::prompt(t, s))
                .padding([10, 14])
                .on_input(Message::KitTextInputChanged),
            text_input("Prompt rejected", &self.kit_text_input_value)
                .style(style::text_input::prompt_rejected(t, s))
                .padding([10, 14])
                .on_input(Message::KitTextInputChanged),
        ]
        .spacing(12);

        // `widget::search_field`: live (type to see the clear button appear;
        // click it, or Tab to it and press Enter or Space, and the focus goes
        // back to the field; click in for the full-pill ring),
        // a field with fixed text, and the disabled field.
        let search_states = column![
            widget::search_field(
                t,
                s,
                Icon::Search,
                "Search files",
                &self.search_value,
                Message::SearchChanged,
                Message::SearchCleared,
                search_id(s),
            ),
            widget::search_field_disabled(t, s, Icon::Funnel, "Filter", ""),
            widget::search_field_disabled(t, s, Icon::Funnel, "Filter", "report.pdf"),
        ]
        .spacing(12);

        // Radio group: 9d's Ascending/Descending rows.
        let radios = row![
            radio(
                "Ascending",
                true,
                Some(self.radio_selected),
                Message::RadioSelected
            )
            .style(style::radio::radio(t, s)),
            radio(
                "Descending",
                false,
                Some(self.radio_selected),
                Message::RadioSelected
            )
            .style(style::radio::radio(t, s)),
        ]
        .spacing(24);

        // Segmented control: 9d's Files | Folders | All, built as a row of
        // buttons inside a `track` container, not a custom widget.
        const SEGMENTS: [&str; 3] = ["Files", "Folders", "All"];
        let segments: Vec<Element<'_, Message>> = SEGMENTS
            .iter()
            .enumerate()
            .map(|(index, label)| {
                button(text(*label).size(t.typography.role(TypeRole::Body).size))
                    .style(style::segmented::segment(
                        t,
                        s,
                        index == self.segment_selected,
                    ))
                    .padding([8, 16])
                    .on_press(Message::SegmentSelected(index))
                    .into()
            })
            .collect();
        let segmented = container(row(segments).spacing(t.sizes.segment_inset))
            .style(style::segmented::track(t, s))
            .padding(t.sizes.segment_inset);

        // The urgent card: `card` plus the accent ring, no other change —
        // "no life rule".
        let urgent_card = container(
            column![
                text("Battery critical")
                    .font(convert::display_font(t))
                    .size(t.typography.role(TypeRole::Section).size),
                text("6% remaining — plug in now")
                    .size(t.typography.role(TypeRole::Secondary).size)
                    .color(convert::ColorExt::into_iced(t.ground(s).text.secondary)),
            ]
            .spacing(6),
        )
        .style(style::container::card_urgent(t, s))
        .padding(18)
        .width(300);

        // The §8 notification card: `surface.raised` with every color
        // alpha-scaled by its `alpha` parameter, which exists for toast fades
        // (`motion::toast_alpha` drives it) — a static catalog shows it at
        // 1.0. It is drawn from the shell ground on both chromes, so its
        // secondary text is named from that ground, not from `s`.
        let toast_card = container(
            column![
                text("Screenshot saved")
                    .font(convert::display_font(t))
                    .size(t.typography.role(TypeRole::Section).size),
                text("~/Pictures/capture-0142.png")
                    .size(t.typography.role(TypeRole::Secondary).size)
                    .color(convert::ColorExt::into_iced(t.shell.text.secondary)),
            ]
            .spacing(6),
        )
        .style(style::container::notification_card(t, Chrome::Shell, 1.0))
        .padding(18)
        .width(300);

        // Keycap and badge chips, plus the two static shapes: `chip` (a
        // resting control's look with no hover — the ledger clock pill) and
        // `disc` (`tile`'s recipe closed into a circle by `radius.control`).
        let keycap = |label: &'static str| {
            container(
                text(label)
                    .font(convert::mono_font_medium(t))
                    .size(t.typography.role(TypeRole::Keycap).size),
            )
            .style(style::container::keycap(t, s))
            .padding([2, 8])
        };
        let badge = |count: &'static str| {
            container(text(count).size(t.typography.role(TypeRole::Meta).size))
                .style(style::container::badge(t, Chrome::Shell))
                .padding([2, 8])
        };
        let clock_chip = container(
            text("Fri 24 Jul · 09:41")
                .font(convert::ui_font(t))
                .size(t.typography.role(TypeRole::Bar).size),
        )
        .style(style::container::chip(t, s))
        .padding([4, 12]);
        let disc = container(
            text("JD")
                .font(convert::ui_font(t))
                .size(t.typography.role(TypeRole::Keycap).size),
        )
        .center_x(t.sizes.hit_target_bar)
        .center_y(t.sizes.hit_target_bar)
        .style(style::container::disc(t, s));
        let chips = row![
            keycap("↵"),
            keycap("⇥"),
            text("  "),
            badge("3"),
            badge("12"),
            text("  "),
            clock_chip,
            disc,
        ]
        .spacing(8)
        .align_y(iced::Center);

        column![
            text_input_states,
            prompt_states,
            search_states,
            radios,
            segmented,
            urgent_card,
            toast_card,
            chips,
        ]
        .spacing(16)
        .width(Fill)
        .into()
    }

    /// Three container helpers that shipped without a gallery specimen
    /// (CLAUDE.md's "new style helpers get a specimen" rule): `card`, `tile`,
    /// and `tooltip` — in the given chrome.
    fn containers_row(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;

        let card = container(
            column![
                text("Card")
                    .font(convert::display_font(t))
                    .size(t.typography.role(TypeRole::Section).size),
                text("radius.card · surface.raised, hairline outline")
                    .size(t.typography.role(TypeRole::Secondary).size)
                    .color(convert::ColorExt::into_iced(t.ground(s).text.secondary)),
            ]
            .spacing(6),
        )
        .style(style::container::card(t, s))
        .padding(18)
        .width(260);

        let tile = container(
            text("Tile — radius.tile, a fill.subtle recess (not a floating layer)")
                .size(t.typography.role(TypeRole::Secondary).size)
                .color(convert::ColorExt::into_iced(t.ground(s).text.primary)),
        )
        .style(style::container::tile(t, s))
        .padding(14)
        .width(220);

        // `tooltip` is exercised through the real `iced::widget::tooltip` —
        // it styles via `container::Catalog`, same as `card`/`tile` above,
        // so `style::container::tooltip` slots straight into `.style(...)`.
        // The bubble takes the shell ground on both chromes, so only the
        // trigger button below varies with `s`.
        let tooltip_demo = tooltip(
            button(text("Hover me").size(t.typography.role(TypeRole::Body).size))
                .style(style::button::rest(t, s))
                .padding([10, 18])
                .on_press(Message::DemoPressed),
            container(text(
                "A tooltip — surface.raised, radius.tile, popover elevation",
            ))
            .style(style::container::tooltip(t, Chrome::Shell))
            .padding(10),
            tooltip::Position::Bottom,
        );

        row![card, tile, tooltip_demo]
            .spacing(16)
            .align_y(iced::Center)
            .into()
    }

    /// The application-window chrome (`chrome::window_frame` +
    /// `chrome::window_header` over `style::container::window`) drawn from
    /// both grounds, side by side: the window ground that apps use, and the
    /// shell ground for comparison.
    ///
    /// A shell-chrome *section* only — a window always floats on the shell,
    /// so showing these on a window card would be a window inside a window.
    /// Both grounds already appear inside the one specimen.
    ///
    /// Each frame also carries a small control strip in the frame's own
    /// chrome. Tab reaches each header's close pill, which shows the focus
    /// ring.
    fn window_chrome_row(&self) -> Element<'_, Message> {
        let t = &self.theme;

        // Both frames are fixed-size: `window_frame` fills whatever it is
        // given, so a specimen needs a box to fill. 320x210 is enough to
        // show the header, the window's corners (`radius.window`, square in
        // Index), a line of body text, and the control strip below it.
        let frame = |s: Chrome, title: &'static str, body: &'static str| {
            let header = chrome::window_header(
                t,
                s,
                title,
                Message::DemoPressed,
                Message::DemoPressed,
                // `None`: a fixed-size specimen has nothing to maximise into,
                // the same call saola-capture makes for its fixed window.
                None,
            );
            // The strip takes the frame's chrome. "Save" is emphasized and
            // takes `interaction.active`, "Cancel" is a control at rest, and
            // the chosen view segment takes `interaction.selection`.
            let strip = row![
                widget::pill_button(t, s, "Save", Some(Message::DemoPressed), true),
                widget::pill_button(t, s, "Cancel", Some(Message::DemoPressed), false),
                widget::segmented_row_icons(
                    t,
                    s,
                    &[(0usize, Icon::List), (1, Icon::LayoutGrid)],
                    &self.view_selected,
                    Message::ViewSelected,
                ),
            ]
            .spacing(8)
            .align_y(iced::Center);

            let content = container(
                column![
                    text(body)
                        .size(t.typography.role(TypeRole::Secondary).size)
                        .color(convert::ColorExt::into_iced(t.ground(s).text.secondary)),
                    strip,
                ]
                .spacing(12),
            )
            .padding([0, 16]);

            container(chrome::window_frame(t, s, header, content.into()))
                .width(320)
                .height(210)
        };

        row![
            frame(
                Chrome::Window,
                "Window chrome",
                "Text on the window ground."
            ),
            frame(Chrome::Shell, "Shell chrome", "Text on the shell ground."),
        ]
        .spacing(16)
        .align_y(iced::Center)
        .into()
    }

    /// The modal dialog kit's full assembly recipe, as one static
    /// specimen: a `ScrimKind::Modal` backdrop (`style::container::scrim`)
    /// filling the swatch region, with a `style::dialog::surface` card
    /// (`sizes.dialog_width`) centered on top of it — title at
    /// `size.dialog_title` in the display face, body text, and a
    /// `widget::footer_strip` holding `button::rest` (Cancel) /
    /// `button::active` (Discard) actions.
    fn dialog_column(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let size = t.typography.role(TypeRole::Body).size;

        let title = widget::text::role(
            t,
            s,
            TypeRole::DialogTitle,
            widget::text::TextTier::Primary,
            "Discard changes?",
        );

        let body = text("This file has unsaved edits. Discarding them can't be undone.")
            .size(size)
            .color(convert::ColorExt::into_iced(t.ground(s).text.secondary));

        let footer = widget::footer_strip(
            t,
            s,
            row![
                button(text("Cancel").size(size))
                    .style(style::button::rest(t, s))
                    .padding(PADDINGS.dialog_button)
                    .on_press(Message::DemoPressed),
                Space::new().width(Fill),
                button(text("Discard").size(size))
                    .style(style::button::active(t, s))
                    .padding(PADDINGS.dialog_button)
                    .on_press(Message::DemoPressed),
            ]
            .align_y(iced::Center),
        );

        let dialog = container(column![title, body, footer].spacing(16))
            .style(style::dialog::surface(t, s))
            .padding(t.sizes.popover_padding)
            .width(t.sizes.dialog_width);

        // The scrim behind it, per the recipe: `ScrimKind::Modal` filling
        // the swatch region, the dialog centered both axes. The style
        // guide's 7px compositor blur (`sizes.scrim_blur_modal`) has no
        // iced-side render step — see `style::dialog`'s module docs.
        container(dialog)
            .style(style::container::scrim(t, s, ScrimKind::Modal))
            .width(Fill)
            .height(320)
            .align_x(iced::Center)
            .align_y(iced::Center)
            .into()
    }

    /// The notification toast internals: `notification_card` +
    /// `notification::icon_tile` + `widget::life_rule`, as a
    /// fixed-elapsed-times filmstrip — the gallery has no animation clock
    /// (same device as [`Self::marquee_column`]'s sweep and
    /// [`Self::session_status_column`]'s breath), so three frames stand in
    /// for the toast living out `motion.toast_in` → `toast_idle` →
    /// `toast_out`: arriving (alpha rising, life still full), mid-idle
    /// (alpha settled, life half-drained), and fading out (alpha falling,
    /// life already at zero — nothing left to count down). A fourth frame
    /// demonstrates `toast_alpha_over`/`life_fraction_over` against a
    /// shorter, `Notify`-supplied rest span (1500 ms rather than the
    /// theme's default `motion.toast_idle` of 5000 ms) at that same 1500 ms
    /// elapsed mark — still idle, but already well into its drain. The
    /// urgent variant sits beside the filmstrip as two more, static frames:
    /// `card_urgent` (the shell's raised card) and its toast twin
    /// `notification_card_urgent` — both get the ring, neither gets the
    /// rule ("a ring and no life rule").
    fn notification_column(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let caption = convert::ColorExt::into_iced(t.shell.text.tertiary);

        // `swatch` swaps the recessed glyph tile for `icon_tile_colored`:
        // the capture colour-picker's toast, where the tile *is* the payload.
        let toast = |elapsed_ms: u64, rest_ms: u32, swatch: Option<midgard_theme::Color>| {
            let elapsed = Duration::from_millis(elapsed_ms);
            let alpha = motion::toast_alpha_over(t, rest_ms, elapsed);
            let life = motion::life_fraction_over(t, rest_ms, elapsed);

            // iced has no subtree opacity: the icon fades by its own color,
            // like the text beside it.
            let icon_tint = t.shell.text.primary.with_opacity(alpha);
            let tile = container(icon(t, Icon::Image, t.sizes.icon_menu, icon_tint))
                .width(t.sizes.icon_tile)
                .height(t.sizes.icon_tile)
                .align_x(iced::Center)
                .align_y(iced::Center);
            let tile = match swatch {
                Some(fill) => container(Space::new().width(0).height(0))
                    .width(t.sizes.icon_tile)
                    .height(t.sizes.icon_tile)
                    .style(style::notification::icon_tile_colored(
                        t,
                        Chrome::Shell,
                        fill,
                        alpha,
                    )),
                None => tile.style(style::notification::icon_tile(t, Chrome::Shell, alpha)),
            };

            let (title, detail) = match swatch {
                Some(fill) => ("Colour picked", format!("{fill}")),
                None => ("Screenshot saved", "~/Pictures/capture-0142.png".to_owned()),
            };
            let texts = column![
                text(title)
                    .font(convert::display_font(t))
                    .size(t.typography.role(TypeRole::Section).size)
                    .color(t.shell.text.primary.with_opacity(alpha)),
                text(detail)
                    .size(t.typography.role(TypeRole::Secondary).size)
                    .color(t.shell.text.secondary.with_opacity(alpha)),
            ]
            .spacing(4);

            let body =
                container(row![tile, texts].spacing(12).align_y(iced::Center)).padding([14, 18]);

            let rule = widget::life_rule(t, Chrome::Shell, life, alpha);

            container(column![body, rule])
                .style(style::container::notification_card(t, Chrome::Shell, alpha))
                .width(300)
        };

        let filmstrip = row![
            column![
                toast(0, BEHAVIOUR.toast_idle, None),
                text("0 ms — arriving")
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight),
            column![
                toast(3000, BEHAVIOUR.toast_idle, None),
                text("3000 ms — mid-idle, draining")
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight),
            column![
                toast(6000, BEHAVIOUR.toast_idle, None),
                text("6000 ms — fading out, expired")
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight),
            column![
                toast(1500, 1500, None),
                text("1500 ms — 1500 ms rest span, draining faster (toast_alpha_over)")
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight),
            column![
                toast(
                    3000,
                    BEHAVIOUR.toast_idle,
                    Some(midgard_theme::Color {
                        r: 0x3A,
                        g: 0x7D,
                        b: 0xC9,
                        a: 0xFF,
                    })
                ),
                text("icon_tile_colored — the tile is the picked swatch")
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight),
        ]
        .spacing(16);

        let urgent = container(
            column![
                text("Battery critical")
                    .font(convert::display_font(t))
                    .size(t.typography.role(TypeRole::Section).size)
                    .color(convert::ColorExt::into_iced(t.shell.text.primary)),
                text("6% remaining — plug in now")
                    .size(t.typography.role(TypeRole::Secondary).size)
                    .color(convert::ColorExt::into_iced(t.shell.text.secondary)),
            ]
            .spacing(6),
        )
        .style(style::container::card_urgent(t, Chrome::Shell))
        .padding(18)
        .width(300);

        let urgent_toast = container(
            column![
                text("Battery critical")
                    .font(convert::display_font(t))
                    .size(t.typography.role(TypeRole::Section).size)
                    .color(convert::ColorExt::into_iced(t.shell.text.primary)),
                text("6% remaining — plug in now")
                    .size(t.typography.role(TypeRole::Secondary).size)
                    .color(convert::ColorExt::into_iced(t.shell.text.secondary)),
            ]
            .spacing(6),
        )
        .style(style::container::notification_card_urgent(
            t,
            Chrome::Shell,
            1.0,
        ))
        .padding(18)
        .width(300);

        column![
            filmstrip,
            text(format!(
                "toast_in {} ms · toast_idle {} ms (default rest) · toast_out {} ms — life_rule drains across the rest span only",
                t.motion.toast_in.duration, BEHAVIOUR.toast_idle, t.motion.toast_out.duration
            ))
            .size(t.typography.role(TypeRole::Label).size)
            .color(caption),
            row![
                column![
                    text("card_urgent — card with the active ring, no life rule")
                        .size(t.typography.role(TypeRole::Label).size)
                        .color(caption),
                    urgent,
                ]
                .spacing(t.sizes.gap_tight),
                column![
                    text("notification_card_urgent — toast twin, no life rule")
                        .size(t.typography.role(TypeRole::Label).size)
                        .color(caption),
                    urgent_toast,
                ]
                .spacing(t.sizes.gap_tight),
            ]
            .spacing(16),
        ]
        .spacing(16)
        .into()
    }

    /// The power/boot menu's bare-icon row (style guide §8):
    /// `widget::bare_icon_item` for a handful of items, one forced into
    /// `hovered = true` so the contrast between `text.tertiary` at rest and
    /// `interaction.accent_text` hovered is visible without a live cursor,
    /// and another into `focused = true` to show the focus ring — the same
    /// fixed-snapshot device the toast filmstrip above uses for motion it
    /// can't otherwise show statically.
    fn bare_icon_menu_row(&self) -> Element<'_, Message> {
        let t = &self.theme;
        row![
            widget::bare_icon_item(
                t,
                Chrome::Shell,
                Icon::Lock,
                "Lock",
                false,
                false,
                Some(Message::DemoPressed)
            ),
            widget::bare_icon_item(
                t,
                Chrome::Shell,
                Icon::RotateCw,
                "Restart",
                true,
                false,
                Some(Message::DemoPressed)
            ),
            widget::bare_icon_item(
                t,
                Chrome::Shell,
                Icon::X,
                "Cancel",
                false,
                true,
                Some(Message::DemoPressed)
            ),
        ]
        .spacing(t.sizes.island_gap)
        .into()
    }

    /// The top right corner of the login screen, at rest and awake, over a
    /// bright, a dark and a mixed wallpaper: the lock scrim, then
    /// `widget::top_scrim`, then the power icons with the last one hovered.
    /// The white and black stand in for a wallpaper, so they are not tokens.
    fn power_icons_column(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let label_size = t.typography.role(TypeRole::Label).size;
        let wallpapers = [
            ("bright", iced::Color::WHITE, iced::Color::WHITE),
            ("dark", iced::Color::BLACK, iced::Color::BLACK),
            ("mixed", iced::Color::WHITE, iced::Color::BLACK),
        ];
        let mut rows = column![].spacing(t.sizes.popover_padding);
        for (state, kind) in [
            ("at rest", ScrimKind::LockRest),
            ("awake", ScrimKind::LockAwake),
        ] {
            let mut tiles = row![].spacing(t.sizes.popover_padding);
            for (name, from, to) in wallpapers {
                let wallpaper = iced::gradient::Linear::new(iced::Degrees(90.0))
                    .add_stop(0.0, from)
                    .add_stop(1.0, to);
                let icon = |kind, label, hovered| {
                    widget::bare_icon_item(
                        t,
                        Chrome::Shell,
                        kind,
                        label,
                        hovered,
                        false,
                        Some(Message::DemoPressed),
                    )
                };
                let icons = row![
                    icon(Icon::Power, "Shut down", false),
                    icon(Icon::RotateCw, "Restart", false),
                    icon(Icon::Moon, "Suspend", true),
                ]
                .spacing(t.sizes.lock_stack_gap);
                let screen = iced::widget::stack![
                    container(Space::new().width(Fill).height(Fill))
                        .style(move |_| container::Style::default().background(wallpaper)),
                    container(Space::new().width(Fill).height(Fill))
                        .style(style::container::scrim(t, Chrome::Shell, kind)),
                    widget::top_scrim(t, Chrome::Shell),
                    container(icons)
                        .align_right(Fill)
                        .padding(t.sizes.popover_padding),
                ]
                .width(360)
                .height(300);
                tiles = tiles.push(
                    column![screen, text(format!("{name}, {state}")).size(label_size)]
                        .spacing(t.sizes.gap_tight),
                );
            }
            rows = rows.push(tiles);
        }
        rows.into()
    }

    /// A mini notification-centre mock (style guide §8): the
    /// centre itself is `sizes.notification_centre_width` (460 px) wide,
    /// grouped by app with collapsible groups. `widget::group_header` only
    /// ever shows one disclosure state at a time, so this specimen stacks
    /// one collapsed group and one expanded group to put both readings on
    /// screen at once, a hairline, then the DND `toggler` row the centre's
    /// header carries — everything constrained to the real
    /// `notification_centre_width` token rather than the page's own `Fill`.
    /// The outer padding is `sizes.notification_centre_padding`, the gap
    /// between the group rows and the hairline/DND row is
    /// `sizes.notification_centre_group_gap`, and the DND row itself
    /// carries `sizes.notification_centre_row` — the same canonical centre
    /// rhythm a second consumer (a panel indicator popover, a settings
    /// preview) should reuse rather than re-deriving. Shell chrome only, like
    /// the toast and bare-icon menu sections above: the notification centre
    /// is never drawn in a window.
    fn notification_centre_column(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let s = Chrome::Shell;

        let dnd_row = container(
            row![
                text("Do Not Disturb").size(t.typography.role(TypeRole::Body).size),
                Space::new().width(Fill),
                toggler(self.dnd_toggled)
                    .style(style::toggles::toggler(t, s))
                    .on_toggle(Message::DndToggled),
            ]
            .align_y(iced::Center)
            .width(Fill),
        )
        .padding(PADDINGS.strip)
        .height(t.sizes.notification_centre_row);

        container(
            column![
                widget::group_header(
                    t,
                    Chrome::Shell,
                    "Messages",
                    3,
                    true,
                    Some(Message::DemoPressed)
                ),
                widget::group_header(
                    t,
                    Chrome::Shell,
                    "Mail",
                    12,
                    false,
                    Some(Message::DemoPressed)
                ),
                widget::hairline(t, s),
                dnd_row,
            ]
            .spacing(t.sizes.notification_centre_group_gap)
            .width(t.sizes.notification_centre_width),
        )
        .padding(t.sizes.notification_centre_padding)
        .into()
    }

    /// `widget::disclosure_row`: a three-level tree with expanded, collapsed
    /// and leaf rows, one selected and one with the keyboard cursor's ring.
    /// The chevrons fold, and a press on a row selects it. The row under the
    /// tree is always selected and has the cursor.
    fn tree_column(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let g = t.ground(s);
        let mut tree = column![].spacing(t.sizes.gap_tight);
        // The depth of the folded row whose rows are being left out.
        let mut hidden = None;
        for (index, &(depth, name, folder)) in TREE.iter().enumerate() {
            if hidden.is_some_and(|above| depth > above) {
                continue;
            }
            let folded = self.tree_folded.contains(&index);
            hidden = folded.then_some(depth);
            let (disclosure, glyph) = match (folder, folded) {
                (false, _) if name == "Trash" => (Disclosure::Leaf, Icon::Trash2),
                (false, _) => (Disclosure::Leaf, Icon::File),
                (true, true) => (Disclosure::Collapsed, Icon::Folder),
                (true, false) => (Disclosure::Expanded, Icon::FolderOpen),
            };
            let selected = index == self.tree_selected;
            let tint = if selected {
                g.interaction.on_selection
            } else {
                g.text.primary
            };
            let content = row![
                icon(t, glyph, t.sizes.icon_row, tint.into_iced()),
                text(name)
                    .font(convert::ui_font(t))
                    .size(t.typography.role(TypeRole::Body).size)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(t.sizes.pill_gap)
            .align_y(iced::Center);
            let spec = DisclosureRow {
                depth,
                disclosure,
                selected,
                focused: index == TREE_CURSOR,
                height: t.sizes.list_row,
                on_toggle: Some(Message::TreeToggled(index)),
                on_press: Some(Message::TreeSelected(index)),
            };
            tree = tree.push(widget::disclosure_row(t, s, spec, content));
        }
        let both = DisclosureRow {
            depth: 0,
            disclosure: Disclosure::Collapsed,
            selected: true,
            focused: true,
            height: t.sizes.list_row,
            on_toggle: Some(Message::DemoPressed),
            on_press: Some(Message::DemoPressed),
        };
        let label = text("Selected, with the cursor")
            .font(convert::ui_font(t))
            .size(t.typography.role(TypeRole::Body).size);
        let both = widget::disclosure_row(t, s, both, label);
        column![tree, both].spacing(16).width(300).into()
    }

    /// The file-manager kit: `button::list_row` rest, selected, focused and
    /// both (with `widget::row_cursor_ring`) side by side, the same rows
    /// composed inside a `container::inset` panel
    /// (the sidebar/toolbar shape — `tile`'s recipe at `radius.inset`), the
    /// grid-view `selection_tile` twins, the `menu_row` treatment (styled
    /// and bundled), and the `widget::hairline`/`vertical_hairline`
    /// constructors — in the given chrome.
    fn rows_column(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let size = t.typography.role(TypeRole::Body).size;

        let list_row = |label: &'static str, selected: bool, focused: bool| {
            button(text(label).size(size))
                .style(style::button::list_row(t, s, selected, focused))
                .padding([8, 14])
                .on_press(Message::DemoPressed)
        };

        // Rest, selected, focused and both, at their natural width.
        // `focused` is the keyboard cursor: iced buttons have no
        // `Status::Focused`, so the consumer tracks it and the row draws the
        // focus ring in place of its transparent border. That border cannot be
        // seen on the selection, so a row that is both needs `row_cursor_ring`.
        let rows = row![
            list_row("Rest row", false, false),
            list_row("Selected row", true, false),
            list_row("Focused row", false, true),
            widget::row_cursor_ring(t, s, true, true, list_row("Both", true, true)),
        ]
        .spacing(12);

        // The inset panel, filled the way a sidebar fills it: full-width
        // list rows on the recessed `fill.subtle` ground.
        let inset_panel = container(
            column![
                list_row("Home", false, false).width(Fill),
                list_row("Documents", true, false).width(Fill),
                list_row("Trash", false, false).width(Fill),
            ]
            .spacing(t.sizes.gap_tight),
        )
        .style(style::container::inset(t, s))
        .padding(10)
        .width(240);

        // `selection_tile`: `list_row`'s exact recipe at `radius.tile` — the
        // grid-view analogue of a list row, at the `grid_tile` geometry.
        let tile = |label: &'static str, selected: bool, focused: bool| {
            let tile = button(
                container(text(label).size(t.typography.role(TypeRole::Secondary).size))
                    .align_x(iced::Center)
                    .align_y(iced::Center)
                    .width(Fill)
                    .height(Fill),
            )
            .style(style::button::selection_tile(t, s, selected, focused))
            .width(t.sizes.grid_tile)
            .height(t.sizes.grid_tile)
            .on_press(Message::DemoPressed);
            widget::tile_cursor_ring(t, s, selected, focused, tile)
        };
        let tiles = row![
            tile("Rest", false, false),
            tile("Selected", true, false),
            tile("Focused", false, true),
            tile("Both", true, true),
        ]
        .spacing(t.sizes.grid_tile_gap);

        // `app_tile`: the launcher grid cell, at the `launcher_tile`
        // geometry. Same rest/hover/selected/focused as `selection_tile`; the
        // press differs. Press and hold an unselected tile to see it: where
        // `selection` is the color of `text.primary` (Index) it takes the
        // neutral `fill.default`, and otherwise it takes the selection. The
        // icon-bearing composite is the shell-only "Launcher grid" section
        // further down.
        let app_tile = |label: &'static str, selected: bool, focused: bool| {
            let tile = button(
                container(text(label).size(t.typography.role(TypeRole::Secondary).size))
                    .align_x(iced::Center)
                    .align_y(iced::Center)
                    .width(Fill)
                    .height(Fill),
            )
            .style(style::button::app_tile(t, s, selected, focused))
            .width(t.sizes.launcher_tile)
            .height(t.sizes.launcher_tile)
            .on_press(Message::DemoPressed);
            widget::tile_cursor_ring(t, s, selected, focused, tile)
        };
        let app_tiles = row![
            app_tile("Rest", false, false),
            app_tile("Selected", true, false),
            app_tile("Focused", false, true),
            app_tile("Both", true, true),
        ]
        .spacing(t.sizes.launcher_tile_gap);

        // `menu_row`, both ways: the raw style helper (quiet at rest, full
        // `interaction.selection` on hover — hover is the selection preview) and the
        // bundled `widget::menu_row`, whose leading glyph takes its tint
        // from `widget::role` because an `Svg`'s tint can't ride the button
        // status. `menu_width` is the menu-scale width token.
        let styled_menu_row = |label: &'static str, enabled: bool| {
            let row = button(text(label).size(size))
                .style(style::button::menu_row(t, s, enabled))
                .width(Fill)
                .padding(PADDINGS.strip);
            if enabled {
                row.on_press(Message::DemoPressed)
            } else {
                row
            }
        };
        let menu = container(
            column![
                styled_menu_row("Styled row — hover me", true),
                styled_menu_row("Styled row — disabled", false),
                widget::menu_row(
                    t,
                    s,
                    Some(Icon::FolderOpen),
                    "Open",
                    widget::role(t, s, Emphasis::Rest),
                    Some(Message::DemoPressed),
                ),
                widget::menu_row(
                    t,
                    s,
                    Some(Icon::Pencil),
                    "Rename",
                    widget::role(t, s, Emphasis::Rest),
                    Some(Message::DemoPressed),
                ),
                widget::menu_row(
                    t,
                    s,
                    Some(Icon::ExternalLink),
                    // A label that the app builds when it draws.
                    format!("Open with {}", "Loupe"),
                    widget::role(t, s, Emphasis::Rest),
                    Some(Message::DemoPressed),
                ),
                widget::menu_row(
                    t,
                    s,
                    Some(Icon::Trash2),
                    "Unavailable",
                    widget::role(t, s, Emphasis::Disabled),
                    None,
                ),
            ]
            .spacing(2),
        )
        .style(style::container::popover(t, s))
        .padding(t.sizes.popover_padding)
        .width(t.sizes.menu_width);

        // The vertical hairline needs a bounded height to fill (a shrink
        // row would hand it no height at all), so the demo row is fixed.
        let vertical_demo = row![
            text("Name").size(size),
            widget::vertical_hairline(t, s),
            text("Size").size(size),
        ]
        .spacing(12)
        .height(24)
        .align_y(iced::Center);

        column![
            rows,
            inset_panel,
            tiles,
            app_tiles,
            menu,
            widget::hairline(t, s),
            vertical_demo
        ]
        .spacing(16)
        .width(Fill)
        .into()
    }

    /// `widget::bar_row_container` — the `hit_target_bar`-tall twin of
    /// `list_row_container` above, for a control band rather than a list
    /// row (style guide §8: the notification centre's header row is this
    /// shape). A title on the left, a caption naming the height token on
    /// the right.
    fn bar_row_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let caption = convert::ColorExt::into_iced(t.ground(s).text.tertiary);

        widget::bar_row_container(
            t,
            row![
                widget::text::label(t, s, "Section title"),
                text(format!(
                    "bar_row_container · hit_target_bar {:.0}px",
                    t.sizes.hit_target_bar
                ))
                .size(t.typography.role(TypeRole::Label).size)
                .color(caption),
            ]
            .spacing(t.sizes.island_gap)
            .align_y(iced::Center),
        )
        .into()
    }

    /// The `iced::widget::table` specimen: a 3-column, 4-row
    /// detailed list (the saola-files columns view's shape). What Midgard
    /// *can* own here is the cell content and the geometry — header cells
    /// in the `text::label` role per `section_label` conventions, body
    /// cells in `text::body`/`text::secondary`, the row idiom's
    /// "horizontal hairlines only" via `.separator_x(0.0)` /
    /// `.separator_y(stroke.hairline)`, and `PADDINGS.strip`-shaped cell
    /// padding. What it can't own yet is the separator *color*:
    /// iced_widget 0.14.2's `Table` has no `.style(...)` builder (see
    /// `style::table`'s module docs), so the hairlines below draw in the
    /// app palette's derived `background.strong` instead of
    /// `style::table::rest`'s `divider` role until an iced release ships
    /// the builder.
    fn table_column(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;

        // Rows are cloned per column by `Table::new`, so plain `Copy`
        // tuples of `&'static str` keep the demo free of allocation.
        type Row = (&'static str, &'static str, &'static str);
        const FILES: [Row; 4] = [
            ("Field notes.md", "4.1 KiB", "Today 09:12"),
            ("Concept sketches", "12 items", "Yesterday"),
            ("midgard-mock.svg", "18.6 KiB", "Aug 2"),
            ("Recordings", "3 items", "Jul 28"),
        ];

        table(
            [
                table::column(widget::text::label(t, s, "NAME"), move |file: Row| {
                    widget::text::body(t, s, file.0)
                })
                .width(Fill),
                table::column(widget::text::label(t, s, "SIZE"), move |file: Row| {
                    widget::text::secondary(t, s, file.1)
                }),
                table::column(widget::text::label(t, s, "MODIFIED"), move |file: Row| {
                    widget::text::secondary(t, s, file.2)
                }),
            ],
            FILES,
        )
        .width(Fill)
        .padding_x(PADDINGS.strip[1])
        .padding_y(PADDINGS.strip[0])
        // The row idiom: hairlines between rows, no vertical column rules.
        .separator_x(0.0)
        .separator_y(t.geometry.stroke.hairline)
        .into()
    }

    /// `widget::breadcrumb` (style guide §8): a short trail
    /// ending on the current folder, and a longer one so the
    /// `Icon::ChevronRight` separator chain reads across more than one hop.
    /// The current crumb (last segment, `on_press: None`) draws
    /// emphasized — `style::button::breadcrumb`'s `interaction.active` "on"
    /// look —
    /// while every other crumb is quiet until hovered.
    ///
    /// Both of those pass `Length::Shrink`, the width budget that reproduces
    /// the unconstrained row the trail used to be. The third specimen is the
    /// point of the budget: a deep path inside a deliberately narrow
    /// `Length::Fixed(260.0)`, so the trail scrolls horizontally and its
    /// `Anchor::End` keeps the current crumb parked at the trailing edge —
    /// the front of the path is what slides out of view, never the folder
    /// you are standing in.
    fn breadcrumb_row(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let short = widget::breadcrumb(
            t,
            s,
            [("Home", Some(Message::DemoPressed)), ("Documents", None)],
            iced::Length::Shrink,
        );
        // Owned labels — the reason crumbs are by-value: a real consumer
        // builds these from a `PathBuf` each frame.
        let long = widget::breadcrumb(
            t,
            s,
            [
                ("Home".to_string(), Some(Message::DemoPressed)),
                ("Projects".to_string(), Some(Message::DemoPressed)),
                ("libmidgard".to_string(), Some(Message::DemoPressed)),
                ("src".to_string(), None),
            ],
            iced::Length::Shrink,
        );
        let budgeted = widget::breadcrumb(
            t,
            s,
            [
                ("Home".to_string(), Some(Message::DemoPressed)),
                ("Developer".to_string(), Some(Message::DemoPressed)),
                ("libmidgard".to_string(), Some(Message::DemoPressed)),
                ("crates".to_string(), Some(Message::DemoPressed)),
                ("libmidgard".to_string(), Some(Message::DemoPressed)),
                ("src".to_string(), Some(Message::DemoPressed)),
                ("widget".to_string(), None),
            ],
            iced::Length::Fixed(260.0),
        );
        column![
            short,
            long,
            text("Deep trail in a 260 px budget — scrolls, anchored to the current crumb")
                .size(t.typography.role(TypeRole::Label).size)
                .color(convert::ColorExt::into_iced(t.ground(s).text.tertiary)),
            budgeted,
        ]
        .spacing(12)
        .into()
    }

    /// `widget::tab_bar` (style guide §8) with one, three and twelve tabs.
    /// A press opens a tab; the close and new-tab buttons do nothing here.
    /// The bar of three shows the keyboard focus ring on its second tab, and
    /// its third tab has no close button.
    fn tab_bar_column(&self, s: Chrome) -> Element<'_, Message> {
        const LONG: &str = "Photos from the summer holiday in the Annamite mountains";
        const FOLDERS: [&str; 12] = [
            "Home",
            "Documents",
            LONG,
            "Music",
            "Videos",
            "Downloads",
            "libmidgard",
            "東京の写真と旅行の記録を集めたフォルダー",
            "Trash",
            "Invoices, receipts and other paperwork 2026",
            "src",
            "Projects",
        ];
        let t = &self.theme;
        let bar = |id: &'static str, titles: &'static [&'static str]| {
            let open = self.tab_selected.min(titles.len() - 1);
            let is_three = titles.len() == 3;
            let tabs = titles.iter().enumerate().map(move |(i, title)| TabSpec {
                title: (*title).into(),
                active: i == open,
                focused: is_three && i == 1,
                on_select: Message::TabSelected(i),
                on_close: (!is_three || i != 2).then_some(Message::DemoPressed),
            });
            let id = match s {
                Chrome::Shell => format!("gallery-tabs-shell-{id}"),
                Chrome::Window => format!("gallery-tabs-window-{id}"),
            };
            widget::tab_bar(t, s, id, tabs, false, Message::DemoPressed)
        };
        let caption = |label: &'static str| widget::text::label(t, s, label);
        column![
            caption("One tab"),
            bar("one", &FOLDERS[..1]),
            caption("Three tabs: the second has the focus ring, the third has no close button"),
            bar("three", &FOLDERS[..3]),
            caption("Twelve tabs: they scroll sideways, the new-tab button stays"),
            bar("twelve", &FOLDERS),
        ]
        .spacing(12)
        .into()
    }

    /// `widget::sidebar_list` (style guide §8) beside the page it chose. Press
    /// Tab until the ring shows in the list, then use the arrows, Home, End and
    /// Enter. The list is lower than its entries, so it scrolls.
    fn sidebar_list_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let id = match s {
            Chrome::Shell => "gallery-sidebar-shell",
            Chrome::Window => "gallery-sidebar-window",
        };
        let entries = SIDEBAR_PAGES.map(|(title, icon)| SidebarEntry {
            title: title.into(),
            icon,
        });
        let sidebar = widget::sidebar_list(
            t,
            s,
            id,
            entries,
            Some(self.sidebar_selected),
            Message::SidebarSelected,
        );
        let page = text(SIDEBAR_PAGES[self.sidebar_selected].0)
            .size(t.typography.role(TypeRole::Heading).size)
            .color(t.ground(s).text.primary.into_iced());
        row![sidebar, page].spacing(24).height(320).into()
    }

    /// `widget::path_bar` with its trail and with its field, and
    /// `widget::places_sidebar` with a Trash row of the app's own (style guide
    /// §8). A crumb, a place or Enter in the field moves all of them.
    fn files_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let (trail, field, sidebar) = match s {
            Chrome::Shell => (
                "gallery-trail-shell",
                "gallery-path-shell",
                "gallery-places-shell",
            ),
            Chrome::Window => (
                "gallery-trail-window",
                "gallery-path-window",
                "gallery-places-window",
            ),
        };
        let bar = |id: &'static str, edit| {
            widget::path_bar(
                t,
                s,
                &self.directory,
                edit,
                iced::widget::Id::new(id),
                Message::DirectoryOpened,
                Message::PathTextChanged,
                Message::PathSubmitted,
            )
        };
        let mut trash = PlacesRow::new("Trash", Message::TrashOpened);
        trash.icon = Some(Icon::Trash2);
        trash.current = self.trash_open;
        let places = widget::places_sidebar(
            t,
            s,
            sidebar,
            &self.places,
            [trash],
            &self.directory,
            Message::DirectoryOpened,
        );
        let caption = |label: &'static str| widget::text::label(t, s, label);
        column![
            caption("The trail"),
            bar(trail, None),
            caption("The field, for Ctrl+L in an app"),
            bar(field, Some(self.path_text.as_str())),
            caption("Places, with a row of the app's own"),
            container(places).height(360),
        ]
        .spacing(12)
        .into()
    }

    /// `widget::directory_list` and `widget::directory_grid` (style guide §8) of
    /// one directory of 100,000 entries, so the selection and the order are the
    /// same in all of them. The pictures have the thumbnails of the thumbnail
    /// specimens. The last three have nothing to show.
    fn directory_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let (list, grid) = match s {
            Chrome::Shell => ("gallery-list-shell", "gallery-grid-shell"),
            Chrome::Window => ("gallery-list-window", "gallery-grid-window"),
        };
        let image = |entry: &DirectoryEntry| {
            let mut paintings = PAINTINGS.iter().zip(&self.thumbnails);
            let (_, image) = paintings.find(|((name, ..), _)| entry.name == *name)?;
            match image {
                Thumbnail::Ready(image) => Some(image),
                _ => None,
            }
        };
        let list = widget::directory_list(t, s, list, &self.files, Message::Files);
        let grid = widget::directory_grid(t, s, grid, &self.files, Message::Files);
        let caption = |label| widget::text::label(t, s, label);
        let notice = |id: &'static str, directory: &'static Directory| {
            let view = widget::directory_list(t, s, id, directory, Message::Files);
            container(view).height(80)
        };
        let [loading, empty, error] = &*NOTICES;
        column![
            caption(self.files_opened.as_str()),
            container(list.thumbnails(image)).height(340),
            container(grid.thumbnails(image)).height(340),
            caption("Loading, empty, and an error from the app"),
            row![
                notice("gallery-files-loading", loading),
                notice("gallery-files-empty", empty),
                notice("gallery-files-error", error),
            ]
            .spacing(12),
        ]
        .spacing(12)
        .into()
    }

    /// `widget::settings_row` and `settings_group` (style guide §8), with every
    /// kind of control, live and disabled, beside the same rows in a narrow
    /// window. Each side is `keep_focus_in_view` round a page that scrolls:
    /// press Tab and Shift+Tab to go through the controls.
    fn settings_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let page = |width: iced::Length| {
            let t = &self.theme;
            let rail = t.sizes.progress_girth;
            let bar = scrollable::Scrollbar::new()
                .width(rail)
                .scroller_width(rail)
                .spacing(t.sizes.gap_tight);
            let groups = column![
                self.settings_rows(s, "Display", None),
                self.settings_rows(s, "Managed", Some("Your administrator turned this off")),
                self.group_headings(s),
            ]
            .spacing(t.sizes.popover_padding);
            widget::keep_focus_in_view(
                scrollable(groups)
                    .direction(scrollable::Direction::Vertical(bar))
                    .style(style::scrollable::rest(t, s))
                    .width(width)
                    .height(360),
            )
        };
        column![
            row![page(Fill), page(260.into())].spacing(24),
            container(self.form_fields(s)).width(520),
        ]
        .spacing(24)
        .into()
    }

    /// Groups with each mix of title and help, and one with a title and a
    /// help text that are one long word each (style guide §8, "Settings row").
    fn group_headings(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let word = "Donaudampfschifffahrtsgesellschaftskapitaensmuetzenhalterung";
        let help = "What the settings of this group are for, in as many lines as it takes";
        let groups = [
            (None, None),
            (None, Some(help)),
            (Some("Title and help"), Some(help)),
            (Some(word), Some(word)),
        ]
        .map(|(title, help)| {
            let words = SettingsRow {
                label: match (title, help) {
                    (None, None) => "A group with no title and no help".into(),
                    _ => "A setting".into(),
                },
                ..SettingsRow::default()
            };
            let value = text("On").size(t.typography.role(TypeRole::Body).size);
            let group = SettingsGroup {
                title: title.map(Into::into),
                help: help.map(Into::into),
            };
            let row = widget::settings_row(t, s, words, value);
            widget::settings_group_with(t, s, group, [row])
        });
        iced::widget::Column::with_children(groups)
            .spacing(t.sizes.popover_padding)
            .into()
    }

    /// The pick list of the settings and form specimens.
    fn mode_choice(&self, s: Chrome) -> Element<'_, Message> {
        widget::pick_list(
            &self.theme,
            s,
            PICK_LIST_OPTIONS,
            self.pick_list_selected,
            "Choose one",
            Message::PickListSelected,
        )
    }

    /// Form fields at the end of rows (style guide §8, "Text fields"): text,
    /// password and mono fields, a pick list, a field with a unit and step
    /// buttons and disabled fields line up. Too wide for the narrow page of the specimen above.
    fn form_fields(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let row = |label: &'static str, reason: Option<&'static str>, control| {
            let words = SettingsRow {
                label: label.into(),
                disabled: reason.map(Into::into),
                ..SettingsRow::default()
            };
            widget::settings_row(t, s, words, control)
        };

        let name = widget::text_field(
            t,
            s,
            "Name of the theme",
            &self.kit_text_input_value,
            Message::KitTextInputChanged,
            Some(Message::DemoPressed),
            iced::widget::Id::unique(),
        );

        let modes = self.mode_choice(s);

        let value = self.slider_value;
        let step = |kind: Icon, to: f32| {
            let change = Message::SliderChanged(to.clamp(0.0, 100.0));
            let tint = t.ground(s).text.primary.into_iced();
            let button = widget::icon_button(t, s, kind, None, tint, Some(change.clone()));
            widget::focus_stop(t, s, button, move |key| {
                press_key(key).then_some(change.clone())
            })
        };
        let amount = widget::text_field(
            t,
            s,
            "Amount",
            &format!("{value:.0}"),
            move |typed| Message::SliderChanged(typed.parse().unwrap_or(value).clamp(0.0, 100.0)),
            None,
            iced::widget::Id::unique(),
        );
        let amount = row![
            amount,
            text("%"),
            step(Icon::Minus, value - 5.0),
            step(Icon::Plus, value + 5.0),
        ]
        .spacing(t.sizes.gap_tight)
        .align_y(iced::Center);

        // The same text as the name, as dots.
        let password = widget::password_field(
            t,
            s,
            "Password",
            &self.kit_text_input_value,
            Message::KitTextInputChanged,
            Some(Message::DemoPressed),
            iced::widget::Id::unique(),
        );
        let address = widget::mono_field(
            t,
            s,
            "Address",
            &self.path_text,
            Message::PathTextChanged,
            None,
            iced::widget::Id::unique(),
        );

        let rows = [
            row("Name", None, name),
            row("Password", None, password),
            row("Folder", None, address),
            row(
                "Saved password",
                Some("The server holds it"),
                widget::password_field_disabled(t, s, "Password", "hunter2"),
            ),
            row(
                "Server",
                Some("Set by the administrator"),
                widget::mono_field_disabled(t, s, "Address", "sftp://files.example.org/home"),
            ),
            row("Mode", None, modes),
            row("Brightness", None, amount.into()),
            row(
                "Based on",
                Some("A built-in theme keeps its base"),
                widget::text_field_disabled(t, s, "No base", "Index"),
            ),
        ];
        widget::settings_group(t, s, "Form fields", rows)
    }

    /// One group of the settings specimen, disabled when there is a `reason`.
    fn settings_rows(
        &self,
        s: Chrome,
        title: &'static str,
        reason: Option<&'static str>,
    ) -> Element<'_, Message> {
        let t = &self.theme;
        let live = reason.is_none();
        let row = |label: &'static str, help: Option<&'static str>, control| {
            let words = SettingsRow {
                label: label.into(),
                help: help.map(Into::into),
                disabled: reason.map(Into::into),
            };
            widget::settings_row(t, s, words, control)
        };

        let on = self.toggler_toggled;
        let toggle = toggler(on)
            .size(t.sizes.toggle_height)
            .style(style::toggles::toggler(t, s))
            .on_toggle_maybe(live.then_some(Message::TogglerToggled));
        let toggle = widget::focus_stop(t, s, toggle, move |key| {
            press_key(key).then_some(Message::TogglerToggled(!on))
        });

        let value = self.slider_value;
        let volume =
            slider(0.0..=100.0, value, Message::SliderChanged).style(style::slider::rest(t, s));
        let volume = widget::focus_stop(t, s, volume, move |key| {
            let value = match key {
                Named::ArrowLeft | Named::ArrowDown => (value - 5.0).max(0.0),
                Named::ArrowRight | Named::ArrowUp => (value + 5.0).min(100.0),
                Named::Home => 0.0,
                Named::End => 100.0,
                _ => return None,
            };
            Some(Message::SliderChanged(value))
        });

        let modes = self.mode_choice(s);

        let value = &self.kit_text_input_value;
        let name = if live {
            widget::text_field(
                t,
                s,
                "Name",
                value,
                Message::KitTextInputChanged,
                None,
                iced::widget::Id::unique(),
            )
        } else {
            widget::text_field_disabled(t, s, "Name", value)
        };

        let segment = self.segment_selected;
        let segments =
            widget::segmented_row(t, s, &SETTINGS_SEGMENTS, &segment, Message::SegmentSelected);
        let segments = widget::focus_stop(t, s, segments, move |key| {
            choice_key(key, segment, SETTINGS_SEGMENTS.len()).map(Message::SegmentSelected)
        });

        let reset = live.then_some(Message::DemoPressed);
        let reset = widget::pill_button(t, s, "Reset", reset, false);
        let reset = widget::focus_stop(t, s, reset, |key| {
            press_key(key).then_some(Message::DemoPressed)
        });

        let rows = [
            row(
                "Night light",
                Some("Warmer colors after sunset, so that the screen is easier on the eyes late in the evening"),
                toggle,
            ),
            row("Brightness", None, volume),
            row("Follow the system", Some("Which look the apps take"), modes),
            row("Name of this device", Some("Other devices see it"), name),
            row("Appearance", None, segments),
            row(
                "Put every setting on this page back to the value that it had when it was new",
                None,
                reset,
            ),
        ];
        widget::settings_group(t, s, title, rows)
    }

    /// `widget::banner` (style guide §8), one of each status, beside the same
    /// banners in a narrow page. Tab goes through the buttons.
    fn banner_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let page = |width: iced::Length| {
            // A dismissed banner leaves an empty part in its place. Each banner
            // holds its own gap, so that the empty part leaves none.
            let banners = BANNERS.map(|(status, words, action, dismiss)| {
                if self.banners_dismissed.contains(&status) {
                    return Space::new().into();
                }
                let banner = widget::banner(
                    t,
                    s,
                    Banner {
                        status,
                        text: words.into(),
                        action: action.map(|label| (label.into(), Message::BannerAction)),
                        on_dismiss: dismiss.then_some(Message::BannerDismissed(status)),
                    },
                );
                container(banner)
                    .padding(iced::Padding::ZERO.bottom(t.sizes.pill_gap))
                    .into()
            });
            column(banners).width(width)
        };
        column![
            row![page(Fill), page(280.into())].spacing(24),
            widget::pill_button(
                t,
                s,
                "Show all banners",
                Some(Message::BannersRestored),
                false,
            ),
            widget::text::label(t, s, format!("Actions pressed: {}", self.banner_presses)),
        ]
        .spacing(t.sizes.island_gap)
        .into()
    }

    /// `widget::color_picker` (style guide §8) in settings rows, with an opaque
    /// color, a translucent one and a grey. Press a swatch, or Tab to it and
    /// press Enter.
    fn color_picker_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let labels = ["Accent", "Shadow", "Outline"];
        let rows = labels.into_iter().enumerate().map(|(i, label)| {
            let words = SettingsRow {
                label: label.into(),
                ..SettingsRow::default()
            };
            let picker = widget::color_picker(t, s, self.picked[i], move |color| {
                Message::ColorPicked(i, color)
            });
            widget::settings_row(t, s, words, picker)
        });
        widget::settings_group(t, s, "Colors", rows)
    }

    /// `widget::pick_list` (style guide §8) in settings rows: a label that is
    /// too long for its field and menu, no choice yet, and a list that can
    /// be longer than the window.
    fn pick_list_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let lists = [
            ("Night colors", LONG_CHOICES),
            ("No choice yet", PICK_LIST_OPTIONS),
            ("Long list", MANY_CHOICES),
        ];
        let rows = lists.into_iter().enumerate().map(|(i, (label, choices))| {
            let words = SettingsRow {
                label: label.into(),
                ..SettingsRow::default()
            };
            let list = widget::pick_list(
                t,
                s,
                choices,
                self.made_choices[i],
                "Choose one",
                move |choice| Message::ChoiceMade(i, choice),
            );
            widget::settings_row(t, s, words, list)
        });
        widget::settings_group(t, s, "Choices", rows)
    }

    /// `widget::font_picker` (style guide §8) in settings rows, over the fonts
    /// of this system: a family of the built-in themes, one that no system has,
    /// and a picker that never gets its list.
    fn font_picker_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let labels = ["Interface", "Missing", "Still loading"];
        let rows = labels.into_iter().enumerate().map(|(i, label)| {
            let words = SettingsRow {
                label: label.into(),
                ..SettingsRow::default()
            };
            let fonts = self.fonts.as_ref().filter(|_| i < 2);
            let picker = widget::font_picker(t, s, &self.picked_fonts[i], fonts, move |family| {
                Message::FontPicked(i, family)
            });
            widget::settings_row(t, s, words, picker)
        });
        widget::settings_group(t, s, "Fonts", rows)
    }

    /// `widget::thumbnail` (style guide §8): the loading and failed states, also
    /// in a box that is too small for words, the painted images, and one that
    /// can be pressed. A press takes it from loading to an image to failed. Under
    /// them is a large preview in a card as wide as the narrowest pane, which its
    /// frame and focus ring fill; a press on it steps the same thumbnail.
    fn thumbnail_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let captioned = |label: &'static str, thumbnail| {
            column![thumbnail, widget::text::label(t, s, label)]
                .spacing(t.sizes.gap_tight)
                .align_x(iced::Center)
                .into()
        };
        let show = |label, thumbnail: &Thumbnail, size: Size| {
            captioned(label, widget::thumbnail(t, s, thumbnail, size, None))
        };
        let small = Size::new(t.sizes.hit_target_bar, t.sizes.hit_target_bar);
        let (loading, failed) = (Thumbnail::Loading, Thumbnail::Failed);
        let mut specimens = vec![
            show("Loading", &loading, THUMBNAIL),
            show("Failed", &failed, THUMBNAIL),
            show("Loading", &loading, small),
            show("Failed", &failed, small),
        ];
        let paintings = PAINTINGS.iter().zip(&self.thumbnails);
        specimens.extend(paintings.map(|((label, ..), image)| show(label, image, THUMBNAIL)));
        let pressed = [&loading, &self.thumbnails[0], &failed][self.thumbnail_presses % 3];
        let press = Some(Message::ThumbnailPressed);
        specimens.push(captioned(
            "Press me",
            widget::thumbnail(t, s, pressed, THUMBNAIL, press),
        ));
        let size = large_preview(t);
        let press = Some(Message::ThumbnailPressed);
        let preview = widget::thumbnail(t, s, &self.preview, size, press);
        let pane = container(preview)
            .width(t.sizes.pane_min_width)
            .style(style::container::card(t, s));
        column![
            row(specimens).spacing(t.sizes.grid_tile_gap).wrap(),
            captioned("Large preview in the narrowest pane", pane.into()),
        ]
        .spacing(t.sizes.grid_tile_gap)
        .into()
    }

    /// `widget::split_view` (style guide §8): two file lists, each with its
    /// second row selected, with the cursor on it. The left pane has the
    /// keyboard focus until you press in the right one; the other pane is
    /// dimmed, its selected row is softer and its cursor does not show. Drag
    /// the divider.
    /// Every color in a row comes from the theme that `view` is given.
    fn split_view_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let split = widget::split_view(
            &self.theme,
            s,
            &self.split,
            self.split_focused,
            |t, _pane, files| {
                let g = t.ground(s);
                let rows = files.iter().enumerate().map(|(i, (glyph, name, size))| {
                    let selected = i == 1;
                    let (label, meta) = if selected {
                        (t.selected_text(), t.selected_text())
                    } else {
                        (g.text.primary, g.text.tertiary)
                    };
                    let file = button(widget::centered(
                        row![
                            icon(t, *glyph, t.sizes.icon_row, label.into_iced()),
                            text(*name).size(t.typography.role(TypeRole::Body).size),
                            Space::new().width(Fill),
                            text(*size)
                                .size(t.typography.role(TypeRole::Meta).size)
                                .color(meta.into_iced()),
                        ]
                        .spacing(t.sizes.pill_gap)
                        .align_y(iced::Center),
                    ))
                    .style(t.list_row(selected, selected))
                    .width(Fill)
                    .height(t.sizes.list_row)
                    .padding(PADDINGS.strip)
                    .on_press(Message::DemoPressed);
                    t.row_cursor_ring(selected, selected, file)
                });
                // The caption sets no color, so it shows the inherited one.
                let caption = container(text("Name").size(t.typography.role(TypeRole::Label).size))
                    .padding(PADDINGS.strip);
                column![caption]
                    .extend(rows)
                    .padding(t.sizes.gap_tight)
                    .spacing(t.sizes.gap_tight)
            },
            Message::PaneFocused,
            Message::SplitResized,
        );
        container(split).height(220).into()
    }

    /// `widget::panel` (style guide §8): a panel at each side of a window's
    /// content and one below it. Drag an edge to resize, close a panel with
    /// its button and bring it back with the button above.
    fn docked_panel_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let [start, end, bottom] = [0, 1, 2].map(|i| {
            let (dock, title, rows) = PANELS[i];
            if self.panel_closed[i] {
                // Keeps the places of its siblings.
                return Space::new().into();
            }
            let spec = PanelSpec {
                dock,
                title: title.into(),
                size: self.panel_sizes[i],
                close_focused: false,
                on_close: Some(Message::PanelClosed(dock)),
                keep_beside: match dock {
                    // The start panel is laid out first, so it keeps the end
                    // panel and its handle as well as the content.
                    Dock::Start if !self.panel_closed[1] => {
                        Some(self.panel_sizes[1] + t.sizes.split_handle + PANEL_CONTENT_MIN)
                    }
                    Dock::Start | Dock::End => Some(PANEL_CONTENT_MIN),
                    Dock::Bottom => None,
                },
            };
            let rows = rows.iter().map(|name| {
                container(text(*name).size(t.typography.role(TypeRole::Body).size))
                    .padding(PADDINGS.strip)
                    .into()
            });
            widget::panel(
                t,
                s,
                spec,
                move |size| Message::PanelResized(dock, size),
                scrollable(column(rows).width(Fill)).style(style::scrollable::rest(t, s)),
            )
        });
        let reopen = widget::pill_button(
            t,
            s,
            "Reopen panels",
            self.panel_closed
                .contains(&true)
                .then_some(Message::PanelsReopened),
            false,
        );
        let content = widget::empty_state(t, s, "Window content");
        let window = column![row![start, content, end], bottom];
        column![row![reopen], container(window).height(440)]
            .spacing(t.sizes.pill_gap)
            .into()
    }

    /// The bundled composite constructors from `widget`: the pill/icon
    /// buttons (tokens for height, padding, and centering pre-applied,
    /// including `pill_button_faded`, the `alpha`-scaled sibling that
    /// `pill_button` itself wraps at `alpha: 1.0`), the generic
    /// `segmented_row` (sharing the Kit section's selection state — same
    /// control, one constructor call), and the small envelopes
    /// (`section_label`, `quiet_row`, `separator`, `empty_state`,
    /// `empty_state_row`, `footer_strip`) — in the given chrome.
    fn composites_column(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;

        // `pill_button` = `button::emphasis` + `hit_target_bar` height +
        // `PADDINGS.pill_button` + the centering sandwich; `icon_button` is
        // its icon-bearing sibling, whose tint is the caller's job (an
        // `Svg`'s color can't follow the button's status), so the disabled
        // one passes the disabled role by hand.
        let buttons = row![
            widget::pill_button(t, s, "Save", Some(Message::DemoPressed), true),
            widget::pill_button(t, s, "Cancel", Some(Message::DemoPressed), false),
            widget::pill_button(t, s, "Disabled", None, false),
            widget::pill_button_faded(t, s, "Faded", Some(Message::DemoPressed), true, 0.5),
            widget::icon_button(
                t,
                s,
                Icon::Check,
                Some("Apply"),
                widget::role(t, s, Emphasis::Rest),
                Some(Message::DemoPressed),
            ),
            widget::icon_button(
                t,
                s,
                Icon::X,
                None,
                widget::role(t, s, Emphasis::Rest),
                Some(Message::DemoPressed),
            ),
            widget::icon_button(
                t,
                s,
                Icon::RefreshCw,
                None,
                widget::role(t, s, Emphasis::Disabled),
                None,
            ),
        ]
        .spacing(12)
        .align_y(iced::Center);

        // The generic `segmented_row`, driving the same state as the Kit
        // section's hand-assembled control — flipping one flips the other,
        // which is the point: same tokens, one constructor call, and the
        // assembled track totals exactly `hit_target_bar`.
        let segmented = widget::segmented_row(
            t,
            s,
            &[(0usize, "Files"), (1, "Folders"), (2, "All")],
            &self.segment_selected,
            Message::SegmentSelected,
        );

        // Its icon-only sibling, the list/grid view switcher —
        // `segmented_row_icons` computes each glyph's tint internally from
        // `is_selected` + surface (unlike `icon_button`, where tint is the
        // caller's job).
        let view_switcher = widget::segmented_row_icons(
            t,
            s,
            &[(0usize, Icon::List), (1, Icon::LayoutGrid)],
            &self.view_selected,
            Message::ViewSelected,
        );

        // `empty_state` centers in all the space it's given, so the specimen
        // hands it a bounded band.
        let empty = container(widget::empty_state(t, s, "This folder is empty"))
            .width(Fill)
            .height(90);
        // With a message that the app builds when it draws.
        let no_match = format!("Nothing matches “{}”", "tax");
        let no_match = container(widget::empty_state(t, s, no_match))
            .width(Fill)
            .height(90);

        // `empty_state_row`: the same tertiary-text treatment, laid out at a
        // fixed `sizes.list_row` height instead — for a layer-shell surface
        // that declares its height before layout and can't hand `empty_state`
        // a Fill×Fill box to center in.
        let empty_row = widget::empty_state_row(t, s, "No notifications");

        // `footer_strip`: the card band a window docks its
        // transient chrome into (a progress readout, an undo toast). The
        // card is the `surface.raised` of the ground `s` names, so its
        // content is built for `s` too.
        let footer = widget::footer_strip(
            t,
            s,
            row![
                widget::text::secondary(t, s, "Moving 3 items…"),
                Space::new().width(Fill),
                widget::pill_button(t, s, "Undo", Some(Message::DemoPressed), false),
            ]
            .spacing(12)
            .align_y(iced::Center),
        );
        // The strip grows with content that is taller than `ops_strip`.
        let tall = widget::footer_strip(
            t,
            s,
            column![
                widget::text::secondary(t, s, "Moving 3 items…"),
                widget::text::secondary(t, s, "Field notes.md to Documents"),
                widget::text::meta(t, s, "About 2 minutes left"),
            ],
        );

        column![
            buttons,
            row![segmented, view_switcher].spacing(12),
            widget::section_label(t, s, "PLACES"),
            widget::quiet_row(t, s, "Media — no player"),
            widget::separator(t, s),
            empty,
            no_match,
            empty_row,
            footer,
            tall,
            self.status_bar_specimen(s),
        ]
        .spacing(16)
        .width(Fill)
        .into()
    }

    /// `status_bar`: the ambient, always-present band (hairline top, no card
    /// raise), which shares `footer_strip`'s height and is replaced by it, not
    /// stacked. The first bar holds a neutral `capacity_meter`,
    /// `sizes.meter_width` wide, in its end slot. The second is narrow and has
    /// a long text, which ends in `…` while the end slot keeps its width.
    fn status_bar_specimen(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let reading = row![
            container(widget::capacity_meter(t, s, 0.62)).width(t.sizes.meter_width),
            widget::text::meta(t, s, "48 GB free"),
        ]
        .spacing(t.sizes.pill_gap)
        .align_y(iced::Center);
        let with_meter = widget::status_bar(
            t,
            s,
            "128 items, 3 selected (4.2 MB)",
            Element::from(reading),
        );
        let long = widget::status_bar(
            t,
            s,
            "1 item selected: Holiday photographs from the long weekend by the sea, \
             originals and edits.tar.zst (4.2 GB)",
            "48 GB free",
        );
        column![with_meter, container(long).width(420)]
            .spacing(16)
            .width(Fill)
            .into()
    }

    /// The five text roles from `widget::text` — pre-sized, pre-fonted,
    /// pre-colored constructors, one per named role — in the given chrome
    /// context.
    fn text_roles_column(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        column![
            widget::text::body(t, s, "Body — primary emphasis, regular UI face"),
            widget::text::secondary(t, s, "Secondary — the detail line under a title"),
            widget::text::label(t, s, "LABEL — MONO-MEDIUM, TERTIARY"),
            widget::text::hint(t, s, "Hint — interaction.accent_text, for inline guidance"),
            widget::text::error(
                t,
                s,
                "Error — status.danger; the wording carries the severity too"
            ),
        ]
        .spacing(8)
        .into()
    }

    /// The `widget::Emphasis` ladder as labeled dots: the four-way status
    /// mark role (`Live`/`Rest`/`Quiet`/`Disabled`) that picks the tint an
    /// icon constructor takes. The dot itself is `widget::dot`, handed an
    /// inline style painting `widget::role`'s color — the ladder is about
    /// the *colors*, so the specimen paints them directly.
    fn status_marks_row(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let caption = convert::ColorExt::into_iced(t.ground(s).text.tertiary);
        let radius = t.geometry.radius.control;

        let labeled = |emphasis: Emphasis, label: &'static str| {
            let color = widget::role(t, s, emphasis);
            column![
                widget::dot(t.sizes.dash_height, move |_: &iced::Theme| {
                    iced::widget::container::Style {
                        background: Some(iced::Background::Color(color)),
                        border: style::border_none(radius),
                        ..Default::default()
                    }
                }),
                text(label)
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(6)
            .align_x(iced::Center)
        };

        row![
            labeled(Emphasis::Live, "live"),
            labeled(Emphasis::Rest, "rest"),
            labeled(Emphasis::Quiet, "quiet"),
            labeled(Emphasis::Disabled, "disabled"),
        ]
        .spacing(22)
        .into()
    }

    /// The colors of the braid's strands (style guide §9, "The braid"), each
    /// as a plain stroke as long as one column and as wide as a strand. The
    /// wider focused stroke is the `beard` shape's. These are swatches, not a
    /// braid: the panel draws the shapes.
    fn braid_row(&self, s: Chrome) -> Element<'_, Message> {
        let t = &self.theme;
        let sizes = t.sizes;
        let caption = convert::ColorExt::into_iced(t.ground(s).text.secondary);

        let strokes = [
            (
                DashState::Focused,
                sizes.braid_column_focused,
                sizes.braid_strand,
                "focused",
            ),
            (
                DashState::Focused,
                sizes.braid_column_focused,
                sizes.braid_strand_focused,
                "focused, beard",
            ),
            (
                DashState::Rest,
                sizes.braid_column,
                sizes.braid_strand,
                "other",
            ),
            (
                DashState::Stub,
                sizes.braid_column,
                sizes.braid_strand,
                "past the limit",
            ),
        ];
        let specimens = strokes.map(|(state, length, width, name)| {
            let color = style::braid::strand(t, s, state);
            let stroke = container(Space::new()).width(length).height(width).style(
                move |_: &iced::Theme| iced::widget::container::Style {
                    background: Some(iced::Background::Color(color)),
                    ..Default::default()
                },
            );
            column![
                container(stroke)
                    .height(sizes.braid_height)
                    .align_y(iced::Center),
                text(format!("{name} · {length} by {width}"))
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(6)
            .align_x(iced::Center)
            .into()
        });
        row(specimens).spacing(22).wrap().into()
    }

    /// The Midgard marks (style guide §9): each in the bar at the theme's icon
    /// line and, beside it, as the mark in the bar is now drawn, larger and
    /// with the heavy line. Then the boot and lock screen sizes. The mode
    /// picker shows them in the other mode.
    fn marks_row<'a>(&'a self, s: Chrome) -> Element<'a, Message> {
        let t = &self.theme;
        let tint = widget::role(t, s, Emphasis::Rest);
        let caption = convert::ColorExt::into_iced(t.ground(s).text.secondary);

        const MARKS: [(Icon, &str); 6] = [
            (Icon::MarkMannaz, "Woven Mannaz (default)"),
            (Icon::MarkMannazPlain, "Plain Mannaz"),
            (Icon::MarkLoops, "Loops"),
            (Icon::MarkTriquetra, "Triquetra"),
            (Icon::MarkHorns, "Horns"),
            (Icon::MarkNotch, "Notch"),
        ];
        let specimens = MARKS.map(|(kind, name)| {
            column![
                row![
                    icon(t, kind, t.sizes.icon_bar, tint),
                    icon::heavy_mark(t, kind, t.sizes.icon_bar_mark, tint),
                    icon(t, kind, 46.0, tint),
                    icon(t, kind, 112.0, tint),
                ]
                .spacing(16)
                .align_y(iced::Center),
                text(name)
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(8)
            .into()
        });
        row(specimens).spacing(32).wrap().into()
    }

    /// The shared icon module: a sampling of `Icon` variants at the three
    /// in-context icon sizes, then the leveled glyph ladders — the pure
    /// state → glyph functions a bar readout and its popover both call, so
    /// they can never drift onto different mappings.
    fn icons_column<'a>(&'a self, s: Chrome) -> Element<'a, Message> {
        let t = &self.theme;
        let tint = widget::role(t, s, Emphasis::Rest);
        let caption = convert::ColorExt::into_iced(t.ground(s).text.tertiary);
        let label_size = t.typography.role(TypeRole::Label).size;

        // A caption column wide enough for the longest label, so the glyph
        // rows line up into columns.
        let captioned = |label: String, glyphs: Vec<Element<'a, Message>>| {
            row![
                container(text(label).size(label_size).color(caption)).width(150),
                row(glyphs).spacing(t.sizes.pill_gap).align_y(iced::Center),
            ]
            .spacing(12)
            .align_y(iced::Center)
        };

        const SAMPLE: [Icon; 8] = [
            Icon::House,
            Icon::Folder,
            Icon::FileText,
            Icon::Music,
            Icon::Wifi,
            Icon::BatteryFull,
            Icon::Play,
            Icon::Check,
        ];
        let strip = |name: &str, size: f32| {
            let glyphs = SAMPLE
                .iter()
                .map(|kind| icon(t, *kind, size, tint).into())
                .collect();
            captioned(format!("{name} · {size:.0}px"), glyphs)
        };
        let ladder = |name: &'static str, kinds: Vec<Icon>| {
            let glyphs = kinds
                .into_iter()
                .map(|kind| icon(t, kind, t.sizes.icon_menu, tint).into())
                .collect();
            captioned(name.to_owned(), glyphs)
        };

        // The saola-files parity-backlog glyphs, wrapped into rows of 14 so
        // they fit the page, at the two sizes menu rows and list rows use.
        const BACKLOG: [Icon; 42] = [
            Icon::Plus,
            Icon::Minus,
            Icon::Columns2,
            Icon::LayoutList,
            Icon::ZoomIn,
            Icon::ZoomOut,
            Icon::AppWindow,
            Icon::Funnel,
            Icon::Search,
            Icon::TextSearch,
            Icon::ListChecks,
            Icon::ArrowLeftRight,
            Icon::Regex,
            Icon::ListTodo,
            Icon::CopyPlus,
            Icon::LayoutTemplate,
            Icon::Hash,
            Icon::ClipboardCopy,
            Icon::Zap,
            Icon::ArchiveRestore,
            Icon::BookmarkPlus,
            Icon::BookmarkMinus,
            Icon::ArrowDown,
            Icon::Eject,
            Icon::LockOpen,
            Icon::History,
            Icon::Star,
            Icon::StarOff,
            Icon::Tag,
            Icon::Tags,
            Icon::Move,
            Icon::PanelRight,
            Icon::FolderTree,
            Icon::ChevronDown,
            Icon::PackageOpen,
            Icon::Package,
            Icon::SquareTerminal,
            Icon::Settings,
            Icon::Keyboard,
            Icon::Network,
            Icon::Smartphone,
            Icon::Shield,
        ];
        let backlog = |name: &str, size: f32| {
            let rows = BACKLOG.chunks(14).enumerate().map(|(i, chunk)| {
                let glyphs = chunk
                    .iter()
                    .map(|kind| icon(t, *kind, size, tint).into())
                    .collect();
                let label = if i == 0 {
                    format!("{name} · {size:.0}px")
                } else {
                    String::new()
                };
                captioned(label, glyphs).into()
            });
            column(rows).spacing(6)
        };

        column![
            strip("icon_bar", t.sizes.icon_bar),
            strip("icon_row", t.sizes.icon_row),
            strip("icon_menu", t.sizes.icon_menu),
            backlog("backlog icon_row", t.sizes.icon_row),
            backlog("backlog icon_menu", t.sizes.icon_menu),
            // Each ladder climbs its levels left to right, ending on the
            // state that overrides the level (charging, mute, offline-first
            // for Wi-Fi).
            ladder(
                "battery 5 → 90, charging",
                vec![
                    icon::battery_icon(5.0, false),
                    icon::battery_icon(20.0, false),
                    icon::battery_icon(50.0, false),
                    icon::battery_icon(90.0, false),
                    icon::battery_icon(50.0, true),
                ],
            ),
            ladder(
                "wi-fi off, 10 → 90",
                vec![
                    icon::wifi_icon(false, None),
                    icon::wifi_icon(true, Some(10)),
                    icon::wifi_icon(true, Some(30)),
                    icon::wifi_icon(true, Some(60)),
                    icon::wifi_icon(true, Some(90)),
                ],
            ),
            ladder(
                "volume 0 → 80, muted",
                vec![
                    icon::volume_icon(0, false),
                    icon::volume_icon(30, false),
                    icon::volume_icon(80, false),
                    icon::volume_icon(50, true),
                ],
            ),
            ladder(
                "brightness 10 → 90",
                vec![
                    icon::brightness_icon(10),
                    icon::brightness_icon(50),
                    icon::brightness_icon(90),
                ],
            ),
        ]
        .spacing(10)
        .into()
    }

    /// Every shell `ScrimKind` as a small labeled tile, drawn on a window
    /// card that stands in for the wallpaper the scrim dims. The tiles only
    /// stand out where the card differs in tone from `scrim.tint`, as in
    /// Classic's light mode. `lock_rest` paints its three-stop gradient
    /// (Index gives all three stops one alpha), the reason the specimen is a
    /// *styled container* rather than the Colors page's flat token swatches.
    fn scrims_column(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let label_color = convert::ColorExt::into_iced(t.window.text.secondary);
        let label_size = t.typography.role(TypeRole::Label).size;

        let kinds: [(&'static str, ScrimKind); 10] = [
            ("boot", ScrimKind::Boot),
            ("shutdown", ScrimKind::Shutdown),
            ("lock_awake", ScrimKind::LockAwake),
            ("lock_rest ▒", ScrimKind::LockRest),
            ("launcher", ScrimKind::Launcher),
            ("overview", ScrimKind::Overview),
            ("capture", ScrimKind::Capture),
            ("modal", ScrimKind::Modal),
            ("translucent_panel", ScrimKind::TranslucentPanel),
            ("canvas", ScrimKind::Canvas),
        ];
        let tiles: Vec<Element<'_, Message>> = kinds
            .into_iter()
            .map(|(name, kind)| {
                column![
                    widget::swatch(108.0, 48.0, style::container::scrim(t, Chrome::Shell, kind)),
                    text(name).size(label_size).color(label_color),
                ]
                .spacing(t.sizes.gap_tight)
                .width(108)
                .into()
            })
            .collect();

        // `row!` doesn't wrap, so the ten tiles are chunked by hand into
        // rows of five (the Colors page's `swatch_grid` idiom; `Element`
        // isn't `Clone`, so the Vec is consumed with `into_iter`).
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        let mut current: Vec<Element<'_, Message>> = Vec::new();
        for tile in tiles {
            current.push(tile);
            if current.len() == 5 {
                rows.push(row(std::mem::take(&mut current)).spacing(12).into());
            }
        }
        if !current.is_empty() {
            rows.push(row(current).spacing(12).into());
        }

        container(column(rows).spacing(12))
            .style(style::container::window(t, Chrome::Window))
            .padding(20)
            .into()
    }

    /// The §6 ping-pong marquee at three fixed elapsed times — the gallery
    /// is a static catalog with no animation clock, so like the semaphore's
    /// breath this is a filmstrip of one run (dwell 2000 ms, then a
    /// 24 px/s sweep: 0 ms parks at the head, the later frames sit
    /// mid-sweep).
    fn marquee_column(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let caption = convert::ColorExt::into_iced(t.shell.text.tertiary);
        const TITLE: &str = "Nala Sinephro — Space 1.8 · 01 Space 1 (Continuum Mix, 2021 Remaster)";

        let frame = |label: &'static str, ms: u64| {
            column![
                marquee(
                    t,
                    TITLE,
                    Duration::from_millis(ms),
                    24,
                    t.typography.role(TypeRole::Bar).size,
                    convert::ColorExt::into_iced(t.shell.text.secondary),
                ),
                text(label)
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight)
        };

        column![
            frame("0 ms — dwelling at the head", 0),
            frame("3000 ms — 1 s into the sweep", 3000),
            frame("6000 ms — 4 s into the sweep", 6000),
            text(format!(
                "marquee_dwell {} ms · marquee_speed {} px/s — translation only, no fade",
                BEHAVIOUR.marquee_dwell, BEHAVIOUR.marquee_speed
            ))
            .size(t.typography.role(TypeRole::Label).size)
            .color(caption),
        ]
        .spacing(10)
        .into()
    }

    /// The §7 "Launcher (grid)" cell composite: `button::app_tile` at the
    /// `launcher_tile*` geometry, holding an icon square
    /// (`launcher_tile_icon`) over a label band (`launcher_tile_label`).
    /// The gallery bundles no app icons, so every cell shows the
    /// missing-icon fallback — `container::icon_placeholder` with
    /// `Icon::LayoutGrid` — at rest, selected, focused and both.
    fn launcher_grid_row(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let caption = convert::ColorExt::into_iced(t.shell.text.tertiary);

        let cell = |label: &'static str, selected: bool, focused: bool| {
            // Text on a selection takes `on_selection`, and so does the glyph.
            let glyph_tint = convert::ColorExt::into_iced(if selected {
                t.shell.interaction.on_selection
            } else {
                t.shell.text.primary
            });
            let placeholder = container(icon(t, Icon::LayoutGrid, t.sizes.icon_menu, glyph_tint))
                .width(t.sizes.launcher_tile_icon)
                .height(t.sizes.launcher_tile_icon)
                .align_x(iced::Center)
                .align_y(iced::Center)
                .style(style::container::icon_placeholder(t, Chrome::Shell));
            let name = container(text(label).size(t.typography.role(TypeRole::Label).size))
                .height(t.sizes.launcher_tile_label)
                .align_y(iced::Center);
            let tile = button(column![placeholder, name].align_x(iced::Center).width(Fill))
                .style(style::button::app_tile(t, Chrome::Shell, selected, focused))
                .width(t.sizes.launcher_tile)
                .height(t.sizes.launcher_tile)
                .padding(0)
                .on_press(Message::DemoPressed);
            widget::tile_cursor_ring(t, Chrome::Shell, selected, focused, tile)
        };

        row![
            row![
                cell("Files", false, false),
                cell("Terminal", true, false),
                cell("Settings", false, true),
                cell("Monitor", true, true),
            ]
            .spacing(t.sizes.launcher_tile_gap),
            column![
                text(format!(
                    "launcher_tile · {:.0}px, gap {:.0}px",
                    t.sizes.launcher_tile, t.sizes.launcher_tile_gap
                ))
                .size(t.typography.role(TypeRole::Label).size)
                .color(caption),
                text(format!(
                    "icon {:.0}px + label {:.0}px",
                    t.sizes.launcher_tile_icon, t.sizes.launcher_tile_label
                ))
                .size(t.typography.role(TypeRole::Label).size)
                .color(caption),
                text("icon_placeholder + Icon::LayoutGrid — no app icon")
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight),
        ]
        .spacing(16)
        .align_y(iced::Center)
        .into()
    }

    /// The avatar composite, initials arm and placeholder arm — the
    /// gallery bundles no photo asset, and the initials disc is the part
    /// the design system owns end to end (`initials_from` +
    /// `container::disc` + the `avatar_initials`/`avatar_lock` tokens). The
    /// placeholder is `Icon::UserRound` in the same disc, used where the
    /// greeter's "Not listed?" tile stands in for an account.
    fn avatar_row(&self) -> Element<'_, Message> {
        let t = &self.theme;
        let caption = convert::ColorExt::into_iced(t.shell.text.tertiary);
        let initials = avatar::Avatar::Initials(avatar::initials_from("Jordan Dunn"));

        row![
            avatar::view(t, Chrome::Shell, &initials, t.sizes.avatar_lock),
            column![
                text(format!("avatar_lock · {:.0}px", t.sizes.avatar_lock))
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
                text("initials_from(\"Jordan Dunn\") → \"JD\"")
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight),
            avatar::placeholder(t, Chrome::Shell, t.sizes.avatar_lock),
            column![
                text(format!("avatar_glyph · {:.0}px", t.sizes.avatar_glyph))
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
                text("Icon::UserRound — the greeter's \"Not listed?\" tile")
                    .size(t.typography.role(TypeRole::Label).size)
                    .color(caption),
            ]
            .spacing(t.sizes.gap_tight),
        ]
        .spacing(16)
        .align_y(iced::Center)
        .into()
    }

    /// The canvas-side token bridge: a small fixed scene painted by
    /// `SelectionChrome` (capture scrim bands around a hole, the dashed
    /// `interaction.active` edge, the eight handles). The window ground's
    /// `surface.base` stands in for the content being captured; where it
    /// matches `scrim.tint`, the dimmed bands look like the hole.
    fn selection_chrome_pane(&self) -> Element<'_, Message> {
        let t = &self.theme;
        canvas(SelectionDemo {
            chrome: SelectionChrome::new(t, Chrome::Shell, ScrimKind::Capture),
            content: convert::ColorExt::into_iced(t.window.surface.base),
        })
        .width(320)
        .height(180)
        .into()
    }
}

/// The Selection chrome section's `canvas::Program`: a static scene — no
/// state, no interaction — that exercises the three `SelectionChrome`
/// drawing operations on a fixed hole.
struct SelectionDemo {
    chrome: SelectionChrome,
    /// The stand-in "content" fill behind the scrim (the window ground's `surface.base`).
    content: iced::Color,
}

impl<Message> canvas::Program<Message> for SelectionDemo {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        // Frame coordinates are local, so the drawable area is the bounds'
        // size at the origin — not `bounds` itself, which is in window
        // space.
        let outer = Rectangle::with_size(bounds.size());
        let hole = Rectangle::new(
            Point::new(outer.width * 0.3, outer.height * 0.28),
            Size::new(outer.width * 0.4, outer.height * 0.44),
        );

        frame.fill_rectangle(Point::ORIGIN, outer.size(), self.content);
        self.chrome.fill_scrim_around(&mut frame, outer, hole);
        self.chrome.stroke_dashed_edge(&mut frame, hole);
        self.chrome.fill_handles(&mut frame, hole);

        vec![frame.into_geometry()]
    }
}

/// A home directory that no machine needs to have.
const GALLERY_HOME: &str = "/home/kari";

/// The places of the specimens, built from text, not from the files of this
/// machine.
fn gallery_places() -> Vec<Place> {
    let user_dirs = b"XDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\n\
        XDG_DOCUMENTS_DIR=\"$HOME/Documents\"\n\
        XDG_MUSIC_DIR=\"$HOME/Music\"\n\
        XDG_PICTURES_DIR=\"$HOME/Pictures\"\n";
    let bookmarks = b"file:///home/kari/Developer\n\
        file:///srv/photos Photos from the summer in the mountains\n";
    widget::places(Path::new(GALLERY_HOME), user_dirs, bookmarks)
}

/// The directory of the list and grid specimens: a few names of each kind, and
/// many files.
fn gallery_files() -> Directory {
    use std::os::unix::ffi::OsStringExt as _;

    let directories = ["Documents", "Music", "Pictures"];
    let directories = directories.map(|name| DirectoryEntry::new(name, EntryKind::Directory));
    let pictures = PAINTINGS.map(|(name, ..)| DirectoryEntry::new(name, EntryKind::File));
    let not_utf_8 = std::ffi::OsString::from_vec(b"caf\xe9.txt".to_vec());
    let odd = [
        "A film with a name that is far too long for its row and for its tile.mkv".into(),
        "two\nlines.txt".into(),
        // It must not read as `exe.png`.
        "\u{202e}gnp.exe".into(),
        "מסמך חשוב.pdf".into(),
        "日本語のとても長いファイル名のドキュメント.pdf".into(),
        not_utf_8,
    ];
    let odd = odd.map(|name| DirectoryEntry::new(name, EntryKind::File));
    let mut link = DirectoryEntry::new("Link to Music", EntryKind::Directory);
    link.is_symlink = true;
    let numbered =
        (1..100_000 - 14).map(|i| DirectoryEntry::new(format!("track {i}.flac"), EntryKind::File));
    let entries = (directories.into_iter().chain(pictures).chain(odd))
        .chain([link])
        .chain(numbered);
    let mut files = Directory::new(SelectionMode::Multiple);
    files.set_entries(entries.zip(1u64..).map(|(mut entry, i)| {
        entry.size = i * i * 997;
        let age = Duration::from_secs(1_786_354_860 - i * 7919);
        entry.modified = Some(std::time::UNIX_EPOCH + age);
        entry
    }));
    files
}

/// Directories with nothing to show.
static NOTICES: std::sync::LazyLock<[Directory; 3]> = std::sync::LazyLock::new(|| {
    let mut notices = [(); 3].map(|()| Directory::new(SelectionMode::Single));
    notices[1].set_entries([]);
    notices[2].set_error("You don't have permission to open this folder");
    notices
});

#[cfg(test)]
mod tests {
    /// At start, iced reads the system color scheme over zbus.
    /// The `live` feature puts zbus on Tokio for the whole build, so iced must
    /// run on Tokio too, or the gallery panics with "there is no reactor
    /// running". The executor's type shows which one this build has, with no
    /// display and no session bus.
    #[test]
    fn iced_runs_on_tokio_because_zbus_does() {
        let executor = std::any::type_name::<iced::executor::Default>();
        assert!(
            executor.starts_with("tokio::"),
            "iced's executor is `{executor}`: the gallery's iced needs the `tokio` feature"
        );
    }
}
