//! Typing the start of a name to go to it.
//!
//! Lifted from `src/ui/dirview/typeahead.rs` of `MidgardDesktop/skidbladnir`
//! at commit `536d6cc` (`MIT OR Apache-2.0`). Later fixes there do not reach
//! this copy by themselves.

use std::ffi::OsStr;
use std::time::{Duration, Instant};

/// A longer pause between two keys starts a new search.
const PAUSE: Duration = Duration::from_millis(900);

/// What was typed so far. Nothing runs on a timer: the next key looks at the
/// time of the last one.
#[derive(Debug, Clone, Default)]
pub(super) struct TypeAhead {
    typed: String,
    last: Option<Instant>,
}

impl TypeAhead {
    /// Whether a key at `now` goes on with the search.
    pub(super) fn is_running(&self, now: Instant) -> bool {
        self.last
            .is_some_and(|last| now.saturating_duration_since(last) <= PAUSE)
    }

    /// Adds `text`, typed at `now`, and finds the name to go to, in upper or
    /// lower case alike. `names` are in the order on the screen, and `cursor`
    /// is the place of the cursor.
    ///
    /// The search starts at the cursor and goes round the end. A new search
    /// starts after the cursor, so a letter that is typed again goes to the
    /// next name with it. If no name starts with all that was typed, `text`
    /// starts a new search.
    pub(super) fn feed(
        &mut self,
        text: &str,
        now: Instant,
        names: &[&OsStr],
        cursor: Option<usize>,
    ) -> Option<usize> {
        let running = self.is_running(now);
        self.last = Some(now);
        if running {
            let longer = format!("{}{text}", self.typed);
            if let Some(found) = find(names, cursor.unwrap_or(0), &longer) {
                self.typed = longer;
                return Some(found);
            }
        }
        text.clone_into(&mut self.typed);
        find(names, cursor.map_or(0, |cursor| cursor + 1), text)
    }
}

/// The first name from `start` on, and then from the first one, that starts
/// with `typed`.
fn find(names: &[&OsStr], start: usize, typed: &str) -> Option<usize> {
    let typed = typed.to_lowercase();
    (start..names.len())
        .chain(0..start.min(names.len()))
        .find(|i| {
            let name = names[*i].to_string_lossy();
            name.to_lowercase().starts_with(&typed)
        })
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStrExt as _;

    use super::*;

    /// Types each text after its pause, and moves the cursor to what is found.
    fn typing(names: &[&str], keys: &[(&str, u64)]) -> Vec<Option<usize>> {
        let names: Vec<_> = names.iter().map(OsStr::new).collect();
        let mut search = TypeAhead::default();
        let (mut now, mut cursor) = (Instant::now(), None);
        keys.iter()
            .map(|(text, pause)| {
                now += Duration::from_millis(*pause);
                let found = search.feed(text, now, &names, cursor);
                cursor = found.or(cursor);
                found
            })
            .collect()
    }

    #[test]
    fn typing_on_narrows_the_search_and_a_pause_starts_a_new_one() {
        let names = ["desk", "Documents", "Downloads", "own"];
        let found = typing(&names, &[("d", 0), ("o", 100), ("w", 900), ("o", 901)]);
        assert_eq!(found, [Some(0), Some(1), Some(2), Some(3)]);
    }

    #[test]
    fn a_letter_typed_again_goes_to_the_next_name_and_round_the_end() {
        let found = typing(&["a", "bed", "bin"], &[("b", 0), ("b", 9), ("b", 9)]);
        assert_eq!(found, [Some(1), Some(2), Some(1)]);
    }

    #[test]
    fn a_letter_that_fits_nothing_after_the_others_starts_a_new_search() {
        let found = typing(&["dog", "zoo"], &[("d", 0), ("z", 9), ("o", 9), ("x", 9)]);
        assert_eq!(found, [Some(0), Some(1), Some(1), None]);
    }

    #[test]
    fn any_name_can_be_searched() {
        let names = [
            OsStr::from_bytes(b"\xff\xfe"),
            OsStr::new(""),
            "Åse".as_ref(),
        ];
        let mut search = TypeAhead::default();
        assert_eq!(search.feed("å", Instant::now(), &names, Some(2)), Some(2));
        assert_eq!(search.feed("x", Instant::now(), &[], None), None);
    }
}
