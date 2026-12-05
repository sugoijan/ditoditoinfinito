//! Settings' pictures of a Battle stage (round PX-H, `docs/plans/ui-levels.md`,
//! section 33): each a stage's whole screen the game plays and draws, the
//! player's field in the middle and the opponents' fields at its sides, as
//! a stage places and chooses them. The scene describes the stage
//! ([`SceneBattle`]: its opponents, the player's attack power, the attacks
//! on their way and their shocks, what happens once the life runs out,
//! the chart line); the engine plays it, the shocks put into the play as
//! an attack delivers them, and the shell draws what a stage draws round
//! it (`ddi_shell::battle_scene`).
//!
//! | Row | Tiles | Live |
//! |---|---|---|
//! | Opponents' fields | sixteen opponents: every one a field, or eight with the ladder's strip of everyone's life | the focused one |
//! | Attacks (When you host, This room) | On: the bar over the life, an attack on its way from a field at the right (its line, the warning by the receptors) and its shocks among the notes; Off: the same stage without any of it | both |
//! | Shocks per attack | the same attack as 2, 4, 6 or 8 shocks, placed by the engine's own placement | the dial's |
//! | Attacks at once | 1, 2, 3 or five attacks standing, the warning with those behind it, their shocks one section after another | the dial's |
//! | Twitch chat in rooms | a small room's stage, the room's chat behind it: none, its emotes, or its messages | the focused one |
//! | Play or watch (This room) | a small stage at one moment: played, the player's field among the opponents'; or watched, the same opponents' fields in a spectator's grid | both |
//! | Show my Twitch chat (When you host, This room) | Twitch chat in rooms' stage at the level the room allows | the focused one |
//! | Targeting (When you host, This room) | the player's own attack launched, its line to the opponent the policy chose: Spread the one with none of the player's still to come, Retaliate whoever just attacked them, Top score the plainly highest score | the focused one |
//! | When life runs out | the life running out: failed and playing on, or the field out of the stage; under Adaptive charts after a step down to the easiest chart | the focused one |

use ddi_engine::demo::scene::{
    BEAT as B, Framing, Scene, SceneAttack, SceneBattle, SceneKind, SceneLifeOut, SceneNote, SceneSending,
    SceneSent, SceneTo,
};

use super::chooser::{Picture, StillPicture};
use super::options_model::OptionsModel;
use crate::state::settings::{OpponentFields, Settings};

/// The opponents a stage's picture has: more than a room of nine's eight,
/// so that the two ways of showing them differ.
pub const OPPONENTS: u8 = 16;

/// The stage's tempo.
const BPM: f64 = 150.0;

/// The beat the loop starts on.
const FROM: i64 = 4 * B;

/// `s` made a stage's: Single at a speed that reads at a picture's size,
/// the field in the middle, its band and the background as a stage shows
/// them, played under DDI (a stage's ruleset whatever the player's).
fn stage_settings(mut s: Settings) -> Settings {
    super::options_choosers::plain_notes(&mut s);
    s.transform = Default::default();
    s.style = "dance-single".into();
    s.speed = 1.5;
    s.reverse = false;
    s.field_place = Default::default();
    s.field_filter = s.field_filter.max(0.8);
    s.bg_brightness = s.bg_brightness.max(0.6);
    s.ruleset = crate::state::settings::DEFAULT_RULESET.into();
    s.ruleset_mode = Default::default();
    s.ddi.practice = false;
    s
}

/// A stream of eighths across the lanes, a jump each phrase, `beats` long
/// from beat 1, hit on time but at `misses` (ticks: every note there left
/// to pass).
fn stream(beats: i64, misses: &[i64]) -> (Vec<SceneNote>, Vec<ddi_engine::demo::scene::ScenePress>) {
    let pat: &[(i64, u8)] = &[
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
    let notes: Vec<SceneNote> = (0..(beats + 3) / 4)
        .flat_map(|k| {
            pat.iter().map(move |&(t, lane)| SceneNote {
                tick: B + k * 4 * B + t,
                lane,
                kind: SceneKind::Tap,
            })
        })
        .filter(|n| n.tick < B + beats * B)
        .collect();
    let missed: Vec<(i64, u8)> = notes
        .iter()
        .filter(|n| misses.contains(&n.tick))
        .map(|n| (n.tick, n.lane))
        .collect();
    let presses = Scene::hit_all(&notes, &missed);
    (notes, presses)
}

/// The opponents' calmer play (quarters and eighths' rests, a jump now
/// and then), each field at a moment of its own.
fn others() -> Vec<SceneNote> {
    let at: &[(i64, u8)] = &[
        (2, 0),
        (4, 2),
        (6, 1),
        (8, 3),
        (11, 1),
        (12, 0),
        (12, 3),
        (14, 2),
        (16, 1),
        (18, 0),
        (21, 2),
        (22, 3),
        (24, 1),
        (26, 2),
        (28, 0),
        (28, 2),
        (30, 3),
        (32, 1),
        (34, 2),
    ];
    at.iter()
        .map(|&(half, lane)| SceneNote {
            tick: half * B / 2,
            lane,
            kind: SceneKind::Tap,
        })
        .collect()
}

/// A stage's scene of `beats` of the stream (misses at `misses`), the
/// loop `length` ticks from [`FROM`], still at `moment`, its opponents
/// shown as `s` says, with attacks where `attacks`.
fn stage(s: &Settings, beats: i64, misses: &[i64], length: i64, moment: i64, attacks: bool) -> Scene {
    stage_of(s, OPPONENTS, (beats, misses), length, moment, attacks)
}

/// [`stage`] with `opponents` opponents.
fn stage_of(s: &Settings, opponents: u8, (beats, misses): (i64, &[i64]), length: i64, moment: i64, attacks: bool) -> Scene {
    let (notes, presses) = stream(beats, misses);
    let mut sc = Scene::new(BPM, notes, presses, length, moment, Framing::Screen);
    sc.from = FROM;
    stage_with(s, opponents, sc, attacks)
}

/// The play `sc` made a stage of `opponents` opponents, as `s` shows them,
/// with attacks where `attacks`.
fn stage_with(s: &Settings, opponents: u8, mut sc: Scene, attacks: bool) -> Scene {
    sc.opponents = opponents;
    sc.battle = Some(SceneBattle {
        up_to_eight: s.opponent_fields == OpponentFields::UpToEight,
        others: others(),
        power: attacks.then_some(0.55),
        ..SceneBattle::default()
    });
    sc
}

/// The rules key, settings and chart the scene is played under, for the
/// engine's own placement of its shocks.
fn rules_of(s: &Settings) -> Option<ddi_engine::rules::RulesetKey> {
    let chart = ddi_engine::demo::song("dance-single", BPM)?.charts.into_iter().next()?;
    Some(s.ruleset_for(&chart).key())
}

/// Attacks of `shocks` shocks each, `n` of them standing at once, seen
/// at `seen` and placed one section after another from `beat` on by the
/// engine's own placement (each from another field at the right).
fn attacks_in(sc: &Scene, s: &Settings, n: usize, shocks: usize, seen: i64, beat: u32) -> Vec<SceneAttack> {
    let Some(rules) = rules_of(s) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut from = beat;
    for k in 0..n {
        let cells = sc.placed("dance-single", &rules, shocks, from, 7);
        let Some(&(last, _)) = cells.last() else {
            break;
        };
        // The next where this one has cleared (attacks against one player
        // chain, never in the same region).
        from = (last / B) as u32 + 1;
        out.push(SceneAttack {
            from: k as u8,
            seen,
            shocks: cells,
        });
    }
    out
}

/// Opponents' fields' tile for the settings `s` give: a stage some way in,
/// every opponent's field or eight with the ladder.
pub fn opponent_fields(s: Settings) -> Picture {
    let s = stage_settings(s);
    let sc = stage(&s, 24, &[], 8 * B, FROM + 3 * B, true);
    StillPicture::scene(s, sc, None)
}

/// The opponents of a stage whose point is the player's own field (the
/// attacks against them, their life running out): a small room's, so
/// that its own field, its gauge, its power bar, the warning and the
/// shocks are what the picture is about.
const SMALL: u8 = 4;

/// The tick the attack scenes' stills show: two beats after an attack's
/// warning would first show at the loop's start ([`ATTACK_FROM`]), its
/// first shocks in sight.
const ATTACK_MOMENT: i64 = 7 * B;

/// The tick an attack is seen at: a moment before the still, so that the
/// still has its line with the pulse half way along it (the pulse runs
/// 0.6 s, `ddi_shell::attack_links`), the warning grown to its size.
const SEEN: i64 = ATTACK_MOMENT - 3 * B / 4;

/// The attack scenes' loop starts a beat before the attack is seen.
const ATTACK_FROM: i64 = SEEN - B;

/// The first beat an attack's shocks may be in: in sight at the still.
const SHOCKS_FROM: u32 = 8;

/// A stage's attack of `shocks` shocks on its way, `n` standing at once
/// (the stage `s` as When you host's or the room's rules give it), on a
/// small stage: the loop from a beat before they are seen to past the
/// last shock of one attack, or, with several, to just before the first
/// has cleared, so that all of them stand for most of it; still a moment
/// after they are seen (the line's pulse, the warning, the first shocks
/// in sight).
fn attack_scene(s: &Settings, n: usize, shocks: usize) -> Scene {
    let mut sc = stage_of(s, SMALL, (44, &[]), 4 * B, ATTACK_MOMENT, true);
    sc.from = ATTACK_FROM;
    let attacks = attacks_in(&sc, s, n, shocks, SEEN, SHOCKS_FROM);
    let last = |a: &SceneAttack| a.shocks.iter().map(|c| c.0).max();
    let end = match attacks.as_slice() {
        // Past the last shock, the warning gone.
        [one] => last(one).map_or(SEEN + 8 * B, |t| t + 2 * B),
        // Before the first clears (0.2 s, half a beat, past its last
        // shock): every one of them still standing.
        [first, ..] => last(first).map_or(SEEN + 8 * B, |t| t + B / 4),
        [] => SEEN + 8 * B,
    };
    sc.length = (end - ATTACK_FROM).max(6 * B);
    if let Some(b) = &mut sc.battle {
        b.attacks = attacks;
    }
    sc
}

/// Attacks' tile: On, an attack of the rules' shocks on its way; Off, the
/// same stage with none of it.
pub fn attacks(model: &OptionsModel, id: &str, on: bool) -> (Settings, Scene) {
    let s = stage_settings(model.settings.clone());
    let mut sc = attack_scene(&s, 1, shocks_of(model, id));
    if !on && let Some(b) = &mut sc.battle {
        b.power = None;
        b.attacks.clear();
    }
    (s, sc)
}

/// Play or watch's tile (`room.intent`, round PX-I): one small stage at
/// one moment, played (the player's field, its gauge and the opponents'
/// fields at its sides) or watched (the same opponents' fields in a
/// spectator's grid over the whole screen, the status line's hint), the
/// power bars where the room's rules have attacks.
pub fn intent(model: &OptionsModel, id: &str, watch: bool) -> (Settings, Scene) {
    let s = stage_settings(model.settings.clone());
    let attacks = super::options_room::rule_now(model, id, "attacks") == 1;
    let mut sc = stage_of(&s, SMALL, (24, &[]), 8 * B, FROM + 3 * B, attacks);
    if let Some(b) = &mut sc.battle {
        b.watched = watch;
    }
    (s, sc)
}

/// Targeting's tile for policy `i` (`Targeting::ALL`'s order: Spread,
/// Retaliate, Top score; round PX-K), on the attack scenes' small stage:
/// the player's attack launched a moment before the still, its line from
/// the player's field to the recipient's as a stage draws it (the pulse
/// half way), the recipient outlined, the policy's word under the gauge,
/// the power bar just spent. Whom it goes to is what the policy chose:
/// Spread, the one opponent with no attack of the player's still to come
/// (the three others outlined by theirs, their lines gone); Retaliate,
/// whoever just attacked the player (that attack's line, its warning and
/// its shocks on their way); Top score, the opponent whose score is
/// plainly the highest.
pub fn policy(model: &OptionsModel, i: usize) -> (Settings, Scene) {
    let s = stage_settings(model.settings.clone());
    let mut sc = attack_scene(&s, 1, 4);
    let incoming = sc.battle.as_ref().map(|b| b.attacks.clone()).unwrap_or_default();
    let clear = sc.from + sc.length + 4 * B;
    let now = |to| SceneSent { to, at: SEEN, clear };
    let (sent, scores, attacks) = match i {
        // Spread: an attack of the player's still to come on three of
        // them, sent well before the loop (their lines over), the new one
        // to the fourth, the first at the left (each policy's tile sends
        // it to someone else).
        0 => {
            let mut sent: Vec<SceneSent> = (1..SMALL)
                .map(|k| SceneSent {
                    to: SceneTo::Seat(k),
                    at: ATTACK_FROM - (8 - 2 * i64::from(k)) * B,
                    clear,
                })
                .collect();
            sent.push(now(SceneTo::Seat(0)));
            (sent, Vec::new(), Vec::new())
        }
        // Retaliate: the attack against the player, from the last of
        // them, seen a beat before the answer goes back to its sender.
        1 => {
            let mut attacks = incoming;
            for a in &mut attacks {
                a.from = 1;
                a.seen = SEEN - B;
            }
            (vec![now(SceneTo::SenderOf(0))], Vec::new(), attacks)
        }
        // Top score: one score far above the rest.
        _ => {
            let scores = vec![0.52, 0.6, 0.93, 0.57];
            (vec![now(SceneTo::Seat(2))], scores, Vec::new())
        }
    };
    if let Some(b) = &mut sc.battle {
        b.power = Some(0.08);
        b.attacks = attacks;
        b.sending = Some(SceneSending {
            policy: i.min(2) as u8,
            sent,
            scores,
        });
    }
    (s, sc)
}

/// The shocks an attack has under the rules row `id` shows.
fn shocks_of(model: &OptionsModel, id: &str) -> usize {
    let i = super::options_room::rule_now(model, id, "shocks");
    ddi_room::ShocksPerAttack::ALL
        .get(i)
        .map_or(4, |s| s.count() as usize)
}

/// Shocks per attack's dial at `count` shocks.
pub fn shocks(s: Settings, count: usize) -> Picture {
    let s = stage_settings(s);
    let sc = attack_scene(&s, 1, count.max(1));
    StillPicture::scene(s, sc, None)
}

/// Attacks at once's dial at `n` attacks (`None`: no limit, five shown),
/// each of four shocks.
pub fn at_once(s: Settings, n: Option<usize>) -> Picture {
    let s = stage_settings(s);
    let sc = attack_scene(&s, n.unwrap_or(5), 4);
    StillPicture::scene(s, sc, None)
}

/// The loop of When life runs out starts after sixteen beats played well
/// (the score above zero, the life full).
const LIFE_FROM: i64 = FROM + 16 * B;

/// When life runs out's tile for value `i` (Play on, Out: `AtEasiest`'s
/// order), on a small stage: every note missed from a beat into the loop,
/// the life running out, then what the value does; still once it has run
/// out (failed and playing on, its notes still coming and missed; or the
/// field out of the stage), and for a few seconds more. Under the rules' Adaptive charts the stage's
/// chart steps down first, as a stage's play does (the engine's own
/// ladder: the old chart's notes taken away, the breather, half the life
/// back), and the life runs out on the easiest chart's first notes; the
/// still a moment after the step's boundary, the chart line bright with
/// its chevron.
pub fn life_out(model: &OptionsModel, id: &str, i: usize) -> (Settings, Scene) {
    let play_on = ddi_room::AtEasiest::ALL.get(i) == Some(&ddi_room::AtEasiest::PlayOn);
    let adaptive = ddi_room::Charts::ALL.get(super::options_room::rule_now(model, id, "charts"))
        == Some(&ddi_room::Charts::Adaptive);
    let mut s = stage_settings(model.settings.clone());
    // Played on at no life, or ended there.
    s.ddi.practice = play_on;
    s.ddi.difficulty = Default::default();
    let from = LIFE_FROM;
    let out = if play_on { SceneLifeOut::PlayOn } else { SceneLifeOut::Out };
    // The stage's chart: the stream to five beats into the loop, then a
    // rest and quarters; hit to a beat into the loop, then every note
    // missed, the life gone with the stream's last.
    let (stream_notes, _) = stream(28, &[]);
    let mut notes: Vec<SceneNote> = stream_notes.into_iter().filter(|n| n.tick <= from + 5 * B).collect();
    notes.extend(quarters(from + 7 * B, from + 40 * B));
    let lead: Vec<SceneNote> = notes.iter().filter(|n| n.tick <= from + B / 2).copied().collect();
    let presses = Scene::hit_all(&lead, &[]);
    let mut sc = Scene::new(BPM, notes, presses, 15 * B, from, Framing::Screen);
    sc.from = from;
    let mut sc = stage_with(&s, SMALL, sc, true);
    if let Some(b) = &mut sc.battle {
        b.life_out = Some(out);
    }
    if !adaptive {
        // The still past it: the miss's word the last shown, the notes
        // that passed gone over the top, the next coming; and eight beats
        // more of it.
        sc.moment = from + 13 * B / 2;
        return (s, sc);
    }
    // Under Adaptive the play steps down instead; the boundary found by
    // playing it.
    if let Some(b) = &mut sc.battle {
        b.easier = easier(None);
    }
    let boundary = step_boundary(&s, &sc).unwrap_or(from + 12 * B);
    // The easiest chart from the boundary: four notes at once and one a
    // sixteenth later, missed (the life, half given back, gone with them),
    // then a rest and quarters, missed too; the still as the life has run
    // out there, the chart line still bright, the notes that passed gone
    // over the top, and eight beats more of it.
    if let Some(b) = &mut sc.battle {
        b.easier = easier(Some(boundary));
        b.chart = Some({
            let name = |d: ddi_chart::Difficulty, meter: u32| format!("{} {meter}", d.name().to_uppercase());
            (name(ddi_chart::Difficulty::Easy, 3), name(ddi_chart::Difficulty::Beginner, 1), boundary)
        });
    }
    sc.moment = boundary + 13 * B / 8;
    sc.length = (boundary + 10 * B - from).max(12 * B);
    (s, sc)
}

/// Quarters across the lanes from tick `from` to before `to`.
fn quarters(from: i64, to: i64) -> impl Iterator<Item = SceneNote> {
    (from..to).step_by(B as usize).enumerate().map(|(k, tick)| SceneNote {
        tick,
        lane: [0, 2, 1, 3][k % 4],
        kind: SceneKind::Tap,
    })
}

/// The easiest chart of When life runs out's ladder: quarters across the
/// lanes; from `rows` on four notes at once and one a sixteenth later
/// (the life given back on the step gone with them, missed), then a rest
/// and quarters again.
fn easier(rows: Option<i64>) -> Vec<SceneNote> {
    let end = LIFE_FROM + 60 * B;
    let Some(r) = rows else {
        return quarters(0, end).collect();
    };
    let tap = |tick, lane| SceneNote {
        tick,
        lane,
        kind: SceneKind::Tap,
    };
    let mut out: Vec<SceneNote> = quarters(0, r).collect();
    out.extend((0..4).map(|lane| tap(r, lane)));
    out.push(tap(r + B / 4, 1));
    out.extend(quarters(r + 2 * B, end));
    out
}

/// The tick at which the play of `sc` under `s` steps down (its first
/// step's boundary), as the engine plays it.
fn step_boundary(s: &Settings, sc: &Scene) -> Option<i64> {
    let rules = rules_of(s)?;
    let mut play = ddi_engine::demo::scene::ScenePlay::new(sc, "dance-single", s.play_options(None), &rules)?;
    let length = play.length();
    let mut t = 0.0;
    while t < length && play.steps().is_empty() {
        t += 0.05;
        play.step(t);
    }
    let step = play.steps().first()?;
    Some((step.boundary * sc.bpm / 60.0 * B as f64).round() as i64)
}

/// Show my Twitch chat's tile (`host.twitch_chat`, This room's too;
/// round PX-I): the stage and moment of Twitch chat in rooms' tiles
/// ([`chat`]), the chat at the level the room allows (`i`, one of
/// [`ddi_room::TwitchChat::ALL`]) in this device's style, as a device
/// that shows all of it shows the room's. Its pictures are Twitch chat
/// in rooms' of the same level, and share their stills.
pub fn host_chat(model: &OptionsModel, i: usize) -> (Settings, Scene) {
    let level = ddi_room::TwitchChat::ALL.get(i).copied().unwrap_or_default();
    let mut s = model.settings.clone();
    s.twitch_chat = crate::state::twitch::level_of(level);
    chat(s)
}

/// The opponents of the chat's stage: a small room's, so that the chat
/// behind the fields reads.
const CHAT_OPPONENTS: u8 = 3;

/// Twitch chat in rooms' tile for the settings `s` give (round PX-H): a
/// room's stage with the room's chat behind it, as the device shows it
/// (none for Off), the picture's own scripted chat (`ddi_shell::chat_scene`).
pub fn chat(s: Settings) -> (Settings, Scene) {
    let s = stage_settings(s);
    let mut sc = stage_of(&s, CHAT_OPPONENTS, (24, &[]), 8 * B, FROM + 3 * B, false);
    sc.chat = true;
    (s, sc)
}

/// A tile of the chat's own rows (round PX-M: Chat style, Chatter names,
/// Emotes from, Chat opacity) for the settings `s` give: Twitch chat in
/// rooms' stage and chat ([`chat`]), the chat as the device shows it but,
/// for Chatter names, with its messages (a name is a message's: at
/// "Emotes" alone the two sides would be one picture).
pub fn chat_row(id: &str, mut s: Settings) -> (Settings, Scene) {
    if s.twitch_chat == ddi_chat::Level::Off
        || (id == "chat_names" && s.twitch_chat == ddi_chat::Level::Emotes)
    {
        s.twitch_chat = ddi_chat::Level::Messages;
    }
    chat(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::options_model::World;
    use ddi_engine::demo::scene::ScenePlay;

    fn model(settings: Settings) -> OptionsModel {
        OptionsModel::new(settings, World::default())
    }

    fn scene_of(p: Picture) -> (Settings, Scene) {
        match p {
            Picture::Still(p) => (p.settings, p.scene.expect("a scene")),
            _ => panic!("a scene is a still"),
        }
    }

    fn shocks(sc: &Scene) -> Vec<Vec<(i64, u8)>> {
        sc.battle.as_ref().map_or_else(Vec::new, |b| b.attacks.iter().map(|a| a.shocks.clone()).collect())
    }

    /// Play or watch (round PX-I): one stage at one moment, played or
    /// watched, nothing else different.
    #[test]
    fn play_or_watch_is_one_stage_played_or_watched() {
        let m = model(Settings::default());
        let (s, play) = intent(&m, "room.intent", false);
        let (s2, watch) = intent(&m, "room.intent", true);
        assert_eq!(s, s2);
        assert_eq!(play.opponents, SMALL);
        assert!(!play.battle.as_ref().unwrap().watched);
        assert!(watch.battle.as_ref().unwrap().watched);
        let mut same = watch.clone();
        same.battle.as_mut().unwrap().watched = false;
        assert_eq!(same, play, "the same stage and moment");
        // The room's attacks: the power bars.
        assert!(play.battle.as_ref().unwrap().power.is_some());
    }

    /// Show my Twitch chat (round PX-I): Twitch chat in rooms' stage and
    /// moment at the level the room allows, the same picture (so the same
    /// still) as that row's tile of the level.
    #[test]
    fn show_my_chat_is_the_chat_tile_at_the_room_s_level() {
        let m = model(Settings::default());
        for (i, level) in [ddi_chat::Level::Off, ddi_chat::Level::Emotes, ddi_chat::Level::Messages]
            .into_iter()
            .enumerate()
        {
            let mine = host_chat(&m, i);
            let theirs = chat(Settings {
                twitch_chat: level,
                ..m.settings.clone()
            });
            assert_eq!(mine, theirs, "{level:?}");
            assert!(mine.1.chat);
        }
    }

    /// The same stage at the same moment, its opponents every one a field
    /// or eight at most.
    #[test]
    fn opponent_fields_tiles_are_one_moment_shown_two_ways() {
        let tile = |f| {
            scene_of(opponent_fields(Settings {
                opponent_fields: f,
                ..Settings::default()
            }))
            .1
        };
        let (all, eight) = (tile(OpponentFields::AsManyAsFit), tile(OpponentFields::UpToEight));
        assert_eq!(all.opponents, OPPONENTS);
        assert!(usize::from(OPPONENTS) > 8);
        assert!(!all.battle.as_ref().unwrap().up_to_eight);
        assert!(eight.battle.as_ref().unwrap().up_to_eight);
        let mut same = eight.clone();
        same.battle.as_mut().unwrap().up_to_eight = false;
        assert_eq!(same, all, "the same stage and moment");
    }

    /// Attacks: On, an attack of the rules' shocks on its way and the
    /// power bar; Off, neither. Shocks per attack's dial: the engine's
    /// placement gives each count. Attacks at once: so many attacks, each
    /// after the one before has cleared.
    #[test]
    fn the_attack_rules_scenes_carry_their_attacks() {
        let m = model(Settings::default());
        let (_, on) = attacks(&m, "host.attacks", true);
        let (_, off) = attacks(&m, "host.attacks", false);
        let want = ddi_room::ShocksPerAttack::ALL[crate::screens::options_room::rule_now(&m, "host.attacks", "shocks")].count() as usize;
        let on_shocks = shocks(&on);
        assert_eq!(on_shocks.len(), 1);
        assert_eq!(on_shocks[0].len(), want);
        assert!(on.battle.as_ref().unwrap().power.is_some());
        assert!(shocks(&off).is_empty());
        assert!(off.battle.as_ref().unwrap().power.is_none());
        for n in [2, 4, 6, 8] {
            let (_, sc) = scene_of(super::shocks(Settings::default(), n));
            assert_eq!(shocks(&sc).iter().map(Vec::len).collect::<Vec<_>>(), vec![n], "{n}");
        }
        for (n, want) in [(Some(1), 1), (Some(2), 2), (Some(3), 3), (None, 5)] {
            let (_, sc) = scene_of(at_once(Settings::default(), n));
            let all = shocks(&sc);
            assert_eq!(all.len(), want, "{n:?}");
            for w in all.windows(2) {
                assert!(w[0].last().unwrap().0 < w[1][0].0, "{n:?}: one after another");
            }
            let end = sc.from + sc.length;
            let first_last = all[0].last().unwrap().0;
            if want == 1 {
                // Every shock within the loop.
                assert!(all.iter().flatten().all(|c| c.0 < end), "{n:?}");
            } else {
                // Every one standing until the loop ends, before the
                // first clears (0.2 s past its last shock), for most of
                // the loop.
                assert!(end > first_last && end < first_last + B / 2, "{n:?}");
                assert!((end - SEEN) * 10 >= sc.length * 6, "{n:?}");
            }
            // A small stage; the still with the line's pulse (0.3 s after
            // it is seen) and the shocks in sight.
            assert_eq!(sc.opponents, SMALL);
            assert!(sc.moment > SEEN && sc.moment - SEEN < B, "{n:?}");
            assert!(all[0][0].0 - sc.moment < 2 * B, "{n:?}");
        }
    }

    /// When life runs out: the life runs out in both; Play on plays on
    /// (failed, not ended), Out ends it; under Adaptive charts the chart's
    /// line, under As picked none.
    #[test]
    fn when_life_runs_out_plays_on_or_ends() {
        let m = model(Settings::default());
        let played = |i| {
            let (s, sc) = life_out(&m, "host.easiest", i);
            let chart = ddi_engine::demo::song("dance-single", BPM).unwrap().charts.remove(0);
            let rules = s.ruleset_for(&chart).key();
            let mut p = ScenePlay::new(&sc, "dance-single", s.play_options(None), &rules).unwrap();
            (p.step(sc.moment_seconds()).frame, sc)
        };
        let (on, sc_on) = played(0);
        let (out, sc_out) = played(1);
        assert!(on.life <= 0.0 && out.life <= 0.0, "{} {}", on.life, out.life);
        assert!(!on.failed, "Play on plays on");
        assert!(out.failed, "Out ends it");
        // No good word at the still: a miss's, the last judged.
        for f in [&on, &out] {
            assert!(f.judgement.as_ref().is_none_or(|j| j.judgement == ddi_engine::rules::Judgement::Miss));
        }
        assert!(!on.notes.is_empty(), "notes still coming");
        assert_eq!(sc_on.opponents, SMALL);
        // Under Adaptive the chart line's step is the play's own, the
        // still a moment past its boundary (bright, `CHART_EMPHASIS`).
        let (s, sc) = life_out(&m, "host.easiest", 0);
        if let Some((_, _, at)) = &sc.battle.as_ref().unwrap().chart {
            assert_eq!(step_boundary(&s, &sc), Some(*at));
            assert!(sc.moment > *at && sc.moment - at <= 2 * B, "{} {at}", sc.moment);
        }
        assert_eq!(sc_on.battle.as_ref().unwrap().life_out, Some(SceneLifeOut::PlayOn));
        assert_eq!(sc_out.battle.as_ref().unwrap().life_out, Some(SceneLifeOut::Out));
        let adaptive = crate::screens::options_room::rule_now(&m, "host.easiest", "charts");
        assert_eq!(
            sc_on.battle.as_ref().unwrap().chart.is_some(),
            ddi_room::Charts::ALL[adaptive] == ddi_room::Charts::Adaptive
        );
        let mut s = Settings::default();
        let mut h = s.host_defaults();
        h.charts = ddi_room::Charts::AsPicked;
        s.hosting = Some(h);
        let (_, picked) = life_out(&model(s), "host.easiest", 0);
        assert!(picked.battle.unwrap().chart.is_none());
    }

    /// The chat's own rows (round PX-M): Twitch chat in rooms' stage, the
    /// settings each tile gives; Chatter names with the messages shown.
    #[test]
    fn the_chat_rows_are_the_chat_tile_s_stage() {
        let s = Settings {
            twitch_chat: ddi_chat::Level::Emotes,
            ..Settings::default()
        };
        let (names, sc) = chat_row("chat_names", s.clone());
        assert!(sc.chat);
        assert_eq!(names.twitch_chat, ddi_chat::Level::Messages);
        let (style, sc2) = chat_row("chat_style", s.clone());
        assert_eq!(style.twitch_chat, ddi_chat::Level::Emotes);
        assert_eq!(sc2, chat(s).1);
        assert_eq!(sc, sc2);
    }

    /// Twitch chat in rooms: the stage's scene shows the chat (the shell
    /// draws it where the settings' level is not Off).
    #[test]
    fn the_chat_tile_is_a_stage_with_the_chat() {
        let (s, sc) = chat(Settings {
            twitch_chat: ddi_chat::Level::Emotes,
            ..Settings::default()
        });
        assert!(sc.chat);
        assert_eq!(s.twitch_chat, ddi_chat::Level::Emotes);
        assert_eq!(sc.opponents, CHAT_OPPONENTS);
    }
}
