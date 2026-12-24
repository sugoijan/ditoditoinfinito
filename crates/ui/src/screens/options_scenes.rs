//! Settings' pictures drawn by the game itself (round PX-A,
//! plan `ui-levels`, section 26): for a row that changes what a
//! play looks like, each tile is a small play staged for it
//! ([`ddi_engine::demo::scene::Scene`]: a few notes and the presses that
//! judge them, some late, one stray, a mine stepped on), played by the
//! engine's own player under the rules and options that tile's choice
//! gives and drawn by the field preview as a play draws it, in the
//! player's skin. Tiles of one row show the same scene and differ only by
//! the setting.
//!
//! | Row | Scene | Framing | Live |
//! |---|---|---|---|
//! | Reverse | a stream of notes hit on time | the field | both tiles |
//! | Scroll action | quarter notes stepping across the lanes | the field | every tile |
//! | Turn | a staircase, a jump and a hold | the field | the focused one |
//! | Practice | the life emptied by misses, then notes hit | the field and the HUD | both |
//! | Boos | notes hit, a rest, a stray press on the right arrow | the field and the HUD | both |
//! | Dancing☆Onigiri's Gauge | hits, four misses, hits | the field and the HUD | the focused one |
//! | Dancing☆Onigiri's Excessive | a note pressed far too early, then on time | the field and the HUD | every tile |
//! | Charge by note timing | notes of every timing, slowly | the field | both |
//! | Onigiri note | notes in Dancing☆Onigiri 5's onigiri lane | the field | both |
//! | Shock arrows | mines coming down every lane | the field | both |
//! | Explosions | jumps and taps hit | the field | both |
//! | Receptor interior | notes reaching two receptors | the receptors close up | both |
//! | Vary bursts | a staircase hit again and again | the field | both |
//! | Field position | a stream hit on time | the whole screen over the dusk sky | the focused one |
//! | Ghost of your best | a stream hit better than the best | the field, the HUD, the score's side | both |
//! | Lyrics | a stream and a line of lyrics | the whole screen | both |
//! | Timing error of each hit | hits a little late and early | the field and the HUD | both |
//! | Receptor snap | a fast note's frames around its arrival | a pane, then three frames side by side, the closest marked | the pane alone (stepped) |
//! | Assist clap, Mine sound | rows hit on the beat; a mine stepped on | the field (and the HUD) | both |
//! | Dancing hand (round PX-C) | a stream hit on time, the hand playing it in its frame | the whole screen over the dusk sky | both |
//! | Dancing hand in Battle | the same, the hand behind the field, four opponents' fields beside it | the whole screen | both |
//! | Debug overlay (round PX-I) | Field position's stream, the web's overlay over its lower left corner (On) or nothing (Off) | the screen's lower left quarter | stills |
//! | Chatter names (round PX-M) | Twitch chat in rooms' stage, its chat's messages with their names or without (`super::options_battle::chat_row`) | the whole screen | both, on one clock |
//!
//! Field + hand layout's tiles and the hand frame's dials are the same
//! scene with the hand ([`hand_screen`]; `super::options_pictures`,
//! `super::options_dials`): the hand the game's own, prepared and drawn by
//! the shell (`ddi_shell::hand_scene`).
//!
//! No stretch is a phrase through the game's own transform on Double, as
//! Limit jumps' tiles are (`super::options_choosers`).

use ddi_engine::demo::scene::{
    BEAT as B, Framing, Scene, SceneBackdrop, SceneHand, SceneKind, SceneNote, ScenePress,
};
use ddi_engine::transform::Turn;

use super::chooser::{DrawFn, MovingFn, Picture, StillPicture};
use super::options_battle as battle;
use super::options_model::OptionsModel;
use crate::state::settings::Settings;

/// A row the game draws (round PX-A and after): its key
/// ([`super::options_room::rule_key`]), how each value's picture is made
/// and what is drawn over it. The one place a scene-drawn row says what
/// it draws: [`switch`] (a switch's tiles, sized by
/// `super::options_cards_art`'s `Art::Scene`), [`explained`] (an
/// Explained row's, sized by `super::options_explained`) and
/// [`scene_of`] read it.
struct SceneRow {
    key: &'static str,
    build: Build,
    over: Over,
}

/// How a row's picture for a value is made.
#[derive(Clone, Copy)]
enum Build {
    /// A scene from the settings the value gives, staged as the scenes
    /// are ([`staged`]: the notes alone, Single read downwards); given the
    /// settings and the turn the player chose.
    Staged(fn(&mut Settings, Turn) -> Scene),
    /// A scene and its settings from the model, the row's id and the
    /// value (a room's rules: a Battle stage).
    Model(fn(&OptionsModel, &str, usize) -> (Settings, Scene)),
    /// A picture of its own from the model, the row's id and the value
    /// (a phrase, a chart beside its version).
    Picture(fn(&OptionsModel, &str, usize) -> Option<Picture>),
}

/// What a row's tiles draw over its scene.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Over {
    Nothing,
    /// Receptor snap's closest frame marked ([`snap_mark`]).
    Snap,
    /// The web's debug overlay over On's ([`debug_overlay`]).
    Debug,
    /// The spectrum of what the tile plays under it (round PX-D,
    /// `super::options_spectrum::strip`).
    Heard,
    /// The scene's stray press's ring round its receptor ([`pressed`]).
    StrayPress,
}

/// Every row the game draws ([`SceneRow`]).
#[rustfmt::skip]
const ROWS: &[SceneRow] = &[
    SceneRow { key: "reverse", build: Build::Staged(|_, _| stream_scene(FIELD)), over: Over::Nothing },
    SceneRow { key: "scroll_action", build: Build::Staged(|_, _| scroll_scene()), over: Over::Nothing },
    SceneRow { key: "turn", build: Build::Staged(turn_scene), over: Over::Nothing },
    SceneRow {
        key: "ddi.practice",
        build: Build::Staged(|s, _| {
            // At Normal's drain, so that the same misses empty it.
            s.ddi.difficulty = Default::default();
            practice_scene()
        }),
        over: Over::Nothing,
    },
    SceneRow { key: "ddi.boos", build: Build::Staged(|_, _| boos_scene()), over: Over::StrayPress },
    // A room's Boos (round PX-F): Boos' own scene under the match's
    // ruleset, DDI at its Normal timing, never Practice, Boos the row's
    // value.
    SceneRow { key: "rule.boos", build: Build::Model(room_boos), over: Over::StrayPress },
    SceneRow {
        key: "danoni.gauge",
        build: Build::Staged(|s, _| {
            s.ruleset_mode = ddi_engine::rules::presets::RulesetMode::AllDanoni;
            gauge_scene()
        }),
        over: Over::Nothing,
    },
    SceneRow {
        key: "danoni.excessive",
        build: Build::Staged(|s, _| {
            s.ruleset_mode = ddi_engine::rules::presets::RulesetMode::AllDanoni;
            // Faster, so that the note pressed too early is still clear
            // of its receptor.
            s.speed = 5.0;
            excessive_scene()
        }),
        over: Over::StrayPress,
    },
    SceneRow { key: "skin.NoteTimedCharge", build: Build::Staged(|_, _| charge_scene()), over: Over::Nothing },
    SceneRow { key: "skin.Onigiri", build: Build::Staged(|_, _| onigiri_scene()), over: Over::Nothing },
    SceneRow { key: "skin.ShockArrows", build: Build::Staged(|_, _| mines_scene()), over: Over::Nothing },
    SceneRow { key: "skin.Explosions", build: Build::Staged(|_, _| explosions_scene()), over: Over::Nothing },
    SceneRow { key: "skin.ReceptorFill", build: Build::Staged(|_, _| receptor_fill_scene()), over: Over::Nothing },
    SceneRow { key: "skin.HitVariation", build: Build::Staged(|_, _| hit_variation_scene()), over: Over::Nothing },
    SceneRow { key: "field_place", build: Build::Staged(field_place_scene), over: Over::Nothing },
    // Debug overlay (round PX-I): the screen's corner where it stands.
    SceneRow { key: "debug", build: Build::Staged(debug_scene), over: Over::Debug },
    SceneRow { key: "ghost", build: Build::Staged(ghost_scene), over: Over::Nothing },
    SceneRow { key: "lyrics", build: Build::Staged(lyrics_scene), over: Over::Nothing },
    SceneRow { key: "show_deltas", build: Build::Staged(|_, _| deltas_scene()), over: Over::Nothing },
    SceneRow {
        key: "receptor_snap",
        build: Build::Staged(|s, _| {
            s.speed = 8.0;
            snap_scene()
        }),
        over: Over::Snap,
    },
    SceneRow { key: "assist_clap", build: Build::Staged(|_, _| clap_scene()), over: Over::Heard },
    SceneRow { key: "mine_sound", build: Build::Staged(|_, _| mine_sound_scene()), over: Over::Heard },
    // No stretch: a phrase through the game's own transform on Double,
    // as Limit jumps' tiles are (`super::options_choosers`).
    SceneRow {
        key: "no_stretch",
        build: Build::Picture(|m, id, i| Some(super::options_choosers::stretch_phrase(m.preview_settings_with(id, i)))),
        over: Over::Nothing,
    },
    SceneRow { key: "dancing_hand", build: Build::Staged(hand_scene), over: Over::Nothing },
    SceneRow { key: "dancing_hand_multiplayer", build: Build::Staged(hand_in_battle_scene), over: Over::Nothing },
    // The backgrounds' rows (round PX-C): the play's screen over what its
    // backdrop shows under the choice.
    SceneRow { key: "video", build: Build::Staged(video_scene), over: Over::Nothing },
    SceneRow { key: "random_movies", build: Build::Staged(random_movies_scene), over: Over::Nothing },
    SceneRow { key: "generated_over_pictures", build: Build::Staged(over_pictures_scene), over: Over::Nothing },
    // A chart beside the version the game makes of it (round PX-G).
    // Holds and Fail: a play judged under the rule, two stills side by
    // side (round PN, `super::options_judged`).
    SceneRow { key: "holds", build: Build::Picture(super::options_judged::holds), over: Over::Nothing },
    SceneRow { key: "fail", build: Build::Picture(super::options_judged::fail), over: Over::Nothing },
    SceneRow { key: "simplify_onigiri", build: Build::Picture(version), over: Over::Nothing },
    SceneRow { key: "convert_pump_single", build: Build::Picture(version), over: Over::Nothing },
    SceneRow { key: "convert_five_keys", build: Build::Picture(version), over: Over::Nothing },
    // A match's Attacks (round PX-H): a stage with an attack on its way,
    // or without any; the value is the rules', not the settings'.
    SceneRow { key: "rule.attacks", build: Build::Model(|m, id, i| battle::attacks(m, id, i == 1)), over: Over::Nothing },
    // Play or watch (round PX-I): the stage played or watched (Watch its
    // second value).
    SceneRow { key: "rule.intent", build: Build::Model(|m, id, i| battle::intent(m, id, i == 1)), over: Over::Nothing },
    // When life runs out (round PX-H): its value is the rules'.
    SceneRow { key: "rule.easiest", build: Build::Model(battle::life_out), over: Over::Nothing },
    SceneRow {
        key: "twitch_chat",
        build: Build::Model(|m, id, i| battle::chat(m.preview_settings_with(id, i))),
        over: Over::Nothing,
    },
    // Chatter names (round PX-M): a room's stage with its chat behind it,
    // with names or without.
    SceneRow { key: "chat_names", build: Build::Model(chat_row), over: Over::Nothing },
    // Emotes from (round PX-M): the same stage, the chat's emotes Twitch's
    // alone or the others' too.
    SceneRow { key: "chat_emotes_from", build: Build::Model(chat_row), over: Over::Nothing },
    // Show my Twitch chat (round PX-I): the same stage at the level the
    // room allows.
    SceneRow { key: "rule.twitch_chat", build: Build::Model(|m, _, i| battle::host_chat(m, i)), over: Over::Nothing },
    // Targeting (round PX-K): the policy's choice of whom to attack.
    SceneRow { key: "rule.policy", build: Build::Model(|m, _, i| battle::policy(m, i)), over: Over::Nothing },
];

/// A whole screen's picture (16:9).
pub const SCREEN: [f32; 2] = [400.0, 225.0];

/// A small Battle stage's whole screen (4:3, round PX-H): a screen of that
/// shape, so that the player's own field, its gauge and power bar, the
/// warning and the shocks take more of the picture.
pub const STAGE: [f32; 2] = [400.0, 300.0];

/// The field's framing in most tiles: the lanes most of the width, the
/// receptors near the top.
const FIELD: Framing = Framing::Field {
    lane: 0.21,
    at: 0.5,
    receptors: 0.13,
    hud: false,
};

/// The field and the HUD around it: the gauge over the receptors, the
/// judgment in the middle; the field a little left of the middle, so that
/// the score at the picture's right edge clears its last lane.
const WITH_HUD: Framing = Framing::Field {
    lane: 0.15,
    at: 0.4,
    receptors: 0.225,
    hud: true,
};

/// The row the game draws by key `id` (a row's id: its key found by
/// [`super::options_room::rule_key`]).
fn row(id: &str) -> Option<&'static SceneRow> {
    let key = super::options_room::rule_key(id);
    ROWS.iter().find(|r| r.key == key)
}

/// Whether switch row `id` (its key) is drawn by the game, and its
/// picture's size (`super::options_cards_art`'s `Art::Scene`).
pub fn switch_picture(id: &str) -> Option<[f32; 2]> {
    super::options_cards_art::scene_size(id)
}

/// The keys of the switches the game draws (tests, the report).
#[cfg(test)]
pub fn switches() -> Vec<&'static str> {
    super::options_cards_art::drawn().into_iter().filter(|k| switch_picture(k).is_some()).collect()
}

/// Switch row `id`'s side `on` (value 1 On, 0 Off) as its scene draws it,
/// where it is drawn by one.
pub fn switch(model: &OptionsModel, id: &str, on: bool) -> Option<Picture> {
    switch_picture(id)?;
    picture(model, id, usize::from(on))
}

/// Row `id`'s picture for its value `i`: its scene in the settings that
/// value gives and what is drawn over it, or its own picture.
fn picture(model: &OptionsModel, id: &str, i: usize) -> Option<Picture> {
    let row = row(id)?;
    let (settings, scene) = match row.build {
        Build::Picture(make) => return make(model, id, i),
        Build::Staged(build) => staged(id, model.preview_settings_with(id, i), build),
        Build::Model(build) => build(model, id, i),
    };
    let volume = model.settings.volume;
    Some(match row.over {
        Over::Nothing => StillPicture::scene(settings, scene, None),
        Over::Snap => StillPicture::scene(settings, scene, Some(snap_mark())),
        Over::Debug => {
            let over = (i == 1).then(|| debug_overlay(&scene, volume));
            StillPicture::scene(settings, scene, over)
        }
        // Assist clap and Mine sound: a strip under the play, the
        // spectrum of what the tile plays (round PX-D).
        Over::Heard => {
            let strip = super::options_spectrum::strip(id, i == 1, volume);
            StillPicture::heard(settings, scene, strip)
        }
        Over::StrayPress => pressed(settings, scene),
    })
}

/// Row `id`'s scene for its value `i` and the settings it is played in,
/// where it is a scene (the tests' and the report's).
#[cfg(test)]
pub fn scene_for(model: &OptionsModel, id: &str, i: usize) -> Option<(Settings, Scene)> {
    match row(id)?.build {
        Build::Picture(_) => None,
        Build::Staged(build) => Some(staged(id, model.preview_settings_with(id, i), build)),
        Build::Model(build) => Some(build(model, id, i)),
    }
}

/// A room's Boos' scene (`rule.boos`): Boos' own, in the settings value
/// `i` gives with the match's ruleset and Boos On for its second value.
fn room_boos(model: &OptionsModel, id: &str, i: usize) -> (Settings, Scene) {
    let mut settings = model.preview_settings_with(id, i);
    settings.ruleset = crate::state::settings::DEFAULT_RULESET.into();
    settings.ruleset_mode = ddi_engine::rules::presets::RulesetMode::AllStepMania;
    settings.ddi = ddi_engine::rules::ddi::DdiOptions {
        boos: i == 1,
        ..Default::default()
    };
    staged(id, settings, |_, _| boos_scene())
}

/// The chat's own rows' scene (Chatter names, Emotes from: round PX-M,
/// [`battle::chat_row`]).
fn chat_row(model: &OptionsModel, id: &str, i: usize) -> (Settings, Scene) {
    battle::chat_row(id, model.preview_settings_with(id, i))
}

/// A More charts row's tile: a chart beside its version (round PX-G).
fn version(model: &OptionsModel, id: &str, i: usize) -> Option<Picture> {
    super::options_versions::picture(id, i, &model.preview_settings_with(id, i))
}

/// The part of the play's screen Debug overlay's tiles show (round
/// PX-I): its lower left quarter, where the overlay stands, the field's
/// left lanes beside it, so that its text reads at a tile's size.
pub const DEBUG_PART: [f32; 4] = [0.0, 0.5, 0.5, 1.0];

/// The web's debug overlay over a [`DEBUG_PART`] of a play's screen 720
/// pixels tall (round PX-I), as its page draws it (`site/styles.css`'s
/// `.debug-hud`: 12 px from the left and 8 from the bottom, 12 px
/// monospace text a line of 16.8, white at three quarters over black at
/// 0.35, 4.8 and 8 px of padding, corners of 6), its lines by the
/// overlay's own formatting (`crate::debug_overlay`): the scene's song
/// second at its moment and the player's volume as they are; the rest a
/// plausible play's on a 1280×720 window (WebGPU, 60 frames a second,
/// a 48 kHz output), fixed, since no play runs.
fn debug_overlay(scene: &Scene, volume: f32) -> DrawFn {
    use crate::debug_overlay as d;
    let song = scene.moment as f64 / B as f64 * 60.0 / scene.bpm;
    let text = [
        d::frames_line("WebGPU", 60.0, 17.4, [1280, 720]),
        d::play_lines(&d::PlayFacts {
            song,
            frame_ms: 16.7,
            latency_ms: 21.3,
            drift_ms: 0.2,
            last_ms: Some(-4.0),
            mean_ms: 1.6,
            sigma_ms: 9.2,
            fast: 14,
            slow: 11,
        }),
        d::audio_line("Running", 48000.0, 1.0, Some(-9.8), volume),
        d::devices_line("48 kHz · ~21 ms output latency (wired/built-in?)", "1280×720 (1×), ~60 Hz"),
    ]
    .join("\n");
    std::rc::Rc::new(move |env, [w, h], _| {
        // A developer's numbers, English as the overlay's (data).
        let lines: Vec<String> = text.lines().map(|l| String::from(ddi_l10n::UiText::data(l))).collect();
        let [l, t, r, b] = DEBUG_PART;
        // Screen pixels to the tile's: the screen 720 tall.
        let u = h / (b - t) / 720.0;
        let x = |sx: f32| -w / 2.0 + (sx * u - l * w / (r - l));
        let y = |sy: f32| -h / 2.0 + (sy * u - t * h / (b - t));
        let (font, line, pad) = (12.0 * u, 16.8 * u, [8.0 * u, 4.8 * u]);
        // Iosevka Term's advance is half an em.
        let most = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
        let bw = most * font * 0.5 + 2.0 * pad[0];
        let bh = lines.len() as f32 * line + 2.0 * pad[1];
        let (left, bottom) = (x(12.0), y(720.0 - 8.0));
        let mut c = vec![super::options_cards_art::piece(
            "Box",
            [bw, bh],
            [left + bw / 2.0, bottom - bh / 2.0],
            [0.0, 0.0, 0.0, 0.35],
            6.0 * u,
        )];
        let ink = [1.0, 1.0, 1.0, 0.75];
        for (k, text) in lines.iter().enumerate() {
            let mut a = crate::look::text_weighted(
                &crate::look::font_for(&*env.look, "Text"),
                400,
                &format!("Line{k}"),
                text,
                font,
                ink,
            );
            crate::look::call(&mut a, "xy", &[left + pad[0], bottom - bh + pad[1] + (k as f32 + 0.5) * line]);
            crate::look::call(&mut a, "halign", &[0.0]);
            c.push(a);
        }
        super::frame("Debug", c)
    })
}

/// `scene` in `settings`, its stray press (the one held down) marked
/// round that lane's receptor ([`press_mark`]): held in the still, and
/// where its frames move, only round the press.
fn pressed(settings: Settings, scene: Scene) -> Picture {
    let (still, live) = press_mark(&scene);
    let mut picture = StillPicture::scene(settings, scene, Some(still));
    if let Picture::Still(p) = &mut picture {
        p.over_live = Some(live);
    }
    picture
}

/// Row `id`'s scene staged in `s` by `build`: the notes alone (the
/// player's Appearance, covers and simplifications, which would hide
/// them, left out), on Single read downwards but where the row is about
/// the direction, at a speed that reads at a tile's size; and the
/// settings it is played in.
fn staged(id: &str, mut s: Settings, build: fn(&mut Settings, Turn) -> Scene) -> (Settings, Scene) {
    let turn = s.transform.turn;
    scene_settings(&mut s, "dance-single", 1.5);
    if id != "reverse" {
        s.reverse = false;
    }
    let scene = build(&mut s, turn);
    (s, scene)
}

/// What every scene is played in: `s` with the notes alone (the player's
/// Appearance, covers and simplifications, which would hide them, left
/// out) and no transform, on `layout` at `speed`.
pub(super) fn scene_settings(s: &mut Settings, layout: &str, speed: f64) {
    super::options_choosers::plain_notes(s);
    s.transform = Default::default();
    s.style = layout.into();
    s.speed = speed;
}

/// The scene row `id` shows for a choice that gives `settings`, and the
/// settings it is played in ([`staged`]); `None` for a row whose scene is
/// not made from the settings alone.
pub fn scene_of(id: &str, s: Settings) -> Option<(Settings, Scene)> {
    match row(id)?.build {
        Build::Staged(build) => Some(staged(id, s, build)),
        _ => None,
    }
}

/// Scroll action: quarter notes stepping across the lanes.
fn scroll_scene() -> Scene {
    let mut sc = periodic(&[(0, 0), (B, 1), (2 * B, 2), (3 * B, 3)], 4 * B, B, FIELD);
    sc.framing = Framing::Field {
        lane: 0.23,
        at: 0.5,
        receptors: 0.1,
        hud: false,
    };
    sc
}

/// Turn: a staircase, a jump and a hold, in the turn chosen.
fn turn_scene(s: &mut Settings, turn: Turn) -> Scene {
    s.transform.turn = turn;
    let pat: &[(i64, u8)] = &[(0, 0), (B / 2, 1), (B, 2), (3 * B / 2, 3), (2 * B, 0), (2 * B, 2)];
    let mut sc = periodic(pat, 4 * B, B, FIELD);
    // A hold in the right lane closes each phrase.
    for k in 0..4 {
        sc.notes.push(SceneNote {
            tick: B + k * 4 * B + 3 * B,
            lane: 3,
            kind: SceneKind::Hold(B / 2),
        });
    }
    sc.notes.sort_by_key(|n| (n.tick, n.lane));
    sc.presses = Scene::hit_all(&sc.notes, &[]);
    sc.framing = Framing::Field {
        lane: 0.22,
        at: 0.5,
        receptors: 0.1,
        hud: false,
    };
    sc
}

/// Explosions: jumps and taps hit.
fn explosions_scene() -> Scene {
    let pat: &[(i64, u8)] = &[(0, 0), (0, 3), (B / 2, 1), (B, 2), (3 * B / 2, 1), (2 * B, 1), (2 * B, 2), (5 * B / 2, 3), (3 * B, 0)];
    let mut sc = periodic(pat, 4 * B, B, FIELD);
    // Just after the second copy's jump in the middle lanes.
    sc.moment = B + 4 * B + 2 * B + 4;
    sc
}

/// Receptor interior: notes reaching two receptors, close up.
fn receptor_fill_scene() -> Scene {
    let mut sc = periodic(&[(0, 1), (B, 2), (2 * B, 1), (3 * B, 2)], 4 * B, B, FIELD);
    sc.framing = Framing::Field {
        lane: 0.4,
        at: 0.5,
        receptors: 0.3,
        hud: false,
    };
    sc.bpm = 100.0;
    // The receptors clear, a note on its way to one.
    sc.moment = B + 4 * B + B / 2;
    sc
}

/// Vary bursts: every lane at once, again and again: each hit's bursts.
fn hit_variation_scene() -> Scene {
    let pat: &[(i64, u8)] = &[(0, 0), (0, 1), (0, 2), (0, 3), (B, 1), (B, 2), (3 * B / 2, 0), (3 * B / 2, 3)];
    let mut sc = periodic(pat, 2 * B, B, FIELD);
    sc.bpm = 120.0;
    // Two receptors close up: their bursts' rays.
    sc.framing = Framing::Field {
        lane: 0.42,
        at: 0.5,
        receptors: 0.5,
        hud: false,
    };
    sc.moment = B + 2 * B + 2;
    sc
}

/// Field position: the whole screen, the band's darkness and the
/// background's light enough to see it by (the maintainer's note: a mock
/// background, a darker field).
fn field_place_scene(s: &mut Settings, _: Turn) -> Scene {
    super::chooser::backdrop_floor(s);
    stream_scene(Framing::Screen)
}

/// Debug overlay (round PX-I): Field position's play screen, its lower
/// left corner where the web's overlay stands; both sides the same
/// picture, the overlay drawn over On's.
fn debug_scene(s: &mut Settings, _: Turn) -> Scene {
    super::chooser::backdrop_floor(s);
    let mut sc = stream_scene(Framing::Screen);
    sc.part = Some(DEBUG_PART);
    sc
}

/// Ghost of your best: a stream hit better than the best.
fn ghost_scene(s: &mut Settings, _: Turn) -> Scene {
    let mut sc = stream_scene(Framing::Field {
        lane: 0.12,
        at: 0.32,
        receptors: 0.2,
        hud: true,
    });
    // The best: the same with two presses a little late.
    let mut best = sc.presses.clone();
    for p in best.iter_mut().filter(|p| p.tick >= sc.from).step_by(5).take(3) {
        p.late = 0.07;
    }
    // Its line where the choice shows it (Off: the score alone).
    sc.ghost = s.ghost.then_some(best);
    sc.moment = sc.from + 3 * B + B / 2;
    sc
}

/// Lyrics: a stream and a line of lyrics.
fn lyrics_scene(s: &mut Settings, _: Turn) -> Scene {
    let mut sc = stream_scene(Framing::Screen);
    s.bg_brightness = s.bg_brightness.max(super::chooser::SCENE_BACKDROP[0]);
    // Its line where the choice shows lyrics (Off: the play alone).
    sc.lyric = s
        .lyrics
        .then(|| String::from(ddi_l10n::msg::options::scene_lyric()));
    sc.moment = sc.from + 2 * B;
    sc
}

/// Assist clap: rows hit on the beat.
fn clap_scene() -> Scene {
    let pat: &[(i64, u8)] = &[(0, 0), (B, 1), (B, 2), (2 * B, 3), (3 * B, 0), (3 * B, 3)];
    let mut sc = periodic(pat, 4 * B, B, WITH_HUD);
    sc.moment = sc.from + 2 * B + 6;
    // At the sample song's tempo: heard over its music.
    sc.bpm = super::options_sounds::SAMPLE_BPM;
    sc
}

/// Dancing hand (round PX-C): the hand in its frame where it is on.
fn hand_scene(s: &mut Settings, _: Turn) -> Scene {
    let on = s.dancing_hand_for("dance-single");
    let (settings, scene) = hand_screen(s.clone(), on.then_some(SceneHand::Frame));
    *s = settings;
    scene
}

/// Dancing hand in Battle: a stage, the field in the middle, four
/// opponents beside it; the hand where the player has it in a stage.
fn hand_in_battle_scene(s: &mut Settings, _: Turn) -> Scene {
    s.field_place = Default::default();
    let on = s.dancing_hand_in("dance-single", true);
    let filter = s.field_filter;
    let (mut settings, sc) = hand_screen(s.clone(), on.then_some(SceneHand::BehindField));
    // The hand behind the field seen through the player's own filter, as
    // a stage shows it, on both sides.
    settings.field_filter = filter;
    // A stage as every Battle picture's: four opponents on their calmer
    // play, their names and gauges, no attacks (round DP).
    let sc = super::options_battle::stage_with(&settings, 4, sc, false);
    *s = settings;
    sc
}

/// Background movies: a movie where they play, the song's picture else.
fn video_scene(s: &mut Settings, _: Turn) -> Scene {
    let movies = s.video != crate::state::settings::VideoMode::Off;
    backdrop_screen(s, if movies { SceneBackdrop::Movie } else { SceneBackdrop::Song })
}

/// Random movies: a song of no background changes, one of the movies
/// where they are on and movies play, its own picture else.
fn random_movies_scene(s: &mut Settings, _: Turn) -> Scene {
    let movies = s.random_movies && s.video != crate::state::settings::VideoMode::Off;
    backdrop_screen(s, if movies { SceneBackdrop::Movie } else { SceneBackdrop::Song })
}

/// Over song backgrounds: the generated background over the song's
/// picture where it goes over it; the sky never covers a song's picture
/// (round SK).
fn over_pictures_scene(s: &mut Settings, _: Turn) -> Scene {
    let over = s.generated_over_pictures && !s.generated_background.look().as_picture();
    backdrop_screen(s, if over { SceneBackdrop::Generated } else { SceneBackdrop::Song })
}

/// The whole play screen in `s` over the dusk sky (as Field
/// position's), a stream hit on time, the dancing hand playing it where
/// `hand` says (round PX-C); the still on a jump, both fingers down.
/// Field + hand layout's tiles and the frame's dials draw it too.
pub fn hand_screen(mut s: Settings, hand: Option<SceneHand>) -> (Settings, Scene) {
    scene_settings(&mut s, "dance-single", 1.5);
    s.reverse = false;
    super::chooser::backdrop_floor(&mut s);
    let mut sc = stream_scene(Framing::Screen);
    // The second copy's jump at the field's ends.
    sc.moment = B + 4 * B + 3 * B;
    sc.hand = hand;
    (s, sc)
}

/// A background row's tile (round PX-C): the play's screen, the field
/// where the player puts it, over `backdrop` (a bundled song's picture,
/// the generated background over it, a movie), the stream hit on time.
fn backdrop_screen(s: &mut Settings, backdrop: SceneBackdrop) -> Scene {
    // The background seen as a play shows it, a little brighter than
    // dimmed to the faintest.
    s.bg_brightness = s.bg_brightness.max(super::chooser::SCENE_BACKDROP[0]);
    let mut sc = stream_scene(Framing::Screen);
    sc.backdrop = backdrop;
    sc
}

/// Field + hand layout's tile, a hand frame's dial: [`hand_screen`] with
/// the hand in its frame where the settings `s` play it.
pub fn hand_picture(s: Settings) -> Picture {
    let on = s.dancing_hand_for("dance-single");
    let (s, sc) = hand_screen(s, on.then_some(SceneHand::Frame));
    StillPicture::scene(s, sc, None)
}

/// `pattern` (ticks in a period, lanes) every `period` ticks from tick
/// `lead`, four times; the loop the second copy, staged from its start
/// (the first judged at once), hit on time, still a beat into it.
pub(super) fn periodic(pattern: &[(i64, u8)], period: i64, lead: i64, framing: Framing) -> Scene {
    let notes: Vec<SceneNote> = (0..4)
        .flat_map(|k| {
            pattern.iter().map(move |&(t, lane)| SceneNote::tap(lead + k * period + t, lane))
        })
        .collect();
    let presses = Scene::hit_all(&notes, &[]);
    let from = lead + period - B / 4;
    let mut scene = Scene::new(150.0, notes, presses, period, from + B, framing);
    scene.from = from;
    scene
}

/// A stream of eighths stepping across the lanes and back, a jump each
/// phrase: ticks in four beats, lanes (the scenes' and a Battle stage's,
/// `super::options_battle`).
pub(super) const STREAM: &[(i64, u8)] = &[
    (0, 0),
    (B / 2, 1),
    (B, 2),
    (3 * B / 2, 3),
    (2 * B, 2),
    (5 * B / 2, 1),
    (3 * B, 0),
    (3 * B, 3),
    (7 * B / 2, 1),
];

/// [`STREAM`] hit on time.
fn stream_scene(framing: Framing) -> Scene {
    periodic(STREAM, 4 * B, B, framing)
}

/// Practice: four misses before the loop (the life at a tenth), two more
/// in it (empty), then notes hit: On, the play goes on; Off, it ends.
fn practice_scene() -> Scene {
    let notes: Vec<SceneNote> = (0..18)
        .map(|i| SceneNote::tap(i * B / 2, [0, 1, 2, 3, 2, 1][i as usize % 6]))
        .collect();
    let misses: Vec<(i64, u8)> = notes.iter().take(6).map(|n| (n.tick, n.lane)).collect();
    let presses = Scene::hit_all(&notes, &misses);
    let mut sc = Scene::new(150.0, notes, presses, 6 * B, 4 * B + B / 2, WITH_HUD);
    sc.from = 2 * B + B / 8;
    sc
}

/// A stray press's still, ticks after it: its receptor at its deepest
/// (Infinito's press: its receptor at 0.9 of its size for a 60th of a
/// second, then back over four), the press held down
/// ([`STRAY_HELD`]), the word just come up.
const STRAY_SEEN: i64 = 1;
/// Ticks a stray press is held.
const STRAY_HELD: i64 = 12;

/// Boos: quarter notes hit, a rest long enough for their last word to
/// go (a flash's second), a press on the right arrow where no note is near (its receptor
/// pressed; On, the Boo and the life it costs; Off, nothing more), then
/// notes again.
fn boos_scene() -> Scene {
    let stray = 6 * B + 3 * B / 4;
    let notes: Vec<SceneNote> = [(B, 0), (2 * B, 1), (3 * B, 2), (4 * B, 1), (8 * B, 0), (9 * B, 1), (9 * B + B / 2, 2), (10 * B, 1), (11 * B, 0)]
        .into_iter()
        .map(|(tick, lane)| SceneNote::tap(tick, lane))
        .collect();
    let mut presses = Scene::hit_all(&notes, &[]);
    presses.push(ScenePress::at(stray, 3).held(STRAY_HELD));
    let mut sc = Scene::new(150.0, notes, presses, 4 * B, stray + STRAY_SEEN, WITH_HUD);
    sc.from = 5 * B + B / 4;
    sc
}

/// Dancing☆Onigiri's gauges: eighths hit, four missed, then hit again.
fn gauge_scene() -> Scene {
    let notes: Vec<SceneNote> = (0..20)
        .map(|i| SceneNote::tap(B + i * B / 2, [0, 1, 2, 3][i as usize % 4]))
        .collect();
    let misses: Vec<(i64, u8)> = notes[7..11].iter().map(|n| (n.tick, n.lane)).collect();
    let presses = Scene::hit_all(&notes, &misses);
    Scene::new(150.0, notes, presses, 12 * B, 7 * B, WITH_HUD)
}

/// Excessive: notes hit, a rest long enough for their last word to go,
/// then a note pressed far too early (twelve of danoniplus's frames, half
/// a beat at 150 beats a minute, outside every window: its receptor
/// pressed; On, the Excessive word and the life it costs; Off, nothing
/// more) and hit on time; the still just after the early press.
fn excessive_scene() -> Scene {
    let note = 5 * B;
    let notes: Vec<SceneNote> = [(B, 0), (B + B / 2, 1), (note, 2), (6 * B, 1), (6 * B + B / 2, 0), (7 * B, 1), (8 * B, 2)]
        .into_iter()
        .map(|(tick, lane)| SceneNote::tap(tick, lane))
        .collect();
    let mut presses = Scene::hit_all(&notes, &[]);
    let early = note - B / 2;
    presses.push(ScenePress::at(early, 2).held(STRAY_HELD));
    let mut sc = Scene::new(150.0, notes, presses, 4 * B, early + STRAY_SEEN, WITH_HUD);
    sc.from = 3 * B + B / 4;
    sc
}

/// Charge by note timing: notes of every timing (beats, eighths, triplets,
/// sixteenths) coming slowly.
fn charge_scene() -> Scene {
    let pat: &[(i64, u8)] = &[
        (0, 0),
        (B / 2, 1),
        (B + B / 3, 2),
        (B + 2 * B / 3, 3),
        (2 * B, 0),
        (2 * B + B / 4, 1),
        (3 * B, 2),
        (3 * B + B / 2, 3),
    ];
    let mut sc = periodic(pat, 4 * B, B, FIELD);
    sc.bpm = 60.0;
    sc.moment = sc.from + B / 2 + 8;
    sc
}

/// The onigiri: notes in Dancing☆Onigiri 5's middle lane, and around it.
fn onigiri_scene() -> Scene {
    // Its lanes: Left, Down, Up, Right, then the onigiri.
    let pat: &[(i64, u8)] = &[(0, 4), (B / 2, 1), (B, 4), (3 * B / 2, 3), (2 * B, 4), (5 * B / 2, 0), (3 * B, 4), (7 * B / 2, 2)];
    let mut sc = periodic(pat, 4 * B, B, FIELD);
    sc.layout = Some("danoni-5".into());
    sc.framing = Framing::Field {
        lane: 0.18,
        at: 0.5,
        receptors: 0.13,
        hud: false,
    };
    sc
}

/// Mines coming down every lane between taps.
fn mines_scene() -> Scene {
    let mut sc = periodic(&[(0, 0), (B, 3), (2 * B, 1), (3 * B, 2)], 4 * B, B, FIELD);
    let mines: Vec<SceneNote> = (0..4)
        .flat_map(|k| {
            [(B / 2, 1), (3 * B / 2, 0), (3 * B / 2, 2), (5 * B / 2, 3), (7 * B / 2, 1)]
                .into_iter()
                .map(move |(t, lane)| SceneNote::mine(B + k * 4 * B + t, lane))
        })
        .collect();
    sc.notes.extend(mines);
    sc.notes.sort_by_key(|n| (n.tick, n.lane));
    sc
}

/// The timing error: hits a little late and early, the still just after a
/// late one.
fn deltas_scene() -> Scene {
    let mut sc = periodic(&[(0, 0), (B, 1), (2 * B, 2), (3 * B, 3)], 4 * B, B, WITH_HUD);
    let lates = [0.028, -0.016, 0.041, -0.009];
    for p in &mut sc.presses {
        p.late = lates[((p.tick / B) % 4) as usize];
    }
    sc.moment = sc.from + B / 4 + 6;
    sc
}

/// Receptor snap's frames: the stills beside the pane.
const SNAP_FRAMES: u8 = 3;
/// Receptor snap's pane: its share of the picture's width, at the left.
const SNAP_PANE: f32 = 0.25;

/// Receptor snap: a fast note's frames around its arrival at an ordinary
/// sixty frames a second, side by side (stills that never move), the
/// middle one the closest, beside a pane where the note arrives a drawn
/// frame at a time.
fn snap_scene() -> Scene {
    let notes: Vec<SceneNote> = (0..6)
        .map(|k| SceneNote::tap(2 * B + k * 2 * B, 1))
        .collect();
    let presses = Scene::hit_all(&notes, &[]);
    let mut sc = Scene::new(
        180.0,
        notes,
        presses,
        2 * B,
        4 * B,
        Framing::Strip {
            frames: SNAP_FRAMES,
            lane: 0.78,
            at: 0.5 + 0.5 * 0.78,
            receptors: 0.3,
            pane: SNAP_PANE,
        },
    );
    sc.from = 3 * B;
    sc
}

/// Receptor snap's mark over its picture: the closest frame outlined, a
/// line between the pane and the stills.
fn snap_mark() -> DrawFn {
    std::rc::Rc::new(|env, [w, h], _cx| {
        let cell = w * (1.0 - SNAP_PANE) / f32::from(SNAP_FRAMES);
        let mid = -w / 2.0 + w * SNAP_PANE + cell * (f32::from(SNAP_FRAMES / 2) + 0.5);
        let line = (w * 0.006).max(1.5);
        let mut mark = crate::look::quad("Closest", [cell - line, h - line], env.color("Accent"));
        crate::look::call(&mut mark, "outline", &[line]);
        crate::look::call(&mut mark, "cornerradius", &[4.0]);
        crate::look::call(&mut mark, "x", &[mid]);
        let mut split = crate::look::quad("Split", [line, h], crate::look::with_alpha(env.color("Line2"), 0.9));
        crate::look::call(&mut split, "x", &[-w / 2.0 + w * SNAP_PANE]);
        super::frame("SnapMark", vec![split, mark])
    })
}

/// A stray press's mark (round PX-F; a key over the receptor in round
/// PX-E): a ring round the receptor of the scene's stray press (its one
/// press held down, [`stray`]), in the theme's gold
/// (the skin's own pressed look, Infinito's a tenth smaller for a 60th
/// of a second, does not read in a still, nor is there a held look to
/// keep). The still's held; the live one's, on the chooser's clock as
/// the scene's frames are drawn on it ([`Scene::looped`]), comes at the
/// press's second, is held [`PRESS_SHOWN`] seconds, then lets go, widening
/// and fading over [`PRESS_FADE`], and is gone until the loop's next
/// press. Nothing between the receptors and the life gauge. For
/// [`WITH_HUD`]'s field, at any size.
fn press_mark(scene: &Scene) -> (DrawFn, MovingFn) {
    let stray = stray(scene);
    let lane = stray.map_or(0, |p| usize::from(p.lane));
    let draw = move |env: &super::Env, [w, h]: [f32; 2], after: Option<f32>| {
        let Some(after) = after else {
            return super::frame("PressMark", Vec::new());
        };
        let Framing::Field { lane: share, at, receptors, .. } = WITH_HUD else {
            unreachable!()
        };
        let arrow = share * w;
        let x = w * at + (lane as f32 - 1.5) * arrow - w / 2.0;
        let y = receptors * h - h / 2.0;
        let s = arrow * (1.08 + 0.3 * after);
        let width = (arrow * 0.06).max(1.5);
        let mut ring = crate::look::outlined("PressRing", [s, s], env.color("Gold"), s / 2.0, width, [x, y]);
        ring.base_alpha = 1.0 - after;
        // The picture places the drawing over it by its outer frame.
        super::frame("PressMark", vec![ring])
    };
    let still: DrawFn = std::rc::Rc::new(move |env, size, _cx| draw(env, size, Some(0.0)));
    let press = stray.map(|p| (p.tick - scene.from) as f64 / B as f64 * 60.0 / scene.bpm);
    let scene = scene.clone();
    let live: MovingFn = std::rc::Rc::new(move |env, size, clock, _cx| {
        let after = press.and_then(|press| press_state(scene.looped(clock) - press, scene.seconds()));
        draw(env, size, after)
    });
    (still, live)
}

/// A scene's stray press: its one press held down ([`STRAY_HELD`]; its
/// hits' presses are taps).
fn stray(scene: &Scene) -> Option<ScenePress> {
    scene.presses.iter().find(|p| p.hold > 0).copied()
}

/// Seconds a stray press's ring is held.
const PRESS_SHOWN: f64 = 1.0 / 3.0;
/// Seconds it widens and fades once the press lets go.
const PRESS_FADE: f64 = 0.2;

/// A stray press's ring `since` seconds after the press (round a loop of
/// `loop_s` seconds): held (`Some(0.0)`), let go and that share of its
/// fade gone (`Some(0.0..1.0)`), or gone (`None`).
fn press_state(since: f64, loop_s: f64) -> Option<f32> {
    match since.rem_euclid(loop_s) {
        s if s < PRESS_SHOWN => Some(0.0),
        s if s < PRESS_SHOWN + PRESS_FADE => Some(((s - PRESS_SHOWN) / PRESS_FADE) as f32),
        _ => None,
    }
}

/// The mine sound: mines between taps, one stepped on, at the sample
/// song's tempo (heard over its music).
fn mine_sound_scene() -> Scene {
    let mut sc = periodic(&[(0, 0), (B, 3), (2 * B, 1), (3 * B, 2)], 4 * B, B, WITH_HUD);
    let mines: Vec<SceneNote> = (0..4)
        .flat_map(|k| {
            [(B / 2, 2), (5 * B / 2, 0)].into_iter().map(move |(t, lane)| SceneNote::mine(B + k * 4 * B + t, lane))
        })
        .collect();
    // The second copy's first mine stepped on.
    let stepped = B + 4 * B + B / 2;
    sc.presses.push(ScenePress::at(stepped, 2));
    sc.notes.extend(mines);
    sc.notes.sort_by_key(|n| (n.tick, n.lane));
    sc.moment = stepped + 6;
    sc.bpm = super::options_sounds::SAMPLE_BPM;
    sc
}

/// When row `id`'s scene played in `settings` makes its row's sound
/// (the clap's on Assist clap's, the mine sound's on Mine sound's),
/// seconds into its loop, whatever the settings say of the sound (the
/// sounds of the tiles, `super::options_sounds`).
pub fn scene_sounds(id: &str, settings: Settings) -> Vec<f64> {
    let Some(wanted) = super::options_sounds::sound_of(id) else {
        return Vec::new();
    };
    let Some((s, scene)) = scene_of(id, settings) else {
        return Vec::new();
    };
    let layout = scene.layout.clone().unwrap_or_else(|| s.style.clone());
    let rules = s.demo_rules(&layout);
    let Some(play) = ddi_engine::demo::scene::ScenePlay::new(&scene, &layout, s.play_options(None), &rules) else {
        return Vec::new();
    };
    play.sounds()
        .into_iter()
        .filter(|(_, sound)| *sound == wanted)
        .map(|(t, _)| t)
        .collect()
}

/// The tiles of an Explained row drawn by its scene (Scroll action, Turn,
/// Dancing☆Onigiri's Gauge and Excessive, When life runs out, the chat's
/// and Targeting's stages): the scene each value gives ([`ROWS`]), those
/// `wanted`.
pub fn explained(model: &OptionsModel, id: &str, n: usize, wanted: impl Fn(usize) -> bool) -> Vec<Option<Picture>> {
    (0..n).map(|i| if wanted(i) { picture(model, id, i) } else { None }).collect()
}

/// Field position's tile for the settings `s` give: the whole screen.
pub fn field_place(s: Settings) -> Picture {
    match scene_of("field_place", s.clone()) {
        Some((s, scene)) => StillPicture::scene(s, scene, None),
        None => Picture::words(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::options_model::World;
    use ddi_engine::demo::scene::ScenePlay;

    fn model(settings: Settings) -> OptionsModel {
        OptionsModel::new(settings, World::default())
    }

    /// Debug overlay (round PX-I): both sides the one play's screen cut
    /// to its lower left quarter, a still; On the overlay over it.
    #[test]
    fn debug_overlay_s_sides_are_one_screen_with_and_without_it() {
        let m = model(Settings::default());
        let side = |on| match switch(&m, "debug", on) {
            Some(Picture::Still(p)) => *p,
            _ => panic!("a still"),
        };
        let (off, on) = (side(false), side(true));
        assert_eq!(off.subject.scene(), on.subject.scene());
        let scene = on.subject.scene().cloned().unwrap();
        assert_eq!(scene.part, Some(DEBUG_PART));
        assert_eq!(scene.framing, Framing::Screen);
        assert!(off.over.is_none() && on.over.is_some());
        // Never live: drawn whole, then cut.
        assert!(!on.request("debug".into(), [400, 225], true).live);
    }

    /// Row `id`'s scene for its value `i` played as the field preview
    /// plays it: its rules from the settings that value gives.
    fn play(m: &OptionsModel, id: &str, i: usize) -> ScenePlay {
        let (s, scene) = scene_for(m, id, i).expect("a scene");
        let layout = scene.layout.clone().unwrap_or_else(|| s.style.clone());
        let rules = s.demo_rules(&layout);
        ScenePlay::new(&scene, &layout, s.play_options(None), &rules).expect("played")
    }

    /// Every frame of a loop, a 60th of a second apart.
    fn frames(p: &mut ScenePlay) -> Vec<ddi_engine::demo::DemoFrame> {
        let n = (p.length() * 60.0) as usize;
        (0..n).map(|k| p.step(k as f64 / 60.0)).collect()
    }

    #[test]
    fn every_row_a_scene_draws_has_one_for_each_value_and_plays_it() {
        let m = model(Settings::default());
        // No Stretch's and the More charts rows' are phrases (round PX-G,
        // `super::super::options_versions`).
        for id in switches()
            .into_iter()
            .filter(|k| *k != "no_stretch" && !super::super::options_versions::drawn(k))
        {
            for i in 0..2 {
                let mut p = play(&m, id, i);
                assert!(!frames(&mut p).is_empty(), "{id} {i}");
            }
        }
        let danoni = model(Settings {
            ruleset_mode: ddi_engine::rules::presets::RulesetMode::AllDanoni,
            ..Settings::default()
        });
        for id in ["danoni.gauge", "danoni.excessive"] {
            let mut p = play(&danoni, id, 1);
            assert!(frames(&mut p).iter().any(|f| !f.frame.notes.is_empty()), "{id}");
        }
        for id in ["turn", "scroll_action", "field_place"] {
            let mut p = play(&m, id, 1);
            assert!(!frames(&mut p).is_empty(), "{id}");
        }
    }

    /// Lyrics: the line over the play where they are On alone.
    #[test]
    fn the_lyric_shows_where_lyrics_are_on() {
        let m = model(Settings::default());
        let lyric = |i| scene_of("lyrics", m.preview_settings_with("lyrics", i)).unwrap().1.lyric;
        assert!(lyric(0).is_none());
        assert!(lyric(1).is_some_and(|l| !l.is_empty()));
    }

    /// Practice: Off, the empty life ends the play (the field cleared,
    /// "FAILED"); On, it goes on and the notes after are hit.
    #[test]
    fn practice_off_fails_and_on_goes_on() {
        let m = model(Settings::default());
        let last = |i| frames(&mut play(&m, "ddi.practice", i)).pop().unwrap().frame;
        let off = last(0);
        assert!(off.failed, "Off fails");
        let on = last(1);
        assert!(!on.failed);
        assert!(on.combo >= 4, "{}", on.combo);
    }

    /// Boos: On, the stray presses are Boos; Off, nothing.
    #[test]
    fn boos_on_judge_the_stray_presses() {
        let m = model(Settings::default());
        let boos = |i| {
            frames(&mut play(&m, "ddi.boos", i))
                .iter()
                .filter(|f| f.frame.judgement.is_some_and(|j| j.boo))
                .count()
        };
        assert_eq!(boos(0), 0);
        assert!(boos(1) > 0);
    }

    /// Boos' and Excessive's stills: the stray press's receptor held down
    /// in both; On, its word (the Boo, Excessive in danoniplus's color)
    /// and less life; Off, no word at all and the life kept.
    #[test]
    fn a_stray_press_shows_its_receptor_and_its_word_where_on() {
        let ddi = model(Settings::default());
        let danoni = model(Settings {
            ruleset_mode: ddi_engine::rules::presets::RulesetMode::AllDanoni,
            ..Settings::default()
        });
        // Excessive's values: From the chart, Off, On.
        for (m, id, lane, word, off_on) in [(&ddi, "ddi.boos", 3, "Boo", [0, 1]), (&danoni, "danoni.excessive", 2, "Excessive", [1, 2])] {
            let still = |i| {
                let (settings, scene) = scene_of(id, m.preview_settings_with(id, i)).unwrap();
                let chart = ddi_engine::demo::song("dance-single", 150.0).unwrap().charts.remove(0);
                let rules = settings.ruleset_for(&chart);
                let f = play(m, id, i).step(scene.moment_seconds()).frame;
                (f, rules)
            };
            let (off, _) = still(off_on[0]);
            let (on, rules) = still(off_on[1]);
            for f in [&off, &on] {
                assert!(f.receptors[lane].pressed, "{id}: the receptor pressed");
            }
            assert!(off.judgement.is_none(), "{id} Off: {:?}", off.judgement);
            let j = on.judgement.unwrap_or_else(|| panic!("{id}: a word On"));
            assert!(j.boo && j.age < 0.1, "{id}: {j:?}");
            assert_eq!(rules.names.boo.as_deref(), Some(word), "{id}");
            assert!(on.life < off.life, "{id}: {} {}", on.life, off.life);
        }
    }

    /// A stray press's ring where the scene moves: nothing before the
    /// press, held from its second for a third of a second, widening and
    /// fading as it lets go, then gone round the rest of the loop; the
    /// still's moment (the press's tick and one) within the time it is
    /// held.
    #[test]
    fn a_stray_press_ring_shows_only_round_its_press() {
        for (scene, lane) in [(boos_scene(), 3u8), (excessive_scene(), 2)] {
            let press = scene.presses.iter().find(|p| p.lane == lane && p.hold > 0).unwrap();
            let at = (press.tick - scene.from) as f64 / B as f64 * 60.0 / scene.bpm;
            let len = scene.seconds();
            assert_eq!(press_state(scene.moment_seconds() - at, len), Some(0.0));
            assert_eq!(press_state(-0.1, len), None);
            assert_eq!(press_state(0.0, len), Some(0.0));
            assert_eq!(press_state(0.32, len), Some(0.0));
            let fading = press_state(0.4, len).unwrap();
            assert!(fading > 0.0 && fading < 1.0, "{fading}");
            assert_eq!(press_state(0.6, len), None);
            assert_eq!(press_state(-0.5, len), None);
            // Round the loop: a loop on is the same press.
            assert_eq!(press_state(len + 0.1, len), Some(0.0));
            // Held for about a third of a second of the loop, gone for
            // more than half of its 1.6.
            let steps = 1000;
            let down = (0..steps).filter(|k| press_state(*k as f64 / steps as f64 * len, len) == Some(0.0)).count();
            let gone = (0..steps).filter(|k| press_state(*k as f64 / steps as f64 * len, len).is_none()).count();
            assert!((down as f64 / steps as f64 * len - PRESS_SHOWN).abs() < 0.01, "{down}");
            assert!(gone * 2 > steps, "{gone}");
        }
    }

    /// The timing error's scene: a hit a little late or early at its
    /// moment, as the HUD writes it.
    #[test]
    fn the_deltas_still_shows_a_hit_off_its_beat() {
        let m = model(Settings::default());
        let (_, scene) = scene_of("show_deltas", m.preview_settings_with("show_deltas", 1)).unwrap();
        let mut p = play(&m, "show_deltas", 1);
        let f = p.step(scene.moment_seconds()).frame;
        let j = f.judgement.expect("a judgment at its moment");
        assert!(j.delta_seconds.abs() > 0.005, "{}", j.delta_seconds);
    }

    /// The ghost's lead is worked out from the best's play: ahead; Off,
    /// none.
    #[test]
    fn the_ghosts_lead_is_ahead_of_a_worse_best() {
        let m = model(Settings::default());
        let (_, off) = scene_of("ghost", m.preview_settings_with("ghost", 0)).unwrap();
        assert!(off.ghost.is_none());
        let (_, scene) = scene_of("ghost", m.preview_settings_with("ghost", 1)).unwrap();
        let mut p = play(&m, "ghost", 1);
        p.step(scene.moment_seconds());
        match p.ghost_lead() {
            Some(ddi_engine::demo::scene::GhostLead::Ddi { points, .. }) => assert!(points > 0),
            other => panic!("{other:?}"),
        }
    }

    /// Where the scenes' sounds fall: the clap on each row of Assist
    /// clap's scene, the mine sound once in Mine sound's (the mine stepped
    /// on), none for a row that plays no sound.
    #[test]
    fn a_scene_says_when_its_sounds_fall() {
        let claps = scene_sounds("assist_clap", Settings::default());
        assert!(claps.len() >= 4, "{claps:?}");
        assert!(claps.windows(2).all(|w| w[0] < w[1]));
        let mines = scene_sounds("mine_sound", Settings::default());
        assert_eq!(mines.len(), 1, "{mines:?}");
        assert!(scene_sounds("reverse", Settings::default()).is_empty());
    }

    /// Receptor snap: at the strip's middle frame the note is on its
    /// receptor where On, a third of a frame short where Off.
    #[test]
    fn receptor_snap_puts_the_closest_frame_on_the_receptor() {
        let m = model(Settings::default());
        let at = |i| {
            let (_, scene) = scene_of("receptor_snap", m.preview_settings_with("receptor_snap", i)).unwrap();
            let mut p = play(&m, "receptor_snap", i);
            let t = scene.moment_seconds() - 0.35 / scene.fps;
            let f = p.step(t).frame;
            f.notes.iter().map(|n| n.y).fold(f32::MAX, f32::min)
        };
        let (off, on) = (at(0), at(1));
        assert!(on.abs() < 1e-6, "{on}");
        assert!(off > 0.05, "{off}");
    }

    /// The hand's rows (round PX-C): On the hand where the setting puts
    /// it, Off none, the two sides the same scene at the same moment
    /// otherwise; in Battle a stage with opponents on both sides.
    #[test]
    fn the_hand_rows_play_the_hand_where_it_is_on() {
        let m = model(Settings::default());
        let side = |id: &str, i| scene_of(id, m.preview_settings_with(id, i)).unwrap();
        let ((_, off), (_, on)) = (side("dancing_hand", 0), side("dancing_hand", 1));
        assert_eq!((off.hand, on.hand), (None, Some(SceneHand::Frame)));
        assert_eq!((off.moment, off.notes.len()), (on.moment, on.notes.len()));
        let ((_, off), (_, on)) = (side("dancing_hand_multiplayer", 0), side("dancing_hand_multiplayer", 1));
        assert_eq!((off.hand, on.hand), (None, Some(SceneHand::BehindField)));
        assert_eq!((off.opponents, on.opponents), (4, 4));
        // The still on a jump: two notes at its moment, both fingers down.
        let at = on.notes.iter().filter(|n| n.tick == on.moment).count();
        assert_eq!(at, 2, "{:?}", on.notes);
    }

    /// Round DP, item 14: Dancing hand in Battle's two sides are a real
    /// stage, as the other Battle pictures are: four opponents on their
    /// own calmer play (`super::super::options_battle::others`), no
    /// attacks, nothing of the stage's own (no life run out, no chart
    /// line, no ladder, played rather than watched); the field, the
    /// notes, the hand and the framing those of the hand's screen.
    #[test]
    fn the_hand_in_battle_is_a_real_stage() {
        let m = model(Settings::default());
        for i in 0..2 {
            let id = "dancing_hand_multiplayer";
            let (_, sc) = scene_of(id, m.preview_settings_with(id, i)).unwrap();
            let battle = sc.battle.clone().expect("a stage");
            assert_eq!(
                battle,
                ddi_engine::demo::scene::SceneBattle {
                    others: super::super::options_battle::others(),
                    ..Default::default()
                },
                "{i}"
            );
            assert_eq!(sc.opponents, 4);
            let (_, screen) = hand_screen(m.preview_settings_with(id, i), None);
            let what = |sc: &Scene| (sc.notes.clone(), sc.moment, sc.from, sc.length, sc.framing);
            assert_eq!(what(&sc), what(&screen));
        }
    }

    /// Round PN, item 7: one sky floor for every Settings scene, framed
    /// round the field or the whole screen, a play's screen on the sky or
    /// over its background, pairs' parts too (Holds, Fail):
    /// [`super::super::chooser::SCENE_BACKDROP`]'s, 0.8; each band's floor
    /// as it was.
    #[test]
    fn every_scene_row_reads_the_one_sky_floor() {
        let dark = Settings {
            bg_brightness: 0.0,
            field_filter: 0.0,
            ..Settings::default()
        };
        let m = model(dark.clone());
        let [floor, _] = super::super::chooser::SCENE_BACKDROP;
        // Every scene drawn in a picture, the pair's parts each.
        fn scenes(p: &StillPicture, into: &mut Vec<f32>) {
            if p.subject.scene().is_some() {
                into.push(p.settings.bg_brightness);
            }
            if let Some(b) = &p.beside {
                scenes(b, into);
            }
        }
        let mut floors: Vec<(String, f32)> = Vec::new();
        let mut push = |name: String, p: Option<Picture>| {
            let mut found = Vec::new();
            if let Some(Picture::Still(p)) = &p {
                scenes(p, &mut found);
            }
            floors.extend(found.into_iter().map(|f| (name.clone(), f)));
        };
        for row in ROWS {
            for i in 0..2 {
                push(format!("{} {i}", row.key), picture(&m, row.key, i));
            }
        }
        push("hand_layout".into(), Some(hand_picture(dark.clone())));
        push("touch".into(), Some(super::super::options_touch::picture("touch_controls", dark.clone(), "dance-single")));
        push("field_place".into(), Some(field_place(m.preview_settings_with("field_place", 1))));
        assert!(floors.len() > 80, "{} scenes", floors.len());
        for name in ["holds 0", "fail 1", "lyrics 1", "field_place", "debug 1", "twitch_chat 1", "reverse 0"] {
            assert!(floors.iter().any(|(n, _)| n == name), "{name} is a scene");
        }
        let off: Vec<&(String, f32)> = floors.iter().filter(|(_, f)| *f != floor).collect();
        assert!(off.is_empty(), "off the one floor {floor}: {off:?}");
        assert_eq!(floor, 0.8);
        // Each band's floor as it was.
        let band = |id: &str| scene_of(id, m.preview_settings_with(id, 1)).unwrap().0.field_filter;
        assert_eq!(
            ["field_place", "debug", "dancing_hand", "dancing_hand_multiplayer", "lyrics", "video"].map(band),
            [0.8, 0.8, 0.8, 0.0, 0.0, 0.0]
        );
    }

    /// The background rows (round PX-C): each side's backdrop as a play
    /// under it shows one.
    #[test]
    fn the_background_rows_show_what_the_play_shows() {
        use crate::state::settings::VideoMode;
        let m = model(Settings::default());
        let backdrop = |id: &str, i| scene_of(id, m.preview_settings_with(id, i)).unwrap().1.backdrop;
        let video: Vec<SceneBackdrop> = (0..3).map(|i| backdrop("video", i)).collect();
        let modes: Vec<VideoMode> = (0..3).map(|i| m.preview_settings_with("video", i).video).collect();
        for (b, mode) in video.iter().zip(&modes) {
            let want = if *mode == VideoMode::Off { SceneBackdrop::Song } else { SceneBackdrop::Movie };
            assert_eq!(*b, want, "{mode:?}");
        }
        assert!(modes.contains(&VideoMode::Off));
        assert_eq!(
            (backdrop("random_movies", 0), backdrop("random_movies", 1)),
            (SceneBackdrop::Song, SceneBackdrop::Movie)
        );
        // The sky (the default) never goes over a song's picture; a look
        // drawn from the music does (round SK).
        assert_eq!(
            (backdrop("generated_over_pictures", 0), backdrop("generated_over_pictures", 1)),
            (SceneBackdrop::Song, SceneBackdrop::Song)
        );
        let field = model(Settings {
            generated_background: crate::state::settings::GeneratedBackground::Field,
            ..Settings::default()
        });
        let over = |i| {
            scene_of("generated_over_pictures", field.preview_settings_with("generated_over_pictures", i))
                .unwrap()
                .1
                .backdrop
        };
        assert_eq!((over(0), over(1)), (SceneBackdrop::Song, SceneBackdrop::Generated));
        // With movies off, Random movies has nothing to play: its picture.
        let off = model(Settings { video: VideoMode::Off, ..Settings::default() });
        let (_, sc) = scene_of("random_movies", off.preview_settings_with("random_movies", 1)).unwrap();
        assert_eq!(sc.backdrop, SceneBackdrop::Song);
    }

    /// The switches a scene draws keep their sentences (`SwitchArt`'s
    /// lines); the drawings they replaced are gone (Reverse's too, since
    /// the home's Gameplay and Battle tiles are the game's, round PX-E).
    #[test]
    fn a_scene_switch_has_its_lines_and_no_drawing() {
        for id in switches() {
            let art = super::super::options_cards_art::switch(id, true).expect(id);
            assert!(!art.line(true).is_empty() && !art.line(false).is_empty(), "{id}");
            assert!(matches!(art.art, super::super::options_cards_art::Art::Scene(_)), "{id}");
            assert!(row(id).is_some(), "{id}");
        }
    }

    /// What a picture of a row is, as a text: its settings, its scene or
    /// phrase, and whether something is drawn over it (pinned below).
    fn described(p: Option<Picture>) -> String {
        match p {
            Some(Picture::Still(p)) => format!(
                "{:?}|{:?}|{:?}|{}|{}|{}|{}|{}\n",
                p.settings,
                p.subject.scene(),
                p.subject.phrase(),
                p.over.is_some(),
                p.over_live.is_some(),
                p.subject.is_generated(),
                p.moves,
                p.beside.map_or(String::new(), |b| described(Some(Picture::Still(b)))),
            ),
            Some(_) => "another picture\n".into(),
            None => "none\n".into(),
        }
    }

    /// Every picture the scene-drawn rows make (each switch's two sides,
    /// each Explained row's every value, Field position's), as a text.
    fn every_picture() -> String {
        let m = model(Settings::default());
        let danoni = model(Settings {
            ruleset_mode: ddi_engine::rules::presets::RulesetMode::AllDanoni,
            ..Settings::default()
        });
        let mut out = String::new();
        for id in [
            "reverse", "ddi.practice", "ddi.boos", "skin.NoteTimedCharge", "skin.Onigiri", "skin.ShockArrows",
            "skin.Explosions", "skin.ReceptorFill", "skin.HitVariation", "ghost", "lyrics", "show_deltas",
            "host.boos", "receptor_snap", "assist_clap", "mine_sound", "no_stretch", "dancing_hand",
            "dancing_hand_multiplayer", "random_movies", "generated_over_pictures", "simplify_onigiri",
            "convert_pump_single", "convert_five_keys", "host.attacks", "rule.intent", "debug", "chat_names",
            "danoni.excessive",
        ] {
            for on in [false, true] {
                out += &format!("{id} {on}: ");
                out += &described(switch(&m, id, on));
            }
        }
        for (m, id, n) in [
            (&m, "turn", 5),
            (&m, "scroll_action", 4),
            (&m, "twitch_chat", 3),
            (&m, "chat_emotes_from", 2),
            (&m, "host.easiest", 2),
            (&m, "host.twitch_chat", 3),
            (&m, "host.policy", 3),
            (&m, "video", 3),
            (&danoni, "danoni.gauge", 5),
            (&danoni, "danoni.excessive", 3),
        ] {
            for (i, p) in explained(m, id, n, |_| true).into_iter().enumerate() {
                out += &format!("{id} {i}: ");
                out += &described(p);
            }
        }
        for i in 0..3 {
            out += &format!("field_place {i}: ");
            out += &described(Some(field_place(m.preview_settings_with("field_place", i))));
        }
        out
    }

    /// The scene-drawn rows' pictures as they were made before their
    /// table (2026-12-08): each row's settings and scene the same.
    #[test]
    fn every_scene_row_draws_what_it_drew() {
        use std::hash::{Hash, Hasher};
        let text = crate::testing::rounded(&every_picture());
        let mut h = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut h);
        if let Some(path) = std::env::var_os("DDI_PIN_TEXT") {
            std::fs::write(path, &text).unwrap();
        }
        assert_eq!(h.finish(), PIN, "{} bytes", text.len());
    }

    /// [`every_scene_row_draws_what_it_drew`]'s hash (its text the same
    /// but for the dusk sky's backdrop named `Sky` where it was `Mock`,
    /// cleanup round S5D; and for Dancing hand in Battle's two a stage,
    /// round DP; and for the backdrop's brightness 0.8 where it was 0.6,
    /// one sky floor for every scene, round PN; and for the settings'
    /// `stills_ahead_off: false`, round PL, and `log_json: false`, round
    /// LG3, and `song_ending: AfterLastNote, song_end_fade: 0.000`, round
    /// SE; and for the settings' `announcer_lines: Normal`, round S10,
    /// the text otherwise byte for byte the same: checked by hashing it
    /// with that field taken out, 17220161622253668630; and for the
    /// settings' `stage_results: Split`, round RT, the same check giving
    /// 7425179706984375452; and for the settings' `announcer_remarks:
    /// Fixed`, round E5b, the same check giving 7822771645326922175; and
    /// for the settings' `sound_output: None`, the same check giving
    /// 8683320022319290374; and for the settings' `press_correction:
    /// false`, the same check giving 6893846022142659446; and for the
    /// settings' `sound_check: false`, the same check giving
    /// 7802088494517353390).
    const PIN: u64 = 10182226858396156146;
}
