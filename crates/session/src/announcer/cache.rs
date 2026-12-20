//! An announcer's sounds kept decoded for the game (round EA, B7; one
//! store for the whole game since round SC, decided 2026-12-19), for both
//! shells: the shell reads a sound's file, then asks here before it
//! decodes it. Pure: the shell's sound is `S` (desktop's PCM, the web's
//! `AudioBuffer`), its size in bytes the shell's to say.
//!
//! - A sound is found by what it was decoded from and at what rate,
//!   nothing else: whose file it is ([`owner`]: none for the bundled
//!   announcers', an imported or a song folder's announcer's own key for
//!   its, review 7), its take ([`TakeId`]: the file's path in its pack and
//!   its bytes' hash) and the rate in Hz. A shell's decode and its tail
//!   depend on nothing more (desktop's on the bytes, the path's extension
//!   and the rate; the web's on the bytes and the rate), so a change of
//!   the announcer, its pack's files, the player's choices for it, the
//!   announcer's level or the game's language drops nothing: whatever
//!   the next voice asks for and is kept is not decoded again. The
//!   bundled announcers' files of one path are one sound where their
//!   bytes are the same and two where they differ; an imported pack's
//!   are its own, so its file never stands for another pack's of the same
//!   path and hash (the hash is no defense against a file made to match
//!   one), identical files of two imported packs decoded once each; a replay's stored take and a play's
//!   drawn one share a sound only where their bytes are the same; a file
//!   changed in place is decoded again. A sound kept at another rate is
//!   not found, and goes by the same order as every other.
//! - At most [`Sounds::bound`] bytes of decoded sound are kept (desktop's
//!   and the web's [`BOUND`]); past it the sounds used least recently are
//!   dropped first, a sound found ([`Sounds::get`]) or kept
//!   ([`Sounds::put`]) counting as used, and those a voice is about to
//!   ask for made the most recently used before it reads any
//!   ([`Sounds::wanted`]): what a voice decodes drops every sound it does
//!   not ask for before any of its own. One larger than the bound is not
//!   kept.
//! - The shells let go of them all where they find no voice to load
//!   ([`Sounds::clear`], proposed); a voice whose load began before keeps
//!   none of those it decodes after (review 7: it notes
//!   [`Sounds::clears`] as it begins, [`Sounds::begin`]), though it
//!   speaks them.
//!
//! A voice's load asks the store through one [`Asking`] (whose files,
//! the rate, the lettings go as it began): [`Asking::want`],
//! [`Asking::get`], [`Asking::keep`].

use super::TakeId;
use super::kept::Plan;

/// Whose files the sounds of the announcer `key` are, as the store tells
/// them apart (review 7): none for a bundled announcer's (the game's own
/// files, shared by every bundled one), the key itself for an imported
/// or a song folder's announcer's.
pub fn owner(key: &str) -> Option<&str> {
    (!ddi_library::announcer::is_bundled(key)).then_some(key)
}

/// The bytes of decoded sound kept at most (proposed): 64 MiB, about
/// three minutes of 48 kHz stereo at 32 bits a sample. The bundled
/// announcer's sounds for a play are about 30 MiB (81 sounds, desktop's
/// test; 80 on the web) and song select's about 12 MiB (32, the web's):
/// one language's and most of another's fit.
pub const BOUND: usize = 64 << 20;

/// A voice's load as it began ([`Sounds::begin`]): the times the sounds
/// had been let go then.
#[derive(Clone, Copy, Debug, Default)]
pub struct Begun {
    since: u64,
}

impl Begun {
    /// The load, its announcer `key` decided, asking for sounds decoded
    /// at `rate` Hz.
    pub fn asking(self, key: &str, rate: u32) -> Asking {
        Asking {
            owner: owner(key).map(String::from),
            rate,
            since: self.since,
        }
    }
}

/// One voice's load asking the store: whose files its sounds are
/// ([`owner`]), the rate it decodes at and the lettings go as it began
/// ([`Sounds::begin`]).
#[derive(Clone, Debug)]
pub struct Asking {
    owner: Option<String>,
    rate: u32,
    since: u64,
}

impl Asking {
    /// The sounds `plan` asks for made the most recently used before any
    /// is read ([`Sounds::wanted`]).
    pub fn want<S: Clone>(&self, sounds: &mut Sounds<S>, plan: &Plan) {
        let files = plan.wanted.iter().flat_map(|(_, f)| f.iter());
        sounds.wanted(files.map(|f| f.as_str()), self.rate);
    }

    /// The sound of `take` and its tail, where it is kept ([`Sounds::get`]).
    pub fn get<S: Clone>(&self, sounds: &mut Sounds<S>, take: &TakeId) -> Option<(S, f64)> {
        sounds.get(self.owner.as_deref(), take, self.rate)
    }

    /// `sound` decoded from `take` kept ([`Sounds::put`]), unless the
    /// sounds were let go since the load began: then nothing is kept and
    /// no decode counted (review 7).
    pub fn keep<S: Clone>(
        &self,
        sounds: &mut Sounds<S>,
        take: TakeId,
        sound: S,
        tail: f64,
        size: usize,
    ) {
        if sounds.clears() == self.since {
            sounds.put(self.owner.as_deref(), take, self.rate, sound, tail, size);
        }
    }
}

struct Entry<S> {
    /// Whose file it was decoded from ([`owner`]).
    owner: Option<String>,
    take: TakeId,
    /// The rate it was decoded at, in Hz.
    rate: u32,
    sound: S,
    tail: f64,
    size: usize,
}

/// The sounds kept, the least recently used first.
pub struct Sounds<S> {
    entries: Vec<Entry<S>>,
    bytes: usize,
    bound: usize,
    /// Sounds decoded since it was made: those asked for and not found.
    decoded: usize,
    /// The times they were let go ([`Sounds::clear`]).
    clears: u64,
}

impl<S: Clone> Sounds<S> {
    /// None kept, at most `bound` bytes.
    pub fn new(bound: usize) -> Sounds<S> {
        Sounds {
            entries: Vec::new(),
            bytes: 0,
            bound,
            decoded: 0,
            clears: 0,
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

    /// The takes kept, at whatever rate, the least recently used first.
    pub fn takes(&self) -> impl Iterator<Item = &TakeId> {
        self.entries.iter().map(|e| &e.take)
    }

    /// Lets go of every sound kept: the shell found no voice to load (the
    /// announcer off, its level None; review 6, shells L1; proposed), so
    /// none is asked for till another play's voice decodes them again.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.clears += 1;
    }

    /// The times the sounds were let go ([`Sounds::clear`]): a voice's
    /// load notes it as it begins, and keeps nothing it decodes once it
    /// changed (review 7: song select's voice still loading as the
    /// announcer is turned off).
    pub fn clears(&self) -> u64 {
        self.clears
    }

    /// A voice's load beginning now: it keeps nothing it decodes once the
    /// sounds were let go again ([`Begun::asking`], [`Asking::keep`]).
    pub fn begin(&self) -> Begun {
        Begun { since: self.clears }
    }

    /// A voice about to ask for the files at `paths` decoded at `rate` Hz
    /// (its plan's, before any is read): the sounds kept of those paths,
    /// whatever their bytes, made the most recently used, so that what
    /// the voice decodes drops every other sound before any of them.
    pub fn wanted<'a>(&mut self, paths: impl IntoIterator<Item = &'a str>, rate: u32) {
        let paths: std::collections::HashSet<&str> = paths.into_iter().collect();
        let (mut wanted, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|e| e.rate == rate && paths.contains(e.take.path.as_str()));
        self.entries = others;
        self.entries.append(&mut wanted);
    }

    fn find(&self, owner: Option<&str>, take: &TakeId, rate: u32) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.rate == rate && e.take == *take && e.owner.as_deref() == owner)
    }

    /// The sound of `owner`'s ([`owner`]) `take` (a file's path and its
    /// bytes' hash, [`TakeId::of`]) decoded at `rate` Hz, and its tail,
    /// where it is kept (then the most recently used).
    pub fn get(&mut self, owner: Option<&str>, take: &TakeId, rate: u32) -> Option<(S, f64)> {
        let at = self.find(owner, take, rate)?;
        let e = self.entries.remove(at);
        let found = (e.sound.clone(), e.tail);
        self.entries.push(e);
        Some(found)
    }

    /// `sound` (`size` bytes decoded, with its `tail`) decoded from
    /// `owner`'s `take` at `rate` Hz: kept as the most recently used, the
    /// least recently used dropped while more than the bound is kept. One
    /// larger than the bound is not kept.
    pub fn put(
        &mut self,
        owner: Option<&str>,
        take: TakeId,
        rate: u32,
        sound: S,
        tail: f64,
        size: usize,
    ) {
        self.decoded += 1;
        if let Some(at) = self.find(owner, &take, rate) {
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
            owner: owner.map(String::from),
            take,
            rate,
            sound,
            tail,
            size,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// What a play of `owner`'s files decodes at `rate`: each sound
    /// asked for, decoded where it is not kept. Counts the decodes.
    fn play_of(
        s: &mut Sounds<u32>,
        owner: Option<&str>,
        rate: u32,
        files: &[(&str, &[u8])],
    ) -> Vec<u32> {
        files
            .iter()
            .map(|&(path, bytes)| {
                let take = TakeId::of(path, bytes);
                match s.get(owner, &take, rate) {
                    Some((sound, _)) => sound,
                    None => {
                        let sound = bytes.len() as u32;
                        s.put(owner, take, rate, sound, 0.1, 100);
                        sound
                    }
                }
            })
            .collect()
    }

    /// [`play_of`] the bundled announcers' files.
    fn play_at(s: &mut Sounds<u32>, rate: u32, files: &[(&str, &[u8])]) -> Vec<u32> {
        play_of(s, None, rate, files)
    }

    /// [`play_at`] 48 kHz.
    fn play(s: &mut Sounds<u32>, files: &[(&str, &[u8])]) -> Vec<u32> {
        play_at(s, RATE, files)
    }

    /// The paths kept, the least recently used first.
    fn kept(s: &Sounds<u32>) -> Vec<&str> {
        s.takes().map(|t| t.path.as_str()).collect()
    }

    /// A second play of the same sounds decodes none of them.
    #[test]
    fn a_second_play_decodes_nothing_it_kept() {
        let mut s = Sounds::new(BOUND);
        let files: [(&str, &[u8]); 3] = [("a.mp3", b"a"), ("b.mp3", b"bb"), ("c.mp3", b"ccc")];
        assert_eq!(play(&mut s, &files), [1, 2, 3]);
        assert_eq!(s.decoded(), 3);
        assert_eq!(play(&mut s, &files), [1, 2, 3]);
        assert_eq!(s.decoded(), 3);
        assert_eq!((s.len(), s.bytes()), (3, 300));
    }

    /// The same path with other bytes (a replay's stored take against the
    /// pack's file as it is now, a file changed in place, another pack's
    /// file of that path) is another sound: decoded, never the one kept.
    #[test]
    fn other_bytes_under_the_same_path_are_decoded_anew() {
        let mut s = Sounds::new(BOUND);
        assert_eq!(play(&mut s, &[("a.mp3", b"stored")]), [6]);
        assert_eq!(play(&mut s, &[("a.mp3", b"now")]), [3]);
        assert_eq!(s.decoded(), 2);
        assert_eq!(
            play(&mut s, &[("a.mp3", b"stored"), ("a.mp3", b"now")]),
            [6, 3]
        );
        assert_eq!(s.decoded(), 2);
    }

    /// Another announcer, its pack's files, the player's choices, the
    /// level or the language is only other takes asked for (round SC,
    /// turned from round EA's `a_change_of_scope_drops_every_sound`):
    /// those kept are found whoever asks, only the takes not kept are
    /// decoded, and going back decodes none.
    #[test]
    fn a_change_of_set_up_decodes_only_the_takes_not_kept() {
        // A play of one announcer at Normal in English.
        let first: [(&str, &[u8]); 3] = [
            ("en/ready/1.mp3", b"ready"),
            ("en/cleared/1.mp3", b"cleared"),
            ("en/comment/2.mp3", b"comment"),
        ];
        // Another level (a line fewer), choices (another take of a
        // line), language (another voice's files) or announcer (another
        // pack: one file of the same path and bytes, one of the same
        // path and other bytes).
        let changes: [&[(&str, &[u8])]; 4] = [
            &[
                ("en/ready/1.mp3", b"ready"),
                ("en/cleared/1.mp3", b"cleared"),
            ],
            &[
                ("en/ready/2.mp3", b"ready 2"),
                ("en/cleared/1.mp3", b"cleared"),
                ("en/comment/2.mp3", b"comment"),
            ],
            &[
                ("ja/ready/1.mp3", b"junbi"),
                ("en/cleared/1.mp3", b"cleared"),
            ],
            &[("en/ready/1.mp3", b"ready"), ("en/cleared/1.mp3", b"other")],
        ];
        for (i, changed) in changes.into_iter().enumerate() {
            let mut s = Sounds::new(BOUND);
            play(&mut s, &first);
            assert_eq!(s.decoded(), 3);
            play(&mut s, changed);
            let new = [0, 1, 1, 1][i];
            assert_eq!(s.decoded(), 3 + new, "change {i}");
            assert_eq!(s.len(), 3 + new, "change {i}: nothing dropped");
            play(&mut s, &first);
            play(&mut s, changed);
            assert_eq!(s.decoded(), 3 + new, "change {i}: back and forth");
        }
    }

    /// Review 7: an imported pack's sound is its own. A file of the same
    /// path and bytes (or one made to hash as another's) asked for by
    /// another pack, imported or bundled, is decoded for it, never the
    /// one kept; the bundled announcers' own files are one sound, whichever
    /// asks.
    #[test]
    fn one_pack_s_sound_never_stands_for_another_s() {
        let mut s = Sounds::new(BOUND);
        let file: [(&str, &[u8]); 1] = [("en/ready/1.mp3", b"ready")];
        for owner in [Some("song-folder:one"), Some("imported:two"), None] {
            play_of(&mut s, owner, RATE, &file);
        }
        assert_eq!((s.decoded(), s.len()), (3, 3));
        for owner in [Some("song-folder:one"), Some("imported:two"), None] {
            play_of(&mut s, owner, RATE, &file);
        }
        assert_eq!(s.decoded(), 3, "each found again by its owner");
        assert_eq!(owner("song-folder:one"), Some("song-folder:one"));
        let bundled = ddi_library::announcer::bundled_key("Clank");
        assert_eq!(owner(&bundled), None);
        assert_eq!(owner(ddi_library::announcer::BUILT_IN), None);
    }

    /// The same take at two rates is two sounds kept side by side, each
    /// found at its own rate alone.
    #[test]
    fn two_rates_are_kept_side_by_side() {
        let mut s = Sounds::new(BOUND);
        assert_eq!(play_at(&mut s, 48_000, &[("a", b"1")]), [1]);
        assert_eq!(play_at(&mut s, 44_100, &[("a", b"1")]), [1]);
        assert_eq!((s.decoded(), s.len()), (2, 2));
        play_at(&mut s, 48_000, &[("a", b"1")]);
        play_at(&mut s, 44_100, &[("a", b"1")]);
        assert_eq!(s.decoded(), 2);
        assert!(s.get(None, &TakeId::of("a", b"1"), 96_000).is_none());
        // Another rate's sound goes by the same order: here the oldest.
        let mut s = Sounds::new(200);
        play_at(&mut s, 44_100, &[("a", b"1")]);
        play(&mut s, &[("a", b"1"), ("b", b"2")]);
        assert!(s.get(None, &TakeId::of("a", b"1"), 44_100).is_none());
        assert_eq!(kept(&s), ["a", "b"]);
    }

    /// Two set-ups' sounds that together pass the bound: the second's,
    /// found or just decoded, are the last to go, the first's least
    /// recently used dropped before any of them; a play of the second
    /// again decodes none.
    #[test]
    fn the_newest_set_up_s_sounds_are_the_last_to_go() {
        let mut s = Sounds::new(500);
        play(
            &mut s,
            &[("a", b"1"), ("b", b"2"), ("c", b"3"), ("d", b"4")],
        );
        let second: [(&str, &[u8]); 4] = [("c", b"3"), ("e", b"5"), ("f", b"6"), ("g", b"7")];
        play(&mut s, &second);
        assert_eq!(s.decoded(), 7);
        assert_eq!(kept(&s), ["d", "c", "e", "f", "g"]);
        play(&mut s, &second);
        assert_eq!(s.decoded(), 7);
    }

    /// Back to a set-up whose sounds and another's together pass the
    /// bound: its voice says first which files it wants
    /// ([`Sounds::wanted`]), so the sounds of its own still kept outlast
    /// what it decodes, and only the ones dropped are decoded again
    /// (without it, each decode would drop the next sound it asks for).
    #[test]
    fn a_voice_s_wanted_sounds_outlast_its_own_decodes() {
        let mut s = Sounds::new(500);
        let first: [(&str, &[u8]); 3] = [("a", b"1"), ("b", b"2"), ("c", b"3")];
        let ask = |s: &mut Sounds<u32>, files: &[(&str, &[u8])]| {
            s.wanted(files.iter().map(|(p, _)| *p), RATE);
            play(s, files);
        };
        ask(&mut s, &first);
        ask(&mut s, &[("d", b"4"), ("e", b"5"), ("f", b"6")]);
        assert_eq!(kept(&s), ["b", "c", "d", "e", "f"]);
        ask(&mut s, &first);
        assert_eq!(s.decoded(), 7, "only `a` decoded again");
        assert_eq!(kept(&s), ["e", "f", "a", "b", "c"]);
        // At another rate, or with no sound of the paths kept, nothing
        // moves.
        s.wanted(["e"], 44_100);
        s.wanted(["z"], RATE);
        assert_eq!(kept(&s), ["e", "f", "a", "b", "c"]);
    }

    /// A set-up whose sounds alone pass the bound, asked for in the same
    /// order each play, keeps its last ones and decodes every sound
    /// again the next play (as before round SC): each sound decoded drops
    /// the one the next asks for.
    #[test]
    fn a_set_up_past_the_bound_alone_decodes_its_sounds_again() {
        let mut s = Sounds::new(300);
        let files: [(&str, &[u8]); 4] = [("a", b"1"), ("b", b"2"), ("c", b"3"), ("d", b"4")];
        play(&mut s, &files);
        assert_eq!(kept(&s), ["b", "c", "d"]);
        play(&mut s, &files);
        assert_eq!(s.decoded(), 8);
        assert_eq!(kept(&s), ["b", "c", "d"]);
    }

    /// Past the bound the sounds used least recently go first; one larger
    /// than the bound is decoded and not kept.
    #[test]
    fn past_the_bound_the_least_recently_used_go_first() {
        let mut s = Sounds::new(300);
        play(&mut s, &[("a", b"1"), ("b", b"2"), ("c", b"3")]);
        // `a` used again: `b` is now the least recently used.
        play(&mut s, &[("a", b"1")]);
        play(&mut s, &[("d", b"4")]);
        assert_eq!((s.len(), s.bytes(), s.decoded()), (3, 300, 4));
        play(&mut s, &[("a", b"1"), ("c", b"3"), ("d", b"4")]);
        assert_eq!(s.decoded(), 4);
        play(&mut s, &[("b", b"2")]);
        assert_eq!(s.decoded(), 5);
        s.put(None, TakeId::of("huge", b"5"), RATE, 9, 0.0, 301);
        assert!(s.get(None, &TakeId::of("huge", b"5"), RATE).is_none());
        assert_eq!(s.bytes(), 300);
    }

    /// Let go of (review 6, shells L1): nothing kept, every sound decoded
    /// again; each letting go counted (review 7).
    #[test]
    fn let_go_of_none_is_kept() {
        let mut s = Sounds::new(BOUND);
        let files: [(&str, &[u8]); 2] = [("a", b"1"), ("b", b"2")];
        play(&mut s, &files);
        assert!(s.len() == 2 && s.bytes() > 0);
        assert_eq!(s.clears(), 0);
        s.clear();
        assert_eq!((s.len(), s.bytes(), s.clears()), (0, 0, 1));
        play(&mut s, &files);
        assert_eq!((s.decoded(), s.len()), (4, 2));
    }

    /// A load asks as its owner at its rate ([`Asking`]); one begun
    /// before the sounds were let go keeps none of those it decodes after
    /// and counts no decode (review 7), while one begun after keeps them.
    #[test]
    fn a_load_begun_before_a_let_go_keeps_nothing() {
        let mut s = Sounds::new(BOUND);
        let (a, b) = (TakeId::of("a", b"1"), TakeId::of("b", b"2"));
        let imported = s.begin().asking("song-folder:one", 44_100);
        imported.keep(&mut s, a.clone(), 1, 0.1, 100);
        assert_eq!(imported.get(&mut s, &a), Some((1, 0.1)));
        assert!(s.get(None, &a, 44_100).is_none(), "its owner's alone");
        assert!(
            s.get(Some("song-folder:one"), &a, RATE).is_none(),
            "its rate's alone"
        );
        assert_eq!(s.decoded(), 1);

        let before = s.begin().asking(ddi_library::announcer::BUILT_IN, RATE);
        s.clear();
        before.keep(&mut s, b.clone(), 2, 0.2, 100);
        assert_eq!((s.len(), s.decoded()), (0, 1), "nothing kept or counted");
        assert!(before.get(&mut s, &b).is_none());

        let after = s.begin().asking(ddi_library::announcer::BUILT_IN, RATE);
        after.keep(&mut s, b.clone(), 2, 0.2, 100);
        assert_eq!(after.get(&mut s, &b), Some((2, 0.2)));
        assert_eq!((s.len(), s.decoded()), (1, 2));
        before.keep(&mut s, a, 3, 0.3, 100);
        assert_eq!(s.len(), 1, "still nothing from the earlier load");
    }

    /// [`Asking::want`] is [`Sounds::wanted`] of every file the plan asks
    /// for, at the load's rate.
    #[test]
    fn a_load_wants_its_plan_s_files_at_its_rate() {
        use ddi_library::announcer::Line;
        let mut s = Sounds::new(BOUND);
        play(&mut s, &[("a", b"1"), ("b", b"2"), ("c", b"3")]);
        play_at(&mut s, 44_100, &[("a", b"1")]);
        let plan = Plan {
            made: None,
            wanted: vec![
                (Line::Ready, vec!["a".into()]),
                (Line::HereWeGo, vec!["b".into(), "z".into()]),
            ],
            checks: Default::default(),
        };
        s.begin()
            .asking(ddi_library::announcer::BUILT_IN, RATE)
            .want(&mut s, &plan);
        assert_eq!(kept(&s), ["c", "a", "a", "b"]);
        assert_eq!(s.get(None, &TakeId::of("a", b"1"), 44_100), Some((1, 0.1)));
    }
}
