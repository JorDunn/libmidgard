use super::*;

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use iced::advanced::mouse;
use iced::futures::executor::block_on;
use iced::keyboard::Modifiers;
use iced::widget::{column as column_of, container as container_of, text_input};
use iced::{Event, Point, Rectangle};
use midgard_theme::Mode;

use crate::style::every_theme_and_chrome;
use crate::widget::testing::{embedded_face, App, Shot};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const ANY: Size<u32> = Size::new(4096, 4096);

fn pixels(size: Size<u32>, color: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    (0..size.height)
        .flat_map(|y| (0..size.width).map(move |x| (x, y)))
        .flat_map(|(x, y)| color(x, y))
        .collect()
}

fn plain(width: u32, height: u32) -> Thumbnail {
    let size = Size::new(width, height);
    ThumbnailImage::new(size, pixels(size, |_, _| RED), ANY).into()
}

fn bytes(image: &ThumbnailImage) -> &[u8] {
    match &image.handle {
        iced::widget::image::Handle::Rgba { pixels, .. } => pixels,
        other => panic!("not pixels: {other:?}"),
    }
}

// ---- pixels ----------------------------------------------------------------

#[test]
fn the_decode_size_is_the_box_in_pixels_and_has_a_limit() {
    let of = |w: f32, h: f32, scale| {
        let size = ThumbnailImage::pixels_for([w, h], scale);
        (size.width, size.height)
    };
    assert_eq!(of(224.0, 126.0, 1.0), (224, 126));
    assert_eq!(of(224.0, 126.0, 1.5), (336, 189));
    assert_eq!(of(96.5, 96.0, 1.25), (121, 120), "rounded up");
    assert_eq!(of(4000.0, 100.0, 2.0), (2048, 200));
    assert_eq!(of(100.0, 100.0, 0.5), (100, 100), "never less than the box");
    assert_eq!(of(0.0, -5.0, 1.0), (1, 1));
    assert_eq!(of(f32::NAN, f32::INFINITY, 1.0), (1, 2048));
    for scale in [f32::NAN, 0.0, -2.0] {
        assert_eq!(of(100.0, 50.0, scale), (100, 50), "{scale}");
    }
}

#[test]
fn an_image_that_fits_keeps_its_pixels() {
    let size = Size::new(3, 2);
    let given = pixels(size, |x, y| [x as u8, y as u8, 7, 100]);
    let image = ThumbnailImage::new(size, given.clone(), size).expect("an image");
    assert_eq!(image.size(), size);
    assert_eq!(bytes(&image), given);
}

#[test]
fn a_larger_image_is_scaled_to_fit_with_its_proportions() {
    let cases = [
        ((400, 200), (100, 100), (100, 50)),
        ((200, 400), (100, 100), (50, 100)),
        ((300, 300), (100, 40), (40, 40)),
        ((101, 100), (100, 100), (100, 99)),
        // No side goes away.
        ((3000, 1), (100, 100), (100, 1)),
        ((1, 3000), (100, 100), (1, 100)),
        // The limit holds whatever the caller asks for.
        ((5000, 10), (9000, 9000), (2048, 4)),
        ((10, 10), (0, 0), (1, 1)),
    ];
    for ((w, h), (in_w, in_h), (out_w, out_h)) in cases {
        let size = Size::new(w, h);
        let image = ThumbnailImage::new(size, pixels(size, |_, _| RED), Size::new(in_w, in_h))
            .expect("an image");
        assert_eq!(image.size(), Size::new(out_w, out_h), "{w}x{h}");
        assert_eq!(bytes(&image).len(), (out_w * out_h * 4) as usize);
        assert!(bytes(&image).chunks(4).all(|p| p == RED), "{w}x{h}");
    }
}

/// Every pixel of the image counts, and one that cannot be seen gives no color.
#[test]
fn scaling_averages_the_pixels_by_their_alpha() {
    let half = |a: [u8; 4], b: [u8; 4]| {
        let given = pixels(Size::new(2, 1), |x, _| if x == 0 { a } else { b });
        let image = ThumbnailImage::new(Size::new(2, 1), given, Size::new(1, 1));
        bytes(&image.expect("an image")).to_vec()
    };
    assert_eq!(
        half([0, 0, 0, 255], [200, 100, 50, 255]),
        [100, 50, 25, 255]
    );
    assert_eq!(half(RED, [0, 255, 0, 0]), [255, 0, 0, 128]);
    assert_eq!(half([9, 9, 9, 0], [0, 255, 0, 0]), [0, 0, 0, 0]);
}

#[test]
fn scaling_keeps_the_place_of_the_parts() {
    let size = Size::new(90, 60);
    let given = pixels(size, |x, _| if x < 45 { RED } else { BLUE });
    let image = ThumbnailImage::new(size, given, Size::new(20, 20)).expect("an image");
    let row = &bytes(&image)[..20 * 4];
    assert_eq!(row[..9 * 4], RED.repeat(9));
    assert_eq!(row[11 * 4..], BLUE.repeat(9));
}

#[test]
fn an_image_only_slightly_too_large_is_not_softened_all_over() {
    let stripe = |at: u32| [[0, 0, 0, 255], [255; 4]][(at % 2) as usize];
    let cases = [
        (Size::new(101, 1), Size::new(100, 1)),
        (Size::new(1, 101), Size::new(1, 100)),
    ];
    for (size, within) in cases {
        let given = pixels(size, |x, y| stripe(x + y));
        let image = ThumbnailImage::new(size, given, within).expect("an image");
        let got = bytes(&image);
        assert!(got[0] <= 5, "{size:?}: {}", got[0]);
        assert!(got[4] >= 250, "{size:?}: {}", got[4]);
        assert!(got[50 * 4].abs_diff(128) <= 2, "{size:?}: {}", got[50 * 4]);
    }
}

#[test]
fn wrong_pixels_are_refused() {
    let new = |w, h, length| ThumbnailImage::new(Size::new(w, h), vec![0; length], ANY).err();
    assert_eq!(new(0, 5, 0), Some(ThumbnailError::Empty));
    assert_eq!(new(5, 0, 0), Some(ThumbnailError::Empty));
    assert_eq!(new(2, 2, 15), Some(ThumbnailError::WrongLength));
    assert_eq!(new(2, 2, 17), Some(ThumbnailError::WrongLength));
    // Four times this is zero in 32 bits, and the last one is over 64 bits.
    assert_eq!(new(1 << 15, 1 << 15, 0), Some(ThumbnailError::TooLarge));
    assert_eq!(new(u32::MAX, u32::MAX, 0), Some(ThumbnailError::TooLarge));
    assert_eq!(new(8192, 8193, 0), Some(ThumbnailError::TooLarge));
    assert_eq!(new(8192, 8192, 0), Some(ThumbnailError::WrongLength));
}

// ---- loading ---------------------------------------------------------------

#[test]
fn an_image_is_decoded_on_another_thread_to_the_given_size() {
    let (sender, receiver) = mpsc::channel();
    let within = ThumbnailImage::pixels_for([100.0, 50.0], 2.0);
    let got = block_on(decoded(within, move |within| {
        sender.send((thread::current().id(), within)).expect("sent");
        // As a decoder that cannot scale.
        let size = Size::new(400, 400);
        Some((size, pixels(size, |_, _| RED)))
    }));
    let Thumbnail::Ready(image) = &got else {
        panic!("{got:?}");
    };
    assert_eq!(image.size(), Size::new(100, 100));
    let (id, within) = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("a decode");
    assert_ne!(id, thread::current().id());
    assert_eq!(within, Size::new(200, 100));
}

#[test]
fn a_decode_that_fails_in_any_way_gives_the_failed_state() {
    let failed = |got: Thumbnail| assert!(matches!(got, Thumbnail::Failed), "{got:?}");
    failed(block_on(decoded(ANY, |_| None)));
    failed(block_on(decoded(ANY, |_| {
        Some((Size::new(3, 3), vec![0; 5]))
    })));
    failed(block_on(decoded(ANY, |_| panic!("a bug in the decoder"))));
}

// ---- the widget ------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct Pressed;

const BOX: Size = Size::new(160.0, 100.0);
const ROOM: Size = Size::new(300.0, 200.0);
const PAD: f32 = 40.0;
const GROUND: iced::Color = iced::Color::BLACK;

fn page(
    t: &Theme,
    cx: Chrome,
    shown: &Thumbnail,
    size: Size,
    on_press: Option<Pressed>,
) -> Element<'static, Pressed> {
    container_of(thumbnail(t, cx, shown, size, on_press))
        .padding(PAD)
        .into()
}

fn app(t: &Theme, cx: Chrome, shown: &Thumbnail, on_press: Option<Pressed>) -> App<Pressed> {
    App::new(ROOM, page(&embedded_face(t), cx, shown, BOX, on_press))
}

/// The part of the picture that is `color`.
fn extent(shot: &Shot, color: [u8; 4]) -> Option<Rectangle> {
    let height = shot.pixels.len() / 4 / shot.width;
    let mut found: Option<Rectangle> = None;
    for y in 0..height {
        for x in 0..shot.width {
            let at = Point::new(x as f32, y as f32);
            if shot.at(at) == color {
                let pixel = Rectangle::new(at, Size::new(1.0, 1.0));
                found = Some(found.map_or(pixel, |all| all.union(&pixel)));
            }
        }
    }
    found
}

#[test]
fn the_whole_image_is_shown_in_the_middle_and_never_enlarged() {
    let t = Theme::default();
    let cases = [
        // As wide as the box, as high as the box, and of its shape.
        ((320, 100), (160.0, 50.0)),
        ((100, 200), (50.0, 100.0)),
        ((320, 200), (160.0, 100.0)),
        // Small ones keep their size.
        ((40, 20), (40.0, 20.0)),
        ((1, 1), (1.0, 1.0)),
        ((1600, 40), (160.0, 4.0)),
    ];
    for ((w, h), (shown_w, shown_h)) in cases {
        let mut app = app(&t, Chrome::Window, &plain(w, h), None);
        let shot = app.draw(GROUND, None);
        let got = extent(&shot, RED).unwrap_or_else(|| panic!("{w}x{h} is not there"));
        let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
        assert!(near(got.width, shown_w), "{w}x{h}: {got:?}");
        assert!(near(got.height, shown_h), "{w}x{h}: {got:?}");
        assert!(near(got.center_x(), PAD + 80.0), "{w}x{h}: {got:?}");
        assert!(near(got.center_y(), PAD + 50.0), "{w}x{h}: {got:?}");
    }
}

#[test]
fn an_image_stays_in_its_box_at_any_place() {
    let t = Theme::default();
    let ground = [0, 0, 0, 255];
    for (w, h) in [(160, 100), (320, 200), (37, 100), (160, 9), (333, 211)] {
        for pad in [40.0, 40.3, 40.5, 40.8] {
            let content = thumbnail(&t, Chrome::Window, &plain(w, h), BOX, None::<Pressed>);
            let mut app = App::new(ROOM, container_of(content).padding(pad));
            let shot = app.draw(GROUND, None);
            for (i, pixel) in shot.pixels.chunks(4).enumerate() {
                let x = (i % shot.width) as f32 + 0.5;
                let y = (i / shot.width) as f32 + 0.5;
                let near = Rectangle::new(Point::new(pad, pad), BOX).expand(0.6);
                if !near.contains(Point::new(x, y)) {
                    assert_eq!(pixel, ground, "{w}x{h} at {pad} spills at {x},{y}");
                }
            }
        }
    }
}

/// A strip that would be less than a pixel high still shows.
#[test]
fn a_very_long_image_that_was_scaled_for_the_box_is_visible() {
    let long = Size::new(8000, 4);
    let within = ThumbnailImage::pixels_for(BOX, 1.0);
    let shown = ThumbnailImage::new(long, pixels(long, |_, _| RED), within).into();
    let shot = app(&Theme::default(), Chrome::Window, &shown, None).draw(GROUND, None);
    let got = extent(&shot, RED).expect("the image");
    assert_eq!(got.size(), Size::new(160.0, 1.0));
}

#[test]
fn the_rest_of_the_box_is_sunken() {
    for (t, cx) in every_theme_and_chrome() {
        let surface = t.ground(cx).surface;
        let want = surface.sunken.over(surface.base);
        let mut app = app(&t, cx, &plain(10, 10), None);
        let got = app
            .draw(surface.base.into_iced(), None)
            .at(Point::new(PAD + 80.0, PAD + 20.0));
        for (got, want) in got.into_iter().zip([want.r, want.g, want.b]) {
            assert!(got.abs_diff(want) <= 1, "{} {cx:?}", t.id);
        }
    }
}

/// Black or white on a see-through ground shows in a light and a dark theme.
#[test]
fn a_translucent_image_lies_over_a_checker() {
    let size = Size::new(160, 60);
    let image = |alpha: u8| -> Thumbnail {
        ThumbnailImage::new(size, pixels(size, |_, _| [255, 0, 0, alpha]), ANY).into()
    };
    for (t, cx) in every_theme_and_chrome() {
        let tones = |shown: &Thumbnail, y: f32| {
            let ground = t.ground(cx).surface.base.into_iced();
            let shot = app(&t, cx, shown, None).draw(ground, None);
            let mut tones: Vec<_> = (0..40)
                .map(|x| shot.at(Point::new(PAD + 60.0 + x as f32, PAD + y)))
                .collect();
            tones.sort_unstable();
            tones.dedup();
            tones.len()
        };
        assert!(tones(&image(0), 50.0) >= 2, "{} {cx:?}", t.id);
        assert_eq!(tones(&image(0), 10.0), 1, "only behind the image");
        assert_eq!(tones(&image(255), 50.0), 1, "{} {cx:?}", t.id);
    }
}

#[test]
fn the_checker_stays_in_the_image_and_out_of_the_corners() {
    let t = Theme::classic(Mode::Light);
    let bounds = Rectangle::new(Point::new(10.0, 10.0), BOX);
    let radius = t.geometry.radius.tile;
    assert!(radius > 0.0);
    // One that fills the box, one that does not, and a small one.
    for (w, h) in [(320, 200), (320, 100), (30, 30)] {
        let checker = Checker::new(&t, Chrome::Window, Size::new(w, h));
        let squares: Vec<_> = checker.squares(bounds).collect();
        assert!(squares.len() > 2, "{w}x{h}");
        for square in &squares {
            assert!(square.is_within(&bounds), "{w}x{h}: {square:?}");
            let corner = Rectangle::new(bounds.position(), Size::new(radius, radius));
            assert!(!square.intersects(&corner), "{w}x{h}: {square:?}");
        }
    }
    // A large box does not take more of them.
    let checker = Checker::new(&t, Chrome::Window, Size::new(2048, 2048));
    let large = Rectangle::with_size(Size::new(2000.0, 2000.0));
    assert!(checker.squares(large).count() <= 512);
}

#[test]
fn the_box_keeps_its_size_in_every_state() {
    let t = Theme::default();
    for on_press in [None, Some(Pressed)] {
        let sizes = [
            Thumbnail::Loading,
            Thumbnail::Failed,
            plain(10, 10),
            plain(900, 20),
        ]
        .map(|shown| {
            app(&t, Chrome::Window, &shown, on_press.clone())
                .node
                .size()
        });
        assert!(sizes.iter().all(|size| *size == sizes[0]), "{sizes:?}");
        if on_press.is_none() {
            assert_eq!(sizes[0], BOX + Size::new(2.0 * PAD, 2.0 * PAD));
        }
    }
}

/// The style guide's size for a large preview (section 8, "Thumbnail").
#[test]
fn a_large_preview_fits_the_narrowest_pane_with_its_focus_ring() {
    for (t, cx) in every_theme_and_chrome() {
        let stroke = t.geometry.stroke;
        let ring_space = if stroke.ring_offset > 0.0 {
            stroke.ring_offset
        } else {
            stroke.ring
        };
        let around = t.sizes.gap_tight + ring_space + stroke.ring;
        let width = t.sizes.pane_min_width - 2.0 * around;
        let size = Size::new(width, width * 9.0 / 16.0);
        assert_eq!(size, Size::new(224.0, 126.0), "{}", t.id);

        let shown = plain(1600, 900);
        let preview = thumbnail(&t, cx, &shown, size, Some(Pressed));
        // More room than a pane has, so that nothing is squeezed into it.
        let app = App::new(Size::new(400.0, 400.0), preview);
        // The frame and the ring's room take all of the rest, and no more.
        assert_eq!(
            app.node.size().width,
            t.sizes.pane_min_width,
            "{} {cx:?}",
            t.id
        );
    }
}

#[test]
fn a_box_of_no_size_draws_no_image() {
    let t = Theme::default();
    let clear = Size::new(4, 4);
    let clear = ThumbnailImage::new(clear, pixels(clear, |_, _| [255, 0, 0, 9]), ANY).into();
    for size in [[0.0, 0.0], [-5.0, 20.0], [f32::NAN, 20.0]] {
        for shown in [
            &Thumbnail::Loading,
            &Thumbnail::Failed,
            &plain(9, 9),
            &clear,
        ] {
            let mut app = App::new(ROOM, page(&t, Chrome::Window, shown, size.into(), None));
            assert_eq!(app.node.size().width, 2.0 * PAD, "{size:?}");
            assert_eq!(extent(&app.draw(GROUND, None), RED), None, "{size:?}");
        }
    }
}

#[test]
fn loading_and_failed_say_so_in_words() {
    let words = |shown: &Thumbnail, size: Size| {
        let t = embedded_face(&Theme::default());
        let mut app = App::new(ROOM, page(&t, Chrome::Window, shown, size, None));
        let seen = app.seen();
        seen.texts
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    };
    let none: Vec<String> = Vec::new();
    assert_eq!(words(&Thumbnail::Loading, BOX), ["Loading…"]);
    assert_eq!(words(&Thumbnail::Failed, BOX), ["Can't read image"]);
    assert_eq!(words(&plain(5, 5), BOX), none);
    // A file grid at its smallest step still has the words; an icon does not.
    let step = Theme::default().sizes.zoom_step(0).grid_tile;
    assert_eq!(words(&Thumbnail::Failed, Size::new(step, step)).len(), 1);
    for small in [Size::new(32.0, 32.0), Size::new(200.0, 40.0)] {
        assert_eq!(words(&Thumbnail::Failed, small), none);
    }
}

#[test]
fn the_words_fit_in_the_smallest_tile() {
    for mode in [Mode::Light, Mode::Dark] {
        for t in [Theme::index(mode), Theme::classic(mode)] {
            let t = embedded_face(&t);
            let step = t.sizes.zoom_step(0).grid_tile;
            let tile = Rectangle::new(Point::new(PAD, PAD), Size::new(step, step));
            for shown in [Thumbnail::Loading, Thumbnail::Failed] {
                let content = page(&t, Chrome::Window, &shown, tile.size(), None);
                let mut app = App::new(ROOM, content);
                let (text, bounds) = app.seen().texts.remove(0);
                assert!(bounds.is_within(&tile), "{} {text}: {bounds:?}", t.id);
            }
        }
    }
}

/// Without the words, the shape alone tells the two states apart.
#[test]
fn the_icons_of_loading_and_failed_differ() {
    let t = Theme::default();
    let shot = |shown| {
        let content = page(&t, Chrome::Window, &shown, Size::new(32.0, 32.0), None);
        App::new(ROOM, content).draw(GROUND, None).pixels
    };
    assert_ne!(shot(Thumbnail::Loading), shot(Thumbnail::Failed));
}

#[test]
fn no_state_asks_for_a_frame() {
    use iced::advanced::{clipboard, Layout, Shell};
    use iced::window::{Event as WindowEvent, RedrawRequest};

    let t = Theme::default();
    for shown in [Thumbnail::Loading, plain(50, 50), Thumbnail::Failed] {
        let mut app = app(&t, Chrome::Window, &shown, Some(Pressed));
        let now = std::time::Instant::now();
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        app.element.as_widget_mut().update(
            &mut app.tree,
            &Event::Window(WindowEvent::RedrawRequested(now)),
            Layout::new(&app.node),
            mouse::Cursor::Unavailable,
            &app.renderer,
            &mut clipboard::Null,
            &mut shell,
            &Rectangle::with_size(ROOM),
        );
        assert_eq!(shell.redraw_request(), RedrawRequest::Wait, "{shown:?}");
    }
}

// ---- pressing --------------------------------------------------------------

#[test]
fn only_a_thumbnail_that_can_be_pressed_is_a_focus_stop() {
    let t = Theme::default();
    for shown in [Thumbnail::Loading, plain(50, 50), Thumbnail::Failed] {
        let mut still = app(&t, Chrome::Window, &shown, None);
        assert_eq!(still.stops(), (None, 0));
        assert_eq!(still.click(Point::new(PAD + 20.0, PAD + 20.0)), []);

        let mut live = app(&t, Chrome::Window, &shown, Some(Pressed));
        assert_eq!(live.stops(), (None, 1));
    }
}

#[test]
fn tab_reaches_it_and_enter_and_space_press_it() {
    let t = Theme::default();
    let content = column_of![
        text_input("", ""),
        thumbnail(&t, Chrome::Window, &plain(50, 50), BOX, Some(Pressed)),
    ];
    let mut app = App::new(ROOM, content);
    assert_eq!(app.press(Named::Enter), []);
    app.tab();
    app.tab();
    assert_eq!(app.stops(), (Some(1), 2));
    for key in [Named::Enter, Named::Space] {
        assert_eq!(app.press(key), [Pressed], "{key:?}");
        assert!(app.captured);
        let none = Modifiers::empty();
        assert_eq!(app.press_with(key, none, true), [], "a held key");
        assert_eq!(app.press_with(key, Modifiers::CTRL, false), []);
    }
    for key in [Named::ArrowDown, Named::Escape, Named::Tab] {
        assert_eq!(app.press(key), []);
        assert!(!app.captured, "{key:?} is the app's");
    }
}

#[test]
fn a_click_and_a_tap_press_it_and_give_it_the_focus() {
    let t = Theme::default();
    let at = Point::new(PAD + 60.0, PAD + 40.0);
    let mut clicked = app(&t, Chrome::Window, &plain(50, 50), Some(Pressed));
    assert_eq!(clicked.click(at), [Pressed]);
    assert_eq!(clicked.stops().0, Some(0));
    assert_eq!(clicked.click(Point::new(2.0, 2.0)), []);
    assert_eq!(clicked.stops().0, None);
    let mut tapped = app(&t, Chrome::Window, &plain(50, 50), Some(Pressed));
    assert_eq!(tapped.tap(at), [Pressed]);
}

#[test]
fn the_focus_stays_when_the_image_arrives() {
    let t = Theme::default();
    let mut app = app(&t, Chrome::Window, &Thumbnail::Loading, Some(Pressed));
    app.tab();
    for shown in [plain(50, 50), Thumbnail::Failed, Thumbnail::Loading] {
        app.show(page(&t, Chrome::Window, &shown, BOX, Some(Pressed)));
        assert_eq!(app.stops().0, Some(0));
        assert_eq!(app.press(Named::Enter), [Pressed]);
    }
}

/// The image fills the box, so the ring must have clear space beside it.
#[test]
fn the_focus_ring_goes_all_the_way_round_and_clear_of_the_image() {
    for (t, cx) in every_theme_and_chrome() {
        let g = t.ground(cx);
        let ground = g.surface.base.into_iced();
        let mut app = app(&t, cx, &plain(160, 100), Some(Pressed));
        let before = app.draw(ground, None);
        app.tab();
        let after = app.draw(ground, None);
        let focus = g.interaction.focus;
        let ring = [focus.r, focus.g, focus.b, 255];
        let image = extent(&after, RED).expect("the image");
        assert_eq!(extent(&before, RED), Some(image), "nothing moves");

        // From the image outward: clear space, then a ring of two or more.
        let walk = |start: Point, dx: f32, dy: f32| {
            let is_ring = |i: &f32| after.at(start + iced::Vector::new(dx * i, dy * i)) == ring;
            let steps: Vec<_> = (1..=12).map(|i| i as f32).collect();
            let first = steps.iter().position(is_ring).expect("a ring");
            let thick = steps[first..].iter().take_while(|i| is_ring(i)).count();
            assert!(first >= 1, "{} {cx:?}: it touches the image", t.id);
            assert!(thick >= 2, "{} {cx:?}: {thick} px", t.id);
        };
        let (left, right) = (image.x, image.x + image.width - 1.0);
        let (top, bottom) = (image.y, image.y + image.height - 1.0);
        walk(Point::new(left, image.center_y()), -1.0, 0.0);
        walk(Point::new(right, image.center_y()), 1.0, 0.0);
        walk(Point::new(image.center_x(), top), 0.0, -1.0);
        walk(Point::new(image.center_x(), bottom), 0.0, 1.0);
    }
}

#[test]
fn the_pointer_shows_beside_an_image_that_fills_the_box() {
    for (t, cx) in every_theme_and_chrome() {
        let ground = t.ground(cx).surface.base.into_iced();
        let mut app = app(&t, cx, &plain(160, 100), Some(Pressed));
        let rest = app.draw(ground, None).pixels;
        let over = Point::new(PAD + 60.0, PAD + 40.0);
        let hover = app.draw(ground, Some(over)).pixels;
        assert_ne!(rest, hover, "{} {cx:?}", t.id);
        let down = mouse::Event::ButtonPressed(mouse::Button::Left);
        app.send(Event::Mouse(down), Some(over));
        assert_ne!(hover, app.draw(ground, Some(over)).pixels);
    }
}

#[test]
fn a_box_with_an_infinite_side_draws_without_a_panic() {
    let t = embedded_face(&Theme::default());
    let shown = plain(10, 10);
    let inf = f32::INFINITY;
    for size in [[inf, inf], [inf, 80.0], [80.0, inf], [-inf, inf]] {
        for on_press in [None, Some(Pressed)] {
            let page = thumbnail(&t, Chrome::Window, &shown, size, on_press);
            let page = iced::widget::scrollable(page).direction(both_ways());
            let mut app = App::new(ROOM, page);
            app.draw(GROUND, None);
        }
    }
}

fn both_ways() -> iced::widget::scrollable::Direction {
    use iced::widget::scrollable::{Direction, Scrollbar};
    Direction::Both {
        vertical: Scrollbar::new(),
        horizontal: Scrollbar::new(),
    }
}
