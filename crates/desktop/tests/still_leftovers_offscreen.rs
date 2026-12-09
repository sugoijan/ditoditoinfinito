//! Round ES: a picture of Settings shows only what it was asked to show,
//! whatever its preview drew before. A chat scene (Twitch chat in rooms'
//! stage, its chat behind the play) is drawn first on the stills'
//! previews, then each other kind of picture at other sizes (the field
//! preview, a phrase of notes in the lanes alone, a scene without a chat,
//! a pair, and the live tiles' frames); each must be the same, byte for
//! byte, as the same picture drawn by stills that never drew a chat.
//! Before, the chat's layer stayed on the preview's renderer and was
//! drawn, stretched to the next picture's shape, behind every picture
//! that was no scene (the maintainer saw it behind Sudden+ height's
//! dial). Offscreen on this machine's GPU, without a sound device;
//! skipped where there is none (CI).

mod common;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use ddi_desktop::field_preview::Load;
use ddi_desktop::gpu;
use ddi_render::cosmic::CosmicRasterizer;
use ddi_shell::stills::Stills;
use ddi_ui::screens::chooser::{self, Still, StillsInbox, Subject};
use ddi_ui::state::settings::Settings;

/// The chat's stage (Battle → Twitch chat in rooms' picture).
fn chat_still(source: &str, size: [u32; 2], live: bool) -> Still {
    let (settings, scene) = ddi_ui::screens::options_battle::chat(Settings {
        twitch_chat: ddi_chat::Level::Messages,
        ..Settings::default()
    });
    Still {
        source: source.into(),
        settings,
        size,
        subject: Subject::Scene(Box::new(scene)),
        live,
        beside: None,
        share: ddi_ui::screens::chooser::PAIR_HALF,
        foot: 0.0,
    }
}

fn plain(source: &str, size: [u32; 2]) -> Still {
    Still {
        source: source.into(),
        settings: Settings::default(),
        size,
        subject: Subject::Field,
        live: false,
        beside: None,
        share: ddi_ui::screens::chooser::PAIR_HALF,
        foot: 0.0,
    }
}

/// Every other kind of picture, none of them a chat, at sizes other than
/// the chat's (a dial's tall picture among them).
fn others(live: bool) -> Vec<Still> {
    let size = |s: [u32; 2]| s.map(|v| v as f32);
    // The field preview's picture.
    let field = plain("es/field", [400, 300]);
    // A phrase in the lanes alone, as Sudden+ height's dial draws one.
    let mut phrase = plain("es/phrase", [180, 420]);
    let travel = ddi_ui::screens::options_choosers::travel(4, size(phrase.size));
    phrase.subject = Subject::Phrase(travel);
    phrase.live = live;
    // A scene without a chat (Reverse's).
    let (settings, scene) = ddi_ui::screens::options_scenes::scene_of("reverse", Settings::default()).expect("a scene");
    let mut scene_still = plain("es/scene", [320, 400]);
    scene_still.settings = settings;
    scene_still.subject = Subject::Scene(Box::new(scene));
    // Two phrases side by side.
    let mut pair = plain("es/pair", [300, 200]);
    let showcase = || ddi_ui::screens::options_choosers::showcase(4, [150.0, 200.0]);
    pair.subject = Subject::Phrase(showcase());
    let mut right = plain("es/pair-right", [150, 200]);
    right.subject = Subject::Phrase(showcase());
    pair.beside = Some(Box::new(right));
    if live {
        vec![phrase]
    } else {
        vec![field, phrase, scene_still, pair]
    }
}

/// Stills as desktop's frame runs them.
struct Rig {
    stills: Stills<Load>,
    inbox: StillsInbox,
    owner: Rc<()>,
    clock: Rc<Cell<f64>>,
}

impl Rig {
    fn new() -> Rig {
        let mut stills = Stills::default();
        stills.set_text(Box::new(|| {
            ddi_shell::stills::Text::Ready(Box::new(CosmicRasterizer::with_families(&gpu::faces(), true)))
        }));
        Rig {
            stills,
            inbox: StillsInbox::default(),
            owner: Rc::new(()),
            clock: Rc::new(Cell::new(0.0)),
        }
    }

    /// A frame of the stills, as desktop's runs it: what the painter is
    /// given.
    fn frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<(String, wgpu::Texture)> {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        let given = self.stills.frame(
            &mut self.inbox,
            device,
            queue,
            &mut encoder,
            Some(wgpu::TextureFormat::Rgba16Float),
            Load::start,
            |prepared| {
                let mut staged = ddi_shell::stage::StagedSkin::new(
                    prepared.play,
                    prepared.images,
                    Box::new(|_: ddi_desktop::play::view::Rgba| {}),
                );
                Box::new(move |preview, device, queue, budget| staged.step(preview, device, queue, budget))
            },
        );
        queue.submit(Some(encoder.finish()));
        given
    }

    /// `asked` drawn, each picture (a live tile's frame by its live source)
    /// read back once given.
    fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, asked: Vec<Still>) -> HashMap<String, Vec<u8>> {
        let want: Vec<String> = asked
            .iter()
            .map(|s| if s.live { chooser::live_source(&s.source) } else { s.source.clone() })
            .collect();
        self.inbox.push(chooser::Stills {
            stills: asked,
            drawn: Default::default(),
            clock: self.clock.clone(),
            ask: chooser::Ask::Draw,
            owner: Rc::downgrade(&self.owner),
        });
        let mut got = HashMap::new();
        for _ in 0..common::SKIN_FRAMES {
            let given = self.frame(device, queue);
            for (source, texture) in given {
                if want.contains(&source) {
                    got.insert(source, gpu::read_rgba(device, queue, &texture));
                }
            }
            ddi_shell::picture_emotes::pump();
            if want.iter().all(|w| got.contains_key(w)) {
                return got;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("never drawn: {:?}", want.iter().filter(|w| !got.contains_key(*w)).collect::<Vec<_>>());
    }
}

/// Each picture after a chat's is as without it, for stills and for a
/// live tile (the live tiles' previews draw a chat's live frames too).
#[test]
fn a_picture_shows_no_chat_drawn_before_it() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    ddi_shell::picture_emotes::install(Box::new(ddi_desktop::chat::PictureIo::default()));
    for live in [false, true] {
        let fresh = Rig::new().draw(&device, &queue, others(live));
        let mut after = Rig::new();
        let chat = after.draw(&device, &queue, vec![chat_still("es/chat", [640, 360], live)]);
        assert!(!chat.is_empty());
        let drawn = after.draw(&device, &queue, others(live));
        let mut differ = Vec::new();
        for (source, pixels) in &fresh {
            let other = &drawn[source];
            assert_eq!(pixels.len(), other.len(), "{source}");
            let changed = pixels.chunks(8).zip(other.chunks(8)).filter(|(a, b)| a != b).count();
            println!("{source} (live {live}): {changed} of {} texels differ", pixels.len() / 8);
            if changed > 0 {
                differ.push(source.clone());
            }
        }
        assert!(differ.is_empty(), "drawn with what came before: {differ:?}");
    }
}

/// A live chat tile's frames keep its chat's layer (cleanup round S5B): its
/// preview's picture is its own from frame to frame, so nothing of it is
/// let go and made again each frame (before, the layer's image and bind
/// group were made again every frame).
#[test]
fn a_live_chat_tiles_frames_keep_its_layer() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    ddi_shell::picture_emotes::install(Box::new(ddi_desktop::chat::PictureIo::default()));
    let mut rig = Rig::new();
    rig.draw(&device, &queue, vec![chat_still("es/live-chat", [640, 360], true)]);
    let before = ddi_render::background::overlays_made();
    const FRAMES: usize = 30;
    for k in 1..=FRAMES {
        rig.clock.set(k as f64 / 60.0);
        rig.frame(&device, &queue);
    }
    let made = ddi_render::background::overlays_made() - before;
    println!("chat layers made over {FRAMES} live frames: {made}");
    assert_eq!(made, 0, "the layer made again as the tile went on");
}

/// A live tile's frames start once its still is in (round PL follow-up):
/// a chooser shows a tile's still first and its frames after, so a frame
/// drawn before its still is drawn for nobody, and a chat's tile makes its
/// chat's layer for it. Its still asked behind many others (one drawn a
/// frame), its tile ready long before it (shown already, asked again at
/// another size): before, the tile's first frame came first every run,
/// and the still drawn later made a layer of its own among the frames
/// `a_live_chat_tiles_frames_keep_its_layer` counts (its failures, about
/// one whole-file run in seven, as often before round PL as after: there
/// the tile's skin and its still's raced).
#[test]
fn a_live_tiles_frames_wait_for_its_still() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    ddi_shell::picture_emotes::install(Box::new(ddi_desktop::chat::PictureIo::default()));
    let mut rig = Rig::new();
    // The tile shown first (the pictures' emotes, its skin and its
    // preview in), then asked at another size: its frames ready at once,
    // its new still behind the others.
    rig.draw(&device, &queue, vec![chat_still("order/chat", [640, 360], true)]);
    let size = |s: [u32; 2]| s.map(|v| v as f32);
    let mut asked: Vec<Still> = (0..24)
        .map(|k| {
            let mut phrase = plain(&format!("order/phrase-{k}"), [120 + 4 * k, 300]);
            phrase.subject = Subject::Phrase(ddi_ui::screens::options_choosers::travel(4, size(phrase.size)));
            phrase
        })
        .collect();
    asked.push(chat_still("order/chat", [600, 340], true));
    let live = chooser::live_source("order/chat");
    rig.inbox.push(chooser::Stills {
        stills: asked,
        drawn: Default::default(),
        clock: rig.clock.clone(),
        ask: chooser::Ask::Draw,
        owner: Rc::downgrade(&rig.owner),
    });
    let (mut still_at, mut live_at) = (None, None);
    for frame in 0..common::SKIN_FRAMES {
        rig.clock.set(frame as f64 / 60.0);
        for (source, _) in rig.frame(&device, &queue) {
            if source == "order/chat" {
                still_at.get_or_insert(frame);
            }
            if source == live {
                live_at.get_or_insert(frame);
            }
        }
        ddi_shell::picture_emotes::pump();
        if still_at.is_some() && live_at.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let (still_at, live_at) = (still_at.expect("its still"), live_at.expect("its frames"));
    println!("the chat tile's still at frame {still_at}, its first frame at {live_at}");
    assert!(live_at >= still_at, "the tile's frame ({live_at}) before its still ({still_at})");
}

/// A live tile asked again with no chat (its settings' Twitch chat in rooms
/// now Off) shows none (cleanup round S5D, item 5): its frames as a tile's
/// that never had one. Before, the chat it had played on stayed on the tile
/// and went on being drawn behind its play.
#[test]
fn a_live_tile_that_loses_its_chat_shows_none() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    ddi_shell::picture_emotes::install(Box::new(ddi_desktop::chat::PictureIo::default()));
    let with_chat = || chat_still("es/live-off", [640, 360], true);
    let off = || {
        let mut still = with_chat();
        still.settings.twitch_chat = ddi_chat::Level::Off;
        still
    };
    let source = chooser::live_source("es/live-off");
    let fresh = Rig::new().draw(&device, &queue, vec![off()]);
    let mut after = Rig::new();
    after.draw(&device, &queue, vec![with_chat()]);
    let drawn = after.draw(&device, &queue, vec![off()]);
    let (a, b) = (&fresh[&source], &drawn[&source]);
    assert_eq!(a.len(), b.len());
    let changed = a.chunks(8).zip(b.chunks(8)).filter(|(a, b)| a != b).count();
    println!("{source}: {changed} of {} texels differ", a.len() / 8);
    assert_eq!(changed, 0, "the chat it had drawn behind its play");
}

/// A live tile asked again for a picture that is no scene (a phrase, the
/// field, a generated background) keeps no chat either (round DP, item
/// 23): one rule, a tile that shows no chat keeps none, whatever it shows
/// instead; asked for the chat again, it starts a fresh one. Before, the
/// chat stayed on the tile, unseen, until a scene without one came.
#[test]
fn a_live_tile_that_shows_no_scene_keeps_no_chat() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    ddi_shell::picture_emotes::install(Box::new(ddi_desktop::chat::PictureIo::default()));
    let with_chat = || chat_still("es/live-phrase", [640, 360], true);
    let phrase = || {
        let mut still = with_chat();
        still.subject = Subject::Phrase(ddi_ui::screens::options_choosers::travel(4, [640.0, 360.0]));
        still
    };
    let mut rig = Rig::new();
    rig.draw(&device, &queue, vec![with_chat()]);
    assert_eq!(rig.stills.live_chats(), 1, "the chat tile's chat");
    rig.draw(&device, &queue, vec![phrase()]);
    assert_eq!(rig.stills.live(), 1, "the same tile, now a phrase");
    assert_eq!(rig.stills.live_chats(), 0, "a phrase's tile keeps no chat");
    rig.draw(&device, &queue, vec![with_chat()]);
    assert_eq!(rig.stills.live_chats(), 1, "the chat again, a fresh one");
}

/// A live Battle tile (Twitch chat in rooms' stage) keeps its opponents'
/// play (efficiency round S5B, finding 1): made once as it starts, not
/// again for each of its frames (before, one a frame).
#[test]
fn a_live_battle_tiles_frames_keep_its_opponents_play() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    ddi_shell::picture_emotes::install(Box::new(ddi_desktop::chat::PictureIo::default()));
    let mut rig = Rig::new();
    rig.draw(&device, &queue, vec![chat_still("es/live-stage", [640, 360], true)]);
    let before = ddi_shell::battle_scene::plays_made();
    const FRAMES: usize = 30;
    for k in 1..=FRAMES {
        rig.clock.set(k as f64 / 60.0);
        rig.frame(&device, &queue);
    }
    let made = ddi_shell::battle_scene::plays_made() - before;
    println!("opponents' plays made over {FRAMES} live frames: {made}");
    assert_eq!(made, 0, "the play made again as the tile went on");
}
