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
//!
//! Round PX-M: the chat's own rows draw it too (Chat style, Chatter
//! names, Emotes from, Chat opacity), so a picture's chat follows the
//! picture's "Emotes from" ([`picture_script`]: Twitch alone leaves the
//! other providers' words as words) and its tiles play on one clock
//! ([`SceneChat::draw`]'s `clock`: seconds since the chooser's chats
//! began), its opacity changed without playing it again
//! ([`SceneChat::set_opacity`], a dial's steps).

use ddi_chat::EmotesFrom;
use ddi_chat::cache::Fetch;
use ddi_chat::emotes::{List, Provider};
use ddi_chat::script::Script;
use ddi_render::{Painter, RunRasterizer};
use ddi_session::chat::{ChatConfig, ChatLayer, ChatSource};
use ddi_ui::state::settings::Settings;

use crate::chat::{ChatView, Decoded};

/// The picture's chat: a message of several words every 0.6 s from a
/// chatter each (round PN: so that "Emotes and messages" reads as
/// messages, eight or more on screen at its still and through its loop,
/// under the layer's own budgets), emotes still and animated among them
/// (every picture made by code: `shape:` and `anim:`), a small burst of
/// emotes and a hype, looping every twelve seconds. Its words are data, never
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
0.0 say mika that combo was so clean ddiWave
0.6 say ren first time seeing this chart ddiStar
1.2 say jo ddiJam ddiJam ddiJam
1.3 say pia how are the jumps that fast
1.9 say lee the ending is my favorite part ddiBounce
2.5 say ken hello from the back row ddiLeaf
3.0 emotes 3 1
3.1 say ana this song gets stuck in my head
3.7 say tom keep the combo going ddiSpin
4.3 say ivy the lights in this one are lovely
4.9 say sam hype for the next stage ddiWave ddiJam
5.5 say eve that hold was perfect timing
6.1 say kai who picked this song, great choice ddiStar
6.7 say dee one more full combo please
7.2 hype 4 1 ddiJam
7.3 say zoe my hands could never do that ddiWide
7.9 say max the arrows look great today
8.5 say liv good luck everyone ddiBounce ddiLeaf
9.1 say ray this is the best part coming up
9.7 say una so smooth on the stream ddiSpin
10.3 say bo calm before the big drop
10.9 say cy clap clap clap ddiWave
11.5 say fe saving this song for later
";

/// The chat a Settings picture shows: [`PICTURE`], its emotes those
/// [`crate::picture_emotes::shown`] has in (round EM), else its own
/// shapes; under "Emotes from: Twitch" (`from`, round PX-M) as a device
/// that shows Twitch's emotes alone has it: the other providers' words
/// stay words, and its two Twitch places take Twitch's own emotes where
/// they are in (a signed-in player's), else the first of the bundled ones
/// (the bundled emoji belong to no provider: fewer of them, the rest
/// words, so that the two choices differ as they do in a real chat).
pub fn picture_script(from: EmotesFrom) -> Script {
    let script = Script::parse(PICTURE).expect("the picture's chat script reads");
    let shown = crate::picture_emotes::shown();
    match from {
        EmotesFrom::TwitchAndOthers => script.with_emotes(&shown),
        EmotesFrom::TwitchOnly => {
            let mine = script.twitch_only();
            let places = mine.emotes().len();
            let twitch: List = shown
                .iter()
                .filter(|(_, e, _)| e.provider == Provider::Twitch)
                .cloned()
                .collect();
            let picked: List = if twitch.is_empty() {
                shown
                    .iter()
                    .filter(|(_, e, _)| e.provider == Provider::Test)
                    .take(places)
                    .cloned()
                    .collect()
            } else {
                twitch
            };
            mine.with_emotes(&picked)
        }
    }
}

/// The chat `settings` show behind a picture's play: none where "Twitch
/// chat in rooms" is Off.
pub fn config(settings: &Settings) -> Option<ChatConfig> {
    (settings.twitch_chat != ddi_chat::Level::Off).then(|| {
        ChatConfig::from_settings(settings, ChatSource::Script(picture_script(settings.chat_emotes_from)))
    })
}

/// How the chat shows in a job's key (its script is the picture's own,
/// its emotes those of [`crate::picture_emotes::version`]).
pub fn key(config: &ChatConfig, reduced: bool) -> String {
    format!("{}|{}", play_key(config, reduced), config.opacity)
}

/// How the chat plays, its opacity aside (a chat played is kept through a
/// change of opacity alone: Chat opacity's dial, round PX-M).
fn play_key(config: &ChatConfig, reduced: bool) -> String {
    format!(
        "{:?}|{:?}|{}|{:?}|{reduced}|emotes {}",
        config.level,
        config.style,
        config.names,
        config.emotes_from,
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
    /// The chat's second last drawn.
    at: f64,
    /// Its images asked for and not in yet, and those in to hand over
    /// at the next step ([`crate::picture_emotes::answer`]).
    waiting: Vec<Fetch>,
    back: Vec<(Fetch, Option<std::rc::Rc<Decoded>>)>,
}

impl SceneChat {
    /// The chat `config` shows (`reduced`: motion reduced).
    pub fn new(config: ChatConfig, reduced: bool) -> SceneChat {
        let key = play_key(&config, reduced);
        let layer = ChatLayer::new(config);
        let view = ChatView::new(&layer, reduced);
        SceneChat {
            key,
            layer,
            view,
            at: 0.0,
            waiting: Vec::new(),
            back: Vec::new(),
        }
    }

    /// Whether it plays the chat `config` shows (its opacity aside: put
    /// on it by [`SceneChat::set_opacity`]).
    pub fn shows(&self, config: &ChatConfig, reduced: bool) -> bool {
        self.key == play_key(config, reduced)
    }

    /// What its last drawing did (tests, round ES: each emote's rect and
    /// image).
    pub fn drawn(&self) -> crate::chat::ChatDrawn {
        self.view.drawn()
    }

    /// Its layer's opacity from now on, the chat played on as it was.
    pub fn set_opacity(&mut self, opacity: f32) {
        self.layer.set_opacity(opacity);
    }

    /// The chat at `clock` (`None`: its still, at [`STILL_AT`]; else the
    /// seconds since the chooser's chats began, from the still's moment,
    /// so that tiles begun together play on one clock) drawn into its
    /// layer, which `renderer` shows under the field: played on from
    /// where it was, a still's from its start in steps.
    pub fn draw(
        &mut self,
        (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
        painter: &mut Painter,
        renderer: &mut ddi_render::Renderer,
        size: [u32; 2],
        clock: Option<f64>,
    ) {
        // The picture's own size as the field preview draws it (within
        // the device's largest texture, `draw_scene_with`), so that the
        // layer is its target texel for texel (round ES).
        let limit = device.limits().max_texture_dimension_2d;
        let size = size.map(|v| v.clamp(1, limit));
        // A live tile starts where its still stands.
        let to = STILL_AT + clock.unwrap_or(0.0).max(0.0);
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
        let script = picture_script(EmotesFrom::TwitchAndOthers);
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

    /// The messages a picture's chat shows at `settings`' level, second by
    /// second from its still's moment round a loop: each second's items
    /// with words, their words (the layer as a play runs it, on a tile's
    /// picture at twice its size, every image ready).
    fn messages_shown(level: ddi_chat::Level) -> Vec<Vec<String>> {
        use ddi_chat::overlay::{Glyphs, Options, Overlay, Readiness};
        let settings = Settings {
            twitch_chat: level,
            ..Settings::default()
        };
        let config = config(&settings).expect("a chat");
        let mut layer = ChatLayer::new(config.clone());
        let mut overlay = Overlay::new(
            crate::chat::rules(),
            Options {
                level: config.level,
                style: config.style,
                names: config.names,
                reduced: false,
            },
            layer.sets().clone(),
        );
        let size = [704, 396];
        let area = crate::chat::area(size, size[1] as f32 / 720.0);
        let char_w = area.line * 0.55;
        let (mut seen, mut t, mut out) = (0, 0.0, Vec::new());
        let mut next = STILL_AT;
        while t < STILL_AT + 12.0 {
            t += STEP;
            layer.advance(t);
            for (n, at, event) in layer.since(seen) {
                overlay.receive(event, at, true);
                seen = n;
            }
            overlay.advance(t, &area, &|_| Readiness::Ready { aspect: 1.0 }, &mut |s| {
                s.chars().count() as f32 * char_w
            });
            if t + 1e-6 >= next {
                next += 1.0;
                out.push(
                    overlay
                        .drawn(t)
                        .filter_map(|d| {
                            let words: String = d
                                .laid
                                .iter()
                                .filter_map(|l| match &l.what {
                                    Glyphs::Text(w) => Some(w.trim().to_string()),
                                    _ => None,
                                })
                                .collect::<Vec<_>>()
                                .join(" ");
                            (!words.trim().is_empty()).then_some(words)
                        })
                        .collect(),
                );
            }
        }
        out
    }

    /// Round PN: "Emotes and messages" reads as messages: at its still's
    /// moment and through its loop many messages of several words are on
    /// screen, under the layer's own budgets; "Emotes" shows none.
    #[test]
    fn the_pictures_chat_shows_messages_through_its_loop() {
        let shown = messages_shown(ddi_chat::Level::Messages);
        let long = |m: &Vec<String>| m.iter().filter(|w| w.chars().count() >= 16).count();
        assert!(long(&shown[0]) >= 8, "at the still: {:?}", shown[0]);
        for (k, s) in shown.iter().enumerate() {
            assert!(long(s) >= 6, "{k} s into the loop: {s:?}");
        }
        let emotes = messages_shown(ddi_chat::Level::Emotes);
        assert!(emotes.iter().all(Vec::is_empty), "{emotes:?}");
    }

    /// Emotes from (round PX-M): Twitch alone knows the script's Twitch
    /// emotes alone, the others' words left as words; the two choices'
    /// stills differ by their keys, and a change of opacity alone plays
    /// the same chat.
    #[test]
    fn twitch_alone_shows_fewer_emotes_than_with_the_others() {
        let at = |from| Settings {
            twitch_chat: ddi_chat::Level::Messages,
            chat_emotes_from: from,
            ..Settings::default()
        };
        let all = picture_script(EmotesFrom::TwitchAndOthers);
        let twitch = picture_script(EmotesFrom::TwitchOnly);
        assert_eq!(all.emotes().len(), 7);
        let words: Vec<String> = twitch.emotes().into_iter().map(|(w, ..)| w).collect();
        assert_eq!(words, ["ddiWave", "ddiStar"]);
        assert!(
            twitch
                .emotes()
                .iter()
                .all(|(_, e, _)| e.provider == ddi_chat::emotes::Provider::Twitch)
        );
        let (a, b) = (
            config(&at(EmotesFrom::TwitchAndOthers)).unwrap(),
            config(&at(EmotesFrom::TwitchOnly)).unwrap(),
        );
        assert_ne!(key(&a, false), key(&b, false));
        let mut dim = a.clone();
        dim.opacity = 0.2;
        assert_ne!(key(&a, false), key(&dim, false));
        let chat = SceneChat::new(a, false);
        assert!(chat.shows(&dim, false));
        assert!(!chat.shows(&b, false));
    }
}
