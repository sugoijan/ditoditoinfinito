//! A room's Twitch chat behind a Settings picture's play (round PX-H,
//! `docs/plans/ui-levels.md`, section 33): Settings → Battle's "Twitch
//! chat in rooms" shown as a play shows it, the chat's own view
//! ([`crate::chat::ChatView`], `ddi_chat::overlay`) drawn into the layer
//! the backdrop shows under the field, in the picture's settings' level,
//! style, names and opacity.
//!
//! What it shows is [`picture_script`]: a scripted chat
//! (`ddi_chat::script`) played on the picture's own clock. Who says what
//! and when is the script's; since round EM its emotes are those
//! [`crate::picture_emotes`] has in (real global ones once a chooser
//! asked for them, else the bundled fallback: the maintainer's samples
//! and Noto's emoji), their images answered from its store, never
//! fetched by the picture itself; where it has none (a test, the shells
//! before their side is installed), the shapes made by code. It is handed
//! to the chat's layer directly, never through the testing switch
//! (`ddi_session::chat::set_scripted`), so a play's chat is unchanged.
//! [`picture_script`] is the one seam where a picture's emotes come from.

use ddi_chat::cache::Fetch;
use ddi_chat::script::Script;
use ddi_render::{Painter, RunRasterizer};
use ddi_session::chat::{ChatConfig, ChatLayer, ChatSource};
use ddi_ui::state::settings::Settings;

use crate::chat::{ChatView, Decoded};

/// The picture's chat: a few chatters, emotes still and animated (every
/// picture made by code: `shape:` and `anim:`), a short burst of emotes
/// and a hype, looping every twelve seconds. Its words are data, never
/// translated, as a channel's chat is; in Latin letters alone, so that a still's first text needs no other face loaded (round PX-H's
/// cost: 62 ms for a still with Japanese and Cyrillic lines, 40 without).
const PICTURE: &str = "\
ceiling messages
emote ddiWave twitch ddipicture1 anim:circle:f06040:8:100
emote ddiStar twitch ddipicture2 shape:diamond:f0d040
emote ddiJam 7tv ddipicture3 anim:triangle:3090f0:12:70
emote ddiWide 7tv ddipicture4 shape:bar:a050e0:3
emote ddiBounce bttv ddipicture5 anim:square:60d070:10:80
emote ddiLeaf ffz ddipicture6 shape:circle:40d0d0
emote ddiSpin ffz ddipicture7 anim:bar:e0b030:16:50:2
loop 12
0.0 say mika nice combo ddiWave
0.5 say ren go go ddiStar
1.0 say jo ddiJam ddiJam ddiJam
1.4 say pia that was clean ddiWide
1.8 emotes 5 2
2.6 say lee ddiBounce ddiSpin ddiLeaf
3.2 say ken so good ddiWave
3.8 hype 6 1 ddiJam
5.0 say ana let's go ddiStar ddiStar
5.6 say tom GG ddiBounce
6.2 emotes 4 2
7.0 say ivy hi all ddiLeaf
7.6 say sam ddiWave ddiJam ddiSpin
8.4 say eve wow ddiWide
9.0 emotes 4 2
10.4 say kai one more ddiStar
11.0 say dee ddiJam ddiBounce
";

/// The chat a Settings picture shows: [`PICTURE`], its emotes those
/// [`crate::picture_emotes::shown`] has in (round EM), else its own
/// shapes.
pub fn picture_script() -> Script {
    let script = Script::parse(PICTURE).expect("the picture's chat script reads");
    script.with_emotes(&crate::picture_emotes::shown())
}

/// The chat `settings` show behind a picture's play: none where "Twitch
/// chat in rooms" is Off.
pub fn config(settings: &Settings) -> Option<ChatConfig> {
    (settings.twitch_chat != ddi_chat::Level::Off).then(|| ChatConfig {
        level: settings.twitch_chat,
        style: settings.chat_style,
        names: settings.chat_names,
        emotes_from: settings.chat_emotes_from,
        opacity: f32::from(settings.chat_opacity.min(100)) / 100.0,
        source: ChatSource::Script(picture_script()),
    })
}

/// How the chat shows in a job's key (its script is the picture's own,
/// its emotes those of [`crate::picture_emotes::version`]).
pub fn key(config: &ChatConfig, reduced: bool) -> String {
    format!(
        "{:?}|{:?}|{}|{:?}|{}|{reduced}|emotes {}",
        config.level,
        config.style,
        config.names,
        config.emotes_from,
        config.opacity,
        crate::picture_emotes::version()
    )
}

/// Seconds into the picture's chat its still shows (a moment the screen
/// has items across it).
pub const STILL_AT: f64 = 6.0;

/// The step a still's chat is played on to its moment.
const STEP: f64 = 0.1;

/// The 2D pass the pictures' chats draw with: one for them all (its text
/// is the shell's, costly to make), each chat's emotes given to it before
/// it draws ([`ChatView::lend_atlas`]).
pub fn painter(device: &wgpu::Device, queue: &wgpu::Queue, raster: Box<dyn RunRasterizer>) -> Painter {
    let mut painter = Painter::new(device, queue, ddi_render::field_preview::FORMAT);
    painter.set_rasterizer(raster);
    painter
}

/// A picture's chat being played: its layer, its view, and the chat's
/// clock.
pub struct SceneChat {
    key: String,
    layer: ChatLayer,
    view: ChatView,
    /// The picture's clock at its first frame, and the chat's second then.
    since: Option<(f64, f64)>,
    /// The chat's second last drawn.
    at: f64,
    /// Its images asked for and not in yet, and those in to hand over
    /// at the next step ([`crate::picture_emotes::answer`]).
    waiting: Vec<Fetch>,
    back: Vec<(Fetch, Option<Decoded>)>,
}

impl SceneChat {
    /// The chat `config` shows (`reduced`: motion reduced).
    pub fn new(config: ChatConfig, reduced: bool) -> SceneChat {
        let key = key(&config, reduced);
        let layer = ChatLayer::new(config);
        let view = ChatView::new(&layer, reduced);
        SceneChat {
            key,
            layer,
            view,
            since: None,
            at: 0.0,
            waiting: Vec::new(),
            back: Vec::new(),
        }
    }

    /// Whether it shows `key`'s chat.
    pub fn shows(&self, key: &str) -> bool {
        self.key == key
    }

    /// The chat at the picture's clock `clock` (`None`: its still, at
    /// [`STILL_AT`]) drawn into its layer, which `renderer` shows under
    /// the field: played on from where it was, a still's from its start
    /// in steps.
    pub fn draw(
        &mut self,
        (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
        painter: &mut Painter,
        renderer: &mut ddi_render::Renderer,
        size: [u32; 2],
        clock: Option<f64>,
    ) {
        let to = match clock {
            None => STILL_AT,
            Some(c) => {
                // A live tile starts where its still stands.
                let (c0, s0) = *self.since.get_or_insert((c, STILL_AT));
                s0 + (c - c0).max(0.0)
            }
        };
        let ratio = (size[1] as f32 / 720.0).max(0.01);
        let area = crate::chat::area(size, ratio);
        // Played on to `to` in steps (a still and a live tile's first
        // frame from the start), the last one drawn.
        let mut t = if self.at > 0.0 && self.at <= to { self.at } else { 0.0 };
        self.view.lend_atlas(device, painter);
        loop {
            t = (t + STEP).min(to);
            // Only the last step drawn into the layer.
            self.view.set_drawing(t >= to);
            self.layer.advance(t);
            // Its images from the pictures' store: those in handed over
            // at the next step, those not yet asked again then.
            for f in std::mem::take(&mut self.waiting) {
                match crate::picture_emotes::answer(&f.url) {
                    Some(d) => self.back.push((f, d)),
                    None => self.waiting.push(f),
                }
            }
            let fetched = std::mem::take(&mut self.back);
            let (waiting, back) = (&mut self.waiting, &mut self.back);
            self.view.frame(
                (device, queue, &mut *encoder),
                painter,
                renderer,
                &self.layer,
                (size, ddi_render::field_preview::FORMAT),
                &area,
                t,
                &mut |f| {
                    match crate::picture_emotes::answer(&f.url) {
                        Some(d) => back.push((f.clone(), d)),
                        None => waiting.push(f.clone()),
                    }
                    true
                },
                fetched,
            );
            if t >= to {
                break;
            }
        }
        self.at = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off shows no chat; Emotes and Messages show the picture's script,
    /// each its own still (the key differs), the testing switch untouched.
    #[test]
    fn a_pictures_chat_follows_the_settings_and_never_the_switch() {
        let at = |level| Settings {
            twitch_chat: level,
            ..Settings::default()
        };
        assert!(config(&at(ddi_chat::Level::Off)).is_none());
        let emotes = config(&at(ddi_chat::Level::Emotes)).expect("a chat");
        let messages = config(&at(ddi_chat::Level::Messages)).expect("a chat");
        assert!(matches!(emotes.source, ChatSource::Script(_)));
        assert_ne!(key(&emotes, false), key(&messages, false));
        assert_ne!(key(&emotes, false), key(&emotes, true));
        assert!(!ddi_session::chat::scripted(), "the testing switch is never set");
        // The script's every picture is made by code: no provider's
        // address to fetch, nothing asked online.
        let script = picture_script();
        assert!(!script.online());
        let emotes = script.emotes();
        assert!(!emotes.is_empty());
        for (word, _, image) in emotes {
            assert!(
                image.proxy.is_none() && (image.url.starts_with("shape:") || image.url.starts_with("anim:")),
                "{word}: {}",
                image.url
            );
        }
    }
}
