//! SVG icon infrastructure: Lucide icons drawn at the theme's
//! `stroke.icon`, embedded at compile time and tinted at *view* time from
//! theme colors.
//!
//! This module is the shared home of what used to be two hand-synced copies
//! (saola-panel's `src/icons.rs` and saola-files' copy of it, with a third
//! mandated for saola-capture): one `Icon` enum over one bundled asset set,
//! one [`icon`] constructor, and the leveled glyph ladders
//! ([`battery_icon`], [`wifi_icon`], [`volume_icon`], [`brightness_icon`])
//! that keep a bar readout and its popover showing the same glyph for the
//! same state.
//!
//! The style guide (§8 "Icons") asks for [Lucide](https://lucide.dev)
//! icons, drawn at the theme's `stroke.icon` — never a size- or
//! state-dependent stroke. The width is in the units of the icon's 24 by 24
//! view box, as Lucide's own `stroke-width` is, so it scales with the icon:
//! 1.5 is 1.5 px at 24 px and 1 px at 16 px. Each asset is authored at
//! 2.75, Classic's value, and [`icon`] draws a copy at the theme's width.
//! Solid icons and solid parts do not take the theme's width and stay as
//! they are. Size and color always come from the theme too.
//!
//! The one exception to the theme's width is the mark in the bar:
//! [`heavy_mark`] draws it with `sizes.mark_stroke`, the same in every theme.
//!
//! Teaching note (`include_bytes!` and static handles): `include_bytes!`
//! runs at *compile* time — it reads the file at the given path (relative
//! to this source file) and embeds its bytes directly into the compiled
//! binary as a `&'static [u8]`. There is no filesystem access whatsoever at
//! runtime, and a missing or renamed asset is a compile error, not something
//! that can fail while a consumer is running. Each `Icon` variant maps to
//! exactly one embedded byte string. An [`iced::widget::svg::Handle`]
//! wraps those bytes, or the copy at the theme's stroke width, and the
//! renderer parses and rasterizes it lazily, the first time it's actually
//! drawn. `HandleCache` keeps the handles, so drawing an icon again neither
//! copies nor hashes its SVG.
//!
//! Teaching note (tinting mechanics — where the color actually comes from):
//! every asset's own `stroke="currentColor"` is cosmetic and never what
//! appears on screen. `iced::widget::svg::Style { color }` (set by
//! [`icon`]'s `.style()` closure below) is read by the `iced_tiny_skia`
//! renderer's vector cache, which — when a `color` is present — rewrites
//! *every non-transparent pixel* of the rasterized icon to that color,
//! ignoring whatever the source SVG drew (see
//! `iced_tiny_skia::vector::Cache::draw`, the `if let Some([r, g, b, _]) =
//! key.color` branch, for the exact mechanism). That recolor is also part of
//! the rasterization cache key (`RasterKey { id, color, size }`), so drawing
//! the same icon in two different tints (e.g. `text.primary` at rest vs.
//! `interaction.active` live) rasterizes and caches each tint independently rather than fighting
//! over one cached bitmap. Concretely: call sites never set a color inside
//! an SVG file — they always pass a `theme.ground(chrome)....` role (such
//! as `text.primary` or `interaction.active`), converted with
//! [`crate::convert::ColorExt::into_iced`], as this module's `color`
//! argument.
//!
//! The filter replaces red, green and blue only, so it cannot carry the
//! color's alpha. [`icon`] passes the alpha to [`Svg::opacity`] instead and
//! gives the filter an opaque color, so a see-through role (such as
//! `text.disabled` in Classic) draws that much weaker. To fade an icon, put
//! the fade into `color` ([`crate::convert::ColorExt::with_opacity`]):
//! calling `.opacity(..)` on the returned [`Svg`] replaces the color's alpha
//! instead of adding to it.
//!
//! What's bundled: the union of the generic Lucide glyphs the panel and the
//! file manager grew independently, the greeter's power cluster and
//! no-avatar glyphs, the file manager's parity-backlog set (tabs, split and
//! view toggles, zoom, search and filter, selection, bookmarks, stars and
//! tags, devices, archives, preferences), plus the Midgard marks (style
//! guide §9 — the mark is design-system property, so its assets live here).
//! App-specific brand icons (the panel's `anthropic`/`claude-code` pair)
//! stay in the app that reports on that product — an app that needs a brand
//! glyph keeps a tiny local icons module for it and uses this one for
//! everything generic.
//!
//! One design rule worth restating for the `File*` family: **mimetype
//! differentiation is glyph *shape* only, never hue** (style guide §8). A
//! directory row tints `FileImage` with the same theme role a plain `File`
//! glyph gets — never a per-mimetype color.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::svg::{Handle, Style};
use iced::widget::{svg, Svg};
use iced::Color;

use crate::Theme;

/// One embedded icon asset. Each variant is one 24×24 Lucide SVG (or, for
/// the `Mark*` variants, a Midgard mark from style guide §9) living
/// under `assets/icons/`.
///
/// Adding an icon: drop the `.svg` file in `assets/icons/` with
/// `stroke-width="2.75"` on its root element, give any solid part
/// `stroke="none"` (or its own stroke width), add a variant here, add its `bytes()`
/// arm, and add it to `tests::ALL` so the asset tests cover it automatically.
/// (A deliberately solid asset — rare; see [`Icon::Play`] — also goes in
/// `tests::SOLID`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    // ── Volume ladder ────────────────────────────────────────────────────
    Volume2,
    Volume1,
    /// The wave-less speaker — the bottom rung of the volume ladder (audible
    /// but effectively silent), below `Volume1`'s single wave.
    Volume,
    VolumeX,

    // ── Media transport ──────────────────────────────────────────────────
    /// Solid-filled, per style guide §8: "No filled icons except
    /// play, next, record and stop." The one bundled asset with
    /// no stroke at all — see `tests::SOLID`.
    Play,
    Pause,
    SkipBack,
    /// "Next". Its Lucide glyph is a filled triangle *plus* a genuinely
    /// unfillable straight-line bar — that bar is a real stroke at the
    /// theme's width, while the triangle is solid and never changes.
    SkipForward,

    // ── Wi-Fi strength ladder ────────────────────────────────────────────
    /// Full-strength Wi-Fi (all arcs) — the top of the strength ladder;
    /// `WifiHigh`/`WifiLow`/`WifiZero` are the rungs below it, `WifiOff`
    /// the disconnected state.
    Wifi,
    WifiHigh,
    WifiLow,
    WifiZero,
    WifiOff,

    // ── Battery charge ladder ────────────────────────────────────────────
    /// The empty battery outline — the bottom of the charge ladder;
    /// `BatteryLow`/`BatteryMedium`/`BatteryFull` add fill bars,
    /// `BatteryCharging` is the bolt shown while on AC.
    Battery,
    BatteryLow,
    BatteryMedium,
    BatteryFull,
    BatteryCharging,

    // ── Brightness ladder ────────────────────────────────────────────────
    /// The brightness ladder: `SunDim` → `SunMedium` → `Sun`, dimmest to
    /// brightest.
    Sun,
    SunMedium,
    SunDim,

    // ── Bluetooth states ─────────────────────────────────────────────────
    /// Bluetooth states: the bare rune (powered, idle), `Connected` (a
    /// device is attached), `Off` (adapter soft-off).
    Bluetooth,
    BluetoothConnected,
    BluetoothOff,

    // ── The Midgard marks (style guide §9) ─────────────────────────────────
    /// A Midgard mark: two splaying strokes ("horns"), style guide §9. The
    /// marks are design-system property, so their assets live here rather
    /// than in any one app.
    MarkHorns,
    /// A Midgard mark: a broken ring with a dot at the break, style
    /// guide §9. Its dot is a small *filled* circle inside an otherwise
    /// stroked asset — see the asset-invariant tests for how that's covered.
    MarkNotch,
    /// The default Midgard mark: a woven Mannaz, the M rune, whose name means
    /// "human", with one diagonal passing under the other.
    MarkMannaz,
    /// Mannaz without the gap, for where the woven one's gap would close up.
    MarkMannazPlain,
    /// A Midgard mark: two linked loops, one upright and one flat.
    MarkLoops,
    /// A Midgard mark: a three-cornered knot, better at larger sizes.
    MarkTriquetra,

    // ── Places (sidebars) ────────────────────────────────────────────────
    House,
    Download,
    Image,
    /// A picture that cannot be shown.
    ImageOff,
    Music,
    Film,
    HardDrive,
    Usb,
    Trash2,
    Bookmark,
    Monitor,
    /// A saved remote server entry in a places sidebar.
    Server,
    /// "Connect" for a saved server entry.
    PlugZap,

    // ── File-kind glyphs — shape carries mimetype, never hue ────────────
    Folder,
    FolderOpen,
    /// The generic file glyph.
    File,
    FileText,
    FileImage,
    FileAudio,
    FileVideo,
    FileCode,
    FileArchive,
    /// A `.desktop`/config-shaped file.
    FileCog,
    /// Unrecognized mimetype fallback, distinct from the generic
    /// [`File`][Icon::File].
    FileQuestion,
    /// The symlink emblem.
    Link,
    /// A permission-denied/inaccessible entry.
    Lock,

    // ── Navigation chrome ────────────────────────────────────────────────
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    /// Breadcrumb segment separator.
    ChevronRight,
    List,
    LayoutGrid,
    Eye,
    EyeOff,
    /// Ascending name/date/size sort indicator.
    ArrowDownAZ,
    /// Descending name/date/size sort indicator.
    ArrowUpAZ,
    /// The overflow-menu trigger.
    Ellipsis,
    /// The window close pill.
    X,
    /// Rename.
    Pencil,
    /// Manual refresh.
    RefreshCw,

    // ── Clipboard/file actions ──────────────────────────────────────────
    Copy,
    /// Cut.
    Scissors,
    ClipboardPaste,
    FolderPlus,
    FilePlus,
    /// Undo.
    RotateCcw,
    /// "Open in terminal".
    Terminal,
    /// Properties/details.
    Info,
    /// A warning, such as in a [`banner`](crate::widget::banner).
    TriangleAlert,
    /// Something failed. Its eight corners tell it from [`Icon::Info`] and
    /// [`Icon::TriangleAlert`] without color.
    OctagonAlert,
    /// "Open with…" / open in an external app.
    ExternalLink,
    /// A completed/selected affordance (e.g. the active entry in a popover).
    Check,
    /// A network/remote-scheme location.
    Globe,

    // ── Session / power cluster ─────────────────────────────────────────
    /// Shut down.
    Power,
    /// Reboot. Clockwise on purpose: `RotateCcw` is the undo glyph, and a
    /// reboot is a fresh start, not a step back.
    RotateCw,
    /// Suspend.
    Moon,
    /// A person with no avatar — the greeter's "Not listed?" tile, and any
    /// user row that has no picture to show.
    UserRound,

    // ── saola-files parity backlog (theme request #21) ──────────────────
    Plus,
    /// The line of [`Icon::Plus`] alone, for one step less beside it.
    Minus,
    Columns2,
    LayoutList,
    ZoomIn,
    ZoomOut,
    AppWindow,
    Funnel,
    Search,
    TextSearch,
    ListChecks,
    ArrowLeftRight,
    Regex,
    ListTodo,
    CopyPlus,
    LayoutTemplate,
    Hash,
    ClipboardCopy,
    Zap,
    ArchiveRestore,
    BookmarkPlus,
    BookmarkMinus,
    ArrowDown,
    /// Asset from lucide-static 1.76.0; the glyph is absent from 1.30.0, which
    /// the other assets use.
    Eject,
    LockOpen,
    History,
    Star,
    StarOff,
    /// Keeps upstream's small filled dot sub-element.
    Tag,
    /// Keeps upstream's small filled dot sub-element.
    Tags,
    Move,
    PanelRight,
    FolderTree,
    ChevronDown,
    PackageOpen,
    Package,
    SquareTerminal,
    Settings,
    Keyboard,
    Network,
    Smartphone,
    Shield,
}

impl Icon {
    /// The embedded SVG source bytes for this icon. `include_bytes!` reads
    /// the file at compile time (path relative to *this* source file) —
    /// see the module doc comment for why that means no runtime I/O at all.
    fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Volume2 => include_bytes!("../assets/icons/volume-2.svg"),
            Icon::Volume1 => include_bytes!("../assets/icons/volume-1.svg"),
            Icon::Volume => include_bytes!("../assets/icons/volume.svg"),
            Icon::VolumeX => include_bytes!("../assets/icons/volume-x.svg"),
            Icon::Play => include_bytes!("../assets/icons/play.svg"),
            Icon::Pause => include_bytes!("../assets/icons/pause.svg"),
            Icon::SkipBack => include_bytes!("../assets/icons/skip-back.svg"),
            Icon::SkipForward => include_bytes!("../assets/icons/skip-forward.svg"),
            Icon::Wifi => include_bytes!("../assets/icons/wifi.svg"),
            Icon::WifiHigh => include_bytes!("../assets/icons/wifi-high.svg"),
            Icon::WifiLow => include_bytes!("../assets/icons/wifi-low.svg"),
            Icon::WifiZero => include_bytes!("../assets/icons/wifi-zero.svg"),
            Icon::WifiOff => include_bytes!("../assets/icons/wifi-off.svg"),
            Icon::Battery => include_bytes!("../assets/icons/battery.svg"),
            Icon::BatteryLow => include_bytes!("../assets/icons/battery-low.svg"),
            Icon::BatteryMedium => include_bytes!("../assets/icons/battery-medium.svg"),
            Icon::BatteryFull => include_bytes!("../assets/icons/battery-full.svg"),
            Icon::BatteryCharging => include_bytes!("../assets/icons/battery-charging.svg"),
            Icon::Sun => include_bytes!("../assets/icons/sun.svg"),
            Icon::SunMedium => include_bytes!("../assets/icons/sun-medium.svg"),
            Icon::SunDim => include_bytes!("../assets/icons/sun-dim.svg"),
            Icon::Bluetooth => include_bytes!("../assets/icons/bluetooth.svg"),
            Icon::BluetoothConnected => include_bytes!("../assets/icons/bluetooth-connected.svg"),
            Icon::BluetoothOff => include_bytes!("../assets/icons/bluetooth-off.svg"),
            Icon::MarkHorns => include_bytes!("../assets/icons/mark-horns.svg"),
            Icon::MarkNotch => include_bytes!("../assets/icons/mark-notch.svg"),
            Icon::MarkMannaz => include_bytes!("../assets/icons/mark-mannaz.svg"),
            Icon::MarkMannazPlain => include_bytes!("../assets/icons/mark-mannaz-plain.svg"),
            Icon::MarkLoops => include_bytes!("../assets/icons/mark-loops.svg"),
            Icon::MarkTriquetra => include_bytes!("../assets/icons/mark-triquetra.svg"),
            Icon::House => include_bytes!("../assets/icons/house.svg"),
            Icon::Download => include_bytes!("../assets/icons/download.svg"),
            Icon::Image => include_bytes!("../assets/icons/image.svg"),
            Icon::ImageOff => include_bytes!("../assets/icons/image-off.svg"),
            Icon::Music => include_bytes!("../assets/icons/music.svg"),
            Icon::Film => include_bytes!("../assets/icons/film.svg"),
            Icon::HardDrive => include_bytes!("../assets/icons/hard-drive.svg"),
            Icon::Usb => include_bytes!("../assets/icons/usb.svg"),
            Icon::Trash2 => include_bytes!("../assets/icons/trash-2.svg"),
            Icon::Bookmark => include_bytes!("../assets/icons/bookmark.svg"),
            Icon::Monitor => include_bytes!("../assets/icons/monitor.svg"),
            Icon::Server => include_bytes!("../assets/icons/server.svg"),
            Icon::PlugZap => include_bytes!("../assets/icons/plug-zap.svg"),
            Icon::Folder => include_bytes!("../assets/icons/folder.svg"),
            Icon::FolderOpen => include_bytes!("../assets/icons/folder-open.svg"),
            Icon::File => include_bytes!("../assets/icons/file.svg"),
            Icon::FileText => include_bytes!("../assets/icons/file-text.svg"),
            Icon::FileImage => include_bytes!("../assets/icons/file-image.svg"),
            Icon::FileAudio => include_bytes!("../assets/icons/file-audio.svg"),
            Icon::FileVideo => include_bytes!("../assets/icons/file-video.svg"),
            Icon::FileCode => include_bytes!("../assets/icons/file-code.svg"),
            Icon::FileArchive => include_bytes!("../assets/icons/file-archive.svg"),
            Icon::FileCog => include_bytes!("../assets/icons/file-cog.svg"),
            Icon::FileQuestion => include_bytes!("../assets/icons/file-question.svg"),
            Icon::Link => include_bytes!("../assets/icons/link.svg"),
            Icon::Lock => include_bytes!("../assets/icons/lock.svg"),
            Icon::ArrowLeft => include_bytes!("../assets/icons/arrow-left.svg"),
            Icon::ArrowRight => include_bytes!("../assets/icons/arrow-right.svg"),
            Icon::ArrowUp => include_bytes!("../assets/icons/arrow-up.svg"),
            Icon::ChevronRight => include_bytes!("../assets/icons/chevron-right.svg"),
            Icon::List => include_bytes!("../assets/icons/list.svg"),
            Icon::LayoutGrid => include_bytes!("../assets/icons/layout-grid.svg"),
            Icon::Eye => include_bytes!("../assets/icons/eye.svg"),
            Icon::EyeOff => include_bytes!("../assets/icons/eye-off.svg"),
            Icon::ArrowDownAZ => include_bytes!("../assets/icons/arrow-down-a-z.svg"),
            Icon::ArrowUpAZ => include_bytes!("../assets/icons/arrow-up-a-z.svg"),
            Icon::Ellipsis => include_bytes!("../assets/icons/ellipsis.svg"),
            Icon::X => include_bytes!("../assets/icons/x.svg"),
            Icon::Pencil => include_bytes!("../assets/icons/pencil.svg"),
            Icon::RefreshCw => include_bytes!("../assets/icons/refresh-cw.svg"),
            Icon::Copy => include_bytes!("../assets/icons/copy.svg"),
            Icon::Scissors => include_bytes!("../assets/icons/scissors.svg"),
            Icon::ClipboardPaste => include_bytes!("../assets/icons/clipboard-paste.svg"),
            Icon::FolderPlus => include_bytes!("../assets/icons/folder-plus.svg"),
            Icon::FilePlus => include_bytes!("../assets/icons/file-plus.svg"),
            Icon::RotateCcw => include_bytes!("../assets/icons/rotate-ccw.svg"),
            Icon::Terminal => include_bytes!("../assets/icons/terminal.svg"),
            Icon::Info => include_bytes!("../assets/icons/info.svg"),
            Icon::TriangleAlert => include_bytes!("../assets/icons/triangle-alert.svg"),
            Icon::OctagonAlert => include_bytes!("../assets/icons/octagon-alert.svg"),
            Icon::ExternalLink => include_bytes!("../assets/icons/external-link.svg"),
            Icon::Check => include_bytes!("../assets/icons/check.svg"),
            Icon::Globe => include_bytes!("../assets/icons/globe.svg"),
            Icon::Power => include_bytes!("../assets/icons/power.svg"),
            Icon::RotateCw => include_bytes!("../assets/icons/rotate-cw.svg"),
            Icon::Moon => include_bytes!("../assets/icons/moon.svg"),
            Icon::UserRound => include_bytes!("../assets/icons/user-round.svg"),
            Icon::Plus => include_bytes!("../assets/icons/plus.svg"),
            Icon::Minus => include_bytes!("../assets/icons/minus.svg"),
            Icon::Columns2 => include_bytes!("../assets/icons/columns-2.svg"),
            Icon::LayoutList => include_bytes!("../assets/icons/layout-list.svg"),
            Icon::ZoomIn => include_bytes!("../assets/icons/zoom-in.svg"),
            Icon::ZoomOut => include_bytes!("../assets/icons/zoom-out.svg"),
            Icon::AppWindow => include_bytes!("../assets/icons/app-window.svg"),
            Icon::Funnel => include_bytes!("../assets/icons/funnel.svg"),
            Icon::Search => include_bytes!("../assets/icons/search.svg"),
            Icon::TextSearch => include_bytes!("../assets/icons/text-search.svg"),
            Icon::ListChecks => include_bytes!("../assets/icons/list-checks.svg"),
            Icon::ArrowLeftRight => include_bytes!("../assets/icons/arrow-left-right.svg"),
            Icon::Regex => include_bytes!("../assets/icons/regex.svg"),
            Icon::ListTodo => include_bytes!("../assets/icons/list-todo.svg"),
            Icon::CopyPlus => include_bytes!("../assets/icons/copy-plus.svg"),
            Icon::LayoutTemplate => include_bytes!("../assets/icons/layout-template.svg"),
            Icon::Hash => include_bytes!("../assets/icons/hash.svg"),
            Icon::ClipboardCopy => include_bytes!("../assets/icons/clipboard-copy.svg"),
            Icon::Zap => include_bytes!("../assets/icons/zap.svg"),
            Icon::ArchiveRestore => include_bytes!("../assets/icons/archive-restore.svg"),
            Icon::BookmarkPlus => include_bytes!("../assets/icons/bookmark-plus.svg"),
            Icon::BookmarkMinus => include_bytes!("../assets/icons/bookmark-minus.svg"),
            Icon::ArrowDown => include_bytes!("../assets/icons/arrow-down.svg"),
            Icon::Eject => include_bytes!("../assets/icons/eject.svg"),
            Icon::LockOpen => include_bytes!("../assets/icons/lock-open.svg"),
            Icon::History => include_bytes!("../assets/icons/history.svg"),
            Icon::Star => include_bytes!("../assets/icons/star.svg"),
            Icon::StarOff => include_bytes!("../assets/icons/star-off.svg"),
            Icon::Tag => include_bytes!("../assets/icons/tag.svg"),
            Icon::Tags => include_bytes!("../assets/icons/tags.svg"),
            Icon::Move => include_bytes!("../assets/icons/move.svg"),
            Icon::PanelRight => include_bytes!("../assets/icons/panel-right.svg"),
            Icon::FolderTree => include_bytes!("../assets/icons/folder-tree.svg"),
            Icon::ChevronDown => include_bytes!("../assets/icons/chevron-down.svg"),
            Icon::PackageOpen => include_bytes!("../assets/icons/package-open.svg"),
            Icon::Package => include_bytes!("../assets/icons/package.svg"),
            Icon::SquareTerminal => include_bytes!("../assets/icons/square-terminal.svg"),
            Icon::Settings => include_bytes!("../assets/icons/settings.svg"),
            Icon::Keyboard => include_bytes!("../assets/icons/keyboard.svg"),
            Icon::Network => include_bytes!("../assets/icons/network.svg"),
            Icon::Smartphone => include_bytes!("../assets/icons/smartphone.svg"),
            Icon::Shield => include_bytes!("../assets/icons/shield.svg"),
        }
    }

    /// The drawing for the heavy line, for the marks whose cuts or dot are
    /// too small for it. Every other icon has one drawing only.
    fn heavy_asset(self) -> Option<&'static [u8]> {
        match self {
            Icon::MarkMannaz => Some(include_bytes!("../assets/icons/mark-mannaz-heavy.svg")),
            Icon::MarkNotch => Some(include_bytes!("../assets/icons/mark-notch-heavy.svg")),
            Icon::MarkTriquetra => Some(include_bytes!("../assets/icons/mark-triquetra-heavy.svg")),
            _ => None,
        }
    }

    /// The SVG of one drawing of this icon.
    fn asset(self, art: Art) -> &'static [u8] {
        match art {
            Art::Line => self.bytes(),
            Art::Heavy => self.heavy_asset().unwrap_or_else(|| self.bytes()),
        }
    }

    /// The `art` drawing with `stroke` as its stroke width. A drawing with no
    /// stroke, or already at `stroke`, is the embedded asset itself.
    ///
    /// Only the width on the root element is replaced, which is the first in
    /// the file, and every outline inherits it. A solid part has
    /// `stroke="none"` or a stroke width of its own, so it keeps its size.
    fn with_stroke(self, art: Art, stroke: f32) -> Cow<'static, [u8]> {
        let asset = self.asset(art);
        if stroke == ASSET_STROKE {
            return asset.into();
        }
        let parts = std::str::from_utf8(asset)
            .ok()
            .and_then(|source| source.split_once(ASSET_STROKE_ATTRIBUTE));
        match parts {
            // `f32`'s `Display` never writes an exponent, so any width that
            // `drawable_stroke` returns is a valid SVG number.
            Some((before, after)) => format!("{before}stroke-width=\"{stroke}\"{after}")
                .into_bytes()
                .into(),
            None => asset.into(),
        }
    }
}

/// Which drawing of an icon to use: the one [`icon`] draws, or the one
/// [`heavy_mark`] draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Art {
    Line,
    Heavy,
}

/// The stroke width every stroked asset is authored at.
const ASSET_STROKE: f32 = 2.75;

/// How an asset's root element spells [`ASSET_STROKE`].
const ASSET_STROKE_ATTRIBUTE: &str = "stroke-width=\"2.75\"";

/// The side of the assets' view box. A stroke this wide covers the icon.
const VIEW_BOX: f32 = 24.0;

/// `stroke` as a width an SVG can have. A theme file may hold any TOML
/// float: a width that is not finite falls back to the asset's own, a
/// negative one is no stroke, and a huge one stops at [`VIEW_BOX`].
fn drawable_stroke(stroke: f32) -> f32 {
    if !stroke.is_finite() {
        ASSET_STROKE
    } else if stroke <= 0.0 {
        0.0
    } else {
        stroke.min(VIEW_BOX)
    }
}

/// How many stroke widths [`HandleCache`] keeps. Enough for several themes
/// on screen at once; more than that still draws correctly, but builds
/// handles again.
const MAX_STROKES: usize = 8;

/// The handles built so far, by stroke width, most recently used first.
///
/// Building a handle writes a new SVG and hashes it, so `icon` must not do
/// it in every `view`. Editing a theme's stroke live passes through many
/// widths, so the least recently used one is dropped past [`MAX_STROKES`].
/// A handle's id is the hash of its bytes, so a rebuilt handle still hits
/// the renderer's cache, and the renderer drops the rasters of a width that
/// is no longer drawn.
#[derive(Default)]
struct HandleCache {
    sets: Vec<(f32, Handles)>,
}

/// The handles at one stroke width.
type Handles = HashMap<(Icon, Art), Handle>;

impl HandleCache {
    fn handle(&mut self, kind: Icon, art: Art, stroke: f32) -> Handle {
        let stroke = drawable_stroke(stroke);
        match self.sets.iter().position(|(width, _)| *width == stroke) {
            Some(found) => self.sets[..=found].rotate_right(1),
            None => {
                self.sets.truncate(MAX_STROKES - 1);
                self.sets.insert(0, (stroke, HashMap::new()));
            }
        }
        self.sets[0]
            .1
            .entry((kind, art))
            .or_insert_with(|| Handle::from_memory(kind.with_stroke(art, stroke)))
            .clone()
    }
}

thread_local! {
    /// Per thread, because iced builds every view on one thread: no lock is
    /// needed, and the handles are freed with the thread.
    static HANDLES: RefCell<HandleCache> = RefCell::default();
}

/// The handle of `kind`'s `art` drawing at `stroke`, built on first use.
fn handle(kind: Icon, art: Art, stroke: f32) -> Handle {
    HANDLES.with_borrow_mut(|cache| cache.handle(kind, art, stroke))
}

/// Builds a sized, tinted [`Svg`] widget for `kind`, drawn at the icon
/// stroke width of `t` (`geometry.stroke.icon`).
///
/// `size` is a theme size token, in logical pixels — e.g.
/// `theme.sizes.icon_bar` for a panel bar, `theme.sizes.icon_row` for a
/// list row, `theme.sizes.icon_bare` for a bare-icon menu — never a literal
/// number. `color` is likewise always a theme role — a
/// `theme.ground(chrome).text.primary`/`.secondary`/etc, or
/// `interaction.active` for the "live" treatment — converted to
/// [`iced::Color`] with
/// [`crate::convert::ColorExt::into_iced`] before it reaches this function.
///
/// See the module doc comment for exactly how `color` ends up as the pixels
/// on screen (it is not the SVG's own stroke color), including how its alpha
/// is applied.
pub fn icon<'a>(t: &Theme, kind: Icon, size: f32, color: Color) -> Svg<'a> {
    tinted(handle(kind, Art::Line, t.geometry.stroke.icon), size, color)
}

/// [`icon`] as a picture, for a widget that draws it itself.
pub(crate) fn picture(t: &Theme, kind: Icon, color: Color) -> iced::advanced::svg::Svg {
    iced::advanced::svg::Svg::new(handle(kind, Art::Line, t.geometry.stroke.icon))
        // The alpha goes to `opacity` alone, as in `tinted`.
        .color(Color { a: 1.0, ..color })
        .opacity(color.a)
}

/// `handle` as a widget `size` pixels square, in `color`.
fn tinted<'a>(handle: Handle, size: f32, color: Color) -> Svg<'a> {
    // The alpha goes to `opacity` alone. The filter gets an opaque color, so
    // a renderer that starts to honor filter alpha cannot apply it twice.
    let filter = Color { a: 1.0, ..color };
    svg(handle)
        .width(size)
        .height(size)
        .opacity(color.a)
        .style(move |_theme, _status| Style {
            color: Some(filter),
        })
}

/// Builds the mark in the bar: `kind`, one of the Midgard marks, drawn with the
/// heavy line `sizes.mark_stroke` in place of the theme's `stroke.icon`. The
/// arguments are those of [`icon`]; for the bar, `size` is
/// `theme.sizes.icon_bar_mark`.
///
/// The woven Mannaz, the triquetra and the notch have a drawing of their own for
/// this line, with wider cuts (and for the notch a larger dot) so that the
/// gaps do not close up. [`icon`] does not use those drawings.
///
/// This is for the marks only: the other bar icons keep the theme's line.
pub fn heavy_mark<'a>(t: &Theme, kind: Icon, size: f32, color: Color) -> Svg<'a> {
    tinted(handle(kind, Art::Heavy, t.sizes.mark_stroke), size, color)
}

// ─── Leveled glyph ladders ───────────────────────────────────────────────
//
// Pure functions from readout state to glyph, shared so a bar readout and
// its popover row can never drift onto different mappings (that drift is
// exactly what happened when each app hand-copied its own icons module).
// Thresholds are coarse on purpose: the glyph answers "roughly how much /
// how good", the popover has the exact number.

/// Highest percent that still counts as "low" for [`volume_icon`] — i.e.
/// `Volume1` (one sound wave) covers 1–49%, `Volume2` (two waves) covers
/// 50% and up. A two-rung ladder's only sensible split point is its
/// midpoint. (0% gets the wave-less [`Icon::Volume`] and real mute gets
/// [`Icon::VolumeX`] — the two states look different as well as being
/// colored differently.)
const LOW_VOLUME_PERCENT_MAX: u32 = 49;

/// Percentage + charging → which battery glyph a readout shows. Charging
/// always wins (the bolt is the "live" state's own shape, matching its
/// accent tint); otherwise the charge ladder: full ≥ 75, medium ≥ 40,
/// low ≥ 15, and the bare outline below that. Thresholds sit between
/// Lucide's own three fill bars.
///
/// Pure function of its arguments (no D-Bus, no globals) — unit-tested
/// below.
pub fn battery_icon(percentage: f64, charging: bool) -> Icon {
    if charging {
        Icon::BatteryCharging
    } else if percentage >= 75.0 {
        Icon::BatteryFull
    } else if percentage >= 40.0 {
        Icon::BatteryMedium
    } else if percentage >= 15.0 {
        Icon::BatteryLow
    } else {
        Icon::Battery
    }
}

/// Connection state + strength → which Wi-Fi glyph a readout shows. Offline
/// is [`Icon::WifiOff`]; connected climbs the arc ladder — full
/// [`Icon::Wifi`] ≥ 75, [`Icon::WifiHigh`] ≥ 50, [`Icon::WifiLow`] ≥ 25,
/// [`Icon::WifiZero`] below that — and a connection whose strength is
/// unknown (no signal level has arrived yet) shows the full glyph rather
/// than pretending to know it's weak.
///
/// Pure function of its arguments — unit-tested below.
pub fn wifi_icon(connected: bool, strength_percent: Option<u8>) -> Icon {
    if !connected {
        return Icon::WifiOff;
    }
    match strength_percent {
        None => Icon::Wifi,
        Some(p) if p >= 75 => Icon::Wifi,
        Some(p) if p >= 50 => Icon::WifiHigh,
        Some(p) if p >= 25 => Icon::WifiLow,
        Some(_) => Icon::WifiZero,
    }
}

/// Percent + mute → which volume glyph a readout shows. See
/// `LOW_VOLUME_PERCENT_MAX` for the threshold rationale; muted always
/// wins, and unmuted 0% gets the wave-less speaker rather than the mute
/// cross — the states are different and look different.
///
/// Pure function of its arguments — unit-tested below.
pub fn volume_icon(percent: u32, muted: bool) -> Icon {
    if muted {
        Icon::VolumeX
    } else if percent == 0 {
        Icon::Volume
    } else if percent <= LOW_VOLUME_PERCENT_MAX {
        Icon::Volume1
    } else {
        Icon::Volume2
    }
}

/// Brightness percent → which sun glyph a slider row shows:
/// [`Icon::SunDim`] below a third, [`Icon::SunMedium`] below two-thirds,
/// full [`Icon::Sun`] above.
///
/// Pure function of its argument — unit-tested below.
pub fn brightness_icon(percent: u8) -> Icon {
    if percent < 34 {
        Icon::SunDim
    } else if percent < 67 {
        Icon::SunMedium
    } else {
        Icon::Sun
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::advanced::renderer::{self, Headless};
    use iced::advanced::widget::Tree;
    use iced::advanced::{layout, Layout};
    use midgard_theme::Mode;

    use iced::{mouse, Font, Pixels, Rectangle, Size};

    /// The side of the test icon, in pixels at scale factor 1.
    const SIDE: u32 = 24;

    /// The software renderer, which needs no display. It loads the system
    /// fonts for its first SVG, so a test that draws many icons shares one.
    fn software_renderer() -> iced::Renderer {
        iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            Font::DEFAULT,
            Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("the software renderer needs no display")
    }

    /// Draws `svg` over black, `SIDE` pixels square, and returns the RGBA
    /// bytes.
    fn draw(renderer: &mut iced::Renderer, svg: Svg<'_>) -> Vec<u8> {
        draw_square(renderer, svg, SIDE)
    }

    /// [`draw`] at `side` pixels square.
    fn draw_square(renderer: &mut iced::Renderer, svg: Svg<'_>, side: u32) -> Vec<u8> {
        let mut widget: iced::Element<'_, ()> = svg.into();
        let mut tree = Tree::new(&widget);
        let size = Size::new(side as f32, side as f32);
        let node = widget.as_widget_mut().layout(
            &mut tree,
            renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        iced::advanced::Renderer::reset(renderer, Rectangle::with_size(size));
        widget.as_widget().draw(
            &tree,
            renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(size),
        );
        renderer.screenshot(Size::new(side, side), 1.0, Color::BLACK)
    }

    /// Draws [`Icon::Play`] in `color` and returns the RGB of the middle
    /// pixel. The glyph is solid there, so no anti-aliasing is mixed into
    /// the value.
    fn middle_pixel(color: Color) -> [u8; 3] {
        let play = icon(&classic(), Icon::Play, SIDE as f32, color);
        let rgba = draw(&mut software_renderer(), play);
        let middle = ((SIDE / 2 * SIDE + SIDE / 2) * 4) as usize;
        [rgba[middle], rgba[middle + 1], rgba[middle + 2]]
    }

    fn classic() -> Theme {
        Theme::classic(Mode::Light)
    }

    /// A user theme: Classic with its own icon stroke.
    fn with_stroke(stroke: f32) -> Theme {
        let mut theme = classic();
        theme.geometry.stroke.icon = stroke;
        theme
    }

    /// The tag icons' dot is one solid disc. It was a small circle with a
    /// wide stroke, which left a ring-shaped hole in the middle.
    #[test]
    fn the_tag_dot_has_no_hole() {
        const SCALE: f32 = 10.0;
        const SIDE: u32 = 24 * SCALE as u32;
        let mut renderer = software_renderer();
        for t in [Theme::index(Mode::Light), classic()] {
            for (kind, x, y) in [(Icon::Tag, 7.5, 7.5), (Icon::Tags, 10.5, 6.5)] {
                let svg = icon(&t, kind, SIDE as f32, Color::WHITE);
                let rgba = draw_square(&mut renderer, svg, SIDE);
                // Every pixel well inside the dot's radius of 1.875.
                for py in 0..SIDE {
                    for px in 0..SIDE {
                        let dx = (px as f32 + 0.5) / SCALE - x;
                        let dy = (py as f32 + 0.5) / SCALE - y;
                        if dx.hypot(dy) < 1.7 {
                            let red = rgba[((py * SIDE + px) * 4) as usize];
                            assert!(red > 250, "{kind:?} in {}: hole at {px},{py}", t.name);
                        }
                    }
                }
            }
        }
    }

    /// How much of the square `kind` covers in white under `t`: the sum of
    /// the red bytes.
    fn ink(renderer: &mut iced::Renderer, t: &Theme, kind: Icon) -> u64 {
        draw(renderer, icon(t, kind, SIDE as f32, Color::WHITE))
            .into_iter()
            .step_by(4)
            .map(u64::from)
            .sum()
    }

    #[test]
    fn every_stroked_icon_is_drawn_at_the_theme_stroke() {
        let index = Theme::index(Mode::Light);
        assert_eq!(index.geometry.stroke.icon, 1.5);
        assert_eq!(classic().geometry.stroke.icon, 2.75);
        let custom = with_stroke(3.5);

        let mut renderer = software_renderer();
        for kind in stroke_only() {
            let [thin, asset, thick] =
                [&index, &classic(), &custom].map(|t| ink(&mut renderer, t, kind));
            assert!(
                0 < thin && thin < asset && asset < thick,
                "{kind:?} covers {thin} at 1.5, {asset} at 2.75 and {thick} at 3.5"
            );
        }
    }

    #[test]
    fn solid_icons_and_solid_parts_ignore_the_stroke() {
        let mut renderer = software_renderer();
        for kind in SOLID {
            let white = |t: &Theme| icon(t, kind, SIDE as f32, Color::WHITE);
            let asset = draw(&mut renderer, white(&classic()));
            assert_eq!(draw(&mut renderer, white(&with_stroke(1.5))), asset);
            assert_eq!(draw(&mut renderer, white(&with_stroke(3.5))), asset);
        }
        // With no stroke at all, only the solid parts are left.
        let none = with_stroke(0.0);
        for kind in ALL {
            let solid_part = SOLID.contains(&kind) || SOLID_PARTS.contains(&kind);
            assert_eq!(ink(&mut renderer, &none, kind) > 0, solid_part, "{kind:?}");
        }
    }

    /// A stroke comes from a user's TOML, which accepts `nan` and `inf`.
    #[test]
    fn a_stroke_that_is_no_width_still_draws_a_valid_icon() {
        let mut renderer = software_renderer();
        let mut check = |kind: Icon| {
            let mut at = |stroke| ink(&mut renderer, &with_stroke(stroke), kind);
            let asset = at(2.75);
            for stroke in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                assert_eq!(at(stroke), asset, "{kind:?} at {stroke}");
            }
            let none = at(0.0);
            for stroke in [-0.0, -1.0, f32::MIN] {
                assert_eq!(at(stroke), none, "{kind:?} at {stroke}");
            }
            let widest = at(24.0);
            assert!(widest > asset);
            assert_eq!(at(f32::MAX), widest, "{kind:?} at f32::MAX");
            let tiny = at(f32::MIN_POSITIVE);
            assert!(tiny < asset);
            // An SVG that did not parse draws nothing, which is also "less
            // than the asset": a solid part has to be there.
            if SOLID_PARTS.contains(&kind) {
                assert!(tiny > 0, "{kind:?} at f32::MIN_POSITIVE drew nothing");
            }
        };
        check(Icon::House);
        check(Icon::Tag);
    }

    /// Whether two handles are the same allocation, so the second was
    /// neither built nor hashed again.
    fn is_shared(a: &Handle, b: &Handle) -> bool {
        std::ptr::eq(a.data(), b.data())
    }

    #[test]
    fn drawing_an_icon_again_reuses_its_handle() {
        let strokes = [1.5, 2.75, 3.5];
        for kind in ALL {
            let first = strokes.map(|stroke| handle(kind, Art::Line, stroke));
            let again = strokes.map(|stroke| handle(kind, Art::Line, stroke));
            for (first, again) in first.iter().zip(&again) {
                assert!(is_shared(first, again), "{kind:?}");
            }
        }
    }

    #[test]
    fn editing_the_stroke_does_not_grow_the_cache() {
        let mut cache = HandleCache::default();
        let kept = cache.handle(Icon::House, Art::Line, 1.5);
        for step in 0..1000 {
            cache.handle(Icon::House, Art::Line, 2.0 + step as f32 / 100.0);
            // A theme still on screen keeps its handles during the edit.
            assert!(is_shared(&kept, &cache.handle(Icon::House, Art::Line, 1.5)));
            assert!(cache.sets.len() <= MAX_STROKES);
        }
    }

    /// `actual` is `expected`, give or take the renderer's rounding.
    fn assert_near(actual: [u8; 3], expected: [u8; 3]) {
        for (a, e) in actual.iter().zip(expected) {
            assert!(a.abs_diff(e) <= 2, "drew {actual:?}, wanted {expected:?}");
        }
    }

    #[test]
    fn a_see_through_color_draws_the_icon_that_much_weaker() {
        for (alpha, strength) in [(0.5, 128), (0.35, 89), (0.0, 0)] {
            let color = Color {
                a: alpha,
                ..Color::WHITE
            };
            assert_near(middle_pixel(color), [strength; 3]);
        }
    }

    const MARKS: [Icon; 6] = [
        Icon::MarkHorns,
        Icon::MarkNotch,
        Icon::MarkMannaz,
        Icon::MarkMannazPlain,
        Icon::MarkLoops,
        Icon::MarkTriquetra,
    ];

    type Draw = fn(&Theme, Icon, f32, Color) -> Svg<'static>;

    /// Some marks are several paths that cross or meet. A see-through color
    /// must not add up where they do.
    #[test]
    fn a_see_through_color_draws_the_marks_without_darker_joins() {
        const SIDE: u32 = 240;
        let color = Color {
            a: 0.5,
            ..Color::WHITE
        };
        let mut renderer = software_renderer();
        for kind in MARKS {
            for draw_mark in [icon, heavy_mark] {
                let svg = draw_mark(&classic(), kind, SIDE as f32, color);
                let rgba = draw_square(&mut renderer, svg, SIDE);
                let brightest = rgba.iter().step_by(4).copied().max().unwrap();
                assert!((127..=129).contains(&brightest), "{kind:?}: {brightest}");
            }
        }
    }

    /// No mark reaches the edge of its view box, so none is cut off there.
    #[test]
    fn the_marks_stay_inside_their_view_box() {
        const SIDE: u32 = 240;
        let mut renderer = software_renderer();
        for kind in MARKS {
            for draw_mark in [icon as Draw, heavy_mark] {
                let svg = draw_mark(&classic(), kind, SIDE as f32, Color::WHITE);
                let rgba = draw_square(&mut renderer, svg, SIDE);
                for (i, pixel) in rgba.chunks(4).enumerate() {
                    let (x, y) = (i as u32 % SIDE, i as u32 / SIDE);
                    if x == 0 || y == 0 || x == SIDE - 1 || y == SIDE - 1 {
                        assert_eq!(pixel[0], 0, "{kind:?} at {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn an_opaque_color_draws_the_icon_in_exactly_that_color() {
        assert_near(
            middle_pixel(Color::from_rgb8(0xC6, 0x71, 0x39)),
            [0xC6, 0x71, 0x39],
        );
    }

    /// Both built-in themes in both modes.
    fn built_ins() -> [Theme; 4] {
        [
            Theme::classic(Mode::Light),
            Theme::classic(Mode::Dark),
            Theme::index(Mode::Light),
            Theme::index(Mode::Dark),
        ]
    }

    #[test]
    fn the_heavy_mark_is_drawn_at_the_mark_stroke_in_every_theme() {
        let mut renderer = software_renderer();
        for t in built_ins() {
            for kind in MARKS {
                let mut ink = |svg| -> u64 {
                    draw(&mut renderer, svg)
                        .into_iter()
                        .step_by(4)
                        .map(u64::from)
                        .sum()
                };
                let line = ink(icon(&classic(), kind, SIDE as f32, Color::WHITE));
                let heavy = ink(heavy_mark(&t, kind, SIDE as f32, Color::WHITE));
                assert!(heavy > line, "{kind:?} in {}: {heavy} <= {line}", t.name);
            }
        }
    }

    /// The heavy line is not the theme's, so drawing a heavy mark must not
    /// change what [`icon`] draws, even at a theme stroke of the same width.
    #[test]
    fn a_heavy_mark_leaves_icon_as_it_was() {
        let same_width = with_stroke(classic().sizes.mark_stroke);
        for kind in MARKS {
            let mut renderer = software_renderer();
            let mut picture = |svg| draw_square(&mut renderer, svg, 96);
            picture(heavy_mark(&classic(), kind, 96.0, Color::WHITE));
            for t in [classic(), Theme::index(Mode::Light), same_width.clone()] {
                let drawn = picture(icon(&t, kind, 96.0, Color::WHITE));
                let asset = svg(Handle::from_memory(
                    kind.with_stroke(Art::Line, t.geometry.stroke.icon),
                ))
                .width(96.0)
                .height(96.0)
                .style(|_, _| Style {
                    color: Some(Color::WHITE),
                });
                assert_eq!(drawn, picture(asset), "{kind:?}");
            }
        }
    }

    /// Red bytes along the diagonal that passes under, in the woven Mannaz
    /// drawn `SIDE` pixels square: the length of clear ground, in view box
    /// units, from the crossing at (12, 9.25) toward the stave at `toward`.
    fn clear_run(rgba: &[u8], side: u32, toward: (f32, f32)) -> f32 {
        const CROSSING: (f32, f32) = (12.0, 9.25);
        const STEP: f32 = 0.01;
        let scale = side as f32 / VIEW_BOX;
        let (dx, dy) = (toward.0 - CROSSING.0, toward.1 - CROSSING.1);
        let length = dx.hypot(dy);
        let clear = |along: f32| {
            let x = (CROSSING.0 + dx / length * along) * scale;
            let y = (CROSSING.1 + dy / length * along) * scale;
            rgba[((y as u32 * side + x as u32) * 4) as usize] < 128
        };
        let steps = (length / STEP) as u32;
        let samples = (0..steps).map(|i| clear(i as f32 * STEP));
        samples
            .skip_while(|clear| !clear)
            .take_while(|clear| *clear)
            .count() as f32
            * STEP
    }

    /// The woven Mannaz passes one diagonal under the other. The heavy line
    /// keeps at least the 1.16 units of clear ground on each side that the
    /// thinner asset has, and at 24 px there is ground to see in it.
    #[test]
    fn the_heavy_woven_mannaz_keeps_its_gap_at_the_crossing() {
        const BIG: u32 = 480;
        let t = classic();
        let mut renderer = software_renderer();
        let big = heavy_mark(&t, Icon::MarkMannaz, BIG as f32, Color::WHITE);
        let big = draw_square(&mut renderer, big, BIG);
        // The two ends of the diagonal that passes under.
        for end in [(19.0, 3.0), (5.0, 15.5)] {
            let run = clear_run(&big, BIG, end);
            assert!(run >= 1.16, "clear ground toward {end:?} is {run}");
        }

        let side = t.sizes.icon_bar_mark as u32;
        assert_eq!(side, 24);
        let small = heavy_mark(&t, Icon::MarkMannaz, side as f32, Color::WHITE);
        let small = draw_square(&mut renderer, small, side);
        // The pixels in the middle of the gap, one on each side.
        for (x, y) in [(13, 7), (10, 10)] {
            let red = small[((y * side + x) * 4) as usize];
            assert!(red < 80, "pixel {x},{y} is {red}");
        }
    }

    /// Every embedded icon, so the tests below can walk the whole asset set
    /// without a second hand-maintained list of bytes.
    const ALL: [Icon; 129] = [
        Icon::Volume2,
        Icon::Volume1,
        Icon::Volume,
        Icon::VolumeX,
        Icon::Play,
        Icon::Pause,
        Icon::SkipBack,
        Icon::SkipForward,
        Icon::Wifi,
        Icon::WifiHigh,
        Icon::WifiLow,
        Icon::WifiZero,
        Icon::WifiOff,
        Icon::Battery,
        Icon::BatteryLow,
        Icon::BatteryMedium,
        Icon::BatteryFull,
        Icon::BatteryCharging,
        Icon::Sun,
        Icon::SunMedium,
        Icon::SunDim,
        Icon::Bluetooth,
        Icon::BluetoothConnected,
        Icon::BluetoothOff,
        Icon::MarkHorns,
        Icon::MarkNotch,
        Icon::MarkMannaz,
        Icon::MarkMannazPlain,
        Icon::MarkLoops,
        Icon::MarkTriquetra,
        Icon::House,
        Icon::Download,
        Icon::Image,
        Icon::ImageOff,
        Icon::Music,
        Icon::Film,
        Icon::HardDrive,
        Icon::Usb,
        Icon::Trash2,
        Icon::Bookmark,
        Icon::Monitor,
        Icon::Server,
        Icon::PlugZap,
        Icon::Folder,
        Icon::FolderOpen,
        Icon::File,
        Icon::FileText,
        Icon::FileImage,
        Icon::FileAudio,
        Icon::FileVideo,
        Icon::FileCode,
        Icon::FileArchive,
        Icon::FileCog,
        Icon::FileQuestion,
        Icon::Link,
        Icon::Lock,
        Icon::ArrowLeft,
        Icon::ArrowRight,
        Icon::ArrowUp,
        Icon::ChevronRight,
        Icon::List,
        Icon::LayoutGrid,
        Icon::Eye,
        Icon::EyeOff,
        Icon::ArrowDownAZ,
        Icon::ArrowUpAZ,
        Icon::Ellipsis,
        Icon::X,
        Icon::Pencil,
        Icon::RefreshCw,
        Icon::Copy,
        Icon::Scissors,
        Icon::ClipboardPaste,
        Icon::FolderPlus,
        Icon::FilePlus,
        Icon::RotateCcw,
        Icon::Terminal,
        Icon::Info,
        Icon::TriangleAlert,
        Icon::OctagonAlert,
        Icon::ExternalLink,
        Icon::Check,
        Icon::Globe,
        Icon::Power,
        Icon::RotateCw,
        Icon::Moon,
        Icon::UserRound,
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

    /// The solid-filled assets — exempt from the stroke-width and
    /// `fill="none"` invariants below. Style guide §8: "No filled icons
    /// except play, next, record and stop." Only `Play` is fully
    /// solid here: a filled triangle has no stroke to bake a width into.
    /// `SkipForward` ("next") also went solid, but its glyph is a filled
    /// triangle *plus* a genuinely unfillable straight-line bar — that bar
    /// keeps a real stroke and the asset keeps its root-level `fill="none"`,
    /// so it satisfies both invariants and stays out of this list. `MarkNotch`'s dot, and the small
    /// `fill="currentColor"` dot in Lucide's `Tag` and `Tags`, are filled
    /// sub-elements inside otherwise stroked, `fill="none"`-rooted assets, so
    /// they too stay out.
    /// (The panel's other solids, the `anthropic`/`claude-code` brand marks,
    /// are deliberately *not* bundled here — brand assets stay with the app
    /// that reports on that product.)
    const SOLID: [Icon; 1] = [Icon::Play];

    /// The stroked assets that also have a solid part, a shape with a fill.
    const SOLID_PARTS: [Icon; 4] = [Icon::SkipForward, Icon::MarkNotch, Icon::Tag, Icon::Tags];

    /// `ALL` minus [`SOLID`] — every asset that carries a real stroke,
    /// derived by filtering rather than hand-maintained so the two lists
    /// can't fall out of sync.
    fn stroke_only() -> impl Iterator<Item = Icon> {
        ALL.into_iter().filter(|icon| !SOLID.contains(icon))
    }

    /// Every stroked drawing: [`stroke_only`] and the heavy marks.
    fn stroked_assets() -> impl Iterator<Item = (Icon, &'static [u8])> {
        let heavy = ALL
            .into_iter()
            .filter_map(|icon| Some((icon, icon.heavy_asset()?)));
        stroke_only().map(|icon| (icon, icon.bytes())).chain(heavy)
    }

    /// [`Icon::with_stroke`] replaces the first stroke width in the file, so
    /// it must be the one on the root, and it must read [`ASSET_STROKE`].
    #[test]
    fn every_stroked_asset_sets_its_stroke_width_on_the_root() {
        assert_eq!(
            ASSET_STROKE_ATTRIBUTE,
            format!("stroke-width=\"{ASSET_STROKE}\"")
        );
        for (icon, asset) in stroked_assets() {
            let source = std::str::from_utf8(asset)
                .unwrap_or_else(|_| panic!("{icon:?}'s asset is not valid UTF-8"));
            let (_, root) = source.split_once("<svg").expect("an svg element");
            let (root, shapes) = root.split_once('>').expect("a closed root tag");
            assert!(root.contains(ASSET_STROKE_ATTRIBUTE), "{icon:?}");

            // A shape is solid or takes the root's width, never a third way.
            let mut solid_parts = 0;
            for shape in shapes.split('<').filter(|shape| !shape.starts_with('!')) {
                let own_stroke =
                    shape.contains("stroke=\"none\"") || shape.contains("stroke-width");
                let filled = shape.contains("fill=\"currentColor\"");
                assert_eq!(filled, own_stroke, "{icon:?}: <{shape}");
                solid_parts += usize::from(filled);
            }
            assert_eq!(solid_parts > 0, SOLID_PARTS.contains(&icon), "{icon:?}");
        }
    }

    /// Classic draws the assets as they are.
    #[test]
    fn minus_is_plus_without_its_upright_line() {
        let source = |icon: Icon| std::str::from_utf8(icon.bytes()).unwrap();
        let expected = source(Icon::Plus)
            .replace("lucide-plus", "lucide-minus")
            .replace("  <path d=\"M12 5v14\" />\n", "");
        assert_eq!(source(Icon::Minus), expected);
    }

    #[test]
    fn classic_draws_the_untouched_assets() {
        let stroke = classic().geometry.stroke.icon;
        for icon in ALL {
            assert_eq!(
                handle(icon, Art::Line, stroke),
                Handle::from_memory(icon.bytes())
            );
        }
    }

    /// Every stroke-based asset is outline-style at the root
    /// (`fill="none"`), so a future accidental solid-fill asset shows up
    /// here rather than silently passing the stroke-width test above (which
    /// only checks the attribute is *present*, not that it's meaningful on a
    /// genuinely stroked path). `SkipForward`, `MarkNotch`, `Tag` and `Tags`
    /// pass because their filled shapes are sub-elements under a `fill="none"` root —
    /// see [`SOLID`]'s doc comment.
    #[test]
    fn every_stroked_asset_is_unfilled_outline_style() {
        for (icon, asset) in stroked_assets() {
            let source = std::str::from_utf8(asset).unwrap();
            assert!(
                source.contains("fill=\"none\""),
                "{icon:?}'s asset should be an unfilled outline (fill=\"none\")"
            );
        }
    }

    /// The assets exempted above: confirms each is genuinely solid (a
    /// filled shape, no stroke at all) rather than just having drifted off
    /// the token width by accident.
    #[test]
    fn solid_icons_are_filled_with_no_stroke() {
        for icon in SOLID {
            let source = std::str::from_utf8(icon.bytes()).unwrap();
            assert!(
                source.contains("fill=\"currentColor\""),
                "{icon:?}'s asset should be filled solid"
            );
            assert!(
                !source.contains("stroke-width"),
                "{icon:?}'s asset should have no stroke at all"
            );
        }
    }

    /// Cheap well-formedness check: catches a mismatched/truncated asset
    /// (e.g. a copy-paste mistake while authoring one of these files) at
    /// `cargo test` time instead of leaving it for a runtime SVG-parse
    /// failure inside `resvg`, which `include_bytes!` itself can't catch
    /// (it embeds bytes, it doesn't parse them).
    #[test]
    fn every_asset_is_a_24x24_svg() {
        let drawings = ALL.into_iter().flat_map(|icon| {
            [
                (icon, icon.asset(Art::Line)),
                (icon, icon.asset(Art::Heavy)),
            ]
        });
        for (icon, asset) in drawings {
            let source = std::str::from_utf8(asset).unwrap();
            assert!(
                source.contains("viewBox=\"0 0 24 24\""),
                "{icon:?}'s asset is not a 24x24 viewBox"
            );
        }
    }

    // ── The glyph ladders (ported with the panel's test suites) ─────────

    #[test]
    fn charging_always_shows_the_bolt() {
        assert_eq!(battery_icon(3.0, true), Icon::BatteryCharging);
        assert_eq!(battery_icon(100.0, true), Icon::BatteryCharging);
    }

    #[test]
    fn the_charge_ladder_steps_at_its_documented_thresholds() {
        assert_eq!(battery_icon(100.0, false), Icon::BatteryFull);
        assert_eq!(battery_icon(75.0, false), Icon::BatteryFull);
        assert_eq!(battery_icon(74.9, false), Icon::BatteryMedium);
        assert_eq!(battery_icon(40.0, false), Icon::BatteryMedium);
        assert_eq!(battery_icon(39.9, false), Icon::BatteryLow);
        assert_eq!(battery_icon(15.0, false), Icon::BatteryLow);
        assert_eq!(battery_icon(14.9, false), Icon::Battery);
        assert_eq!(battery_icon(0.0, false), Icon::Battery);
    }

    #[test]
    fn the_arc_ladder_steps_at_its_documented_thresholds() {
        assert_eq!(wifi_icon(true, Some(100)), Icon::Wifi);
        assert_eq!(wifi_icon(true, Some(75)), Icon::Wifi);
        assert_eq!(wifi_icon(true, Some(74)), Icon::WifiHigh);
        assert_eq!(wifi_icon(true, Some(50)), Icon::WifiHigh);
        assert_eq!(wifi_icon(true, Some(49)), Icon::WifiLow);
        assert_eq!(wifi_icon(true, Some(25)), Icon::WifiLow);
        assert_eq!(wifi_icon(true, Some(24)), Icon::WifiZero);
        assert_eq!(wifi_icon(true, Some(10)), Icon::WifiZero);
    }

    #[test]
    fn unknown_strength_shows_the_full_glyph_rather_than_guessing_weak() {
        assert_eq!(wifi_icon(true, None), Icon::Wifi);
    }

    #[test]
    fn offline_is_wifi_off_regardless_of_a_stale_strength() {
        assert_eq!(wifi_icon(false, None), Icon::WifiOff);
        // Belt and braces: callers clear strength whenever the link isn't
        // settled, but the glyph must never show arcs while offline even if
        // some future caller forgets.
        assert_eq!(wifi_icon(false, Some(40)), Icon::WifiOff);
    }

    #[test]
    fn muted_always_shows_the_x_glyph() {
        assert_eq!(volume_icon(0, true), Icon::VolumeX);
        assert_eq!(volume_icon(30, true), Icon::VolumeX);
        assert_eq!(volume_icon(100, true), Icon::VolumeX);
    }

    #[test]
    fn unmuted_silence_shows_the_wave_less_speaker_not_the_mute_cross() {
        assert_eq!(volume_icon(0, false), Icon::Volume);
    }

    #[test]
    fn icon_steps_from_low_to_high_at_the_midpoint() {
        assert_eq!(volume_icon(1, false), Icon::Volume1);
        assert_eq!(volume_icon(LOW_VOLUME_PERCENT_MAX, false), Icon::Volume1);
        assert_eq!(
            volume_icon(LOW_VOLUME_PERCENT_MAX + 1, false),
            Icon::Volume2
        );
        assert_eq!(volume_icon(100, false), Icon::Volume2);
        // Above 100% is legitimate — audio servers permit software
        // amplification, and the top rung covers it.
        assert_eq!(volume_icon(150, false), Icon::Volume2);
    }

    #[test]
    fn the_sun_ladder_steps_at_its_documented_thresholds() {
        assert_eq!(brightness_icon(0), Icon::SunDim);
        assert_eq!(brightness_icon(33), Icon::SunDim);
        assert_eq!(brightness_icon(34), Icon::SunMedium);
        assert_eq!(brightness_icon(66), Icon::SunMedium);
        assert_eq!(brightness_icon(67), Icon::Sun);
        assert_eq!(brightness_icon(100), Icon::Sun);
    }
}
