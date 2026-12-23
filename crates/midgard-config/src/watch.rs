//! Following `config.toml` while an app runs.
//!
//! `Config::watch` places the inotify watches before it returns, so no later
//! change is lost. A thread with a single-thread tokio runtime then waits for
//! events about the file, waits out the debounce, places the watches again
//! (folders may have come or gone) and reads the file. The order matters: a
//! change made after the watches are placed gives an event, and one made
//! before is in the file that is read.

use std::future::{poll_fn, Future};
use std::io::{self, ErrorKind};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use inotify::Inotify;
use serde::de::DeserializeOwned;
use tokio::io::unix::AsyncFd;
use tokio::io::Interest;
use tokio::sync::mpsc;

use crate::{Config, ConfigError, Loaded};

mod folders;

use folders::Folders;

/// One save causes several file events. Those that arrive this soon after the
/// first are answered with one read. The same time as `midgard::live`.
const DEBOUNCE: Duration = Duration::from_millis(100);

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
    /// happens in the folder, or, while the folder is missing, in the nearest
    /// one above it that exists. System files are followed in the same way.
    ///
    /// If following cannot start, the first event is a
    /// [`ConfigError::Watch`] and the watcher ends.
    ///
    /// # Limits
    ///
    /// - Moving or relinking a folder *above* the config folder, such as
    ///   `~/.config`, is not noticed while the config folder itself exists.
    /// - A folder that this user may not list cannot be watched. That is
    ///   reported only when no other folder is left to watch.
    /// - inotify does not see changes that another machine makes on a network
    ///   file system.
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
    loop {
        // The first read, before any event, finds a change made between
        // `load` and `watch`.
        if let Some(event) = follower.reload() {
            if out.send(event).await.is_err() {
                return Ok(());
            }
        }
        while !concerned(&mut inotify, &folders).await? {}
        tokio::time::sleep(DEBOUNCE).await;
        drain(inotify.get_mut())?;
        folders.arm()?;
    }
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

/// What the app was last told.
struct Follower<T> {
    config: Config,
    table: String,
    settings: T,
    error: Option<String>,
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
        }
    }

    /// Read the file again. An event only for news.
    fn reload(&mut self) -> Option<Event<T>> {
        let Loaded { settings, error } = self.config.load::<T>(&self.table);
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
