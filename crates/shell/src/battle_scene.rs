//! A Settings scene's Battle stage (round PX-H, plan `ui-levels`,
//! section 33): what a stage draws round the play, from the scene's own
//! description ([`SceneBattle`]) rather than a room: the opponents'
//! fields as the play places and chooses them (`crate::opponents`), each
//! a calmer play at a moment of its own, the player's attack power over
//! the life gauge, an attack on its way (its line from the sender's
//! field, `crate::attack_links`, and the warning by the receptors,
//! `crate::battle_cue`), the chart line under the gauge, and the player's
//! own field out of the stage or failed and playing on. The scene's
//! shocks are in its play already (`ddi_engine::demo::scene`).
//!
//! Presentation only: nothing here is judged, kept or sent.

use ddi_actor::text::TextMeasure;
use ddi_chart::Layout;
use ddi_engine::demo::scene::{BEAT, Scene, SceneBattle, SceneLifeOut, ScenePlay, SceneTo};
use ddi_engine::frame::Frame;
use ddi_engine::player::PlayOptions;
use ddi_engine::rules::RulesetKey;
use ddi_render::FieldGeometry;
use ddi_render::draw2d::DrawList;
use ddi_render::scene::Miniature;
use ddi_session::battle::{Incoming, Link, OpponentView, Targeting};

use crate::attack_links::{self, ATTACK_LINKS_V1, Routes};
use crate::battle_cue::{self, Cue};
use crate::opponents::{self, Fields, Flashes, Locks, Memo, OwnOut, ScoreShown, Shown};
use crate::rivals::{Rivals, Standing};

/// A picture's logical pixel: its height over a 720 px screen's.
pub(crate) const SCREEN_TALL: f32 = 720.0;

/// What a scene's stage shows at a moment ([`stage`]): what the renderer
/// draws (the miniatures, the bar, the lines under the miniatures) and
/// what the 2D pass draws over the picture ([`draw`]).
pub struct Staged {
    pub minis: Vec<Miniature>,
    pub bar: Option<ddi_render::BattleBar>,
    pub links: Vec<attack_links::Shown>,
    fields: Option<Fields>,
    shown: Option<Shown>,
    cue: Option<Cue>,
    own_out: Option<OwnOut>,
    chart: Option<(String, Option<(bool, f32)>)>,
    waiting: Option<String>,
    policy: Option<Targeting>,
    geo: FieldGeometry,
    span: f32,
    ratio: f32,
}

/// The opponents' life, score (as a share of the most) and combo by
/// seat: a field of a stage some way in, a few struggling.
pub(crate) const LIFE: [f32; 12] = [0.82, 0.55, 0.94, 0.38, 0.7, 0.62, 0.88, 0.47, 0.76, 0.3, 0.66, 0.9];
pub(crate) const COMBO: [u32; 12] = [42, 7, 118, 0, 23, 64, 3, 90, 31, 2, 15, 77];
/// Their attack power, where the stage has attacks.
const POWER: [f32; 12] = [0.4, 0.15, 0.8, 0.05, 0.55, 0.3, 1.0, 0.2, 0.65, 0.1, 0.35, 0.7];

/// An opponent's field's frame made from a play's `f`: mirrored where
/// `mirror` (every other seat, so that they differ), at `life` and
/// `combo`, with no judgment's word.
pub(crate) fn seat_frame(mut f: Frame, mirror: bool, life: f32, combo: u32) -> Frame {
    if mirror {
        let last = f.lanes.saturating_sub(1);
        for note in &mut f.notes {
            note.lane = last - note.lane.min(last);
        }
        f.receptors.reverse();
    }
    f.life = life;
    f.combo = combo;
    f.judgement = None;
    f
}

/// The opponents' calmer play a picture's stage steps its seats' moments
/// on ([`stage`]): made once and kept by a live tile, whose job it is
/// made for (its frames are the same from a kept play: each frame's
/// moments are played from its start, `ScenePlay::moments`); a still's
/// made for it alone. With it the attack lines' routes, kept from frame
/// to frame as a play keeps them (round DP: a line never moves while it
/// shows, `attack_links::SPACING_V2`), laid afresh as the loop starts
/// over or the picture's size changes; a still's laid for it alone.
#[derive(Default)]
pub struct Others {
    made: bool,
    play: Option<ScenePlay>,
    routes: Routes,
    /// The song second and the picture's size of the last frame staged.
    last: Option<(f64, [u32; 2])>,
}

thread_local! {
    static PLAYS_MADE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The opponents' plays made on this thread so far (each a song and a
/// play built): what a test counts.
pub fn plays_made() -> u64 {
    PLAYS_MADE.get()
}

impl Others {
    fn play(&mut self, make: impl FnOnce() -> Option<ScenePlay>) -> Option<&mut ScenePlay> {
        if !self.made {
            PLAYS_MADE.set(PLAYS_MADE.get() + 1);
            self.play = make();
            self.made = true;
        }
        self.play.as_mut()
    }
}

/// Seconds at `tick` of a scene at `bpm` (its tempo is constant).
fn seconds(tick: i64, bpm: f64) -> f64 {
    tick as f64 / BEAT as f64 * 60.0 / bpm
}

/// The scene's stage at its play's frame `frame` (`t` seconds into its
/// loop), in a picture `size` big whose field is `geo` (`span` lanes
/// wide); the opponents' calmer play on `layout` with `options` under
/// `rules`, each seat at a moment of its own. `reduced`: reduced motion
/// (a still is drawn as one).
#[allow(clippy::too_many_arguments)]
pub fn stage(
    scene: &Scene,
    battle: &SceneBattle,
    frame: &Frame,
    (layout, options, rules): (&str, PlayOptions, &RulesetKey),
    size: [u32; 2],
    geo: &FieldGeometry,
    span: f32,
    reduced: bool,
    others: &mut Others,
) -> Staged {
    let ratio = (size[1] as f32 / SCREEN_TALL).max(0.01);
    let reverse = geo.direction < 0.0;
    let song = frame.song_time;
    let attacks = battle.power.is_some();
    let watched = battle.watched;
    // Clear of the HUD and the top-left corner's controls (round PC,
    // shown or not), and of the warning's where the stage has attacks, as
    // a play's; a watcher's grid of the corner's alone, as a spectator's.
    let corner = Layout::builtin(layout).map(|l| {
        let corner = crate::play_corner::place(geo, &l, ratio, [0.0; 4]);
        opponents::corner_keep(corner.as_ref(), || ddi_render::scene::quit_button(geo, &l, ratio, [0.0; 4]))
    });
    let (keep_out, line_keep) = opponents::stage_keep_out(geo, span, watched, corner, |_| {}, attacks);
    let n = usize::from(scene.opponents);
    let most = if battle.up_to_eight { opponents::ROOM_OPPONENTS } else { usize::MAX };
    let mut views: Vec<OpponentView> = (0..n).map(|seat| view(seat, attacks)).collect();
    // The scores a scene names (Targeting's Top score: the leader's
    // plainly the highest).
    if let Some(sending) = &battle.sending {
        for (v, &score) in views.iter_mut().zip(&sending.scores) {
            v.score = score;
            v.sum = Some((score * 7_000_000.0).round() as i64);
        }
    }
    let life_now = frame.life;
    let out_now = battle.life_out == Some(SceneLifeOut::Out) && life_now <= 0.0;
    let me = Standing {
        life: if out_now { 0.0 } else { life_now },
        out: out_now,
        score: 0.5,
        out_at: if out_now { song } else { f64::INFINITY },
        rank: ddi_room::rules::RankBy::Life,
    };
    let standings: Vec<Standing> = views
        .iter()
        .map(|v| Standing {
            life: v.life,
            out: v.out,
            score: v.score,
            out_at: f64::INFINITY,
            rank: ddi_room::rules::RankBy::Life,
        })
        .collect();
    let seats: Vec<usize> = (0..n).collect();
    let mut page: Option<(usize, usize)> = None;
    let arranged = if watched {
        opponents::arrange_grid(n, most, geo, span, reverse, ratio, &keep_out)
    } else {
        opponents::arrange_up_to(n, most, geo, span, reverse, ratio, &keep_out)
    };
    let fields = arranged.map(|mut f| {
        page = opponents::choose(
            &mut f,
            &opponents::Choosing {
                shown: &seats,
                grid: watched,
                page: 0,
                pinned: &[],
                time: 0.0,
                reduced: true,
            },
            &mut Rivals::default(),
            || (standings.clone(), Some(me)),
        );
        f
    });
    // Each field a moment of the calmer play of its own: a stride round
    // its loop no two seats share, every other mirrored.
    let mut minis = Vec::new();
    if let Some(f) = &fields
        && let Some(play) = others.play(|| ScenePlay::new(&others_scene(scene, battle), layout, options, rules))
    {
        let len = play.length();
        let times: Vec<f64> = f
            .slots
            .iter()
            .map(|s| (song + len * (0.13 + 0.618_034 * s.seat as f64)).rem_euclid(len))
            .collect();
        let frames = play.moments(&times);
        for (slot, mf) in f.slots.iter().zip(frames) {
            let Some(v) = views.get(slot.seat) else {
                continue;
            };
            let mut mf = seat_frame(mf, slot.seat % 2 == 1, v.life, v.combo);
            mf.visible_range = f.range;
            // Only the notes in the field's own height, faded at its
            // ends, as a stream's field draws them (`FieldFeed::frame`).
            let range = f.range;
            mf.notes.retain_mut(|n| {
                let alpha = ddi_session::battle::feed::fade(n.y, n.y, range);
                n.alpha *= alpha.unwrap_or(1.0);
                alpha.is_some()
            });
            minis.push(Miniature {
                frame: mf,
                geometry: slot.field,
                panel: slot.panel,
                seat: slot.seat,
                combo: f.carry.combo,
                plain: !f.carry.skin_notes,
                fit_combo: f.dense,
                battle: v.power.map(|(power, charged)| ddi_render::BattleBar { power, charged }),
            });
        }
    }
    // The attacks against the player: the one on its way now, those
    // behind it, and their links from their senders' fields.
    let bpm = scene.bpm;
    let standing: Vec<(usize, f64, f64, f64, u8)> = battle
        .attacks
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let seen = seconds(a.seen, bpm);
            let first = a.shocks.iter().map(|s| s.0).min().map(|t| seconds(t, bpm))?;
            let clear = a.shocks.iter().map(|s| s.0).max().map(|t| seconds(t, bpm) + 0.2)?;
            (attacks && !watched && seen <= song && song < clear)
                .then_some((i, seen, first, clear, a.shocks.len() as u8))
        })
        .collect();
    let in_sight = frame.notes.iter().any(|n| {
        n.note_index >= ddi_engine::battle::HAZARD_INDEX_BASE
            && n.alpha > 0.0
            && (0.0..=geo.height).contains(&geo.y(n.y))
    });
    let cue = standing.first().and_then(|&(_, seen, first, clear, shocks)| {
        battle_cue::cue(
            Some(Incoming {
                shocks,
                committed: seen,
                first,
                clear,
                behind: (standing.len() - 1) as u16,
            }),
            song,
            in_sight,
            reduced,
        )
    });
    // A sender among the fields at the right.
    let senders: Vec<usize> = fields
        .iter()
        .flat_map(|f| f.slots.iter().filter(|s| !s.left).map(|s| s.seat))
        .filter(|&s| s < n)
        .collect();
    let sender_of = |i: usize| {
        let from = usize::from(battle.attacks.get(i)?.from);
        senders.get(from % senders.len().max(1)).copied()
    };
    let mut link_list: Vec<Link> = standing
        .iter()
        .enumerate()
        .filter_map(|(k, &(i, seen, first, clear, _))| {
            Some(Link {
                attack: i as u32,
                seat: sender_of(i)?,
                outgoing: false,
                shown_from: seen,
                first,
                clear,
                chained: k > 0,
            })
        })
        .collect();
    // The player's own attacks (round PX-K): each to its recipient from
    // its launch, the line a moment, the recipient outlined until it is
    // over.
    let sent = battle.sending.iter().flat_map(|s| s.sent.iter().enumerate());
    for (k, a) in sent.filter(|_| attacks && !watched) {
        let (at, clear) = (seconds(a.at, bpm), seconds(a.clear, bpm));
        let seat = match a.to {
            SceneTo::Seat(seat) => Some(usize::from(seat)).filter(|&s| s < n),
            SceneTo::SenderOf(i) => sender_of(i),
        };
        if let Some(seat) = seat.filter(|_| at <= song && song < clear) {
            link_list.push(Link {
                attack: 1000 + k as u32,
                seat,
                outgoing: true,
                shown_from: at,
                first: at,
                clear,
                chained: false,
            });
        }
    }
    // The lines laid afresh where the loop started over (the song second
    // went back) or the picture is another size.
    if others.last.is_some_and(|(t, s)| song < t || s != size) {
        others.routes = Routes::default();
    }
    others.last = Some((song, size));
    let links = match &fields {
        Some(f) => attack_links::shown(
            &link_list,
            &attack_links::Layout {
                geo,
                span,
                fields: f,
                ratio,
                keep_out: &keep_out[..line_keep],
            },
            &mut others.routes,
            song,
            reduced,
            ATTACK_LINKS_V1,
        ),
        None => Vec::new(),
    };
    let shown = fields.as_ref().map(|_| {
        use ddi_l10n::msg::room as m;
        Shown {
            opponents: views.clone(),
            out: m::play_out().into(),
            left: (m::play_forfeit().into(), m::table_left().into()),
            failed: m::play_failed().into(),
            page: page.map(|(page, pages)| m::play_page(page + 1, pages).into()),
            named: links.iter().filter(|l| l.outline > 0.0).map(|l| l.seat).collect(),
            score: ScoreShown::Sum,
            // A watcher's status line: how to follow someone, as a
            // spectator's first seconds say it (`play_view::watch_label`).
            label: watched.then(|| m::watch_hint().into()),
            ..Shown::default()
        }
    });
    // The player's life run out: their field out of the stage, dimmed and
    // saying so; or failed and playing on, said under the gauge.
    let own_out = (out_now && !watched).then(|| OwnOut {
        panel: ddi_render::scene::band_box(geo, span),
        mark: ddi_l10n::msg::room::play_out().into(),
        skip: None,
        dimmed: true,
        veil: opponents::OUT_VEIL,
    });
    let waiting = (battle.life_out == Some(SceneLifeOut::PlayOn) && life_now <= 0.0)
        .then(|| String::from(ddi_l10n::msg::room::play_failed_on()));
    // The chart line: the chart before the step, then after it, bright a
    // moment with a chevron down.
    let chart = battle.chart.as_ref().map(|(before, after, at)| {
        let at = seconds(*at, bpm);
        if song < at {
            (before.clone(), None)
        } else {
            let k = battle_cue::chart_emphasis(song - at, reduced);
            (after.clone(), Some((false, k)))
        }
    });
    Staged {
        minis,
        bar: battle.power.filter(|_| !watched).map(|p| ddi_render::BattleBar {
            power: p.clamp(0.0, 1.0),
            charged: p >= 1.0,
        }),
        links,
        fields,
        shown,
        cue: cue.filter(|_| !out_now),
        own_out,
        chart: chart.filter(|_| !watched),
        waiting: waiting.filter(|_| !watched),
        policy: (attacks && !watched).then(|| {
            battle
                .sending
                .as_ref()
                .and_then(|s| ddi_session::battle::policy_of(s.policy))
                .unwrap_or(Targeting::Spread)
        }),
        geo: *geo,
        span,
        ratio,
    }
}

/// Opponent `seat`'s view: a roster CPU's name and level (data), its
/// life, score and combo, its attack power where the stage has attacks.
fn view(seat: usize, attacks: bool) -> OpponentView {
    let catalog = ddi_ui::state::cpu_roster::catalog();
    let cpu = catalog.get(seat % catalog.len().max(1));
    let k = seat % LIFE.len();
    let score = 0.55 + 0.4 * f64::from(LIFE[(k + 5) % LIFE.len()]);
    OpponentView {
        participant: ddi_room::ParticipantId(seat as u64 + 1),
        name: cpu.map_or_else(|| "CPU".into(), |c| c.name.as_str().into()),
        level: cpu.map(|c| c.level),
        life: LIFE[k],
        out: false,
        left: false,
        failed: false,
        score,
        sum: Some((score * 7_000_000.0).round() as i64),
        combo: COMBO[k],
        power: attacks.then(|| (POWER[k], POWER[k] >= 1.0)),
    }
}

/// The calmer play the opponents' fields show ([`SceneBattle::others`]),
/// every note hit, looped over its own notes; the scene itself where it
/// names none.
fn others_scene(scene: &Scene, battle: &SceneBattle) -> Scene {
    if battle.others.is_empty() {
        let mut s = scene.clone();
        s.battle = None;
        s.opponents = 0;
        s.hand = None;
        return s;
    }
    let end = battle.others.iter().map(|n| n.tick).max().unwrap_or(0) + BEAT;
    let presses = Scene::hit_all(&battle.others, &[]);
    Scene::new(scene.bpm, battle.others.clone(), presses, end, 0, scene.framing)
}

/// Draws over the picture what the 2D pass draws of `staged`: the
/// opponents' names and scores, a paged grid's page, the player's own field out, the
/// outlines where the attack lines land, the warning, the policy, the
/// chart line and the line under the gauge.
pub fn draw(list: &mut DrawList, staged: &Staged, measure: &mut dyn TextMeasure) {
    let (geo, span, ratio) = (&staged.geo, staged.span, staged.ratio);
    if let (Some(shown), Some(fields)) = (&staged.shown, &staged.fields) {
        opponents::draw_fields(
            list,
            shown,
            fields,
            &Flashes::default(),
            &Locks::default(),
            ratio,
            measure,
            &mut Memo::default(),
        );
    }
    if let Some(o) = &staged.own_out {
        opponents::draw_own_out(list, o, ratio, measure);
    }
    if let Some(fields) = &staged.fields {
        attack_links::draw(list, &staged.links, fields, ratio);
    }
    if let Some(cue) = &staged.cue {
        battle_cue::draw(list, cue, geo, span);
    }
    let clear = staged.policy.map(|p| {
        battle_cue::draw_policy(list, &battle_cue::policy_word(p), None, geo, span, ratio, measure)
    });
    // The chart kept for its step's bright moment where the waiting line
    // has no row of its own, as a play keeps it.
    battle_cue::draw_lines(
        list,
        staged.chart.as_ref(),
        staged.waiting.as_deref(),
        battle_cue::chart_bright(staged.chart.as_ref()),
        clear.unwrap_or(0.0),
        geo,
        span,
        ratio,
        measure,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_engine::demo::scene::{Framing, SceneKind, SceneNote};

    /// A small stage at one moment, played or watched (round PX-I, Play or
    /// watch): watched, the same opponents' fields in a spectator's grid,
    /// larger than beside a field of one's own, the status line's hint
    /// and nothing of the player's own (no bar, no policy).
    #[test]
    fn a_watched_stage_is_the_spectator_s_grid() {
        let notes: Vec<SceneNote> = (0..16)
            .map(|k| SceneNote {
                tick: BEAT + k * BEAT / 2,
                lane: (k % 4) as u8,
                kind: SceneKind::Tap,
            })
            .collect();
        let presses = Scene::hit_all(&notes, &[]);
        let mut scene = Scene::new(150.0, notes, presses, 8 * BEAT, 3 * BEAT, Framing::Screen);
        scene.opponents = 4;
        let staged = |watched: bool| {
            let mut sc = scene.clone();
            sc.battle = Some(SceneBattle {
                power: Some(0.55),
                watched,
                ..SceneBattle::default()
            });
            let rules = ddi_engine::rules::presets::ddi().key();
            let mut play = ScenePlay::new(&sc, "dance-single", PlayOptions::default(), &rules).expect("a play");
            let frame = play.step(1.0).frame;
            let size = [400, 300];
            let span = 4.0;
            let geo = FieldGeometry::new(400.0, 300.0, span, false);
            let battle = sc.battle.clone().unwrap();
            stage(&sc, &battle, &frame, ("dance-single", PlayOptions::default(), &rules), size, &geo, span, true, &mut Others::default())
        };
        let (play, watch) = (staged(false), staged(true));
        assert!(play.bar.is_some() && play.policy.is_some());
        assert!(watch.bar.is_none() && watch.policy.is_none());
        assert_eq!(play.minis.len(), 4);
        assert_eq!(watch.minis.len(), 4);
        let lane = |s: &Staged| s.minis[0].geometry.arrow;
        assert!(lane(&watch) > lane(&play), "{} {}", lane(&watch), lane(&play));
        assert_eq!(
            watch.shown.as_ref().and_then(|s| s.label.clone()),
            Some(String::from(ddi_l10n::msg::room::watch_hint()))
        );
        assert!(play.shown.as_ref().is_some_and(|s| s.label.is_none()));
    }

    /// Targeting's tiles (round PX-K), at their stills' moment: the
    /// player's attack launched a moment before, its line going to the
    /// opponent the policy chose, the policy's word the tile's. Spread:
    /// to the one opponent with none of the player's attacks still to
    /// come, the three others outlined by theirs, their lines over;
    /// Retaliate: back to whoever sent the attack on its way to the
    /// player (its line too); Top score: to the opponent whose score is
    /// the highest by far. Each to another opponent.
    #[test]
    fn targeting_s_tiles_send_the_attack_where_each_policy_does() {
        use ddi_ui::screens::options_model::{OptionsModel, World};
        use ddi_ui::state::settings::Settings;
        let model = OptionsModel::new(Settings::default(), World::default());
        let mut targets = Vec::new();
        for i in 0..3 {
            let (settings, sc) = ddi_ui::screens::options_battle::policy(&model, i);
            let rules = ddi_engine::rules::presets::ddi().key();
            let options = settings.play_options(None);
            let mut play = ScenePlay::new(&sc, "dance-single", options, &rules).expect("a play");
            let frame = play.step(sc.moment_seconds()).frame;
            let span = 4.0;
            let geo = FieldGeometry::new(400.0, 300.0, span, false);
            let battle = sc.battle.clone().expect("a stage");
            let staged = stage(
                &sc,
                &battle,
                &frame,
                ("dance-single", options, &rules),
                [400, 300],
                &geo,
                span,
                false,
                &mut Others::default(),
            );
            assert_eq!(staged.policy, ddi_session::battle::policy_of(i as u8), "{i}");
            let out: Vec<_> = staged.links.iter().filter(|l| l.outgoing).collect();
            let lined: Vec<_> = out.iter().filter(|l| l.line > 0.0).collect();
            assert_eq!(lined.len(), 1, "{i}: one line, the attack just sent");
            let to = lined[0].seat;
            targets.push(to);
            assert!(out.iter().all(|l| l.outline > 0.0), "{i}: the recipients outlined");
            let views: Vec<_> = staged.shown.as_ref().expect("fields").opponents.clone();
            match i {
                0 => {
                    let others: Vec<usize> = out.iter().filter(|l| l.line == 0.0).map(|l| l.seat).collect();
                    assert_eq!(others.len(), 3, "the three attacked before");
                    assert!(!others.contains(&to));
                }
                1 => {
                    let incoming: Vec<_> = staged.links.iter().filter(|l| !l.outgoing).collect();
                    assert!(incoming.iter().any(|l| l.seat == to && l.line > 0.0), "back to its sender");
                    assert!(staged.cue.is_some(), "its warning");
                }
                _ => {
                    let top = (0..views.len()).max_by(|&a, &b| views[a].score.total_cmp(&views[b].score));
                    assert_eq!(top, Some(to));
                    let mut scores: Vec<f64> = views.iter().map(|v| v.score).collect();
                    scores.sort_by(f64::total_cmp);
                    assert!(scores[3] - scores[2] > 0.2, "plainly the highest");
                }
            }
        }
        // Each policy's attack goes to someone else, so that no two tiles
        // look alike.
        targets.sort();
        targets.dedup();
        assert_eq!(targets.len(), 3, "{targets:?}");
    }

    /// A live tile's opponents played on one kept play draw, frame after
    /// frame (on and round the loop, and back), exactly what a play made
    /// afresh each frame drew (efficiency round S5B, finding 1), and it
    /// is made once rather than a frame.
    #[test]
    fn a_kept_opponents_play_stages_what_a_fresh_one_did() {
        use ddi_ui::state::settings::Settings;
        let (settings, sc) = ddi_ui::screens::options_battle::chat(Settings::default());
        let rules = ddi_engine::rules::presets::ddi().key();
        let options = settings.play_options(None);
        let mut play = ScenePlay::new(&sc, "dance-single", options, &rules).expect("a play");
        let battle = sc.battle.clone().expect("a stage");
        let span = 4.0;
        let geo = FieldGeometry::new(640.0, 360.0, span, false);
        let mut kept = Others::default();
        let staged = |play: &mut ScenePlay, t: f64, others: &mut Others| {
            let frame = play.step(t).frame;
            let st = stage(&sc, &battle, &frame, ("dance-single", options, &rules), [640, 360], &geo, span, false, others);
            format!("{:?}", st.minis)
        };
        let len = play.length();
        let times: Vec<f64> = (0..90).map(|k| (k as f64 / 30.0).rem_euclid(len)).chain([0.5, 0.1]).collect();
        let (mut fresh_made, before) = (0, plays_made());
        for &t in &times {
            let a = staged(&mut play, t, &mut kept);
            let made = plays_made();
            let b = staged(&mut play, t, &mut Others::default());
            fresh_made += plays_made() - made;
            assert_eq!(a, b, "at {t}");
        }
        let kept_made = plays_made() - before - fresh_made;
        println!("opponents' plays made over {} frames: {fresh_made} afresh, {kept_made} kept", times.len());
        assert_eq!(kept_made, 1);
        assert_eq!(fresh_made, times.len() as u64);
    }

    /// Round DP, item 14: Dancing hand in Battle's picture, both sides,
    /// staged as a stage is: its four opponents' fields placed as a
    /// stage's, each on the calmer play at a moment of its own (no two
    /// alike), named and with their gauges; no bar, no line, no warning.
    #[test]
    fn the_hand_in_battle_picture_stages_its_opponents() {
        use ddi_ui::screens::options_model::{OptionsModel, World};
        use ddi_ui::state::settings::Settings;
        let model = OptionsModel::new(Settings::default(), World::default());
        for i in 0..2 {
            let id = "dancing_hand_multiplayer";
            let given = model.preview_settings_with(id, i);
            let (settings, sc) = ddi_ui::screens::options_scenes::scene_of(id, given).expect("a scene");
            let battle = sc.battle.clone().expect("a stage");
            let rules = settings.demo_rules("dance-single");
            let options = settings.play_options(None);
            let mut play = ScenePlay::new(&sc, "dance-single", options, &rules).expect("a play");
            let frame = play.step(sc.moment_seconds()).frame;
            let span = 4.0;
            let geo = FieldGeometry::placed(400.0, 225.0, span, false, Default::default());
            let given = ("dance-single", options, &rules);
            let st = stage(&sc, &battle, &frame, given, [400, 225], &geo, span, false, &mut Others::default());
            assert_eq!(st.minis.len(), 4, "{i}");
            let quiet = st.bar.is_none() && st.links.is_empty() && st.cue.is_none() && st.policy.is_none();
            assert!(quiet, "{i}");
            let shown = &st.shown.as_ref().expect("fields").opponents;
            let names: Vec<String> = shown.iter().map(|v| v.name.to_string()).collect();
            assert_eq!(names.len(), 4);
            assert!(names.iter().all(|n| !n.is_empty() && n != "CPU"), "{names:?}");
            let notes: Vec<String> = st.minis.iter().map(|m| format!("{:?}", m.frame.notes)).collect();
            for (a, k) in notes.iter().enumerate() {
                assert!(!notes[a + 1..].contains(k), "{i}: two fields alike");
            }
        }
    }

    /// Settings' Battle pictures with attack lines, by name: Targeting's
    /// three tiles, Attacks at once's dial at 2, 3 and five attacks, and
    /// Attacks' On side.
    fn attack_pictures() -> Vec<(String, ddi_ui::state::settings::Settings, Scene)> {
        use ddi_ui::screens::chooser::Picture;
        use ddi_ui::screens::options_battle as b;
        use ddi_ui::screens::options_model::{OptionsModel, World};
        use ddi_ui::state::settings::Settings;
        let model = OptionsModel::new(Settings::default(), World::default());
        let mut out = Vec::new();
        for i in 0..3 {
            let (s, sc) = b::policy(&model, i);
            out.push((format!("policy {i}"), s, sc));
        }
        for n in [Some(2), Some(3), None] {
            if let Picture::Still(p) = b::at_once(Settings::default(), n) {
                let sc = p.subject.scene().cloned().expect("a scene");
                out.push((format!("at once {n:?}"), p.settings, sc));
            }
        }
        let (s, sc) = b::attacks(&model, "host.attacks", true);
        out.push(("attacks".into(), s, sc));
        out
    }

    /// A frame's lines showing, by attack (its number, outgoing): their
    /// paths.
    type Lines = Vec<((u32, bool), Vec<[f32; 2]>)>;

    /// A live tile's frames of `sc` in `settings`, a 60th of a second
    /// apart over two loops and a half from its still's moment, staged on
    /// one kept [`Others`] as a live tile stages them at `size`: each
    /// frame's song second and its lines' paths by attack.
    fn live_routes(sc: &Scene, settings: &ddi_ui::state::settings::Settings, size: [u32; 2]) -> Vec<(f64, Lines)> {
        let rules = settings.demo_rules("dance-single");
        let options = settings.play_options(None);
        let mut play = ScenePlay::new(sc, "dance-single", options, &rules).expect("a play");
        let battle = sc.battle.clone().expect("a stage");
        let span = 4.0;
        let geo = FieldGeometry::placed(size[0] as f32, size[1] as f32, span, false, Default::default());
        let mut kept = Others::default();
        let frames = (sc.seconds() * 2.5 * 60.0) as usize;
        (0..frames)
            .map(|k| {
                let frame = play.step(sc.looped(k as f64 / 60.0)).frame;
                let given = ("dance-single", options, &rules);
                let st = stage(sc, &battle, &frame, given, size, &geo, span, false, &mut kept);
                let lines = st
                    .links
                    .iter()
                    .filter(|l| !l.path.is_empty())
                    .map(|l| ((l.attack, l.outgoing), l.path.clone()))
                    .collect();
                (frame.song_time, lines)
            })
            .collect()
    }

    /// Round DP, item 11: a live Battle tile keeps each attack line's
    /// route while the line shows, as a play does (`SPACING_V2`,
    /// [`Routes`]): over its frames round the loop and on, no line showing
    /// in two frames running changes its path (another coming or going
    /// moves none), at a card's and a tile's size; laid afresh as the loop
    /// starts over.
    #[test]
    fn a_live_battle_tile_keeps_its_lines_routes() {
        let (mut changes, mut placed) = (0, 0);
        for (name, settings, sc) in attack_pictures() {
            for size in [[400, 300], [800, 600], [640, 360]] {
                let mut last: std::collections::HashMap<(u32, bool), Vec<[f32; 2]>> = Default::default();
                let mut song = f64::NEG_INFINITY;
                let mut here = 0;
                for (t, lines) in live_routes(&sc, &settings, size) {
                    if t < song {
                        last.clear();
                    }
                    song = t;
                    let mut now = std::collections::HashMap::new();
                    for (key, path) in lines {
                        match last.get(&key) {
                            Some(before) if *before != path => {
                                println!("{name} at {size:?}: line {key:?} moved at song {t:.3}");
                                here += 1;
                            }
                            Some(_) => {}
                            None => placed += 1,
                        }
                        now.insert(key, path);
                    }
                    last = now;
                }
                if here > 0 {
                    println!("{name} at {size:?}: {here} changes of a showing line's route");
                }
                changes += here;
            }
        }
        println!("lines placed: {placed}, routes changed while showing: {changes}");
        assert!(placed > 20, "{placed}");
        assert_eq!(changes, 0);
    }

    /// Round DP, item 12: where the chart line and the waiting line are
    /// both due and no second row fits under the gauge, a picture keeps
    /// the chart line through its step's bright moment, as a play does
    /// (`battle_cue::chart_bright`), and shows the waiting line in its
    /// place once it is at rest.
    #[test]
    fn a_pictures_chart_line_keeps_its_bright_moment() {
        use ddi_render::draw2d::Command;
        let span = 4.0;
        // A screen where no second row fits under the gauge (no picture
        // has one: `which_pictures_meet_both_lines_in_one_row`; a phone's
        // play does).
        let (geo, ratio) = [(390.0, 844.0), (844.0, 390.0)]
            .map(|(w, h)| (FieldGeometry::new(w, h, span, false), 1.0))
            .into_iter()
            .find(|(geo, ratio)| !battle_cue::waiting_below_fits(geo, span, *ratio))
            .expect("a screen with one row under the gauge");
        let texts = |k: f32| {
            let staged = Staged {
                minis: Vec::new(),
                bar: None,
                links: Vec::new(),
                fields: None,
                shown: None,
                cue: None,
                own_out: None,
                chart: Some(("BEGINNER 1".into(), Some((false, k)))),
                waiting: Some("Failed, playing on".into()),
                policy: None,
                geo,
                span,
                ratio,
            };
            let mut list = DrawList::new();
            draw(&mut list, &staged, &mut ddi_actor::text::FixedMeasure);
            list.commands
                .iter()
                .filter_map(|c| match c {
                    Command::Text(t) => Some(t.text.to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(texts(0.6), ["BEGINNER 1"], "bright: the chart line");
        assert_eq!(texts(0.0), ["Failed, playing on"], "at rest: the waiting line");
    }

    /// Every Battle picture Settings draws, by name, with its settings.
    fn battle_pictures() -> Vec<(String, ddi_ui::state::settings::Settings, Scene)> {
        use ddi_ui::screens::chooser::Picture;
        use ddi_ui::screens::options_battle as b;
        use ddi_ui::screens::options_model::{OptionsModel, World};
        use ddi_ui::state::hosting::HostDefaults;
        use ddi_ui::state::settings::{OpponentFields, Settings};
        let still = |p: Picture| match p {
            Picture::Still(p) => Some((p.settings.clone(), p.subject.scene().cloned()?)),
            _ => None,
        };
        let mut out = attack_pictures();
        let model = OptionsModel::new(Settings::default(), World::default());
        for fields in [OpponentFields::default(), OpponentFields::UpToEight] {
            let s = Settings { opponent_fields: fields, ..Settings::default() };
            if let Some((s, sc)) = still(b::opponent_fields(s)) {
                out.push((format!("opponent fields {fields:?}"), s, sc));
            }
        }
        let (s, sc) = b::attacks(&model, "host.attacks", false);
        out.push(("attacks off".into(), s, sc));
        for watch in [false, true] {
            let (s, sc) = b::intent(&model, "host.intent", watch);
            out.push((format!("intent {watch}"), s, sc));
        }
        for count in [2, 4, 6, 8] {
            if let Some((s, sc)) = still(b::shocks(Settings::default(), count)) {
                out.push((format!("shocks {count}"), s, sc));
            }
        }
        if let Some((s, sc)) = still(b::at_once(Settings::default(), Some(1))) {
            out.push(("at once Some(1)".into(), s, sc));
        }
        for charts in ddi_room::Charts::ALL {
            let settings = Settings {
                hosting: Some(HostDefaults { charts, ..HostDefaults::default() }),
                ..Settings::default()
            };
            let model = OptionsModel::new(settings, World::default());
            for i in 0..2 {
                let (s, sc) = b::life_out(&model, "host.easiest", i);
                out.push((format!("life out {charts:?} {i}"), s, sc));
            }
        }
        for level in [ddi_chat::Level::Emotes, ddi_chat::Level::Messages] {
            let (s, sc) = b::chat(Settings { twitch_chat: level, ..Settings::default() });
            out.push((format!("chat {level:?}"), s, sc));
        }
        out
    }

    /// The maintainer's feedback of 2026-12-20: a stage's play says no
    /// ladder ("1 of 11 · 11 still in") and draws no strip of everyone's
    /// life, beside a field of its own or in a watcher's grid, so neither
    /// does a Battle picture: at a card's, a window's and a phone's
    /// shape, every picture's words are its fields' and its lines'.
    #[test]
    fn no_battle_picture_says_a_ladder() {
        use ddi_render::draw2d::Command;
        let mut large = 0;
        for (name, settings, sc) in battle_pictures() {
            let Some(battle) = sc.battle.clone() else {
                continue;
            };
            let rules = settings.demo_rules("dance-single");
            let options = settings.play_options(None);
            let mut play = ScenePlay::new(&sc, "dance-single", options, &rules).expect("a play");
            let frame = play.step(sc.moment_seconds()).frame;
            for size in [[640u32, 360u32], [1280, 720], [390, 844]] {
                let span = 4.0;
                let geo = FieldGeometry::placed(size[0] as f32, size[1] as f32, span, false, Default::default());
                let given = ("dance-single", options, &rules);
                let st = stage(&sc, &battle, &frame, given, size, &geo, span, true, &mut Others::default());
                large += usize::from(st.shown.as_ref().is_some_and(|s| s.opponents.len() > opponents::ROOM_OPPONENTS));
                let mut list = DrawList::new();
                draw(&mut list, &st, &mut ddi_actor::text::FixedMeasure);
                for c in &list.commands {
                    if let Command::Text(t) = c {
                        assert!(!t.text.contains("still in"), "{name} at {size:?}: “{}”", t.text);
                    }
                }
            }
        }
        // Large fields among them, where the ladder was.
        assert!(large > 0);
    }

    /// Round DP, item 12's walk: the Battle pictures, still and live, at
    /// the shapes the cards and choosers draw them (4:3 and 16:9, from a
    /// small card's to a large window's), where both the chart line and
    /// the waiting line are due and no second row fits under the gauge
    /// (the only case the chart line's bright moment decides).
    #[test]
    fn which_pictures_meet_both_lines_in_one_row() {
        let mut met = std::collections::BTreeMap::<String, (usize, usize, Vec<u32>)>::new();
        for (name, settings, sc) in battle_pictures() {
            let Some(battle) = sc.battle.clone() else {
                continue;
            };
            let rules = settings.demo_rules("dance-single");
            let options = settings.play_options(None);
            let mut play = ScenePlay::new(&sc, "dance-single", options, &rules).expect("a play");
            let frames: Vec<Frame> = (0..(sc.seconds() * 60.0) as usize)
                .map(|k| play.step(k as f64 / 60.0).frame)
                .collect();
            for h in (90..=1440).step_by(30) {
                for aspect in [4.0 / 3.0, 16.0 / 9.0] {
                    let size = [(h as f32 * aspect).round() as u32, h];
                    let span = 4.0;
                    let geo = FieldGeometry::placed(size[0] as f32, h as f32, span, false, Default::default());
                    let ratio = h as f32 / SCREEN_TALL;
                    if battle_cue::waiting_below_fits(&geo, span, ratio) {
                        continue;
                    }
                    for frame in &frames {
                        let given = ("dance-single", options, &rules);
                        let st = stage(&sc, &battle, frame, given, size, &geo, span, false, &mut Others::default());
                        if st.chart.is_some() && st.waiting.is_some() {
                            let e = met.entry(name.clone()).or_default();
                            e.0 += 1;
                            e.1 += usize::from(battle_cue::chart_bright(st.chart.as_ref()));
                            if !e.2.contains(&h) {
                                e.2.push(h);
                            }
                        }
                    }
                }
            }
        }
        for (name, (frames, bright, heights)) in &met {
            println!("{name}: {frames} frames, {bright} of them bright, heights {heights:?}");
        }
        println!("pictures meeting both lines in one row: {}", met.len());
        // None, at any of these sizes: a picture's lines never share a
        // row (the bright moment decides nothing there yet).
        assert!(met.is_empty());
    }
}
