//! A Dancing☆Onigiri work's back and mask layers in play
//! (`docs/plans/overlays.md`): the contents a song's layers show (its
//! images and its texts, decoded once per song by the shell: a retry keeps
//! them), their textures, registered as a noteskin's are (so again after a
//! skin replaces them), and the play's timeline (`ddi_session::stage`).
//!
//! Each shell brings its content ([`StageContent`]): the web an
//! `ImageBitmap` copied to its texture by the browser, desktop RGBA rows
//! written to it.

use std::collections::HashMap;

use ddi_engine::sprites::{SpriteSource, SpriteTrack};
use ddi_render::Renderer;
use ddi_render::noteskin::NoteskinPlay;
use ddi_render::stage::{self, StageTexture};
use ddi_render::textured::TexQuad;
use ddi_session::stage::StageLayers;

/// A content decoded by a shell: its pixels' size, and how they are
/// copied to a texture.
pub trait StageContent {
    /// Its pixels' size, `[width, height]` (a side of 0 is taken as 1).
    fn size(&self) -> [u32; 2];

    /// Copies it into `texture`'s first level, `size` pixels (its size,
    /// each side at least 1).
    fn write(&self, queue: &wgpu::Queue, texture: &wgpu::Texture, size: [u32; 2]);

    /// Copies it to a new texture registered as a noteskin image's (a
    /// model's with `mipmaps`, as StepMania's are), and says which.
    fn upload(
        &self,
        renderer: &mut Renderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mipmaps: bool,
    ) -> u32 {
        let [w, h] = self.size();
        let pixels = [w.max(1), h.max(1)];
        renderer.add_noteskin_image(device, queue, pixels, mipmaps, |texture| {
            self.write(queue, texture, pixels);
        })
    }
}

impl<C: StageContent> StageContent for &C {
    fn size(&self) -> [u32; 2] {
        (**self).size()
    }

    fn write(&self, queue: &wgpu::Queue, texture: &wgpu::Texture, size: [u32; 2]) {
        (**self).write(queue, texture, size);
    }
}

/// Gives the renderer `play`'s textures: the built-in art, and the decoded
/// `images` (in texture order; none for built-in art), a model's with
/// mipmaps.
pub fn upload_noteskin<C: StageContent>(
    renderer: &mut Renderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    play: &mut NoteskinPlay,
    images: impl IntoIterator<Item = Option<C>>,
) {
    let keys = play.texture_keys().to_vec();
    let mut images: Vec<Option<C>> = images.into_iter().collect();
    images.resize_with(keys.len(), || None);
    // The same skin on this device already (Options' preview, a chooser's
    // tiles, a play): its textures adopted, nothing uploaded
    // (`ddi_render::skin_store`).
    let uploaded: Vec<bool> = keys
        .iter()
        .zip(&images)
        .map(|(k, i)| matches!(k, ddi_noteskin::build::TextureKey::BuiltIn(_)) || i.is_some())
        .collect();
    let share = play
        .content_key(&uploaded)
        .map(|content| renderer.share_key(content));
    if let Some(key) = &share
        && renderer.adopt_noteskin(device, key, play)
    {
        return;
    }
    for (i, (key, image)) in keys.iter().zip(images).enumerate() {
        let id = match (key, image) {
            (ddi_noteskin::build::TextureKey::BuiltIn(name), _) => {
                renderer.add_builtin_art(device, queue, name)
            }
            (_, Some(image)) => image.upload(renderer, device, queue, play.texture_mipmaps(i)),
            (_, None) => continue,
        };
        play.set_texture(i, id);
    }
    renderer.share_noteskin(share, play.texture_ids().to_vec());
}

/// What a skin is put on over several frames ([`StagedSkin`]): a field
/// preview, or a play's view (round DS-A, phase 4).
pub trait SkinHolder {
    /// `play` put on, the textures of the one before let go, `upload`
    /// given the renderer and the play at once (to adopt the textures
    /// the device holds already).
    fn put_noteskin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        play: NoteskinPlay,
        upload: &mut dyn FnMut(&mut Renderer, &mut NoteskinPlay),
    );

    /// The renderer and the noteskin put on it.
    fn noteskin_parts(&mut self) -> Option<(&mut Renderer, &mut NoteskinPlay)>;
}

impl SkinHolder for ddi_render::field_preview::FieldPreview {
    fn put_noteskin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        play: NoteskinPlay,
        upload: &mut dyn FnMut(&mut Renderer, &mut NoteskinPlay),
    ) {
        self.set_noteskin(device, queue, Some(play), |r, p| upload(r, p));
    }

    fn noteskin_parts(&mut self) -> Option<(&mut Renderer, &mut NoteskinPlay)> {
        ddi_render::field_preview::FieldPreview::noteskin_parts(self)
    }
}

/// A skin's textures put on a field preview a few a frame (round PX-C:
/// Settings' stills, whose skin variants uploaded whole held a frame 30 to
/// 45 ms): the skin put on at its first step, its textures adopted at
/// once where the device holds them already (`ddi_render::skin_store`),
/// else uploaded a budget of pixels a step, in the order
/// [`upload_noteskin`] uploads them, and shared once all are in. Nothing
/// should be drawn with it until [`StagedSkin::step`] says it is in. A
/// play's own skin is put on so too on desktop, behind its prompt (round
/// DS-A, phase 4: uploaded whole it held a frame 65 to 75 ms); the web's
/// is uploaded whole, as before ([`upload_noteskin`]).
pub struct StagedSkin<C> {
    play: Option<NoteskinPlay>,
    images: Vec<Option<C>>,
    next: usize,
    share: Option<ddi_render::skin_store::ShareKey>,
    /// What becomes of an image once uploaded, or given up (the web's
    /// closed after the frame's submission).
    release: Box<dyn FnMut(C)>,
}

impl<C: StageContent> StagedSkin<C> {
    /// `play` and its decoded `images` (in texture order; none for
    /// built-in art), to be put on a preview.
    pub fn new(
        play: NoteskinPlay,
        images: impl IntoIterator<Item = Option<C>>,
        release: Box<dyn FnMut(C)>,
    ) -> StagedSkin<C> {
        let mut images: Vec<Option<C>> = images.into_iter().collect();
        images.resize_with(play.texture_keys().len(), || None);
        StagedSkin {
            play: Some(play),
            images,
            next: 0,
            share: None,
            release,
        }
    }

    /// Puts it on `preview` (the first step) and its next textures, about
    /// `budget` pixels of them (at least one): whether it is all in.
    pub fn step(
        &mut self,
        preview: &mut impl SkinHolder,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: u64,
    ) -> bool {
        if let Some(play) = self.play.take() {
            let uploaded: Vec<bool> = play
                .texture_keys()
                .iter()
                .zip(&self.images)
                .map(|(k, i)| matches!(k, ddi_noteskin::build::TextureKey::BuiltIn(_)) || i.is_some())
                .collect();
            let mut adopted = false;
            let mut share = None;
            preview.put_noteskin(device, queue, play, &mut |renderer, play| {
                share = play
                    .content_key(&uploaded)
                    .map(|content| renderer.share_key(content));
                adopted = share
                    .as_ref()
                    .is_some_and(|key| renderer.adopt_noteskin(device, key, play));
            });
            self.share = share;
            if adopted {
                self.next = self.images.len();
                for image in self.images.drain(..).flatten() {
                    (self.release)(image);
                }
                return true;
            }
        }
        let Some((renderer, play)) = preview.noteskin_parts() else {
            return true;
        };
        let keys = play.texture_keys().to_vec();
        let mut spent = 0u64;
        while self.next < keys.len() && (spent == 0 || spent < budget) {
            let i = self.next;
            self.next += 1;
            let id = match (&keys[i], self.images.get_mut(i).and_then(Option::take)) {
                (ddi_noteskin::build::TextureKey::BuiltIn(name), _) => {
                    spent += 1;
                    renderer.add_builtin_art(device, queue, name)
                }
                (_, Some(image)) => {
                    let [w, h] = image.size();
                    spent += u64::from(w.max(1)) * u64::from(h.max(1));
                    let id = image.upload(renderer, device, queue, play.texture_mipmaps(i));
                    (self.release)(image);
                    id
                }
                (_, None) => continue,
            };
            play.set_texture(i, id);
        }
        if self.next < keys.len() {
            return false;
        }
        if !self.images.is_empty() {
            self.images.clear();
            renderer.share_noteskin(self.share.take(), play.texture_ids().to_vec());
        }
        true
    }
}

impl<C> Drop for StagedSkin<C> {
    fn drop(&mut self) {
        for image in self.images.drain(..).flatten() {
            (self.release)(image);
        }
    }
}

/// How many pixels of a skin's textures a frame puts on, following what
/// its steps take (round DS-A, phase 3: a fixed 8 Mpx a step took 5 to 11
/// ms of the maintainer's loaded machine's frames, and twice that of a
/// cold one's): each step says how long it took; one over
/// [`StageBudget::AIM_MS`] shrinks the next in proportion, one well under
/// it grows it by a quarter, between [`StageBudget::MIN`] and
/// [`StageBudget::MAX`]. What the GPU does with the pixels (their copies
/// and mipmaps) is the GPU's, met at a later frame's acquire with
/// whatever else the machine draws: the frame's whole length is no
/// measure of the step's own (the maintainer's frames waited 30 ms at
/// their acquire with no skin going in at all).
#[derive(Clone, Copy, Debug)]
pub struct StageBudget {
    pixels: f64,
}

impl StageBudget {
    /// A step's time aimed at (ms): a quarter of a 60 Hz frame.
    pub const AIM_MS: f64 = 4.0;
    /// The least put on a frame (pixels): a skin goes in whatever its
    /// steps take (Infinito's 40 Mpx in 80 frames at most).
    pub const MIN: f64 = 500_000.0;
    /// The most (pixels).
    pub const MAX: f64 = 16_000_000.0;
    /// The first step's (pixels): half of round PX-C's fixed budget.
    pub const START: f64 = 4_000_000.0;

    pub fn new() -> StageBudget {
        StageBudget {
            pixels: Self::START,
        }
    }

    /// The pixels the next step may put on.
    pub fn pixels(&self) -> u64 {
        self.pixels as u64
    }

    /// A step took `ms`.
    pub fn step(&mut self, ms: f64) {
        let next = if ms > Self::AIM_MS {
            self.pixels * (Self::AIM_MS / ms).max(0.25)
        } else if ms < Self::AIM_MS * 0.75 {
            self.pixels * 1.25
        } else {
            self.pixels
        };
        self.pixels = next.clamp(Self::MIN, Self::MAX);
    }
}

impl Default for StageBudget {
    fn default() -> Self {
        StageBudget::new()
    }
}

/// The layers in a play: the contents decoded, their textures, the
/// play's timeline.
pub struct StageView<C> {
    /// The play's layers; none between plays or when not shown.
    layers: StageLayers,
    /// Contents decoded and their size in the stage's px.
    contents: HashMap<SpriteSource, (C, (f32, f32))>,
    /// Contents copied to the GPU since the textures were last cleared.
    textures: HashMap<SpriteSource, StageTexture>,
    /// A content decoded is not on the GPU yet.
    pending: bool,
}

impl<C> Default for StageView<C> {
    fn default() -> Self {
        StageView {
            layers: StageLayers::default(),
            contents: HashMap::new(),
            textures: HashMap::new(),
            pending: false,
        }
    }
}

impl<C: StageContent> StageView<C> {
    /// The layers of the play about to start (`None`: none shown).
    pub fn set_track(&mut self, track: Option<SpriteTrack>) {
        self.layers.set_track(track);
    }

    /// Whether a play's layers are shown.
    pub fn shown(&self) -> bool {
        self.layers.shown()
    }

    /// A content decoded (an image, or text drawn), `size` in the stage's
    /// px; the one it replaces, if any, is dropped.
    pub fn add(&mut self, source: SpriteSource, content: C, size: (f32, f32)) {
        self.textures.remove(&source);
        self.contents.insert(source, (content, size));
        self.pending = true;
    }

    /// The renderer's skin textures were cleared, and these with them.
    pub fn forget_textures(&mut self) {
        self.textures.clear();
        self.pending = !self.contents.is_empty();
    }

    /// Whether a decoded content is not on the GPU yet.
    pub fn pending(&self) -> bool {
        self.pending
    }

    /// Copies the decoded contents not on the GPU yet.
    pub fn upload(&mut self, renderer: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !std::mem::take(&mut self.pending) {
            return;
        }
        for (source, (content, size)) in &self.contents {
            if self.textures.contains_key(source) {
                continue;
            }
            let id = content.upload(renderer, device, queue, false);
            self.textures
                .insert(source.clone(), StageTexture { id, size: *size });
        }
    }

    /// The back and mask quads at song second `t`, on a target `height` px
    /// tall with the field centered at `center_x`.
    pub fn quads(
        &self,
        t: f64,
        center_x: f32,
        height: f32,
        srgb: bool,
    ) -> (Vec<TexQuad>, Vec<TexQuad>) {
        let Some((sprites, size)) = self.layers.at(t) else {
            return (Vec::new(), Vec::new());
        };
        stage::quads(
            &sprites,
            size,
            center_x,
            height,
            |s| self.textures.get(s).copied(),
            srgb,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    /// A content that counts its drops.
    struct Counted(Rc<Cell<u32>>);

    impl StageContent for Counted {
        fn size(&self) -> [u32; 2] {
            [1, 1]
        }
        fn write(&self, _: &wgpu::Queue, _: &wgpu::Texture, _: [u32; 2]) {}
    }

    impl Drop for Counted {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    /// A machine where a step costs `per_mpx` ms a million pixels and
    /// `base` ms whatever it puts on: after its first few, no step is
    /// much over the aim (or the least budget's cost, where that is
    /// more), and a 40 Mpx skin goes in within a bounded number of steps,
    /// on a quick machine and on a loaded one alike.
    #[test]
    fn the_budget_follows_what_the_steps_take() {
        for (base, per_mpx) in [(0.1, 0.3), (0.5, 1.2), (1.0, 4.0), (2.0, 9.0)] {
            let mut b = StageBudget::new();
            let mut left = 40_000_000u64;
            let mut steps = 0;
            let mut over = 0;
            let bound = (StageBudget::AIM_MS * 1.5).max(base + per_mpx * StageBudget::MIN / 1e6);
            while left > 0 {
                let put = b.pixels().min(left);
                left -= put;
                let ms = base + per_mpx * put as f64 / 1e6;
                if steps > 3 && ms > bound {
                    over += 1;
                }
                b.step(ms);
                steps += 1;
                assert!(steps <= 80, "{base} {per_mpx}: {steps} steps");
            }
            assert_eq!(over, 0, "{base} {per_mpx}: {over} steps over");
        }
    }

    #[test]
    fn a_content_replaced_or_left_is_dropped() {
        let dropped = Rc::new(Cell::new(0));
        let source = SpriteSource::Image(Rc::from("a.png"));
        let mut view = StageView::default();
        assert!(!view.pending() && !view.shown());
        view.add(source.clone(), Counted(dropped.clone()), (1.0, 1.0));
        assert!(view.pending());
        view.add(source, Counted(dropped.clone()), (2.0, 2.0));
        assert_eq!(dropped.get(), 1);
        drop(view);
        assert_eq!(dropped.get(), 2);
    }

    #[test]
    fn no_track_draws_nothing() {
        let mut view = StageView::<Counted>::default();
        view.set_track(None);
        let (back, mask) = view.quads(0.0, 100.0, 480.0, false);
        assert!(back.is_empty() && mask.is_empty());
    }
}
