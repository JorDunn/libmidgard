//! The font families that are installed on the system: [`FontFamilies`].
//!
//! iced reads the system's fonts once, before it draws its first text, and
//! keeps them in one database for the life of the app. The list comes from that
//! database, so it holds what the app can draw. A font that is installed later
//! appears after the app starts again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::thread;

use iced::advanced::graphics::text::{cosmic_text::fontdb, font_system};
use iced::futures::channel::oneshot;
use iced::Task;

/// The installed font families, sorted without regard to case, each once.
///
/// [`installed`](Self::installed) reads them. It is a [`Task`], so an app cannot
/// stop its window to wait for them. Keep the result
/// in the app's state: a clone is cheap.
///
/// A family is there under its English name, or its first name if it has none
/// in English. [`contains`](Self::contains) knows its names in other languages
/// too. A name is compared as it is written, as iced does when it looks for a
/// font: `inter` is not `Inter`.
///
/// Not in the list are the generic names, such as `sans-serif`, which are no
/// families, and fonts that an app loads from its own bytes, which no other app
/// can use.
///
/// ```no_run
/// use iced::Task;
/// use midgard::fonts::FontFamilies;
///
/// #[derive(Debug, Clone)]
/// enum Message {
///     Fonts(FontFamilies),
/// }
///
/// struct App {
///     fonts: Option<FontFamilies>,
/// }
///
/// fn new() -> (App, Task<Message>) {
///     (App { fonts: None }, FontFamilies::installed().map(Message::Fonts))
/// }
/// ```
#[derive(Debug, Clone, Default, Eq)]
pub struct FontFamilies(Arc<[Family]>);

#[derive(Debug, PartialEq, Eq)]
struct Family {
    name: String,
    /// Its names in other languages.
    others: Vec<String>,
}

impl Family {
    fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(&self.name)
            .chain(&self.others)
            .map(String::as_str)
    }
}

impl PartialEq for FontFamilies {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl FontFamilies {
    /// Reads the installed families on a thread of its own, and gives them once.
    ///
    /// An app that calls this before iced has drawn any text also reads the
    /// fonts themselves there, which can take a second. Otherwise the thread
    /// holds iced's font database for a moment, to copy the names.
    pub fn installed() -> Task<Self> {
        // The thread always answers, unless it panics. Then there is no list,
        // which is not the same as an empty one.
        Task::future(read_on_a_thread(read))
            .then(|read| read.map_or_else(|_| Task::none(), Task::done))
    }

    /// The names, in order.
    pub fn names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.0.iter().map(|family| family.name.as_str())
    }

    /// Whether `name` is an installed family, in any language that the font has
    /// a name in.
    pub fn contains(&self, name: &str) -> bool {
        self.position(name).is_some()
    }

    /// The place of the family with this name in [`names`](Self::names).
    pub(crate) fn position(&self, name: &str) -> Option<usize> {
        self.0
            .iter()
            .position(|family| family.names().any(|known| known == name))
    }

    pub(crate) fn name(&self, index: usize) -> &str {
        &self.0[index].name
    }

    /// The places of the families that have every word of `query` in one of
    /// their names, without regard to case.
    pub(crate) fn search(&self, query: &str) -> Vec<usize> {
        let query = query.to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let fits = |family: &Family| {
            family.names().any(|name| {
                let name = name.to_lowercase();
                words.iter().all(|word| name.contains(word))
            })
        };
        let families = self.0.iter().enumerate();
        families
            .filter_map(|(i, family)| fits(family).then_some(i))
            .collect()
    }

    /// Makes the list from the names of each face, the main one first.
    fn of_faces(faces: impl IntoIterator<Item = Vec<String>>) -> Self {
        let mut families = BTreeMap::<String, BTreeSet<String>>::new();
        for face in faces {
            let mut names = face.into_iter().filter(|name| !name.trim().is_empty());
            if let Some(name) = names.next() {
                families.entry(name).or_default().extend(names);
            }
        }
        let mut families: Vec<_> = families
            .into_iter()
            .map(|(name, mut others)| {
                others.remove(&name);
                let others = others.into_iter().collect();
                Family { name, others }
            })
            .collect();
        // The names were in order by case, which stays for two that differ in
        // nothing else.
        families.sort_by_cached_key(|family| family.name.to_lowercase());
        Self(families.into())
    }
}

/// A list of an app's own, for a test or a preview. It is sorted, and each name
/// is in it once.
impl<S: Into<String>> FromIterator<S> for FontFamilies {
    fn from_iter<I: IntoIterator<Item = S>>(names: I) -> Self {
        Self::of_faces(names.into_iter().map(|name| vec![name.into()]))
    }
}

/// Runs `read` on a thread of its own. The receiver gets nothing if it panics.
pub(crate) fn read_on_a_thread<T: Send + 'static>(
    read: impl FnOnce() -> T + Send + 'static,
) -> oneshot::Receiver<T> {
    let (sender, receiver) = oneshot::channel();
    thread::spawn(move || sender.send(read()));
    receiver
}

/// Copies the names from iced's font database. Drawing waits for the lock, so
/// all other work comes after it.
fn read() -> FontFamilies {
    let faces: Vec<Vec<String>> = {
        let mut system = font_system().write().expect("the font system");
        let faces = system.raw().db().faces();
        faces
            .filter(|face| !matches!(face.source, fontdb::Source::Binary(_)))
            .map(|face| face.families.iter().map(|(name, _)| name.clone()).collect())
            .collect()
    };
    FontFamilies::of_faces(faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    use iced::futures::executor::block_on;

    fn names(list: &FontFamilies) -> Vec<&str> {
        list.names().collect()
    }

    fn face(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn families_are_sorted_without_regard_to_case_and_each_is_there_once() {
        let list: FontFamilies = ["fira", "Zed", "Inter", "Arial", "Inter", "Fira", ""]
            .into_iter()
            .collect();
        assert_eq!(names(&list), ["Arial", "Fira", "fira", "Inter", "Zed"]);
        assert!(!list.contains(""));
    }

    #[test]
    fn a_family_is_found_by_its_name_in_any_language() {
        let list = FontFamilies::of_faces([
            face(&["Source Han Sans", "源ノ角ゴシック"]),
            face(&["Source Han Sans", "본고딕", "Source Han Sans"]),
            face(&["Inter"]),
        ]);
        assert_eq!(names(&list), ["Inter", "Source Han Sans"]);
        for name in ["Source Han Sans", "源ノ角ゴシック", "본고딕"] {
            assert_eq!(list.position(name), Some(1), "{name}");
        }
        assert!(!list.contains("inter"), "iced would not find it");
        assert_eq!(list.search("고딕"), [1]);
    }

    #[test]
    fn a_search_takes_words_in_any_order_and_case() {
        let list: FontFamilies = ["Noto Sans Mono", "Noto Serif", "DejaVu Sans Mono"]
            .into_iter()
            .collect();
        assert_eq!(names(&list)[0], "DejaVu Sans Mono");
        assert_eq!(list.search("  "), [0, 1, 2]);
        assert_eq!(list.search("MONO"), [0, 1]);
        assert_eq!(list.search("mono noto"), [1]);
        assert_eq!(list.search("nothing"), []);
    }

    #[test]
    fn a_font_from_bytes_is_not_installed() {
        // iced loads these two from bytes; the second is a test feature.
        let list = read();
        assert!(!list.contains("Iced-Icons"));
        let mut system = font_system().write().expect("the font system");
        let faces = system.raw().db().faces();
        let installed: BTreeSet<_> = faces
            .filter(|face| !matches!(face.source, fontdb::Source::Binary(_)))
            .map(|face| face.families[0].0.clone())
            .collect();
        assert_eq!(list.names().count(), installed.len());
        assert!(installed.iter().all(|name| list.contains(name)));
    }

    #[test]
    fn the_fonts_are_read_on_another_thread() {
        let here = thread::current().id();
        let there = block_on(read_on_a_thread(|| thread::current().id()));
        assert_ne!(there, Ok(here));
        assert_eq!(block_on(read_on_a_thread(read)), Ok(read()));
    }
}
