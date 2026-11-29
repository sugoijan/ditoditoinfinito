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
//! A preview of its own, beside Options' (which goes on following the
//! focused choice live), so that neither waits for the other's skin;
//! made on the first still and kept with its renderer.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use ddi_chart::Layout;
use ddi_noteskin::lua::Env;
use ddi_render::field_preview::{FieldPreview, FieldPreviewOptions, SkinWant};
use ddi_ui::screens::chooser::Stills as Wanted;

use crate::field_preview::{SkinLoad, SkinSlot};

/// The demo's second every still shows (the one Options' preview holds
/// under reduced motion on the web): notes of each kind in view, a hold
/// under way.
pub const STILL_SECONDS: f64 = 2.5;

/// The most stills kept: the oldest go past it.
pub const KEPT: usize = 64;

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
            let options = FieldPreviewOptions {
                still: true,
                ..crate::field_preview_options(&still.settings)
            };
            let want = crate::field_preview_skin(&still.settings, &options);
            let key = format!("{options:?}|{want:?}|{:?}|{:?}", still.size, still.phrase);
            match self.kept.get(&key) {
                Some(t) => ready.push((still.source.clone(), t.clone())),
                None => self.jobs.push_back(Job {
                    source: still.source.clone(),
                    key,
                    options,
                    want,
                    size: still.size,
                    phrase: still.phrase.clone(),
                }),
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

    fn tell(&self, ready: &[(String, T)]) {
        if let Some(d) = &self.drawn {
            d.borrow_mut().extend(ready.iter().map(|(s, _)| s.clone()));
        }
    }
}

/// The stills' preview, its skin and their queue.
pub struct Stills<L: SkinLoad> {
    preview: Option<FieldPreview>,
    skin: SkinSlot<L>,
    pub queue: Queue<wgpu::Texture>,
}

impl<L: SkinLoad> Default for Stills<L> {
    fn default() -> Stills<L> {
        Stills {
            preview: None,
            skin: SkinSlot::default(),
            queue: Queue::default(),
        }
    }
}

impl<L: SkinLoad> Stills<L> {
    /// A chooser's stills ([`Queue::want`]), the load running given up
    /// when nothing is wanted any more.
    pub fn want(&mut self, wanted: &Wanted) -> Vec<(String, wgpu::Texture)> {
        let ready = self.queue.want(wanted);
        if !self.queue.pending() {
            self.skin.cancel();
        }
        ready
    }

    /// Whether stills wait to be drawn (frames go on meanwhile).
    pub fn pending(&self) -> bool {
        self.queue.pending()
    }

    /// Readies the next still's skin (`start` starting its load the
    /// shell's way, `install` putting it on the preview as the shell puts
    /// a skin on Options' one) and, once it is in, draws the still into
    /// `encoder`: what is drawn now, for the painter.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        float: Option<wgpu::TextureFormat>,
        start: impl FnOnce(&str, &Layout, Env) -> L,
        install: impl FnOnce(&mut FieldPreview, L::Skin),
    ) -> Vec<(String, wgpu::Texture)> {
        let Some(job) = self.queue.next().cloned() else {
            return Vec::new();
        };
        let preview = self.preview.get_or_insert_with(|| {
            FieldPreview::new(device, queue, float, &[ddi_render::HUD_FONT])
        });
        self.skin.want(job.want.clone(), job.want.layout());
        match self.skin.step(start) {
            Some(Some(skin)) => install(preview, skin),
            Some(None) => preview.set_noteskin(device, queue, None, |_, _| {}),
            None => {}
        }
        if !self.skin.ready() {
            return Vec::new();
        }
        preview.set_options(job.options.clone());
        match &job.phrase {
            Some(phrase) => preview.draw_phrase(device, queue, encoder, job.size, phrase),
            None => {
                preview.seek(STILL_SECONDS);
                // The host's time held: the demo stays where it was sought.
                preview.draw(device, queue, encoder, job.size, 0.0);
            }
        }
        match preview.take_texture() {
            Some(t) => self.queue.done(t),
            None => Vec::new(),
        }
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
                })
                .collect(),
            drawn: Rc::default(),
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
    fn a_phrase_is_drawn_apart_from_the_field_and_from_another_phrase() {
        use ddi_engine::demo::{Phrase, PhraseNote};
        let phrase = |alpha| Phrase {
            notes: vec![PhraseNote {
                tick: 0,
                lane: 1,
                end: None,
                alpha,
            }],
            lane: 0.2,
            receptors: 0.1,
            lead: 1.0,
            beat: 1.5,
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
