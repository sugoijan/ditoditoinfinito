//! A room host's Twitch chat behind the play, placed and drawn
//! (`docs/plans/multiplayer-twitch.md`, C6, C7, C9, C10): the session's
//! chat events (`ddi_session::chat`) taken into the layer
//! (`ddi_chat::overlay`) on the host's clock, its items placed over the
//! whole screen in the device's chosen style (round TW5: an ambient
//! effect behind the play's field, the opponents' fields and the HUD,
//! nothing routed around them; the field filter's band dims it in the
//! lanes), and drawn by the play's own 2D painter into a texture the
//! backdrop shows under the field (`ddi_render::Renderer::set_chat_layer`):
//! the text through the platform's runs as the lyrics' is, the emotes
//! from one atlas (one batch), every one by itself.
//!
//! It is the first thing shed when the play's frames run late: no new
//! items while the last measured second was late (the signal the dancing
//! hand's load rule reads, `ddi_session::hand_load`), the items already on
//! screen going on, every animated emote held on the frame it had.
//!
//! Animated emotes (round TW4, `ddi_chat::anim`): each frame a cell of the
//! atlas, the frame drawn chosen by the layer's own clock (the host's,
//! held while shedding, standing still under reduced motion), so every
//! copy of an emote shows the same frame.

use ddi_actor::text::{TextMeasure, TextStyle};
use ddi_chat::cache::{ATLAS, Answer, EmoteCache, Fetch, Got, Via, fit};
use ddi_chat::overlay::{Area, CHAT_OVERLAY_V1, CHAT_OVERLAY_V2, Glyphs, Look, Options, Overlay, Rules};
use ddi_render::texture_cache::TextureKey;
use ddi_render::{DrawList, Painter, Quad, Renderer};
use ddi_session::chat::ChatLayer;

/// The faces chat text is set in: the system's, so any script a chat
/// writes draws.
pub const FONT: &str = "system-ui, \"Noto Sans\", sans-serif";

/// The text's size over an item's height.
const TEXT_SIZE: f32 = 0.62;

/// The chat's one quiet color, its names', and the soft shadow under the
/// text.
const TEXT: [f32; 3] = [0.93, 0.92, 0.98];
const NAME: [f32; 3] = [0.72, 0.78, 0.98];
const SHADOW: [f32; 3] = [0.02, 0.0, 0.05];

thread_local! {
    static LOOK: std::cell::Cell<Option<Look>> = const { std::cell::Cell::new(None) };
    static RULES: std::cell::Cell<Option<Rules>> = const { std::cell::Cell::new(None) };
}

/// TESTING ONLY (round DE): the rules plays from now on are laid by in
/// place of `chat-overlay-v2`'s, for the studies' comparison (the web's
/// `mpfakechatrules=v1`, desktop's `chat_offscreen` study): `None`, v2's.
pub fn set_rules(rules: Option<Rules>) {
    RULES.with(|r| r.set(rules));
}

/// The rules by their name, for [`set_rules`] (`v1`, `v2` or the names).
pub fn rules_named(name: &str) -> Option<Rules> {
    match name {
        "v1" | "chat-overlay-v1" => Some(CHAT_OVERLAY_V1),
        "v2" | "chat-overlay-v2" => Some(CHAT_OVERLAY_V2),
        _ => None,
    }
}

/// TESTING ONLY: the look plays from now on are drawn in (round TW5's
/// candidates, [`ddi_chat::overlay::LOOKS`], for the pictures shown to
/// the maintainer; the web's `mpfakechatlook`, desktop's
/// `--mp-dev-chat-look`); `None`, `chat-overlay-v2`'s own.
pub fn set_look(look: Option<Look>) {
    LOOK.with(|l| l.set(look));
}

/// The rules a play's chat is laid by: `chat-overlay-v2` (or, TESTING
/// ONLY, those [`set_rules`] set), in the look [`set_look`] set where one
/// is.
pub fn rules() -> Rules {
    let base = RULES.with(std::cell::Cell::get).unwrap_or(CHAT_OVERLAY_V2);
    Rules {
        look: LOOK.with(std::cell::Cell::get).unwrap_or(base.look),
        ..base
    }
}

/// The atlas's source for the painter.
const ATLAS_SOURCE: &str = "chat:emotes";

/// A decoded emote image: its frames' size (at most [`fit`]'s), their
/// RGBA rows one frame after another, straight alpha, encoded, and each
/// frame's duration, milliseconds (one frame: a still image).
#[derive(Clone, Debug)]
pub struct Decoded {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
    pub durations: Vec<u32>,
}

impl Decoded {
    /// A still image.
    pub fn still(size: [u32; 2], rgba: Vec<u8>) -> Decoded {
        Decoded {
            size,
            rgba,
            durations: vec![0],
        }
    }

    /// Frame `k`'s pixels.
    pub fn frame(&self, k: usize) -> Option<&[u8]> {
        let n = (self.size[0] as usize) * (self.size[1] as usize) * 4;
        self.rgba.get(k * n..(k + 1) * n)
    }
}

/// An item's height for a target `size` pixels, `ratio` of them a
/// logical pixel: a 22nd of the height (a 14th of the width on a screen
/// held upright), between 18 and 40 logical pixels.
pub fn line_for([width, height]: [f32; 2], ratio: f32) -> f32 {
    (height / 22.0).min(width / 14.0).clamp(18.0 * ratio, 40.0 * ratio)
}

/// What the last frame did, for the debug state and the tests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatDrawn {
    /// Items drawn, their text runs and emotes.
    pub items: usize,
    pub runs: usize,
    pub emotes: usize,
    /// New items are held back (the frames run late).
    pub shed: bool,
    /// The layer's statistics since the play began.
    pub stats: ddi_chat::overlay::Stats,
    /// Images ready, in flight, failed; hosts through the proxy.
    pub images: (usize, usize, usize, usize),
    /// Animated emotes ready and the atlas units their frames take.
    pub animated: (usize, usize),
    /// Images by provider: ready, in flight, failed, animated ready
    /// (the global-emotes demo's report, round TW5).
    pub providers: Vec<(&'static str, [usize; 4])>,
    /// The hosts that needed our server's proxy this session.
    pub proxied: Vec<String>,
    /// The animation clock, milliseconds (held while shedding, 0 under
    /// reduced motion).
    pub anim_ms: u64,
    /// Each emote drawn this frame (which frame of it showed).
    pub emotes_drawn: Vec<EmoteDrawn>,
    /// The level and the style shown (the device's, under the room's
    /// ceiling: the same everywhere since round TW5).
    pub shown: Option<(ddi_chat::Level, ddi_chat::Style)>,
    /// The look's name (`chat-overlay-v2`'s, or a candidate's).
    pub look: &'static str,
    /// The rules' name (`chat-overlay-v2`, or for a study v1).
    pub rules: &'static str,
    /// The texts drawn, for tests (each item's text pieces joined).
    pub texts: Vec<String>,
    /// Where each item was, `[x, y, width, height]` target pixels.
    pub boxes: Vec<[f32; 4]>,
    /// The layer's opacity.
    pub opacity: f32,
    /// The layer's size, pixels: the target the items were placed in
    /// (round ES: shown on its target texel for texel).
    pub layer: [u32; 2],
    /// Milliseconds this frame's chat took on the main thread.
    pub ms: f64,
}

/// An emote as a frame drew it, for the debug state and the tests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmoteDrawn {
    /// Its item's id (the same while the item is on screen).
    pub item: u64,
    /// Where it was drawn, `[left, top, right, bottom]` target pixels.
    pub rect: [f32; 4],
    /// Its atlas cell's left and top: which frame showed.
    pub cell: [u32; 2],
    /// Its first frame's cell's left and top: which emote it is (every
    /// copy of an emote has the same).
    pub first: [u32; 2],
    /// Its provider animates it.
    pub animated: bool,
    /// Its image's size in the atlas, pixels: the shape the rect keeps
    /// (round ES).
    pub image: [u32; 2],
    /// Its id (its provider's).
    pub id: String,
}

/// The chat's view over a play.
pub struct ChatView {
    /// The layer it was made for ([`ChatLayer::id`]).
    layer_id: u64,
    overlay: Overlay,
    cache: EmoteCache,
    seen: u64,
    /// The chat's emote sets taken (round TW6: the live chat's come in as
    /// the providers answer).
    sets_version: u64,
    atlas: Option<wgpu::Texture>,
    layer: Option<wgpu::Texture>,
    list: DrawList,
    /// New items are held back since a late second, until a good one.
    shed: bool,
    /// The host second the first measured second ended at.
    since: Option<f64>,
    /// Animated emotes' clock.
    clock: ddi_chat::anim::Clock,
    /// What the last frame did, of which [`ChatView::drawn`] makes the
    /// record when asked (not each frame); none before the first.
    last: Option<Last>,
    /// Milliseconds the last frame's chat took ([`ChatView::set_ms`]).
    ms: f64,
    /// Frames are drawn into the layer (else only taken in and placed: a
    /// Settings picture's chat played on to its moment, round PX-H).
    drawing: bool,
    /// The game's own `emotes/` folder the chat's emoji are drawn from
    /// (round EM2, `ddi_chat::emoji`); none: they draw nothing.
    emoji: Option<String>,
}

/// What a frame did that is not read again from the overlay and the
/// cache (which stay as they were until the next frame).
#[derive(Clone, Copy, Debug)]
struct Last {
    now: f64,
    anim_ms: u64,
    shed: bool,
    items: usize,
    runs: usize,
    emotes: usize,
    opacity: f32,
    layer: [u32; 2],
}

impl ChatView {
    /// The view of `chat`, reduced motion as `reduced`.
    pub fn new(chat: &ChatLayer, reduced: bool) -> ChatView {
        let c = chat.config();
        ChatView {
            layer_id: chat.id(),
            overlay: Overlay::new(
                rules(),
                Options {
                    level: c.level,
                    style: c.style,
                    names: c.names,
                    reduced,
                },
                chat.sets().clone(),
            ),
            // The scripted chat's own pictures come from no provider: no
            // proxy; the global-emotes demo's real ones through ours.
            cache: EmoteCache::new(chat.api()),
            seen: 0,
            sets_version: chat.sets_version(),
            atlas: None,
            layer: None,
            list: DrawList::new(),
            shed: false,
            since: None,
            clock: ddi_chat::anim::Clock::default(),
            last: None,
            ms: 0.0,
            drawing: true,
            emoji: None,
        }
    }

    /// The chat's emoji drawn from the game's own `emotes/` folder at
    /// `base` (ending in `/`; round EM2): its images asked of the shell as
    /// any emote's, through the cache. None: an emoji draws nothing.
    pub fn set_emoji_base(&mut self, base: Option<String>) {
        if base.is_some() {
            // The table read now rather than in a frame of a burst.
            ddi_chat::emoji::len();
        }
        self.emoji = base;
        let sets = self.with_emoji(self.overlay.sets().clone());
        self.overlay.set_sets(sets);
    }

    /// `sets` with the emoji's folder.
    fn with_emoji(&self, mut sets: ddi_chat::emotes::EmoteSets) -> ddi_chat::emotes::EmoteSets {
        sets.set_emoji_base(self.emoji.clone());
        sets
    }

    /// Its emotes' atlas given to `painter` again (a 2D pass several
    /// views draw with, each its own atlas: Settings' pictures' chats,
    /// round PX-H).
    pub fn lend_atlas(&self, device: &wgpu::Device, painter: &mut Painter) {
        if let Some(t) = &self.atlas {
            painter.set_external_image(device, ATLAS_SOURCE, Some(t));
        }
    }

    /// Whether the next frames are drawn into the layer, or only take in
    /// the chat's events and place its items (round PX-H: a picture's chat
    /// played on to its moment, drawn there alone).
    pub fn set_drawing(&mut self, drawing: bool) {
        self.drawing = drawing;
    }

    /// Whether it is the view of `chat` (round SD: a stage's layer made
    /// anew for another channel needs a view of its own).
    pub fn shows(&self, chat: &ChatLayer) -> bool {
        self.layer_id == chat.id()
    }

    /// The animation clock at host second `now`: running unless the
    /// frames run late (held on the frame it had) or motion is reduced
    /// (every emote's first frame, still); its milliseconds.
    pub fn tick_clock(&mut self, now: f64) -> u64 {
        let running = !self.shed && !self.overlay.options().reduced;
        self.clock.advance(now, running);
        self.clock.ms()
    }

    /// What the last frame did, made now from what it left (the overlay
    /// and the cache as it left them).
    pub fn drawn(&self) -> ChatDrawn {
        let Some(last) = self.last else {
            return ChatDrawn {
                ms: self.ms,
                ..ChatDrawn::default()
            };
        };
        let mut drawn = ChatDrawn {
            items: last.items,
            runs: last.runs,
            emotes: last.emotes,
            shed: last.shed,
            stats: self.overlay.stats(),
            images: self.cache.counts(),
            animated: self.cache.animated(),
            providers: [
                ddi_chat::emotes::Provider::Twitch,
                ddi_chat::emotes::Provider::SevenTv,
                ddi_chat::emotes::Provider::Bttv,
                ddi_chat::emotes::Provider::Ffz,
                ddi_chat::emotes::Provider::Emoji,
            ]
            .into_iter()
            .map(|p| (ddi_chat::global::provider_name(p), self.cache.counts_by(p)))
            .collect(),
            proxied: self.cache.proxied_hosts(),
            anim_ms: last.anim_ms,
            shown: Some((self.overlay.options().level, self.overlay.options().style)),
            look: self.overlay.rules().look.name,
            rules: self.overlay.rules().name,
            opacity: last.opacity,
            layer: last.layer,
            ms: self.ms,
            ..ChatDrawn::default()
        };
        for d in self.overlay.drawn(last.now) {
            let h = d.height * d.scale;
            let mut words = String::new();
            for l in d.laid {
                match &l.what {
                    Glyphs::Name(_) => {}
                    Glyphs::Text(t) => words.push_str(t),
                    Glyphs::Emote(e) => {
                        let Some(cell) = self.cache.cell_at(e, last.anim_ms) else {
                            continue;
                        };
                        let first = self.cache.cell(e).unwrap_or(cell);
                        drawn.emotes_drawn.push(EmoteDrawn {
                            item: d.id,
                            rect: emote_rect(&d, l, [cell[2], cell[3]]),
                            cell: [cell[0], cell[1]],
                            first: [first[0], first[1]],
                            animated: e.animated,
                            image: [cell[2], cell[3]],
                            id: e.id.clone(),
                        });
                        words.push('◆');
                    }
                }
            }
            drawn.texts.push(words);
            drawn.boxes.push([d.x, d.y, d.width * d.scale, h]);
        }
        drawn
    }

    /// Whether new items are held back now (the frames run late).
    pub fn shedding(&self) -> bool {
        self.shed
    }

    /// A measured second (`second`) ended at host second `now`: whether
    /// it was late as the dancing hand's rule has it (fewer frames than
    /// [`ddi_session::hand_load::LATE_SHARE`] of the refresh; a one-off
    /// stall, [`ddi_session::hand_load::HITCH_MS`], and the play's first
    /// [`ddi_session::hand_load::WARMUP_MS`] count for nothing). New items
    /// are held back from a late second to the next good one.
    pub fn second(&mut self, second: ddi_platform::video::Second, refresh: f64, now: f64) {
        use ddi_session::hand_load::{HITCH_MS, LATE_SHARE, WARMUP_MS};
        let since = *self.since.get_or_insert(now);
        if second.worst_ms > HITCH_MS || (now - since) * 1000.0 < WARMUP_MS {
            self.shed = false;
            return;
        }
        self.shed = second.fps < LATE_SHARE * refresh;
    }

    /// One frame at host second `now` into `target` (`size` pixels, the
    /// painter's format): the events since the last frame taken in, the
    /// images fetched (`fetch` hands a shell's fetch on, false where it
    /// cannot; `fetched` are those back since), the items placed in `area`
    /// and drawn into the layer, which `renderer` shows under the field.
    #[allow(clippy::too_many_arguments)]
    pub fn frame<D: std::borrow::Borrow<Decoded>>(
        &mut self,
        (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
        painter: &mut Painter,
        renderer: &mut Renderer,
        chat: &ChatLayer,
        (size, format): ([u32; 2], wgpu::TextureFormat),
        area: &Area,
        now: f64,
        fetch: &mut dyn FnMut(&Fetch) -> bool,
        fetched: Vec<(Fetch, Option<D>)>,
    ) {
        let accepting = !self.shed;
        // Round SD: what the room shows changed while the stage plays.
        if chat.config().level != self.overlay.options().level {
            self.overlay.set_level(chat.config().level);
        }
        if chat.sets_version() != self.sets_version {
            self.sets_version = chat.sets_version();
            let sets = self.with_emoji(chat.sets().clone());
            self.overlay.set_sets(sets);
        }
        for (n, at, event) in chat.since(self.seen) {
            self.overlay.receive(event, at, accepting);
            self.seen = n;
        }
        // The images: kept recent while wanted or drawn, new ones asked
        // for, those back placed in the atlas.
        self.cache.next_frame();
        let sets = self.overlay.sets();
        for e in self.overlay.wanted().into_iter().chain(self.overlay.drawn_emotes()) {
            self.cache.want(e, sets);
        }
        // Those fetched (shared, a picture's: never copied), then those
        // made here.
        let mut made = Vec::new();
        for f in self.cache.start() {
            if let Some((size, rgba)) = ddi_chat::script::shape_pixels(&f.url) {
                // The scripted chat's own plain shapes, drawn here.
                made.push((f, Some(Decoded::still(size, rgba))));
            } else if let Some((size, rgba, durations)) = ddi_chat::script::anim_pixels(&f.url) {
                made.push((
                    f,
                    Some(Decoded {
                        size,
                        rgba,
                        durations,
                    }),
                ));
            } else if !fetch(&f) {
                made.push((f, None));
            }
        }
        let fetched = fetched.iter().map(|(f, d)| (f, d.as_ref().map(std::borrow::Borrow::borrow)));
        for (f, decoded) in fetched.chain(made.iter().map(|(f, d)| (f, d.as_ref()))) {
            let got = decoded.as_ref().map(|d| Got {
                size: d.size,
                durations: d.durations.clone(),
            });
            let answer = self.cache.fetched(&f.emote, f.via, got);
            if let (Answer::Place { cells }, Some(d)) = (answer, decoded) {
                let atlas = self.atlas.get_or_insert_with(|| {
                    let t = device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("ddi-chat-emotes"),
                        size: wgpu::Extent3d {
                            width: ATLAS[0],
                            height: ATLAS[1],
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    });
                    painter.set_external_image(device, ATLAS_SOURCE, Some(&t));
                    t
                });
                for (k, cell) in cells.into_iter().enumerate() {
                    if let Some(frame) = d.frame(k) {
                        write_cell(queue, atlas, cell, d.size, frame);
                    }
                }
            }
        }
        let anim_ms = self.tick_clock(now);
        let line = area.line;
        let style = TextStyle::new(FONT, line * TEXT_SIZE);
        {
            let mut measure = painter.measure(1.0);
            let cache = &self.cache;
            self.overlay.advance(
                now,
                area,
                &|e| cache.readiness(e),
                &mut |t| measure.measure(t, &style).advance,
            );
        }
        if !self.drawing {
            return;
        }
        self.list.clear();
        let atlas_id = painter.texture(TextureKey {
            source: ATLAS_SOURCE.into(),
            max_side: 0,
            blurred: false,
        });
        let mut drawn = Last {
            now,
            anim_ms,
            shed: self.shed,
            items: 0,
            runs: 0,
            emotes: 0,
            opacity: 0.0,
            layer: size,
        };
        // The text first (its shadow, then it), the emotes after, all from
        // the atlas: one batch.
        let mut emotes: Vec<Quad> = Vec::new();
        let shadow = (line / 24.0).max(1.0);
        for d in self.overlay.drawn(now) {
            drawn.items += 1;
            let s = d.scale;
            let h = d.height * s;
            let text_style = TextStyle::new(FONT, line * TEXT_SIZE * s);
            let ty = d.y + (h - text_style.line_height()) / 2.0;
            for l in d.laid {
                let x = d.x + l.x * s;
                match &l.what {
                    Glyphs::Name(t) | Glyphs::Text(t) => {
                        let color = match &l.what {
                            Glyphs::Name(_) => NAME,
                            _ => TEXT,
                        };
                        let [r, g, b] = SHADOW;
                        self.list
                            .text(t.as_str(), &text_style, x + shadow, ty + shadow, [r, g, b, 0.7 * d.alpha]);
                        let [r, g, b] = color;
                        self.list.text(t.as_str(), &text_style, x, ty, [r, g, b, d.alpha]);
                        drawn.runs += 1;
                    }
                    Glyphs::Emote(e) => {
                        let Some(cell) = self.cache.cell_at(e, anim_ms) else {
                            continue;
                        };
                        let rect = emote_rect(&d, l, [cell[2], cell[3]]);
                        let [cx, cy, cw, ch] = cell.map(|v| v as f32);
                        let [aw, ah] = ATLAS.map(|v| v as f32);
                        emotes.push(Quad {
                            texture: Some(atlas_id),
                            uv: [cx / aw, cy / ah, (cx + cw) / aw, (cy + ch) / ah],
                            ..Quad::plain(rect, [1.0, 1.0, 1.0, d.alpha])
                        });
                        drawn.emotes += 1;
                    }
                }
            }
        }
        for q in emotes {
            self.list.quad(q);
        }
        let opacity = chat.config().opacity;
        if drawn.items == 0 || opacity <= 0.0 {
            // Nothing to show: no pass, nothing composited.
            renderer.set_chat_layer(device, None);
        } else {
            let layer = match &self.layer {
                Some(t) if t.width() == size[0] && t.height() == size[1] && t.format() == format => {
                    t.clone()
                }
                _ => {
                    let t = device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("ddi-chat-layer"),
                        size: wgpu::Extent3d {
                            width: size[0].max(1),
                            height: size[1].max(1),
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    });
                    self.layer = Some(t.clone());
                    t
                }
            };
            let view = layer.create_view(&wgpu::TextureViewDescriptor::default());
            painter.draw(
                device,
                queue,
                encoder,
                &view,
                size,
                1.0,
                Some(wgpu::Color::TRANSPARENT),
                &self.list,
                &mut |_, _| {},
            );
            renderer.set_chat_layer(device, Some((&layer, opacity)));
            drawn.opacity = opacity;
        }
        if chat.is_live() {
            chat.note_view(ddi_session::chat::ViewNote {
                stats: self.overlay.stats(),
                images: self.cache.counts(),
                proxied: self.cache.proxied_hosts(),
                animated: self.cache.animated().0,
                per_second: self.overlay.rules().per_second,
                cut_at: self.overlay.rules().cut.emotes,
            });
        }
        self.last = Some(drawn);
    }

    /// The milliseconds the last frame's chat took (the shell's clock).
    pub fn set_ms(&mut self, ms: f64) {
        self.ms = ms;
    }
}

/// An emote's share of its place's sides left clear about it.
const EMOTE_PAD: f32 = 0.04;

/// Where an emote laid in item `d` is drawn, `[left, top, right,
/// bottom]` target pixels, its image `image` pixels in the atlas: its
/// place (its own height, centered in the item's) less
/// [`EMOTE_PAD`] at each side, and in it the image as large as fits at
/// its own shape, centered (round ES: before, the image filled its place
/// with the pad taken from its height alone, 8.7% wider than its shape,
/// and filled a place the overlay had widened or narrowed).
fn emote_rect(d: &ddi_chat::overlay::Drawn<'_>, l: &ddi_chat::overlay::Laid, image: [u32; 2]) -> [f32; 4] {
    let s = d.scale;
    let h = d.height * s;
    let eh = l.height * s;
    let ew = l.width * s;
    let cx = d.x + l.x * s + ew / 2.0;
    let cy = d.y + h / 2.0;
    let (pw, ph) = (ew * (1.0 - 2.0 * EMOTE_PAD), eh * (1.0 - 2.0 * EMOTE_PAD));
    let aspect = image[0].max(1) as f32 / image[1].max(1) as f32;
    let (w, h) = if pw > ph * aspect { (ph * aspect, ph) } else { (pw, pw / aspect) };
    [cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0]
}

/// Writes a frame of `size` pixels (`rgba`) into `cell` of the atlas
/// (cut to the cell where it is larger).
fn write_cell(queue: &wgpu::Queue, atlas: &wgpu::Texture, cell: [u32; 4], size: [u32; 2], rgba: &[u8]) {
    let [x, y, cw, ch] = cell;
    let [w, h] = size;
    let (cw, ch) = (cw.min(w), ch.min(h));
    if cw == 0 || ch == 0 || rgba.len() < (w * h * 4) as usize {
        return;
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: atlas,
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: cw,
            height: ch,
            depth_or_array_layers: 1,
        },
    );
}

/// The size a shell decodes an emote image of `size` pixels to: the
/// atlas's row height, its width in proportion ([`fit`]).
pub fn decode_size(size: [u32; 2]) -> [u32; 2] {
    fit(size)
}

/// The proxy's way of asking: whether a fetch went through it (for the
/// shells' logs).
pub fn proxied(f: &Fetch) -> bool {
    f.via == Via::Proxy
}

/// Where the chat goes in a play: the whole of a `size` target (round
/// TW5: behind the field, the opponents' fields and the HUD, nothing
/// routed around), its lines sized for the screen, `ratio` target pixels
/// a logical one.
pub fn area(size: [u32; 2], ratio: f32) -> Area {
    let [w, h] = size.map(|v| v as f32);
    Area::new([w, h], line_for([w, h], ratio))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_platform::video::Second;
    use ddi_session::chat::{ChatConfig, ChatSource};

    fn view() -> ChatView {
        let chat = ChatLayer::new(ChatConfig {
            level: ddi_chat::Level::Messages,
            style: ddi_chat::Style::Across,
            names: false,
            emotes_from: ddi_chat::EmotesFrom::TwitchAndOthers,
            opacity: 0.6,
            source: ChatSource::Script(ddi_chat::script::Script::builtin("demo").unwrap()),
        });
        ChatView::new(&chat, false)
    }

    /// Round ES: an emote is drawn at its image's own shape, whatever its
    /// place: as large as fits in the place less its pad at every side,
    /// centered, for images from 1:5 to 6:1 in places the overlay gave
    /// them (as wide as the image, the narrowest's, the widest's), at
    /// items' scales and heights; and an image's atlas cell (its shape
    /// kept, `ddi_chat::cache::fit`) gives the same.
    #[test]
    fn an_emote_is_drawn_at_its_images_shape() {
        use ddi_chat::cache::fit;
        use ddi_chat::emotes::{Emote, Provider};
        use ddi_chat::overlay::{Drawn, Glyphs, Laid};
        let mut checked = 0;
        for source in [[64, 64], [72, 72], [112, 56], [56, 112], [13, 64], [384, 64], [224, 32], [28, 140], [1000, 50]] {
            let image = fit(source);
            let shape = source[0] as f32 / source[1] as f32;
            // Within a pixel of the cell's 64 (or its height).
            assert!(
                (image[0] as f32 - image[1] as f32 * shape).abs() <= 1.0
                    || (image[1] as f32 - image[0] as f32 / shape).abs() <= 1.0,
                "{source:?}: {image:?}"
            );
            let aspect = image[0] as f32 / image[1] as f32;
            for (line, scale, item) in [(30.0, 1.0, 30.0), (48.0, 1.15, 60.0), (19.0, 0.85, 19.0)] {
                for place in [aspect.clamp(0.25, 4.0), 1.0, 4.0, 0.25] {
                    let laid = [Laid {
                        what: Glyphs::Emote(Emote::new(Provider::Twitch, "e")),
                        x: 7.0,
                        width: line * place,
                        height: line,
                    }];
                    let d = Drawn {
                        id: 1,
                        x: 100.0,
                        y: 50.0,
                        scale,
                        alpha: 1.0,
                        width: 7.0 + line * place,
                        height: item,
                        laid: &laid,
                    };
                    let [l, t, r, b] = emote_rect(&d, &laid[0], image);
                    let (w, h) = (r - l, b - t);
                    assert!(((w / h) - aspect).abs() < 1e-3 * aspect, "{source:?} in {place}: {w}x{h}");
                    // In its place less the pad, touching it on one axis.
                    let (pw, ph) = (line * place * scale, line * scale);
                    let pad = 1.0 - 2.0 * EMOTE_PAD;
                    assert!(w <= pw * pad + 1e-3 && h <= ph * pad + 1e-3, "{source:?} in {place}");
                    assert!((w - pw * pad).abs() < 1e-3 || (h - ph * pad).abs() < 1e-3, "{source:?} in {place}");
                    // Centered on it.
                    let (cx, cy) = (100.0 + (7.0 + line * place / 2.0) * scale, 50.0 + item * scale / 2.0);
                    assert!(((l + r) / 2.0 - cx).abs() < 1e-3 && ((t + b) / 2.0 - cy).abs() < 1e-3);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 9 * 3 * 4);
    }

    /// The chat is shed as the dancing hand's rule reads a late second:
    /// a late second holds new items back until a good one; the play's
    /// first seconds and a one-off stall count for nothing.
    #[test]
    fn new_items_are_held_back_from_a_late_second_to_a_good_one() {
        let mut v = view();
        let late = Second {
            fps: 40.0,
            worst_ms: 40.0,
        };
        let good = Second {
            fps: 60.0,
            worst_ms: 18.0,
        };
        v.second(late, 60.0, 10.0);
        assert!(!v.shedding(), "warming up");
        v.second(late, 60.0, 13.0);
        assert!(v.shedding());
        v.second(good, 60.0, 14.0);
        assert!(!v.shedding());
        let stall = Second {
            fps: 30.0,
            worst_ms: 400.0,
        };
        v.second(stall, 60.0, 15.0);
        assert!(!v.shedding(), "a stall is not load");
    }

    /// Round TW4: animated emotes' clock runs on the host's seconds, is
    /// held on the frame it had while the frames run late (the same
    /// reading that holds new items back), and stands still under reduced
    /// motion.
    #[test]
    fn animation_is_held_from_a_late_second_and_still_when_reduced() {
        let mut v = view();
        assert_eq!(v.tick_clock(10.0), 0);
        assert_eq!(v.tick_clock(10.5), 500);
        let late = Second {
            fps: 40.0,
            worst_ms: 40.0,
        };
        v.second(late, 60.0, 9.0);
        v.second(late, 60.0, 12.0);
        assert!(v.shedding());
        assert_eq!(v.tick_clock(11.0), 500, "held");
        assert_eq!(v.tick_clock(12.0), 500, "held");
        v.second(
            Second {
                fps: 60.0,
                worst_ms: 18.0,
            },
            60.0,
            13.0,
        );
        assert_eq!(v.tick_clock(12.25), 750, "on from where it held");
        let chat = ChatLayer::new(ChatConfig {
            level: ddi_chat::Level::Emotes,
            style: ddi_chat::Style::Falling,
            names: false,
            emotes_from: ddi_chat::EmotesFrom::TwitchAndOthers,
            opacity: 0.6,
            source: ChatSource::Script(ddi_chat::script::Script::builtin("emotes").unwrap()),
        });
        let mut reduced = ChatView::new(&chat, true);
        for t in 0..50 {
            assert_eq!(reduced.tick_clock(f64::from(t) * 0.1), 0);
        }
    }

    /// Round TW5: the area is the whole screen, whatever the play's
    /// layout (a phone held upright included).
    #[test]
    fn the_area_is_the_whole_screen() {
        for (size, ratio) in [([1280, 720], 1.0), ([1170, 2532], 3.0), ([2532, 1170], 3.0)] {
            let a = area(size, ratio);
            assert_eq!(a.size, size.map(|v| v as f32));
            assert_eq!(a.line, line_for(a.size, ratio));
        }
    }

    /// The look and the rules set for tests, else `chat-overlay-v2`'s
    /// (round DE: v1's limits tripled).
    #[test]
    fn the_rules_are_v2s_unless_a_test_sets_others() {
        assert_eq!(rules(), CHAT_OVERLAY_V2);
        assert_eq!(rules().name, ddi_chat::RULES_NAME);
        assert_eq!(
            (rules().cut.emotes, rules().on_screen, rules().emotes_on_screen, rules().per_second),
            (24, 240, 480, 60)
        );
        set_look(Some(ddi_chat::overlay::LOOK_AS_BUILT));
        assert_eq!(rules().look.name, "as-built");
        assert_eq!(rules().on_screen, CHAT_OVERLAY_V2.on_screen);
        set_rules(rules_named("v1"));
        assert_eq!((rules().on_screen, rules().look.name), (80, "as-built"));
        set_look(None);
        assert_eq!(rules(), CHAT_OVERLAY_V1);
        set_rules(None);
        assert_eq!(rules(), CHAT_OVERLAY_V2);
    }

    #[test]
    fn a_line_suits_the_screen() {
        assert_eq!(line_for([1280.0, 720.0], 1.0), 720.0 / 22.0);
        // A phone held upright: a 14th of its width.
        assert_eq!(line_for([1170.0, 2532.0], 3.0), 1170.0 / 14.0);
        assert_eq!(line_for([320.0, 200.0], 1.0), 18.0);
    }
}
