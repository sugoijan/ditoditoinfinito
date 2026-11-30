//! A chooser's stills for both shells (`ddi_ui::screens::chooser`,
//! `docs/plans/ui-levels.md`, 4.2 and stage 5): each choice drawn once by
//! a field preview of their own (`ddi_render::field_preview`), as Options'
//! preview would draw the settings that choice gives, frozen at
//! [`STILL_SECONDS`] into the demo, then kept for the session by what
//! was drawn, and handed to the shell to give the painter as the image
//! of the tile's source. One still a frame at most, its skin readied as
//! the preview readies one (a shell's own [`SkinLoad`], through the
//! shared skin cache), the others waiting their turn: the dialog never
//! waits for them, and a chooser that closes gives up what it had not.
//!
//! A preview of its own, beside Options' (covered while a chooser is
//! open), made on the first still, or ahead while Options idles
//! ([`Wanted::warm`]), and kept with its renderer.
//!
//! **Live tiles** (round CH3): a tile a chooser asks to be live (Note
//! colors' every tile, Arrows' focused one) is drawn every frame by a
//! field preview of its own, its phrase scrolling on the chooser's clock
//! ([`Wanted::clock`], one for every tile, so that they move in step),
//! given to the painter as the image of its live source
//! ([`ddi_ui::screens::chooser::live_source`]) once, its texture drawn
//! into from then on. A tile that stops being live gives its preview back
//! to a spare kept for the next ([`SPARE`] at most), and its live source
//! is taken out of what is drawn, so its still shows again.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use ddi_chart::Layout;
use ddi_noteskin::lua::Env;
use ddi_render::field_preview::{FieldPreview, FieldPreviewOptions, SkinWant};
use ddi_ui::screens::chooser::{Stills as Wanted, StillsInbox};

use crate::field_preview::{SkinLoad, SkinSlot};

/// The demo's second every still shows (the one Options' preview holds
/// under reduced motion on the web): notes of each kind in view, a hold
/// under way.
pub const STILL_SECONDS: f64 = 2.5;

/// The most stills kept: the oldest go past it.
pub const KEPT: usize = 64;

/// The most live tiles drawn at once (Note colors' three; a chooser asking
/// more has the rest as stills).
pub const LIVE_MOST: usize = 4;

/// The spare previews kept for the next live tiles.
pub const SPARE: usize = 2;

/// A still to draw.
#[derive(Clone, Debug)]
struct Job {
    source: String,
    /// What it is drawn from, for the cache.
    key: String,
    options: FieldPreviewOptions,
    want: SkinWant,
    size: [u32; 2],
    phrase: Option<ddi_engine::demo::Phrase>,
}

/// The stills asked for and those drawn, by what they show (`T`: a
/// texture; anything for the tests).
pub struct Queue<T> {
    kept: HashMap<String, T>,
    /// Their keys, oldest first.
    order: VecDeque<String>,
    jobs: VecDeque<Job>,
    drawn: Option<Rc<RefCell<HashSet<String>>>>,
}

impl<T> Default for Queue<T> {
    fn default() -> Queue<T> {
        Queue {
            kept: HashMap::new(),
            order: VecDeque::new(),
            jobs: VecDeque::new(),
            drawn: None,
        }
    }
}

impl<T: Clone> Queue<T> {
    /// A chooser's stills (none: given up): those drawn before come back
    /// at once, the rest wait in the order asked.
    pub fn want(&mut self, wanted: &Wanted) -> Vec<(String, T)> {
        self.jobs.clear();
        self.drawn = (!wanted.stills.is_empty()).then(|| wanted.drawn.clone());
        let mut ready = Vec::new();
        for still in &wanted.stills {
            let job = job_of(still);
            match self.kept.get(&job.key) {
                Some(t) => ready.push((still.source.clone(), t.clone())),
                None => self.jobs.push_back(job),
            }
        }
        self.tell(&ready);
        ready
    }

    /// Whether stills wait to be drawn.
    pub fn pending(&self) -> bool {
        !self.jobs.is_empty()
    }

    fn next(&self) -> Option<&Job> {
        self.jobs.front()
    }

    /// The next still is drawn, `t`: it and every one waiting that shows
    /// the same, for the shell to give the painter.
    fn done(&mut self, t: T) -> Vec<(String, T)> {
        let Some(job) = self.jobs.pop_front() else {
            return Vec::new();
        };
        let mut ready = vec![(job.source.clone(), t.clone())];
        self.jobs.retain(|j| {
            let same = j.key == job.key;
            if same {
                ready.push((j.source.clone(), t.clone()));
            }
            !same
        });
        self.kept.insert(job.key.clone(), t);
        self.order.push_back(job.key);
        while self.order.len() > KEPT {
            if let Some(old) = self.order.pop_front() {
                self.kept.remove(&old);
            }
        }
        self.tell(&ready);
        ready
    }

    /// Forgets the still drawn as `key` shows: asked for again, it is
    /// drawn again (a stand-in's, round LT).
    fn forget(&mut self, key: &str) {
        self.kept.remove(key);
        self.order.retain(|k| k != key);
    }

    fn tell(&self, ready: &[(String, T)]) {
        if let Some(d) = &self.drawn {
            d.borrow_mut().extend(ready.iter().map(|(s, _)| s.clone()));
        }
    }
}

/// What a still is drawn from: its options, its skin and the key the
/// cache knows it by.
fn job_of(still: &ddi_ui::screens::chooser::Still) -> Job {
    let options = FieldPreviewOptions {
        still: true,
        ..crate::field_preview_options(&still.settings)
    };
    let want = crate::field_preview_skin(&still.settings, &options);
    let key = format!("{options:?}|{want:?}|{:?}|{:?}", still.size, still.phrase);
    Job {
        source: still.source.clone(),
        key,
        options,
        want,
        size: still.size,
        phrase: still.phrase.clone(),
    }
}

/// A live tile: what it draws, its preview and its skin, and the texture
/// generation given to the painter.
struct Live<L> {
    job: Job,
    preview: Option<FieldPreview>,
    skin: SkinSlot<L>,
    registered: Option<u64>,
}

/// The stills' preview, its skin and their queue; the live tiles.
pub struct Stills<L: SkinLoad> {
    preview: Option<FieldPreview>,
    skin: SkinSlot<L>,
    pub queue: Queue<wgpu::Texture>,
    live: Vec<Live<L>>,
    spare: Vec<FieldPreview>,
    /// Previews given back whose skins are still to be let go (their
    /// textures are large: Infinito's about 60 Mpx).
    to_empty: Vec<FieldPreview>,
    clock: Rc<std::cell::Cell<f64>>,
    /// Made ahead at the next step (Options idles).
    warm: bool,
    /// The chooser whose stills these are, alive while it is
    /// ([`Wanted::owner`]).
    owner: std::rc::Weak<()>,
    /// The stills' preview's skin to be let go at the next step: no
    /// chooser wants a still (its textures are large; nothing should
    /// hold them through a play: review 2, finding 3).
    release: bool,
}

impl<L: SkinLoad> Default for Stills<L> {
    fn default() -> Stills<L> {
        Stills {
            preview: None,
            skin: SkinSlot::default(),
            queue: Queue::default(),
            live: Vec::new(),
            spare: Vec::new(),
            to_empty: Vec::new(),
            clock: Rc::default(),
            warm: false,
            owner: std::rc::Weak::new(),
            release: false,
        }
    }
}

impl<L: SkinLoad> Stills<L> {
    /// A chooser's stills ([`Queue::want`]) and live tiles (a request to
    /// warm alone changes nothing else): the load running given up when
    /// nothing is wanted any more, the live tiles no longer asked for
    /// let go.
    pub fn want(&mut self, wanted: &Wanted) -> Vec<(String, wgpu::Texture)> {
        if wanted.warm {
            self.warm = true;
            return Vec::new();
        }
        self.owner = wanted.owner.clone();
        // Another chooser's set (or the same chooser's after a pick): the
        // live tiles kept are told to it again.
        let new_set = !self
            .queue
            .drawn
            .as_ref()
            .is_some_and(|d| Rc::ptr_eq(d, &wanted.drawn));
        let ready = self.queue.want(wanted);
        if !self.queue.pending() {
            self.skin.cancel();
        }
        self.clock = wanted.clock.clone();
        let asked: Vec<Job> = wanted
            .stills
            .iter()
            .filter(|s| s.live)
            .take(LIVE_MOST)
            .map(|s| {
                let mut job = job_of(s);
                job.source = ddi_ui::screens::chooser::live_source(&s.source);
                job
            })
            .collect();
        // Those no longer asked for: their previews kept spare, their
        // pictures no longer shown.
        let mut kept = Vec::new();
        for mut live in std::mem::take(&mut self.live) {
            match asked.iter().find(|j| j.source == live.job.source) {
                Some(job) => {
                    live.job = job.clone();
                    if new_set {
                        live.registered = None;
                    }
                    kept.push(live);
                }
                None => {
                    if let Some(d) = &self.queue.drawn {
                        d.borrow_mut().remove(&live.job.source);
                    }
                    if let Some(p) = live.preview.take()
                        && self.spare.len() + self.to_empty.len() < SPARE
                    {
                        self.to_empty.push(p);
                    }
                }
            }
        }
        for job in asked {
            if !kept.iter().any(|l| l.job.source == job.source) {
                kept.push(Live {
                    job,
                    preview: None,
                    skin: SkinSlot::default(),
                    registered: None,
                });
            }
        }
        self.live = kept;
        // Nothing wanted any more: the stills' preview lets its skin go
        // (its renderer kept for the next chooser).
        if wanted.stills.is_empty() {
            self.skin = SkinSlot::default();
            self.release = self
                .preview
                .as_ref()
                .is_some_and(|p| p.noteskin().is_some());
        }
        ready
    }

    /// Gives up what the chooser had asked for once it is gone, however
    /// it went (its Back says so itself; a `surface` closing it or its
    /// page going do not): its stills not drawn, its live tiles stopped
    /// and their skins let go at the next step. Whether it did.
    pub fn tidy(&mut self) -> bool {
        let owed = self.queue.pending() || !self.live.is_empty();
        if owed && self.owner.upgrade().is_none() {
            self.want(&Wanted::default());
            return true;
        }
        false
    }

    /// Whether stills wait to be drawn or tiles are live (frames go on
    /// meanwhile).
    pub fn pending(&self) -> bool {
        self.queue.pending()
            || !self.live.is_empty()
            || self.warm
            || !self.to_empty.is_empty()
            || self.release
    }

    /// Whether stills wait to be drawn (not the live tiles).
    pub fn stills_waiting(&self) -> bool {
        self.queue.pending()
    }

    /// How many tiles are live.
    pub fn live(&self) -> usize {
        self.live.len()
    }

    /// How many of its previews hold a skin (its stills', the live
    /// tiles', the spares'): each its own copy of the skin's textures.
    pub fn skins_held(&self) -> usize {
        let held = |p: &FieldPreview| p.noteskin().is_some();
        self.preview.iter().filter(|p| held(p)).count()
            + self
                .live
                .iter()
                .filter_map(|l| l.preview.as_ref())
                .filter(|p| held(p))
                .count()
            + self
                .spare
                .iter()
                .chain(&self.to_empty)
                .filter(|p| held(p))
                .count()
    }

    /// A frame of the stills, as both shells run it: what a chooser asked
    /// for since the last frame (`inbox`: its want or give-up, then the
    /// request to warm) taken, a chooser gone however it went given up,
    /// and while anything is pending the next still and the live tiles
    /// drawn ([`Stills::step`]): what the painter is to be given now, in
    /// that order.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        inbox: &mut StillsInbox,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        float: Option<wgpu::TextureFormat>,
        start: impl FnMut(&str, &Layout, Env) -> L,
        install: impl FnMut(&mut FieldPreview, L::Skin),
    ) -> Vec<(String, wgpu::Texture)> {
        let (wanted, warm) = inbox.take();
        let mut out = Vec::new();
        if let Some(wanted) = wanted {
            out.extend(self.want(&wanted));
        }
        if warm {
            out.extend(self.want(&Wanted::warm()));
        }
        self.tidy();
        if self.pending() {
            out.extend(self.step(device, queue, encoder, float, start, install));
        }
        out
    }

    /// Readies the next still's skin (`start` starting its load the
    /// shell's way, `install` putting it on the preview as the shell puts
    /// a skin on Options' one) and, once it is in, draws the still into
    /// `encoder`; then each live tile's frame: what the painter is to be
    /// given now.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        float: Option<wgpu::TextureFormat>,
        mut start: impl FnMut(&str, &Layout, Env) -> L,
        mut install: impl FnMut(&mut FieldPreview, L::Skin),
    ) -> Vec<(String, wgpu::Texture)> {
        self.tidy();
        let new = || FieldPreview::new(device, queue, float, &[ddi_render::HUD_FONT]);
        if self.warm {
            // Made ahead, while Options idles, one a frame: the first
            // chooser then makes no renderer under its opening.
            if self.preview.is_none() {
                self.preview = Some(new());
                return Vec::new();
            }
            if self.spare.is_empty() && self.live.is_empty() {
                self.spare.push(new());
                return Vec::new();
            }
            self.warm = false;
        }
        if std::mem::take(&mut self.release)
            && let Some(p) = &mut self.preview
        {
            p.set_noteskin(device, queue, None, |_, _| {});
        }
        // Previews given back: their skins let go before they wait as
        // spares.
        for mut p in self.to_empty.drain(..) {
            p.set_noteskin(device, queue, None, |_, _| {});
            self.spare.push(p);
        }
        let mut out = self.step_still(device, queue, encoder, &new, &mut start, &mut install);
        // The live tiles, on the chooser's clock (150 beats a minute).
        let beats = self.clock.get() * ddi_render::field_preview::BPM / 60.0;
        for live in &mut self.live {
            let preview = live
                .preview
                .get_or_insert_with(|| self.spare.pop().unwrap_or_else(new));
            if !ready_skin(
                &mut live.skin,
                preview,
                &live.job.want,
                device,
                queue,
                &mut start,
                &mut install,
            ) {
                continue;
            }
            let Some(phrase) = &live.job.phrase else {
                continue;
            };
            show_options(preview, &live.job.options);
            preview.draw_phrase(device, queue, encoder, live.job.size, phrase, Some(beats));
            if live.registered != Some(preview.generation())
                && let Some(t) = preview.texture()
            {
                live.registered = Some(preview.generation());
                out.push((live.job.source.clone(), t.clone()));
                if let Some(d) = &self.queue.drawn {
                    d.borrow_mut().insert(live.job.source.clone());
                }
            }
        }
        out
    }

    fn step_still(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        new: &dyn Fn() -> FieldPreview,
        start: &mut impl FnMut(&str, &Layout, Env) -> L,
        install: &mut impl FnMut(&mut FieldPreview, L::Skin),
    ) -> Vec<(String, wgpu::Texture)> {
        let Some(job) = self.queue.next() else {
            return Vec::new();
        };
        let preview = self.preview.get_or_insert_with(new);
        if !ready_skin(&mut self.skin, preview, &job.want, device, queue, start, install) {
            return Vec::new();
        }
        show_options(preview, &job.options);
        match &job.phrase {
            Some(phrase) => preview.draw_phrase(device, queue, encoder, job.size, phrase, None),
            None => {
                preview.seek(STILL_SECONDS);
                // The host's time held: the demo stays where it was sought.
                preview.draw(device, queue, encoder, job.size, 0.0);
            }
        }
        // A still of a stand-in (its skin built without the Lua its load
        // ran out of time for, round LT) is given, never kept: asked for
        // again, it is drawn again.
        let stand_in = preview
            .noteskin()
            .is_some_and(ddi_render::noteskin::NoteskinPlay::stand_in);
        match preview.take_texture() {
            Some(t) => {
                let key = job.key.clone();
                let ready = self.queue.done(t);
                if stand_in {
                    self.queue.forget(&key);
                }
                ready
            }
            None => Vec::new(),
        }
    }
}

/// `want`'s skin readied on `slot` for `preview` (wanted for its own
/// layout, its load stepped, what came put on the preview): whether it is
/// in.
fn ready_skin<L: SkinLoad>(
    slot: &mut SkinSlot<L>,
    preview: &mut FieldPreview,
    want: &SkinWant,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    start: &mut impl FnMut(&str, &Layout, Env) -> L,
    install: &mut impl FnMut(&mut FieldPreview, L::Skin),
) -> bool {
    slot.want_own_layout(want);
    match slot.step(start) {
        Some(Some(skin)) => install(preview, skin),
        Some(None) => preview.set_noteskin(device, queue, None, |_, _| {}),
        None => {}
    }
    slot.ready()
}

/// `options` shown on `preview`, copied only where it shows others.
fn show_options(preview: &mut FieldPreview, options: &FieldPreviewOptions) {
    if preview.options() != options {
        preview.set_options(options.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_ui::screens::chooser::Still;
    use ddi_ui::state::settings::Settings;

    fn wanted(skins: &[Option<&str>]) -> Wanted {
        Wanted {
            stills: skins
                .iter()
                .enumerate()
                .map(|(i, k)| Still {
                    source: format!("still/{i}"),
                    settings: Settings {
                        noteskin: k.map(String::from),
                        ..Settings::default()
                    },
                    size: [100, 120],
                    phrase: None,
                    live: false,
                })
                .collect(),
            ..Wanted::default()
        }
    }

    #[test]
    fn stills_are_drawn_in_turn_kept_and_given_at_once_after() {
        let mut q: Queue<u32> = Queue::default();
        let w = wanted(&[None, Some("bundled:Delta"), None]);
        assert!(q.want(&w).is_empty());
        assert!(q.pending());
        // The first and the third show the same: drawn once for both.
        assert_eq!(q.next().map(|j| j.source.as_str()), Some("still/0"));
        let ready = q.done(7);
        assert_eq!(
            ready,
            [("still/0".to_string(), 7), ("still/2".to_string(), 7)]
        );
        assert_eq!(q.next().map(|j| j.source.as_str()), Some("still/1"));
        q.done(8);
        assert!(!q.pending());
        assert_eq!(w.drawn.borrow().len(), 3);
        // Asked again (another opening): every one at once.
        let again = wanted(&[Some("bundled:Delta"), None]);
        let ready = q.want(&again);
        assert_eq!(
            ready,
            [("still/0".to_string(), 8), ("still/1".to_string(), 7)]
        );
        assert!(!q.pending());
        assert_eq!(again.drawn.borrow().len(), 2);
    }

    #[test]
    fn a_stand_ins_still_is_given_and_drawn_again_when_asked_again() {
        let mut q: Queue<u32> = Queue::default();
        let w = wanted(&[Some("bundled:Infinito")]);
        q.want(&w);
        let key = q.next().map(|j| j.key.clone()).unwrap();
        // Drawn from a stand-in (round LT): given now, then forgotten.
        assert_eq!(q.done(5), [("still/0".to_string(), 5)]);
        q.forget(&key);
        // The next opening draws it again rather than give the stand-in's.
        assert!(q.want(&wanted(&[Some("bundled:Infinito")])).is_empty());
        assert!(q.pending());
        q.done(6);
        assert_eq!(
            q.want(&wanted(&[Some("bundled:Infinito")])),
            [("still/0".to_string(), 6)]
        );
    }

    #[test]
    fn a_phrase_is_drawn_apart_from_the_field_and_from_another_phrase() {
        use ddi_engine::demo::{Phrase, PhraseNote};
        let phrase = |alpha| Phrase {
            notes: vec![PhraseNote {
                tick: 0,
                lane: 1,
                end: None,
                alpha,
                mine: false,
            }],
            lane: 0.2,
            receptors: 0.1,
            lead: 1.0,
            beat: 1.5,
            period: None,
        };
        let mut q: Queue<u32> = Queue::default();
        let mut w = wanted(&[None, None, None]);
        w.stills[1].phrase = Some(phrase(1.0));
        w.stills[2].phrase = Some(phrase(0.2));
        q.want(&w);
        // Three different pictures, though their settings are the same.
        assert_eq!(q.done(1).len(), 1);
        assert_eq!(q.done(2).len(), 1);
        assert_eq!(q.done(3).len(), 1);
        assert!(!q.pending());
        // The same phrase in another skin is drawn again.
        let mut other = wanted(&[Some("bundled:Delta")]);
        other.stills[0].phrase = Some(phrase(1.0));
        assert!(q.want(&other).is_empty());
        assert!(q.pending());
    }

    #[test]
    fn a_chooser_gone_gives_up_what_it_had_not() {
        let mut q: Queue<u32> = Queue::default();
        let w = wanted(&[None, Some("bundled:Delta")]);
        q.want(&w);
        q.done(1);
        q.want(&Wanted::default());
        assert!(!q.pending());
        // Nothing more is told to the chooser that went.
        assert_eq!(w.drawn.borrow().len(), 1);
    }

    /// What [`Stills::tidy`] needs: a load never in.
    struct Never;

    impl SkinLoad for Never {
        type Skin = ();
        fn poll(&mut self) -> Option<Option<()>> {
            None
        }
    }

    /// A chooser gone without its own give-up (closed by a `surface`, its
    /// page dropped): its stills and live tiles given up all the same
    /// (review 2, finding 2).
    #[test]
    fn a_chooser_gone_without_a_word_is_given_up() {
        let owner = Rc::new(());
        let mut w = wanted(&[None, None]);
        w.owner = Rc::downgrade(&owner);
        w.stills[0].phrase = Some(ddi_engine::demo::Phrase {
            notes: Vec::new(),
            lane: 0.25,
            receptors: 0.1,
            lead: 1.0,
            beat: 1.0,
            period: Some(192),
        });
        w.stills[0].live = true;
        let mut s: Stills<Never> = Stills::default();
        s.want(&w);
        assert_eq!(s.live(), 1);
        assert!(s.pending());
        // While it is there, nothing is given up.
        assert!(!s.tidy());
        assert_eq!(s.live(), 1);
        drop(owner);
        assert!(s.tidy());
        assert_eq!(s.live(), 0);
        assert!(!s.queue.pending());
    }

    /// A live tile kept across a new chooser's request (a new `drawn`
    /// set: a chooser opened again before its tiles were let go, a pick
    /// in a chooser that stays open) is told to the new set again
    /// (review 2, finding 10).
    #[test]
    fn a_live_tile_kept_for_a_new_request_is_told_again() {
        let owner = Rc::new(());
        let ask = || {
            let mut w = wanted(&[None]);
            w.owner = Rc::downgrade(&owner);
            w.stills[0].phrase = Some(ddi_engine::demo::Phrase {
                notes: Vec::new(),
                lane: 0.25,
                receptors: 0.1,
                lead: 1.0,
                beat: 1.0,
                period: Some(192),
            });
            w.stills[0].live = true;
            w
        };
        let mut s: Stills<Never> = Stills::default();
        let first = ask();
        s.want(&first);
        // As if its frames were drawn and told.
        s.live[0].registered = Some(1);
        let again = ask();
        assert!(!Rc::ptr_eq(&first.drawn, &again.drawn));
        s.want(&again);
        assert_eq!(s.live(), 1, "the same live tile kept");
        assert_eq!(s.live[0].registered, None, "told to the new set at its next frame");
        // The same request again: nothing to tell anew.
        s.live[0].registered = Some(1);
        s.want(&again);
        assert_eq!(s.live[0].registered, Some(1));
    }

    #[test]
    fn the_oldest_stills_go_past_the_most_kept() {
        let mut q: Queue<usize> = Queue::default();
        for i in 0..KEPT + 3 {
            let mut w = wanted(&[None]);
            w.stills[0].size = [10 + i as u32, 10];
            q.want(&w);
            q.done(i);
        }
        assert_eq!(q.kept.len(), KEPT);
        let mut first = wanted(&[None]);
        first.stills[0].size = [10, 10];
        assert!(q.want(&first).is_empty());
    }
}
