//! An announcer's sounds kept decoded from one play to the next (round
//! EA, B7, **proposed**), for both shells: the shell reads a sound's
//! file, then asks here before it decodes it. Pure: the shell's sound is
//! `S` (desktop's PCM, the web's `AudioBuffer`), its size in bytes the
//! shell's to say.
//!
//! - A sound is kept by its file's path and its bytes' hash
//!   ([`TakeId`]): a replay's stored take and a play's drawn one share a
//!   sound only where their bytes are the same, and a file changed in
//!   place is decoded again.
//! - Everything is dropped when a sound is kept for another [`Scope`]:
//!   the announcer, the pack's files, the player's choices for it, the
//!   announcer's level, the game's language or the rate decoded at; a
//!   sound is found only for the scope it was kept for.
//! - At most [`Sounds::bound`] bytes of decoded sound are kept (desktop's
//!   and the web's [`BOUND`]); past it the sounds used least recently are
//!   dropped first.

use ddi_library::announcer::Kept;
use ddi_ui::state::settings::Values;
use ddi_voice_director::Level;

use super::TakeId;

/// The bytes of decoded sound kept at most (proposed): 64 MiB, about
/// three minutes of 48 kHz stereo at 32 bits a sample; a play's sounds of
/// the bundled announcer are about 30 MiB (81 sounds, desktop's test).
pub const BOUND: usize = 64 << 20;

/// What the sounds kept were decoded for: any change drops them all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    /// The announcer's key.
    pub key: String,
    /// Its pack's files: a fingerprint of its sounds' paths and their
    /// bytes in all ([`Scope::files_of`]).
    pub files: u64,
    /// The player's choices it was resolved with (`Kept::choice`), and
    /// the values given for them.
    pub choices: String,
    /// The announcer's level, the player's `announcer_lines`.
    pub level: Level,
    /// The game's language (its tag).
    pub language: String,
    /// The rate the sounds are decoded at, in Hz.
    pub rate: u32,
}

impl Scope {
    /// What announcer `key`'s sounds are decoded for, both shells': its
    /// pack's files resolved as `kept` (with the player's values
    /// `values`), the level `level`, the game's language `language`, the
    /// rate `rate` in Hz.
    pub fn new(
        key: &str,
        kept: &Kept,
        values: &Values,
        level: Level,
        language: &str,
        rate: u32,
    ) -> Scope {
        Scope {
            key: key.to_string(),
            files: Scope::files_of(kept),
            choices: format!("{} {values:?}", kept.choice),
            level,
            language: language.to_string(),
            rate,
        }
    }

    /// A fingerprint of `kept`'s files: every list of sounds' paths, in
    /// order, and their bytes and count in all.
    pub fn files_of(kept: &Kept) -> u64 {
        let mut text = format!("{} {}\n", kept.files, kept.bytes);
        for (line, files) in &kept.lines {
            text.push_str(line);
            for f in files {
                text.push('\t');
                text.push_str(f.as_str());
            }
            text.push('\n');
        }
        for (lang, lines) in &kept.voices {
            for (line, files) in lines {
                text.push_str(lang);
                text.push('/');
                text.push_str(line);
                for f in files {
                    text.push('\t');
                    text.push_str(f.as_str());
                }
                text.push('\n');
            }
        }
        ddi_library::pack::fnv1a64(text.as_bytes())
    }
}

struct Entry<S> {
    take: TakeId,
    sound: S,
    tail: f64,
    size: usize,
}

/// The sounds kept, the least recently used first.
pub struct Sounds<S> {
    scope: Scope,
    entries: Vec<Entry<S>>,
    bytes: usize,
    bound: usize,
    /// Sounds decoded since it was made: those asked for and not found.
    decoded: usize,
}

impl<S: Clone> Sounds<S> {
    /// None kept, at most `bound` bytes.
    pub fn new(bound: usize) -> Sounds<S> {
        Sounds {
            scope: Scope::default(),
            entries: Vec::new(),
            bytes: 0,
            bound,
            decoded: 0,
        }
    }

    /// The bytes kept at most.
    pub fn bound(&self) -> usize {
        self.bound
    }

    /// The bytes kept now.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The sounds kept now.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether none is kept.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The sounds decoded since it was made: each [`Sounds::put`].
    pub fn decoded(&self) -> usize {
        self.decoded
    }

    /// Lets go of every sound kept: the shell found no voice to load (the
    /// announcer off, its level None; review 6, shells L1), so none is
    /// asked for till another play's voice decodes them again.
    pub fn clear(&mut self) {
        self.scope = Scope::default();
        self.entries.clear();
        self.bytes = 0;
    }

    /// Keeping for `scope` from now on: every sound kept for another is
    /// dropped.
    fn enter(&mut self, scope: &Scope) {
        if self.scope != *scope {
            self.scope = scope.clone();
            self.entries.clear();
            self.bytes = 0;
        }
    }

    /// The sound of `take` (a file's path and its bytes' hash,
    /// [`TakeId::of`]) and its tail, where it is kept for `scope` (then
    /// the most recently used).
    pub fn get(&mut self, scope: &Scope, take: &TakeId) -> Option<(S, f64)> {
        if self.scope != *scope {
            return None;
        }
        let at = self.entries.iter().position(|e| e.take == *take)?;
        let e = self.entries.remove(at);
        let found = (e.sound.clone(), e.tail);
        self.entries.push(e);
        Some(found)
    }

    /// `sound` (`size` bytes decoded, with its `tail`) decoded from
    /// `take` for `scope`: kept (every sound kept for another scope
    /// dropped), the least recently used dropped while more than the
    /// bound is kept. One larger than the bound is not kept.
    pub fn put(&mut self, scope: &Scope, take: TakeId, sound: S, tail: f64, size: usize) {
        self.decoded += 1;
        self.enter(scope);
        if let Some(at) = self.entries.iter().position(|e| e.take == take) {
            let e = self.entries.remove(at);
            self.bytes -= e.size;
        }
        if size > self.bound {
            return;
        }
        while self.bytes + size > self.bound && !self.entries.is_empty() {
            let e = self.entries.remove(0);
            self.bytes -= e.size;
        }
        self.bytes += size;
        self.entries.push(Entry {
            take,
            sound,
            tail,
            size,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(key: &str) -> Scope {
        Scope {
            key: key.into(),
            files: 1,
            choices: String::new(),
            level: Level::Normal,
            language: "en".into(),
            rate: 48_000,
        }
    }

    /// What a play decodes: each sound asked for, decoded where it is not
    /// kept. Counts the decodes.
    fn play(s: &mut Sounds<u32>, at: &Scope, files: &[(&str, &[u8])]) -> Vec<u32> {
        files
            .iter()
            .map(|&(path, bytes)| {
                let take = TakeId::of(path, bytes);
                match s.get(at, &take) {
                    Some((sound, _)) => sound,
                    None => {
                        let sound = bytes.len() as u32;
                        s.put(at, take, sound, 0.1, 100);
                        sound
                    }
                }
            })
            .collect()
    }

    /// A second play of the same sounds decodes none of them.
    #[test]
    fn a_second_play_decodes_nothing_it_kept() {
        let mut s = Sounds::new(BOUND);
        let at = scope("bundled:clank");
        let files: [(&str, &[u8]); 3] = [("a.mp3", b"a"), ("b.mp3", b"bb"), ("c.mp3", b"ccc")];
        assert_eq!(play(&mut s, &at, &files), [1, 2, 3]);
        assert_eq!(s.decoded(), 3);
        assert_eq!(play(&mut s, &at, &files), [1, 2, 3]);
        assert_eq!(s.decoded(), 3);
        assert_eq!((s.len(), s.bytes()), (3, 300));
    }

    /// The same path with other bytes (a replay's stored take against the
    /// pack's file as it is now, a file changed in place) is another
    /// sound: decoded, never the one kept.
    #[test]
    fn other_bytes_under_the_same_path_are_decoded_anew() {
        let mut s = Sounds::new(BOUND);
        let at = scope("bundled:clank");
        assert_eq!(play(&mut s, &at, &[("a.mp3", b"stored")]), [6]);
        assert_eq!(play(&mut s, &at, &[("a.mp3", b"now")]), [3]);
        assert_eq!(s.decoded(), 2);
        assert_eq!(
            play(&mut s, &at, &[("a.mp3", b"stored"), ("a.mp3", b"now")]),
            [6, 3]
        );
        assert_eq!(s.decoded(), 2);
    }

    /// Another announcer, its pack's files, the player's choices, the
    /// level, the language or the rate: nothing kept is found, and a
    /// sound kept for it drops everything kept before.
    #[test]
    fn a_change_of_scope_drops_every_sound() {
        let files: [(&str, &[u8]); 2] = [("a.mp3", b"a"), ("b.mp3", b"b")];
        let base = scope("bundled:clank");
        let changes = [
            Scope {
                key: "other".into(),
                ..base.clone()
            },
            Scope {
                files: 2,
                ..base.clone()
            },
            Scope {
                choices: "voice=2".into(),
                ..base.clone()
            },
            Scope {
                level: Level::Sparse,
                ..base.clone()
            },
            Scope {
                language: "ja".into(),
                ..base.clone()
            },
            Scope {
                rate: 44_100,
                ..base.clone()
            },
        ];
        for changed in changes {
            let mut s = Sounds::new(BOUND);
            play(&mut s, &base, &files);
            assert!(s.get(&changed, &TakeId::of("a.mp3", b"a")).is_none());
            assert_eq!(s.len(), 2, "{changed:?}");
            play(&mut s, &changed, &files);
            assert_eq!((s.decoded(), s.len()), (4, 2), "{changed:?}");
            assert!(s.get(&base, &TakeId::of("a.mp3", b"a")).is_none());
        }
    }

    /// Past the bound the sounds used least recently go first; one larger
    /// than the bound is decoded and not kept.
    #[test]
    fn past_the_bound_the_least_recently_used_go_first() {
        let mut s = Sounds::new(300);
        let at = scope("bundled:clank");
        play(&mut s, &at, &[("a", b"1"), ("b", b"2"), ("c", b"3")]);
        // `a` used again: `b` is now the least recently used.
        play(&mut s, &at, &[("a", b"1")]);
        play(&mut s, &at, &[("d", b"4")]);
        assert_eq!((s.len(), s.bytes(), s.decoded()), (3, 300, 4));
        play(&mut s, &at, &[("a", b"1"), ("c", b"3"), ("d", b"4")]);
        assert_eq!(s.decoded(), 4);
        play(&mut s, &at, &[("b", b"2")]);
        assert_eq!(s.decoded(), 5);
        s.put(&at, TakeId::of("huge", b"5"), 9, 0.0, 301);
        assert!(s.get(&at, &TakeId::of("huge", b"5")).is_none());
        assert_eq!(s.bytes(), 300);
    }

    /// Let go of (review 6, shells L1): nothing kept, every sound decoded
    /// again for the same scope.
    #[test]
    fn let_go_of_none_is_kept() {
        let mut s = Sounds::new(BOUND);
        let at = scope("bundled:clank");
        let files: [(&str, &[u8]); 2] = [("a", b"1"), ("b", b"2")];
        play(&mut s, &at, &files);
        assert!(s.len() == 2 && s.bytes() > 0);
        s.clear();
        assert_eq!((s.len(), s.bytes()), (0, 0));
        play(&mut s, &at, &files);
        assert_eq!((s.decoded(), s.len()), (4, 2));
    }
}
