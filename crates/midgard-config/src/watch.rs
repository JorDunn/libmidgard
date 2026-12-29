//! Following `config.toml` while an app runs.
//!
//! `Config::watch` places the inotify watches before it returns, so no later
//! change is lost. A thread with a single-thread tokio runtime then waits for
//! events about the file, waits out the debounce, places the watches again
//! (folders may have come or gone) and reads the file. The order matters: a
//! change made after the watches are placed gives an event, and one made
//! before is in the file that is read.
//!
//! A program that saves in place empties the file and then writes it. Emptying
//! gives no event, so a read can find half a save and no sign of it. A read
//! that may be one is not reported. The watcher waits for the end of the save,
//! which does give an event, and reads again. If the file stays as it is, it
//! was no half save, and it is reported after all. See [`Doubt`].

use std::future::{poll_fn, Future};
use std::io::{self, ErrorKind};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

use inotify::Inotify;
use serde::de::DeserializeOwned;
use tokio::io::unix::AsyncFd;
use tokio::io::Interest;
use tokio::sync::mpsc;

use crate::config::parse;
use crate::{Config, ConfigError, Loaded};

mod folders;

use folders::Folders;

/// One save causes several file events. Those that arrive this soon after the
/// first are answered with one read. The same time as `midgard::live`.
const DEBOUNCE: Duration = Duration::from_millis(100);

/// How long an empty or broken file must stay as it is before the app hears
/// of it. Until then it may be a save in place that is only half done.
const HALF_SAVED: Duration = Duration::from_millis(500);

/// While saves never pause, no file stays as it is for long. After this much
/// time in doubt the news goes out all the same. It is longer for an empty or
/// broken file, so that a full one is almost sure to be seen before.
const LIMIT_WHOLE: Duration = Duration::from_millis(200);
const LIMIT_HALF_SAVED: Duration = Duration::from_secs(3);

/// What a [`Watcher`] tells a running app.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Event<T> {
    /// The app's settings changed; these are the new ones.
    Changed(T),
    /// The file has a mistake, or can no longer be followed. The settings the
    /// app has stay in force.
    ///
    /// The same error is not repeated. If the user undoes the mistake and the
    /// settings are again the ones the app has, no event follows, so show the
    /// error as a passing notice.
    Error(ConfigError),
}

/// Follows one table of `config.toml`; made by [`Config::watch`]. Dropping it
/// ends the following.
#[derive(Debug)]
pub struct Watcher<T> {
    events: mpsc::Receiver<Event<T>>,
}

impl<T> Watcher<T> {
    /// Wait for the next event. It works on any async executor, and a wait
    /// that is cancelled loses nothing.
    ///
    /// `None` means that the file is no longer followed. An
    /// [`Event::Error`] came before it and said why.
    pub async fn next(&mut self) -> Option<Event<T>> {
        self.events.recv().await
    }
}

impl Config {
    /// Follow `table` while the app runs (feature `watch`).
    ///
    /// `loaded` is what the app got from [`load`](Config::load) at start. A
    /// change made since then is reported at once.
    ///
    /// An event comes only when the app's own settings differ from the last
    /// ones, or when there is a new error. A save that changes a comment or
    /// another app's table gives none.
    ///
    /// The file and its folder do not have to exist yet, and either may be a
    /// symbolic link. Nothing is polled: the watcher sleeps until something
    /// happens in the folder or in the one that holds it, or, while the folder
    /// is missing, in the nearest one above it that exists. It reads the file
    /// only for a name that leads to it, so a change to anything else there
    /// costs no read. System files are followed in the same way.
    ///
    /// An empty or broken file may be a save that is only half done, so it is
    /// reported about half a second later than other changes.
    ///
    /// If following cannot start, the first event is a
    /// [`ConfigError::Watch`] and the watcher ends.
    ///
    /// # Limits
    ///
    /// - Relinking the folder that holds the config folder, such as
    ///   `~/.config`, or moving or relinking one further up, is not noticed
    ///   while the config folder itself exists.
    /// - A folder that this user may not list cannot be watched. That is
    ///   reported only when no other folder is left to watch; the folder that
    ///   holds it does not count. A symbolic link to such a folder is different:
    ///   the folder that holds the link is watched for the link itself, so it
    ///   counts, and nothing is reported.
    /// - If the folder that holds the config folder cannot be watched, a
    ///   config folder that is deleted while a process still uses it, such as
    ///   a shell in it, is noticed only when that process lets go.
    /// - inotify does not see changes that another machine makes on a network
    ///   file system.
    /// - A program that saves in place and stops in the middle cannot be told
    ///   from one that is done. If the file is empty or broken for more than
    ///   half a second, the app gets the defaults or the error, and the new
    ///   settings when the save ends. If what is written so far is valid, a
    ///   tenth of a second is enough. A save that first deletes the file gets
    ///   no extra time either.
    /// - While a program saves in place again and again without a pause, the
    ///   file is never quiet, and the app gets news later and less often. The
    ///   beginning of a save that is written in several parts can then show, if
    ///   it is valid. If each read finds an empty or broken file for three
    ///   seconds, the app gets the defaults or the error.
    ///
    /// Saving by renaming a finished file into place has neither problem.
    ///
    /// # In an iced app
    ///
    /// `Watcher` has no iced types. Give iced a stream made from it:
    ///
    /// ```ignore
    /// use iced::futures::{stream, Stream};
    /// use iced::Subscription;
    /// use midgard_config::{Config, Event, Loaded};
    ///
    /// /// What iced tells subscriptions apart by.
    /// struct Follow {
    ///     config: Config,
    ///     loaded: Loaded<Panel>, // from `load` at start; keep it unchanged
    /// }
    ///
    /// impl std::hash::Hash for Follow {
    ///     fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
    ///         self.config.hash(state);
    ///     }
    /// }
    ///
    /// fn events(follow: &Follow) -> impl Stream<Item = Event<Panel>> {
    ///     let watcher = follow.config.watch("panel", &follow.loaded);
    ///     stream::unfold(watcher, |mut watcher| async move {
    ///         let event = watcher.next().await?;
    ///         Some((event, watcher))
    ///     })
    /// }
    ///
    /// // In `subscription()`:
    /// Subscription::run_with(Follow { config, loaded }, events).map(Message::Config)
    /// ```
    pub fn watch<T>(&self, table: &str, loaded: &Loaded<T>) -> Watcher<T>
    where
        T: DeserializeOwned + Default + PartialEq + Clone + Send + 'static,
    {
        let (out, events) = mpsc::channel(8);
        let follower = Follower::new(self, table, loaded);
        if let Err(error) = start(self, follower, out.clone()) {
            // The channel is new, so there is room.
            let _ = out.try_send(Event::Error(watch_error(error)));
        }
        Watcher { events }
    }
}

fn watch_error(source: io::Error) -> ConfigError {
    ConfigError::Watch {
        source: Arc::new(source),
    }
}

/// Place the first watches, then hand over to a thread.
fn start<T>(config: &Config, follower: Follower<T>, out: mpsc::Sender<Event<T>>) -> io::Result<()>
where
    T: DeserializeOwned + Default + PartialEq + Clone + Send + 'static,
{
    let inotify = Inotify::init()?;
    let mut folders = Folders::new(&inotify, config.files.clone());
    folders.arm()?;
    std::thread::Builder::new()
        .name("midgard-config".into())
        .spawn(move || {
            let ended = tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .enable_time()
                .build()
                .and_then(|rt| {
                    rt.block_on(until_closed(&out, run(inotify, folders, follower, &out)))
                });
            if let Err(error) = ended {
                // Fails only when the app is gone, and then nobody asks.
                let _ = out.blocking_send(Event::Error(watch_error(error)));
            }
        })?;
    Ok(())
}

/// Run `work` until it ends or the app drops its [`Watcher`].
async fn until_closed<T>(
    out: &mpsc::Sender<T>,
    work: impl Future<Output = io::Result<()>>,
) -> io::Result<()> {
    let mut closed = pin!(out.closed());
    let mut work = pin!(work);
    poll_fn(|cx| match closed.as_mut().poll(cx) {
        Poll::Ready(()) => Poll::Ready(Ok(())),
        Poll::Pending => work.as_mut().poll(cx),
    })
    .await
}

async fn run<T>(
    inotify: Inotify,
    mut folders: Folders,
    mut follower: Follower<T>,
    out: &mpsc::Sender<Event<T>>,
) -> io::Result<()>
where
    T: DeserializeOwned + Default + PartialEq + Clone,
{
    let mut inotify = AsyncFd::with_interest(inotify, Interest::READABLE)?;
    let mut doubt = Doubt::default();
    loop {
        // The first read, before any event, finds a change made between
        // `load` and `watch`.
        let read = follower.read();
        let wait = doubt.wait(read.half_saved, read.age, follower.now());
        if wait.is_zero() {
            if let Some(event) = follower.news(read.found) {
                if out.send(event).await.is_err() {
                    return Ok(());
                }
            }
            change(&mut inotify, &folders).await?;
        } else {
            let timer = follower.timer(wait);
            match tokio::time::timeout(timer, change(&mut inotify, &folders)).await {
                Ok(changed) => changed?,
                Err(_no_event) => {
                    doubt.still += wait;
                    continue;
                }
            }
        }
        doubt.still = Duration::ZERO;
        tokio::time::sleep(DEBOUNCE).await;
        drain(inotify.get_mut())?;
        folders.arm()?;
    }
}

/// Wait for a change to the file.
async fn change(inotify: &mut AsyncFd<Inotify>, folders: &Folders) -> io::Result<()> {
    while !concerned(inotify, folders).await? {}
    Ok(())
}

/// Room for many events: one is 16 bytes and a file name.
const BUFFER: usize = 4096;

/// Wait for events, and say whether any was about the file.
async fn concerned(inotify: &mut AsyncFd<Inotify>, folders: &Folders) -> io::Result<bool> {
    let mut buffer = [0; BUFFER];
    let mut ready = inotify.readable_mut().await?;
    let read = ready.try_io(|fd| {
        let mut events = fd.get_mut().read_events(&mut buffer)?;
        Ok(events.any(|event| folders.concerns(&event)))
    });
    match read {
        Ok(Err(e)) if e.kind() == ErrorKind::Interrupted => Ok(false),
        Ok(read) => read,
        Err(_would_block) => Ok(false),
    }
}

/// Drop the events that are waiting. The read that follows answers them all.
fn drain(inotify: &mut Inotify) -> io::Result<()> {
    let mut buffer = [0; BUFFER];
    loop {
        match inotify.read_events(&mut buffer) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
            Err(e) => return Err(e),
        }
    }
}

/// One look at the file.
struct Read<T> {
    found: Loaded<T>,
    /// The file is empty or broken, or it changed while it was read.
    half_saved: bool,
    /// How long before the read the file was last changed. `None`: there is
    /// no file, or its time is of no use.
    age: Option<Duration>,
}

/// Decides when a read is believed.
///
/// Half a save is mostly an empty file, or one that is cut off and does not
/// parse. It can also be valid, with the app's table still to come; then only
/// the time of the last change gives it away. After an ordinary save the
/// debounce has already waited that out.
///
/// Each kind has its own limit, so that time spent on one does not make the
/// other believed too early.
#[derive(Default)]
struct Doubt {
    /// How long no event has come.
    still: Duration,
    /// The time since the first of the empty or broken reads in a row.
    half_saved: Duration,
    /// The time spent in doubt about whole files.
    whole: Duration,
    /// The last read in doubt: whether it was a half save, and when.
    last: Option<(bool, Instant)>,
}

impl Doubt {
    /// How long to wait for an event before this read is believed. Zero: it
    /// is believed now, and the next read starts afresh.
    fn wait(&mut self, half_saved: bool, age: Option<Duration>, now: Instant) -> Duration {
        if let Some((half_saved, then)) = self.last.take() {
            let spent = now.saturating_duration_since(then);
            if half_saved {
                self.half_saved += spent;
            } else {
                self.whole += spent;
            }
        }
        // Without a useful time there is only the event to go by.
        let age = age.unwrap_or(Duration::MAX);
        let (needed, quiet, spent, limit) = if half_saved {
            // Emptying gives no event, but it does change the time.
            let quiet = self.still.min(age);
            (HALF_SAVED, quiet, self.half_saved, LIMIT_HALF_SAVED)
        } else {
            self.half_saved = Duration::ZERO;
            (DEBOUNCE, age, self.whole, LIMIT_WHOLE)
        };
        if quiet >= needed || spent >= limit {
            *self = Doubt::default();
            return Duration::ZERO;
        }
        self.last = Some((half_saved, now));
        needed - quiet
    }
}

/// What the app was last told.
struct Follower<T> {
    config: Config,
    table: String,
    settings: T,
    error: Option<String>,
    /// Lets a test change the file at an exact moment around a read.
    #[cfg(test)]
    hook: Option<tests::Hook>,
}

impl<T> Follower<T>
where
    T: DeserializeOwned + Default + PartialEq + Clone,
{
    fn new(config: &Config, table: &str, loaded: &Loaded<T>) -> Follower<T> {
        Follower {
            config: config.clone(),
            table: table.into(),
            settings: loaded.settings.clone(),
            error: loaded.error.as_ref().map(ToString::to_string),
            #[cfg(test)]
            hook: None,
        }
    }

    /// The time that [`Doubt`] counts in. A test can give its own, so that a
    /// slow machine does not end a wait that the test is about.
    fn now(&self) -> Instant {
        #[cfg(test)]
        if let Some(now) = self.paced_now() {
            return now;
        }
        Instant::now()
    }

    /// How long the timer for a wait on [`Doubt`] runs. A test can give its
    /// own, so that the wait cannot run out before the test has saved.
    fn timer(&mut self, wait: Duration) -> Duration {
        #[cfg(test)]
        if let Some(timer) = self.hooked_timer(wait) {
            return timer;
        }
        wait
    }

    /// Read the file again.
    fn read(&mut self) -> Read<T> {
        #[cfg(test)]
        self.call_hook(tests::Moment::BeforeRead);
        let mut whole = true;
        let mut age = None;
        let found = self.config.open().and_then(|file| {
            let Some(mut file) = file else {
                return Ok(None);
            };
            let content = file.content();
            #[cfg(test)]
            self.call_hook(tests::Moment::AfterContent);
            // From the same open file, and after the content, so that a save
            // that starts in between shows.
            if let Ok(now) = file.file.metadata() {
                // A time in the future says nothing.
                age = now.modified().ok().and_then(|time| time.elapsed().ok());
                whole = content
                    .as_ref()
                    .is_ok_and(|bytes| !bytes.is_empty() && bytes.len() as u64 == now.len());
            }
            parse(&file.path, &content?, &self.table)
        });
        #[cfg(test)]
        self.call_hook(tests::Moment::AfterRead);
        Read {
            half_saved: !whole || found.is_err(),
            found: Loaded::new(found),
            age,
        }
    }

    /// Take over what was found. An event only for news.
    fn news(&mut self, found: Loaded<T>) -> Option<Event<T>> {
        let Loaded { settings, error } = found;
        let text = error.as_ref().map(ToString::to_string);
        let known = text == self.error;
        self.error = text;
        match error {
            Some(error) => (!known).then_some(Event::Error(error)),
            None if settings == self.settings => None,
            None => {
                self.settings = settings.clone();
                Some(Event::Changed(settings))
            }
        }
    }
}

#[cfg(test)]
mod tests;
