use std::fs::File;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use super::*;
use crate::testing::{panel, Panel, Tmp};

const USER: &str = "home/.config/midgard/config.toml";
const SYSTEM: &str = "etc/midgard/config.toml";
const BOTTOM: &str = "[panel]\nposition = \"bottom\"\n";
const LEFT: &str = "[panel]\nposition = \"left\"\n";

/// How long a test waits for an event it expects. Far more than the watcher
/// needs, because a busy machine can hold up a file write for many seconds. A
/// passing test does not wait this long.
const EXPECT: Duration = Duration::from_secs(60);
/// How long a test listens to prove that no event comes: past the debounce.
const QUIET: Duration = Duration::from_millis(300);
/// How long [`assert_quick_once`] goes on trying.
const PATIENCE: Duration = Duration::from_secs(30);

/// A moment around one read of the file, on the watcher's own thread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Moment {
    BeforeRead,
    /// The content has been read, and nothing else about the file.
    AfterContent,
    AfterRead,
}

/// Called at each moment, with the number of the read, from 1.
pub(super) struct Hook {
    reads: usize,
    call: Box<dyn FnMut(usize, Moment) + Send>,
    /// Set: [`Doubt`] counts this as the time of the first read, and each
    /// later read as [`DEBOUNCE`] after the one before.
    paced: Option<Instant>,
    /// Set: gets each wait on [`Doubt`], and says how long its timer runs.
    timer: Option<Box<dyn FnMut(Duration) -> Duration + Send>>,
}

impl<T> Follower<T>
where
    T: DeserializeOwned + Default + PartialEq + Clone,
{
    pub(super) fn call_hook(&mut self, moment: Moment) {
        if let Some(hook) = &mut self.hook {
            hook.reads += usize::from(moment == Moment::BeforeRead);
            (hook.call)(hook.reads, moment);
        }
    }

    pub(super) fn paced_now(&self) -> Option<Instant> {
        let hook = self.hook.as_ref()?;
        let reads = u32::try_from(hook.reads).unwrap();
        hook.paced.map(|start| start + DEBOUNCE * reads)
    }

    pub(super) fn hooked_timer(&mut self, wait: Duration) -> Option<Duration> {
        let timer = self.hook.as_mut()?.timer.as_mut()?;
        Some(timer(wait))
    }

    fn reload(&mut self) -> Option<Event<T>> {
        let read = self.read();
        self.news(read.found)
    }
}

impl Hook {
    fn new(call: impl FnMut(usize, Moment) + Send + 'static) -> Hook {
        Hook {
            reads: 0,
            call: Box::new(call),
            paced: None,
            timer: None,
        }
    }
}

/// A running app: its watcher, and a runtime to wait on it.
struct App {
    watcher: Watcher<Panel>,
    rt: tokio::runtime::Runtime,
}

impl App {
    fn start(tmp: &Tmp) -> App {
        let config = Config::from_env(&tmp.env());
        App::start_from(&config, &config.load("panel"))
    }

    fn start_from(config: &Config, loaded: &Loaded<Panel>) -> App {
        App::with(config.watch("panel", loaded))
    }

    /// Start with `call` run around every read.
    fn start_hooked(
        config: &Config,
        loaded: &Loaded<Panel>,
        call: impl FnMut(usize, Moment) + Send + 'static,
    ) -> App {
        App::hooked(config, loaded, Hook::new(call))
    }

    /// Like [`start_hooked`](App::start_hooked), for a save that is done
    /// within a few reads. How long the reads take then does not matter: they
    /// cannot run into the limit on doubt.
    fn start_paced(
        config: &Config,
        loaded: &Loaded<Panel>,
        call: impl FnMut(usize, Moment) + Send + 'static,
    ) -> App {
        let mut hook = Hook::new(call);
        hook.paced = Some(Instant::now());
        App::hooked(config, loaded, hook)
    }

    fn hooked(config: &Config, loaded: &Loaded<Panel>, hook: Hook) -> App {
        let (out, events) = mpsc::channel(8);
        let mut follower = Follower::new(config, "panel", loaded);
        follower.hook = Some(hook);
        start(config, follower, out).unwrap();
        App::with(Watcher { events })
    }

    fn with(watcher: Watcher<Panel>) -> App {
        App {
            watcher,
            rt: tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap(),
        }
    }

    fn wait(&mut self, time: Duration) -> Option<Event<Panel>> {
        self.rt.block_on(async {
            tokio::time::timeout(time, self.watcher.next())
                .await
                .ok()
                .map(|event| event.expect("the watcher ended"))
        })
    }

    #[track_caller]
    fn expect_change(&mut self, want: &Panel) {
        match self.wait(EXPECT) {
            Some(Event::Changed(got)) => assert_eq!(&got, want),
            other => panic!("expected {want:?}, got {other:?}"),
        }
    }

    #[track_caller]
    fn expect_quiet(&mut self) {
        let event = self.wait(QUIET);
        assert!(event.is_none(), "{event:?}");
    }
}

// What counts as a change. No watcher here, so nothing to wait for.

fn follower(tmp: &Tmp) -> Follower<Panel> {
    let config = Config::from_env(&tmp.env());
    Follower::new(&config, "panel", &config.load("panel"))
}

#[track_caller]
fn changed(event: Option<Event<Panel>>) -> Panel {
    match event {
        Some(Event::Changed(settings)) => settings,
        other => panic!("expected a change, got {other:?}"),
    }
}

#[test]
fn only_a_change_to_the_apps_own_table_counts() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut f = follower(&tmp);
    assert!(f.reload().is_none());
    tmp.write(USER, format!("# hello\n[launcher]\ncolumns = 5\n{BOTTOM}"));
    assert!(f.reload().is_none());
    tmp.write(USER, format!("[launcher]\ncolumns = 6\n{LEFT}"));
    assert_eq!(changed(f.reload()), panel("left"));
    assert!(f.reload().is_none());
}

#[test]
fn a_broken_file_keeps_the_last_good_settings_and_is_reported_once() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut f = follower(&tmp);
    tmp.write(USER, "[panel]\nposition = \n");
    let event = f.reload();
    assert!(
        matches!(
            event,
            Some(Event::Error(ConfigError::Syntax { line: 2, .. }))
        ),
        "{event:?}"
    );
    assert!(f.reload().is_none());
    // The app still has "bottom", so putting it back changes nothing.
    tmp.write(USER, BOTTOM);
    assert!(f.reload().is_none());
    // The same mistake again is a new one.
    tmp.write(USER, "[panel]\nposition = \n");
    assert!(matches!(f.reload(), Some(Event::Error(_))));
}

#[test]
fn a_bad_value_counts_only_in_the_apps_own_table() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut f = follower(&tmp);
    tmp.write(USER, format!("[launcher]\nheight = \"tall\"\n{BOTTOM}"));
    assert!(f.reload().is_none());
    tmp.write(USER, "[panel]\nheight = \"tall\"\n");
    let event = f.reload();
    assert!(
        matches!(
            event,
            Some(Event::Error(ConfigError::Value { line: 2, .. }))
        ),
        "{event:?}"
    );
}

#[test]
fn an_error_from_the_start_is_not_repeated() {
    let tmp = Tmp::new();
    tmp.write(USER, "[panel\n");
    let mut f = follower(&tmp);
    assert!(f.reload().is_none());
    tmp.write(USER, BOTTOM);
    assert_eq!(changed(f.reload()), panel("bottom"));
}

#[test]
fn removing_the_user_file_goes_back_to_the_system_file() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    tmp.write(SYSTEM, LEFT);
    let mut f = follower(&tmp);
    std::fs::remove_file(tmp.path(USER)).unwrap();
    assert_eq!(changed(f.reload()), panel("left"));
}

// Seeing the change on disk.

#[test]
fn a_file_renamed_into_place_is_seen_every_time() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
    tmp.save_atomic(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_file_written_in_place_is_seen() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    tmp.write(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn another_apps_change_is_not_reported() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    tmp.save_atomic(USER, &format!("[launcher]\ncolumns = 5\n{BOTTOM}"));
    app.expect_quiet();
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn a_mistake_and_then_a_fix_are_seen() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    tmp.save_atomic(USER, "[panel\n");
    let event = app.wait(EXPECT);
    assert!(
        matches!(event, Some(Event::Error(ConfigError::Syntax { .. }))),
        "{event:?}"
    );
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn a_file_made_in_an_existing_folder_is_seen() {
    let tmp = Tmp::new();
    std::fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
    let mut app = App::start(&tmp);
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn several_missing_folders_made_at_once_are_seen() {
    let tmp = Tmp::new();
    // Not even `home` exists.
    let mut app = App::start(&tmp);
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
    // The watch moved to the folder itself.
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn missing_folders_made_one_at_a_time_are_seen() {
    let tmp = Tmp::new();
    let mut app = App::start(&tmp);
    for dir in ["home", "home/.config", "home/.config/midgard"] {
        std::fs::create_dir(tmp.path(dir)).unwrap();
        app.expect_quiet(); // long enough for the watch to move down
    }
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_full_folder_moved_into_place_is_seen() {
    let tmp = Tmp::new();
    tmp.write("ready/.config/midgard/config.toml", BOTTOM);
    let mut app = App::start(&tmp);
    std::fs::rename(tmp.path("ready"), tmp.path("home")).unwrap();
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_folder_deleted_and_made_again_is_followed() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    std::fs::remove_dir_all(tmp.path("home")).unwrap();
    app.expect_change(&Panel::default());
    tmp.write(USER, LEFT);
    app.expect_change(&panel("left"));
    // At once, so that the watcher sees only the new folder.
    std::fs::remove_dir_all(tmp.path("home/.config/midgard")).unwrap();
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

/// The kernel reports the deletion of a folder on the folder itself only when
/// no process uses it any more, and a shell may still be in it.
#[test]
fn an_empty_folder_made_again_while_the_old_one_is_in_use_is_followed() {
    let tmp = Tmp::new();
    let folder = tmp.path("home/.config/midgard");
    std::fs::create_dir_all(&folder).unwrap();
    let mut app = App::start(&tmp);
    app.expect_quiet(); // past the first read
    let _in_use = File::open(&folder).unwrap();
    std::fs::remove_dir(&folder).unwrap();
    std::fs::create_dir(&folder).unwrap();
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
    tmp.save_atomic(USER, LEFT);
    app.expect_change(&panel("left"));
}

/// Make and remove things beside the config folder, as other programs do in
/// `~/.config`.
fn next_door(tmp: &Tmp) {
    tmp.write("home/.config/other.toml", LEFT);
    tmp.save_atomic("home/.config/other.toml", BOTTOM);
    std::fs::create_dir(tmp.path("home/.config/other")).unwrap();
    std::fs::remove_dir(tmp.path("home/.config/other")).unwrap();
    std::fs::remove_file(tmp.path("home/.config/other.toml")).unwrap();
}

#[test]
fn changes_beside_the_config_folder_cause_no_read() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let config = Config::from_env(&tmp.env());
    let loaded = config.load("panel");
    let (seen, reads) = std::sync::mpsc::channel();
    // Old enough for the first read to be believed, so that it is the only one.
    std::thread::sleep(DEBOUNCE);
    let mut app = App::start_hooked(&config, &loaded, move |read, moment| {
        if moment == Moment::AfterRead {
            seen.send(read).unwrap();
        }
    });
    assert_eq!(reads.recv_timeout(EXPECT), Ok(1));
    next_door(&tmp);
    app.expect_quiet();
    assert_eq!(reads.try_iter().count(), 0);
}

/// A running app whose first read is over, and a channel that gets the number
/// of each later one.
fn start_counting(tmp: &Tmp) -> (App, std::sync::mpsc::Receiver<usize>) {
    let config = Config::from_env(&tmp.env());
    let loaded = config.load("panel");
    let (seen, reads) = std::sync::mpsc::channel();
    // Old enough for the first read to be believed, so that it is the only one.
    std::thread::sleep(DEBOUNCE);
    let app = App::start_hooked(&config, &loaded, move |read, moment| {
        if moment == Moment::AfterRead {
            let _ = seen.send(read);
        }
    });
    assert_eq!(reads.recv_timeout(EXPECT), Ok(1));
    (app, reads)
}

/// An empty or broken file is read again after [`HALF_SAVED`], once or, if its
/// time says that it is newer than the wait, twice. Held back until the limit
/// it would be read many more times. Counted, because a busy machine can make
/// any limit in seconds too short.
#[track_caller]
fn assert_believed_soon(reads: &std::sync::mpsc::Receiver<usize>) {
    let count = reads.try_iter().count();
    assert!((2..=3).contains(&count), "{count} reads");
}

#[test]
fn changes_beside_the_config_folder_do_not_hold_a_broken_file_back() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let (mut app, reads) = start_counting(&tmp);
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            // Far more often than the time an empty file must stay as it is.
            while !done.load(Ordering::Relaxed) {
                next_door(&tmp);
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        tmp.write(USER, "");
        let event = app.wait(EXPECT);
        done.store(true, Ordering::Relaxed);
        assert!(matches!(event, Some(Event::Changed(_))), "{event:?}");
        assert_believed_soon(&reads);
    });
}

#[test]
fn moving_the_folder_that_holds_the_config_folder_is_seen() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    std::fs::rename(tmp.path("home/.config"), tmp.path("home/old")).unwrap();
    app.expect_change(&Panel::default());
    tmp.write(USER, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn a_folder_moved_away_is_followed_no_longer() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    std::fs::rename(
        tmp.path("home/.config/midgard"),
        tmp.path("home/.config/old"),
    )
    .unwrap();
    app.expect_change(&Panel::default());
    tmp.write("home/.config/old/config.toml", LEFT);
    app.expect_quiet();
    tmp.write(USER, BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn the_target_of_a_linked_file_is_followed() {
    let tmp = Tmp::new();
    tmp.write("dotfiles/midgard.toml", BOTTOM);
    tmp.write("dotfiles/new.toml", BOTTOM.replace("bottom", "right"));
    std::fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
    // Two links in a row, the first one relative, as stow makes them.
    symlink("../../link.toml", tmp.path(USER)).unwrap();
    symlink(
        tmp.path("dotfiles/midgard.toml"),
        tmp.path("home/link.toml"),
    )
    .unwrap();
    let mut app = App::start(&tmp);
    tmp.save_atomic("dotfiles/midgard.toml", LEFT);
    app.expect_change(&panel("left"));
    // Point the link at another file, as home-manager does.
    symlink(tmp.path("dotfiles/new.toml"), tmp.path("home/link.part")).unwrap();
    std::fs::rename(tmp.path("home/link.part"), tmp.path("home/link.toml")).unwrap();
    app.expect_change(&panel("right"));
    tmp.save_atomic("dotfiles/new.toml", BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_link_to_a_file_that_does_not_exist_yet_is_followed() {
    let tmp = Tmp::new();
    std::fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
    symlink(tmp.path("dotfiles/midgard/config.toml"), tmp.path(USER)).unwrap();
    let mut app = App::start(&tmp);
    tmp.write("dotfiles/midgard/config.toml", BOTTOM);
    app.expect_change(&panel("bottom"));
}

#[test]
fn a_linked_folder_is_followed() {
    let tmp = Tmp::new();
    tmp.write("one/config.toml", BOTTOM);
    tmp.write("two/config.toml", LEFT);
    std::fs::create_dir_all(tmp.path("home/.config")).unwrap();
    let folder = tmp.path("home/.config/midgard");
    symlink(tmp.path("one"), &folder).unwrap();
    let mut app = App::start(&tmp);
    tmp.save_atomic("one/config.toml", &BOTTOM.replace("bottom", "right"));
    app.expect_change(&panel("right"));
    std::fs::remove_file(&folder).unwrap();
    symlink(tmp.path("two"), &folder).unwrap();
    app.expect_change(&panel("left"));
}

#[test]
fn the_system_file_is_followed() {
    let tmp = Tmp::new();
    let config = Config::system_from_env(&tmp.env());
    let mut app = App::start_from(&config, &config.load("panel"));
    tmp.write(SYSTEM, LEFT);
    app.expect_change(&panel("left"));
}

#[test]
fn a_change_between_load_and_watch_is_seen() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let config = Config::from_env(&tmp.env());
    let loaded = config.load("panel");
    tmp.write(USER, LEFT);
    let mut app = App::start_from(&config, &loaded);
    app.expect_change(&panel("left"));
}

#[test]
fn a_watcher_that_cannot_start_says_so_and_ends() {
    // No file to look for, so no folder to watch.
    let config = Config {
        files: Vec::new(),
        ..Config::system()
    };
    let mut app = App::start_from(&config, &config.load("panel"));
    let event = app.wait(EXPECT);
    assert!(
        matches!(event, Some(Event::Error(ConfigError::Watch { .. }))),
        "{event:?}"
    );
    assert!(app.rt.block_on(app.watcher.next()).is_none());
}

// A file that is read while it is being saved in place.

/// Empties `file` just before read number `read`, writes `half` at once, and
/// the rest of `text` just after that read. So the read always finds `half`,
/// written a moment ago however slow the machine is.
fn half_saved_at(
    read: usize,
    file: std::path::PathBuf,
    half: &'static str,
    text: &'static str,
) -> impl FnMut(usize, Moment) + Send + 'static {
    let rest = text.strip_prefix(half).unwrap();
    let mut open = None;
    move |n, moment| match moment {
        Moment::BeforeRead if n == read => {
            let mut writer = File::create(&file).unwrap();
            writer.write_all(half.as_bytes()).unwrap();
            open = Some(writer);
        }
        Moment::AfterContent => {
            if let Some(writer) = &open {
                writer.set_modified(SystemTime::now()).unwrap();
            }
        }
        Moment::AfterRead => {
            if let Some(mut writer) = open.take() {
                writer.write_all(rest.as_bytes()).unwrap();
            }
        }
        _ => {}
    }
}

/// What a read can find: nothing yet, a line cut short, or valid TOML that
/// ends before the app's table.
const HALVES: [(&str, &str); 3] = [
    ("", LEFT),
    ("[panel]\nposition = \"le", LEFT),
    ("# Mine\n", "# Mine\n[panel]\nposition = \"left\"\n"),
];

#[test]
fn a_save_caught_halfway_by_the_first_read_gives_one_event() {
    for (half, text) in HALVES {
        let tmp = Tmp::new();
        tmp.write(USER, BOTTOM);
        let config = Config::from_env(&tmp.env());
        let hook = half_saved_at(1, tmp.path(USER), half, text);
        let mut app = App::start_paced(&config, &config.load("panel"), hook);
        app.expect_change(&panel("left"));
        app.expect_quiet();
    }
}

#[test]
fn a_save_caught_halfway_by_a_later_read_gives_one_event() {
    for (half, text) in HALVES {
        let tmp = Tmp::new();
        // The user's file is a link, and the save goes through it.
        tmp.write("dotfiles/midgard.toml", BOTTOM);
        std::fs::create_dir_all(tmp.path("home/.config/midgard")).unwrap();
        symlink(tmp.path("dotfiles/midgard.toml"), tmp.path(USER)).unwrap();
        let config = Config::from_env(&tmp.env());
        let mut half_saved = half_saved_at(2, tmp.path(USER), half, text);
        let file = tmp.path(USER);
        let hook = move |read, moment| {
            half_saved(read, moment);
            if (read, moment) == (1, Moment::AfterRead) {
                // Makes the watcher read again, just as the next save starts.
                std::fs::write(&file, BOTTOM.replace("bottom", "right")).unwrap();
            }
        };
        let mut app = App::start_paced(&config, &config.load("panel"), hook);
        app.expect_change(&panel("left"));
        app.expect_quiet();
    }
}

#[test]
fn a_system_file_caught_halfway_gives_one_event() {
    let tmp = Tmp::new();
    tmp.write(SYSTEM, BOTTOM);
    let config = Config::system_from_env(&tmp.env());
    let hook = half_saved_at(1, tmp.path(SYSTEM), "", LEFT);
    let mut app = App::start_paced(&config, &config.load("panel"), hook);
    app.expect_change(&panel("left"));
    app.expect_quiet();
}

/// The pause is real, but the wait that it falls in does not run out before the
/// save is done, however slow the machine is. That the wait is long enough for
/// a writer's pause is what the test reads from the timer.
#[test]
fn a_writer_that_pauses_after_emptying_the_file_gives_one_event() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let config = Config::from_env(&tmp.env());
    let loaded = config.load("panel");
    let mut writer = File::create(tmp.path(USER)).unwrap();
    let (asked, waits) = std::sync::mpsc::channel();
    let mut first = true;
    let mut hook = Hook::new(|_, _| {});
    hook.timer = Some(Box::new(move |wait| {
        if std::mem::take(&mut first) {
            let _ = asked.send(wait);
            EXPECT * 2
        } else {
            wait
        }
    }));
    let mut app = App::hooked(&config, &loaded, hook);
    assert_eq!(waits.recv_timeout(EXPECT), Ok(HALF_SAVED));
    let pause = app.wait(HALF_SAVED / 3);
    assert!(pause.is_none(), "{pause:?}");
    writer.write_all(LEFT.as_bytes()).unwrap();
    drop(writer);
    app.expect_change(&panel("left"));
    app.expect_quiet();
}

// How soon the news comes. Only real time can tell.

/// Passes as soon as one `attempt` takes less than `limit`. A busy machine
/// makes some attempts slow, but a watcher that waits too long makes every one
/// slow.
#[track_caller]
fn assert_quick_once(limit: Duration, mut attempt: impl FnMut() -> Duration) {
    let end = Instant::now() + PATIENCE;
    let mut best = Duration::MAX;
    for tries in 1.. {
        best = best.min(attempt());
        if best < limit {
            return;
        }
        // A few tries even if one of them took all the time.
        assert!(
            tries < 3 || Instant::now() < end,
            "the quickest of {tries} tries took {best:?}, not under {limit:?}"
        );
    }
}

/// How long after `save` the app gets `want`. The time that the save takes is
/// not counted.
#[track_caller]
fn time_to(app: &mut App, want: &Panel, save: impl FnOnce()) -> Duration {
    save();
    let saved = Instant::now();
    app.expect_change(want);
    saved.elapsed()
}

#[test]
fn a_save_is_reported_soon() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    let mut next = ["left", "bottom"].into_iter().cycle();
    assert_quick_once(DEBOUNCE * 4, || {
        let position = next.next().unwrap();
        let text = BOTTOM.replace("bottom", position);
        time_to(&mut app, &panel(position), || tmp.save_atomic(USER, &text))
    });
}

#[test]
fn an_empty_file_is_reported_soon() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let mut app = App::start(&tmp);
    let mut first = true;
    assert_quick_once(HALF_SAVED * 2, || {
        if !std::mem::take(&mut first) {
            tmp.save_atomic(USER, BOTTOM);
            app.expect_change(&panel("bottom"));
        }
        time_to(&mut app, &Panel::default(), || tmp.write(USER, ""))
    });
}

#[test]
fn a_file_that_stays_empty_gives_the_defaults() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let (mut app, reads) = start_counting(&tmp);
    tmp.write(USER, "");
    app.expect_change(&Panel::default());
    assert_believed_soon(&reads);
    app.expect_quiet();
}

#[test]
fn a_file_that_stays_broken_gives_its_error() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let (mut app, reads) = start_counting(&tmp);
    tmp.write(USER, "[panel]\nposition = \n");
    let event = app.wait(EXPECT);
    assert!(
        matches!(
            event,
            Some(Event::Error(ConfigError::Syntax { line: 2, .. }))
        ),
        "{event:?}"
    );
    assert_believed_soon(&reads);
    app.expect_quiet();
}

#[test]
fn nothing_is_read_while_the_file_is_quiet() {
    // Also for a file that is empty or broken, and so was looked at twice.
    for text in [LEFT, "", "[panel\n"] {
        let tmp = Tmp::new();
        tmp.write(USER, BOTTOM);
        let config = Config::from_env(&tmp.env());
        let loaded = config.load("panel");
        tmp.write(USER, text);
        let (seen, reads) = std::sync::mpsc::channel();
        let mut app = App::start_hooked(&config, &loaded, move |read, _| {
            let _ = seen.send(read);
        });
        assert!(app.wait(EXPECT).is_some());
        while reads.try_recv().is_ok() {}
        let after = reads.recv_timeout(HALF_SAVED * 2);
        assert!(after.is_err(), "read number {after:?}");
    }
}

#[test]
fn saves_that_never_pause_do_not_hold_the_news_back() {
    // Each read finds a file that was changed a moment ago: good, or empty.
    for text in [LEFT, ""] {
        let tmp = Tmp::new();
        tmp.write(USER, BOTTOM);
        let config = Config::from_env(&tmp.env());
        let loaded = config.load("panel");
        let file = tmp.path(USER);
        // A save before every read and one after it, so that there is always
        // an event waiting.
        let mut app = App::start_hooked(&config, &loaded, move |_, _| {
            std::fs::write(&file, text).unwrap();
        });
        // When the news is due is `doubt_ends_whatever_the_reads_find`.
        assert!(app.wait(EXPECT).is_some(), "{text:?}");
    }
}

#[test]
fn an_ordinary_save_is_believed_at_the_first_read() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let config = Config::from_env(&tmp.env());
    let loaded = config.load("panel");
    let (seen, reads) = std::sync::mpsc::channel();
    // Let the file get old enough for the first read to be believed too.
    std::thread::sleep(DEBOUNCE);
    let file = tmp.path(USER);
    let mut app = App::start_hooked(&config, &loaded, move |read, moment| {
        if (read, moment) == (1, Moment::AfterRead) {
            std::fs::write(&file, LEFT).unwrap();
        }
        seen.send(read).unwrap();
    });
    app.expect_change(&panel("left"));
    app.expect_quiet();
    assert_eq!(reads.try_iter().max(), Some(2));
}

#[test]
fn a_half_save_counts_as_one_when_the_file_is_full_right_after_the_read() {
    // Not a cut-off line: it does not parse, so it counts as one anyway.
    for (half, text) in [HALVES[0], HALVES[2]] {
        let tmp = Tmp::new();
        tmp.write(USER, BOTTOM);
        let config = Config::from_env(&tmp.env());
        let loaded = config.load("panel");
        let file = tmp.path(USER);
        // One save after another, each caught halfway and done a moment later.
        // Many more than the reads that a whole file is given to settle, so
        // the watcher holds on until it reads a whole file.
        let hook = move |read, moment| match moment {
            Moment::BeforeRead if read <= 12 => std::fs::write(&file, half).unwrap(),
            Moment::AfterContent if read <= 12 => std::fs::write(&file, text).unwrap(),
            _ => {}
        };
        let mut app = App::start_paced(&config, &loaded, hook);
        app.expect_change(&panel("left"));
        app.expect_quiet();
    }
}

/// Reads 100 ms apart, as while saves never pause, until one is believed.
/// `half_saved` says what each read finds, by its number from 0.
fn believed_after(half_saved: impl Fn(u32) -> bool) -> Duration {
    let mut doubt = Doubt::default();
    let start = Instant::now();
    let believed = (0..1000).find(|read| {
        let now = start + DEBOUNCE * *read;
        doubt
            .wait(half_saved(*read), Some(Duration::ZERO), now)
            .is_zero()
    });
    DEBOUNCE * believed.expect("held back for ever")
}

/// "Within about a second" for a file that stays empty or broken.
#[test]
fn a_file_that_stays_half_saved_is_believed_after_one_wait() {
    const { assert!(HALF_SAVED.as_millis() <= 1000) };
    let mut doubt = Doubt::default();
    let start = Instant::now();
    assert_eq!(doubt.wait(true, Some(Duration::ZERO), start), HALF_SAVED);
    doubt.still += HALF_SAVED;
    let wait = doubt.wait(true, Some(HALF_SAVED), start + HALF_SAVED);
    assert!(wait.is_zero(), "{wait:?}");
}

#[test]
fn doubt_ends_whatever_the_reads_find() {
    assert_eq!(believed_after(|_| false), LIMIT_WHOLE);
    assert_eq!(believed_after(|_| true), LIMIT_HALF_SAVED);
    // A whole file now and then: it is the one that is believed.
    for every in 2..20 {
        let believed = believed_after(|read| read % every != 0);
        assert!(believed <= LIMIT_HALF_SAVED * 2, "{every}: {believed:?}");
        assert_eq!(believed.as_millis() % (100 * u128::from(every)), 0);
    }
}

#[test]
fn doubt_about_an_empty_file_leaves_the_time_for_a_valid_one() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let config = Config::from_env(&tmp.env());
    let loaded = config.load("panel");
    // The first read finds an empty file, and the second a valid first line.
    let mut first = half_saved_at(1, tmp.path(USER), "", BOTTOM);
    let mut second = half_saved_at(2, tmp.path(USER), HALVES[2].0, HALVES[2].1);
    let hook = move |read, moment| {
        if (read, moment) == (2, Moment::BeforeRead) {
            std::thread::sleep(DEBOUNCE * 2);
        }
        first(read, moment);
        second(read, moment);
    };
    let mut app = App::start_hooked(&config, &loaded, hook);
    app.expect_change(&panel("left"));
    app.expect_quiet();
}

#[test]
fn a_save_that_starts_as_the_wait_for_a_broken_file_ends_gives_one_event() {
    let tmp = Tmp::new();
    tmp.write(USER, BOTTOM);
    let config = Config::from_env(&tmp.env());
    let loaded = config.load("panel");
    tmp.write(USER, "[panel\n");
    // No event comes before the second read: the wait has run out.
    let hook = half_saved_at(2, tmp.path(USER), "", LEFT);
    let mut app = App::start_paced(&config, &loaded, hook);
    app.expect_change(&panel("left"));
    app.expect_quiet();
}
