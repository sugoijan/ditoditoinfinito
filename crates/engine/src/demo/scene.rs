//! A small scene of a play, staged for a picture in Settings (round PX-A,
//! `docs/plans/ui-levels.md`, section 26): a few notes and the presses
//! that judge them (some late, one stray, a mine stepped on, a note left
//! to pass), played by the engine's own [`Player`] under the rules and
//! options a choice gives, looped, so that the field preview draws what a
//! play of them would show (`ddi_render::field_preview`). What came before
//! the loop is judged at once ([`Player::start_staged`], the announcer
//! studio's way), so a scene may begin with the life low or a combo on.
//!
//! Presentation only: nothing judged in a scene is kept, counted, logged or
//! heard. Where a scene's sounds fall is said ([`ScenePlay::sounds`]), for
//! a chooser that plays them in step with its picture.

use ddi_chart::{Chart, Difficulty, Note, NoteKind, Song, Tick, TimingMap};
use ddi_platform::{ClockSample, HostTime};

use super::DemoFrame;
use crate::autoplay;
use crate::frame::SkinEvent;
use crate::judge::JudgeEventKind;
use crate::player::{PlayOptions, Player};
use crate::rules::{RulesetKey, ScoreView};

/// Ticks a beat.
pub const BEAT: i64 = ddi_chart::TICKS_PER_BEAT;

/// A scene: its notes, the presses that judge them, what of it the
/// picture shows and when.
#[derive(Clone, PartialEq)]
pub struct Scene {
    /// A built-in layout's id it is played on (Onigiri's lane, a double
    /// layout); `None`: the player's style's.
    pub layout: Option<String>,
    pub bpm: f64,
    pub notes: Vec<SceneNote>,
    /// The presses, in the chart's lanes (each turned as the play turns
    /// its notes).
    pub presses: Vec<ScenePress>,
    /// The tick the play is staged from: what comes before it judged at
    /// once, the loop starting there.
    pub from: i64,
    /// Ticks a loop lasts from [`Scene::from`].
    pub length: i64,
    /// The tick a still shows (from the chart's start).
    pub moment: i64,
    /// Scene seconds a second of a live picture plays (below 1: slow).
    pub rate: f64,
    /// Frames a second the play is drawn at (a note's closest frame for
    /// receptor snap).
    pub fps: f64,
    pub framing: Framing,
    /// The best play's presses, where the picture shows the ghost's lead
    /// over it under the score.
    pub ghost: Option<Vec<ScenePress>>,
    /// A line of lyrics over the play (its text, a message), from the
    /// loop's start to its end.
    pub lyric: Option<String>,
    /// The dancing hand playing the scene's notes beside the field, and
    /// where (round PX-C): drawn by the shell from the hand's own
    /// preparation of these notes (`ddi_shell::hand_scene`), never by the
    /// engine; [`Framing::Screen`] alone.
    pub hand: Option<SceneHand>,
    /// Opponents' small fields at the field's sides, as a Battle stage
    /// shows them ([`Framing::Screen`] alone), drawn with [`Scene::battle`]
    /// alone: its opponents' calmer play, names and gauges (round DP; none
    /// without a stage).
    pub opponents: u8,
    /// What the backdrop of a [`Framing::Screen`] scene shows (round
    /// PX-C): drawn by the shell, never by the engine.
    pub backdrop: SceneBackdrop,
    /// The touch controls over the screen as the settings choose them,
    /// each lit while the play holds its lane (round PX-G): placed and
    /// drawn by the shell as a play's are (`ddi_shell::touch_controls`),
    /// never by the engine; [`Framing::Screen`] alone.
    pub touch: bool,
    /// A Battle stage round the play (round PX-H): its shocks put into the
    /// play ([`Player::add_hazards`]), the rest drawn by the shell as a
    /// stage draws it (`ddi_shell::battle_scene`); [`Framing::Screen`]
    /// alone.
    pub battle: Option<SceneBattle>,
    /// A room's Twitch chat behind the play (round PX-H): the shell plays
    /// the picture's own scripted chat into it, shown as the scene's
    /// settings show a chat. Presentation only.
    pub chat: bool,
    /// The part of a [`Framing::Screen`] scene's screen its picture shows
    /// (round PX-I: the debug overlay's corner, its text read at a tile's
    /// size), as shares of it, left, top, right and bottom: the whole
    /// screen drawn as large as that makes it, then cut. A still alone,
    /// never live. `None`: the whole screen.
    pub part: Option<[f32; 4]>,
    /// Whether the HUD shows the play's score (round PN's follow-up:
    /// Fail's pictures leave it out, saying nothing of the rule); the
    /// frame's score left empty where it does not. Presentation only.
    pub score: bool,
}

impl std::fmt::Debug for Scene {
    /// As derived, `score` only where it is off: the debug text of every
    /// scene showing it (which records keep) unchanged.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("Scene");
        d.field("layout", &self.layout)
            .field("bpm", &self.bpm)
            .field("notes", &self.notes)
            .field("presses", &self.presses)
            .field("from", &self.from)
            .field("length", &self.length)
            .field("moment", &self.moment)
            .field("rate", &self.rate)
            .field("fps", &self.fps)
            .field("framing", &self.framing)
            .field("ghost", &self.ghost)
            .field("lyric", &self.lyric)
            .field("hand", &self.hand)
            .field("opponents", &self.opponents)
            .field("backdrop", &self.backdrop)
            .field("touch", &self.touch)
            .field("battle", &self.battle)
            .field("chat", &self.chat)
            .field("part", &self.part);
        if !self.score {
            d.field("score", &self.score);
        }
        d.finish()
    }
}

/// A Battle stage round a scene's play ([`Scene::battle`]), described
/// rather than run: no room, no ledger, nothing judged but the scene's own
/// play. Presentation only.
#[derive(Clone, Default, PartialEq)]
pub struct SceneBattle {
    /// The opponents' fields ([`Scene::opponents`] of them) shown eight at
    /// most, with the ladder's strip of everyone's life (Settings' "Up to
    /// eight"), else every one that fits.
    pub up_to_eight: bool,
    /// The calmer play the opponents' fields show, each at a moment of its
    /// own, at the scene's tempo (empty: the scene's own play).
    pub others: Vec<SceneNote>,
    /// The player's attack power, a share of the bar; `None`: a stage
    /// without attacks (no bar, no warning, no line).
    pub power: Option<f32>,
    /// Attacks against the player, in order.
    pub attacks: Vec<SceneAttack>,
    /// What happens once the player's life runs out.
    pub life_out: Option<SceneLifeOut>,
    /// The chart line under the gauge (Charts: Adaptive): the chart played
    /// before tick `.2`, then the one after it, a step down (song select's
    /// names, data).
    pub chart: Option<(String, String, i64)>,
    /// An easier chart, the play's ladder's one rung below it (Charts:
    /// Adaptive): its life run out there, the play steps down to it as a
    /// stage's does ([`Player::add_rung`]: the old chart's notes taken
    /// away, the breather, half the life back, its notes from the
    /// boundary on; [`ScenePlay::steps`]). Empty: no ladder.
    pub easier: Vec<SceneNote>,
    /// Watched rather than played (round PX-I, Play or watch's Watch):
    /// the stage as a spectator's device draws it, every competitor's
    /// field in the grid over the whole screen and none of the player's
    /// own (no HUD, no bar), the status line its hint; the scene's own
    /// play is played and not drawn.
    pub watched: bool,
    /// The player's own attacks and the policy that sends them (round
    /// PX-K, Targeting's pictures); `None`: none sent, the policy as a
    /// stage starts.
    pub sending: Option<SceneSending>,
}

impl std::fmt::Debug for SceneBattle {
    /// As derived, `sending` only where there is one: the debug text of
    /// every stage without it (which records keep) unchanged.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("SceneBattle");
        d.field("up_to_eight", &self.up_to_eight)
            .field("others", &self.others)
            .field("power", &self.power)
            .field("attacks", &self.attacks)
            .field("life_out", &self.life_out)
            .field("chart", &self.chart)
            .field("easier", &self.easier)
            .field("watched", &self.watched);
        if let Some(sending) = &self.sending {
            d.field("sending", sending);
        }
        d.finish()
    }
}

/// The player's own attacks in a scene ([`SceneBattle::sending`]): the
/// attack policy the stage shows under the gauge (a `ddi_session`
/// policy's code: 0 Spread, 1 Retaliate, 2 Top score), the attacks sent
/// in order, and the opponents' scores where the scene names them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneSending {
    pub policy: u8,
    pub sent: Vec<SceneSent>,
    /// The opponents' scores by seat, each a share of the most a chart
    /// gives (empty: the stage's own).
    pub scores: Vec<f64>,
}

/// An attack the player sent ([`SceneSending::sent`]): to `to`, launched
/// at tick `at` (its line from then), over at tick `clear` (the
/// recipient outlined until then).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneSent {
    pub to: SceneTo,
    pub at: i64,
    pub clear: i64,
}

/// Whom a sent attack goes to ([`SceneSent::to`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneTo {
    /// The opponent in seat `.0`.
    Seat(u8),
    /// Whoever sent the attack against the player numbered `.0` in
    /// [`SceneBattle::attacks`] (an answer to it).
    SenderOf(usize),
}

/// An attack against the player in a scene ([`SceneBattle::attacks`]):
/// from the opponent `from` (among those whose fields stand at the right),
/// its warning shown from tick `seen`, its shocks at their ticks in chart
/// lanes.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneAttack {
    pub from: u8,
    pub seen: i64,
    pub shocks: Vec<(i64, u8)>,
}

/// What a scene's stage does once the player's life runs out
/// ([`SceneBattle::life_out`]), as a match's "When life runs out" says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneLifeOut {
    /// Failed and playing on to the song's end.
    PlayOn,
    /// Out of the stage: the field dimmed, saying so.
    Out,
}

impl SceneBattle {
    /// Every shock of its attacks, in order.
    pub fn shocks(&self) -> Vec<(i64, u8)> {
        let mut out: Vec<(i64, u8)> = self.attacks.iter().flat_map(|a| a.shocks.iter().copied()).collect();
        out.sort();
        out
    }
}

/// A whole screen's backdrop ([`Scene::backdrop`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SceneBackdrop {
    /// The dusk sky the field preview draws (round SK), no picture of
    /// a song's.
    #[default]
    Sky,
    /// A bundled song's own background picture.
    Song,
    /// The generated background drawn over that picture, at a moment of
    /// the song's music.
    Generated,
    /// A movie playing.
    Movie,
}

/// Where a scene's dancing hand goes ([`Scene::hand`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneHand {
    /// In the frame the player's settings give it, as a solo play.
    Frame,
    /// Behind the field, past its receptors, as a Battle stage shows it.
    BehindField,
}

/// A note of a scene: its tick, its lane, what it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneNote {
    pub tick: i64,
    pub lane: u8,
    pub kind: SceneKind,
}

impl SceneNote {
    /// A tap at `tick` in lane `lane`.
    pub fn tap(tick: i64, lane: u8) -> SceneNote {
        SceneNote {
            tick,
            lane,
            kind: SceneKind::Tap,
        }
    }

    /// A mine at `tick` in lane `lane`.
    pub fn mine(tick: i64, lane: u8) -> SceneNote {
        SceneNote {
            tick,
            lane,
            kind: SceneKind::Mine,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneKind {
    Tap,
    /// A hold this many ticks long.
    Hold(i64),
    Mine,
}

/// A press: at the time of `tick`, `late` seconds after it (early:
/// negative), in chart lane `lane`, let go `hold` ticks later (a tap's
/// quick release where it is 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScenePress {
    pub tick: i64,
    pub lane: u8,
    pub late: f64,
    pub hold: i64,
}

impl ScenePress {
    /// A tap on time.
    pub fn at(tick: i64, lane: u8) -> ScenePress {
        ScenePress {
            tick,
            lane,
            late: 0.0,
            hold: 0,
        }
    }

    /// This press `late` seconds late.
    pub fn late(self, late: f64) -> ScenePress {
        ScenePress { late, ..self }
    }

    /// This press held `ticks`.
    pub fn held(self, ticks: i64) -> ScenePress {
        ScenePress { hold: ticks, ..self }
    }
}

/// What of the play a scene's picture shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Framing {
    /// The field: a lane `lane` of the picture's width, the field's middle
    /// `at` of its width from its left (0.5: centered), the receptors
    /// `receptors` of its height from the top (from the bottom under
    /// Reverse); with `hud`, the play's HUD placed around it as a play
    /// places it (the gauge over it, the judgment and the combo in the
    /// picture's middle, the score at its right).
    Field {
        lane: f32,
        at: f32,
        receptors: f32,
        hud: bool,
    },
    /// The whole play screen in the picture's shape, the field where the
    /// player's Field position puts it, over its backdrop (the dusk sky
    /// unless [`Scene::backdrop`] says otherwise).
    Screen,
    /// `frames` frames of the play side by side, one drawn frame apart,
    /// the middle one the closest to the moment's note, each framed as
    /// [`Framing::Field`] frames the field (no HUD) in its own share;
    /// with a `pane` (a share of the width, at the left), the frames are
    /// stills that never move and the pane the one live part: the play a
    /// drawn frame at a time round the note's arrival (still, the closest
    /// frame).
    Strip {
        frames: u8,
        lane: f32,
        at: f32,
        receptors: f32,
        pane: f32,
    },
}

impl Framing {
    /// Whether the play's HUD shows.
    pub fn hud(self) -> bool {
        match self {
            Framing::Field { hud, .. } => hud,
            Framing::Screen => true,
            Framing::Strip { .. } => false,
        }
    }
}

/// A sound a scene makes and when ([`ScenePlay::sounds`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneSound {
    /// The assist clap on a row of notes.
    Clap,
    /// A mine (or a shock) stepped on.
    Mine,
}

impl Scene {
    /// A scene of `notes` at `bpm` played by `presses`, a loop of `length`
    /// ticks from the chart's start, still at `moment`, the field framed as
    /// `framing` says; at one second a second, 60 frames a second.
    pub fn new(
        bpm: f64,
        notes: Vec<SceneNote>,
        presses: Vec<ScenePress>,
        length: i64,
        moment: i64,
        framing: Framing,
    ) -> Scene {
        Scene {
            layout: None,
            bpm,
            notes,
            presses,
            from: 0,
            length,
            moment,
            rate: 1.0,
            fps: 60.0,
            framing,
            ghost: None,
            lyric: None,
            hand: None,
            opponents: 0,
            backdrop: SceneBackdrop::Sky,
            touch: false,
            battle: None,
            chat: false,
            part: None,
            score: true,
        }
    }

    /// Seconds a loop lasts.
    pub fn seconds(&self) -> f64 {
        self.length.max(1) as f64 / BEAT as f64 * 60.0 / self.bpm
    }

    /// The still's moment in seconds into the loop.
    pub fn moment_seconds(&self) -> f64 {
        ((self.moment - self.from) as f64 / BEAT as f64 * 60.0 / self.bpm).clamp(0.0, self.seconds())
    }

    /// Where a live picture is `clock` seconds after it began: its scene
    /// seconds from the still's moment on, round the loop.
    pub fn looped(&self, clock: f64) -> f64 {
        (self.moment_seconds() + clock.max(0.0) * self.rate).rem_euclid(self.seconds())
    }

    /// Every press, every note on time but `misses` (each a tick and a
    /// chart lane: left to pass), long notes held to their ends.
    pub fn hit_all(notes: &[SceneNote], misses: &[(i64, u8)]) -> Vec<ScenePress> {
        notes
            .iter()
            .filter(|n| !misses.contains(&(n.tick, n.lane)))
            .filter_map(|n| match n.kind {
                SceneKind::Tap => Some(ScenePress::at(n.tick, n.lane)),
                SceneKind::Hold(len) => Some(ScenePress::at(n.tick, n.lane).held(len)),
                SceneKind::Mine => None,
            })
            .collect()
    }

    /// An attack of `shocks` shocks as the engine's own placement puts it
    /// into this scene's chart on `layout` under `rules`
    /// ([`crate::battle::schedule_of`], seed `seed`): the first section
    /// starting at beat `beat` or later with room for it, its shocks
    /// `(tick, chart lane)` in order; none where none has room (round
    /// PX-H).
    pub fn placed(&self, layout: &str, rules: &RulesetKey, shocks: usize, beat: u32, seed: u64) -> Vec<(i64, u8)> {
        let song = self.song(layout);
        let judge = rules.build(&song.charts[0]).judge;
        crate::battle::schedule_of(&song, 0, &judge, seed, shocks)
            .into_iter()
            .flatten()
            .find(|s| s.start_beat >= beat)
            .map(|s| s.cells.iter().map(|c| (c.tick.0, c.lane)).collect())
            .unwrap_or_default()
    }

    /// The song the scene plays on layout `layout`: its notes at its
    /// tempo.
    fn song(&self, layout: &str) -> Song {
        let mut song = Song::generated(
            "Settings scene",
            TimingMap::constant(self.bpm, 0.0),
            Chart {
                name: "scene".into(),
                ..Chart::plain(layout, Difficulty::Beginner, 1, chart_notes(&self.notes))
            },
            "generated",
        );
        // A stage's easier chart (round PX-H), the ladder's rung below.
        if let Some(b) = self.battle.as_ref().filter(|b| !b.easier.is_empty()) {
            song.charts.push(Chart {
                name: "easier".into(),
                ..Chart::plain(layout, Difficulty::Beginner, 1, chart_notes(&b.easier))
            });
        }
        song
    }
}

/// A scene's notes as a chart's, in order.
fn chart_notes(notes: &[SceneNote]) -> Vec<Note> {
    let mut notes: Vec<Note> = notes
        .iter()
        .map(|n| {
            let kind = match n.kind {
                SceneKind::Tap => NoteKind::Tap,
                SceneKind::Hold(len) => NoteKind::HoldHead {
                    end: Tick(n.tick + len),
                },
                SceneKind::Mine => NoteKind::Mine,
            };
            Note::new(Tick(n.tick), n.lane, kind)
        })
        .collect();
    notes.sort_by_key(|n| (n.tick, n.lane));
    notes
}

/// Lane edges `(song seconds, lane, pressed)`, in order.
type Script = Vec<(f64, u8, bool)>;

/// A scene being played ([`ScenePlay::step`]).
pub struct ScenePlay {
    scene: Scene,
    song: Song,
    options: PlayOptions,
    rules: RulesetKey,
    player: Player,
    /// `(song seconds, lane, pressed)`, in order.
    script: Vec<(f64, u8, bool)>,
    next: usize,
    /// The best play's ([`Scene::ghost`]).
    ghost: Option<(Player, Script, usize)>,
    /// Song seconds the loop starts at.
    from: f64,
    /// Seconds into the loop at the last step; its events numbered on.
    at: f64,
    seq: u64,
    seq_base: u64,
    autoplay: bool,
}

impl ScenePlay {
    /// `scene` on layout `layout` (a built-in layout's id), played with
    /// `options` and judged by the ruleset `rules` builds (its own fail
    /// policy kept: a scene may fail); `None` for a layout that is not
    /// built in.
    pub fn new(
        scene: &Scene,
        layout: &str,
        options: PlayOptions,
        rules: &RulesetKey,
    ) -> Option<ScenePlay> {
        ddi_chart::Layout::builtin(layout)?;
        let song = scene.song(layout);
        let from = song.timing.seconds_at(Tick(scene.from));
        let (player, script) = start(scene, &song, options, rules, &scene.presses, from);
        let ghost = scene
            .ghost
            .as_ref()
            .map(|p| {
                let (g, s) = start(scene, &song, options, rules, p, from);
                (g, s, 0)
            });
        Some(ScenePlay {
            scene: scene.clone(),
            song,
            options,
            rules: rules.clone(),
            player,
            script,
            next: 0,
            ghost,
            from,
            at: 0.0,
            seq: 0,
            seq_base: 0,
            autoplay: false,
        })
    }

    /// The scene played.
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// The steps its play has made so far, as a stage's play keeps them
    /// ([`Player::steps`]: when its life ran out, the boundary its next
    /// chart's notes start at), song seconds.
    pub fn steps(&self) -> &[crate::ladder::Step] {
        self.player.steps()
    }

    /// Its hit effects shown as autoplay's.
    pub fn set_autoplay(&mut self, autoplay: bool) {
        self.autoplay = autoplay;
        self.player.set_autoplay(autoplay);
    }

    /// The ruleset it is judged by.
    pub fn ruleset(&self) -> &crate::rules::Ruleset {
        self.player.ruleset()
    }

    /// Seconds a loop lasts.
    pub fn length(&self) -> f64 {
        self.scene.seconds()
    }

    /// The play at `t` seconds into the loop, with the events since the
    /// last step (numbered on across loops); a step back starts the loop
    /// again, its play judged anew.
    pub fn step(&mut self, t: f64) -> DemoFrame {
        let t = t.clamp(0.0, self.length());
        if t < self.at {
            self.rewind();
        }
        // A jump (a still played in from its start) brings no backlog of
        // events (`super::MAX_STEP`).
        let silent = t - self.at > super::MAX_STEP;
        self.at = t;
        let now = self.from + t;
        while let Some(&(at, lane, pressed)) = self.script.get(self.next) {
            if at > now {
                break;
            }
            self.player.update_at(at);
            self.player.input_at(lane, pressed, at);
            self.next += 1;
        }
        self.player.update_at(now);
        if let Some((g, script, next)) = &mut self.ghost {
            while let Some(&(at, lane, pressed)) = script.get(*next) {
                if at > now {
                    break;
                }
                g.update_at(at);
                g.input_at(lane, pressed, at);
                *next += 1;
            }
            g.update_at(now);
        }
        let base = self.seq_base;
        let events: Vec<SkinEvent> = self
            .player
            .skin_events_since(self.seq)
            .map(|e| SkinEvent {
                seq: e.seq + base,
                ..*e
            })
            .collect();
        if let Some(last) = events.last() {
            self.seq = last.seq - base + 1;
        }
        let mut frame = self.player.frame(HostTime(t));
        // Watched (round PX-I): a spectator's frame, nothing judged shown.
        let watched = self.scene.battle.as_ref().is_some_and(|b| b.watched);
        if watched {
            frame.watched(true);
        }
        if !self.scene.score {
            frame.score = ScoreView::default();
        }
        DemoFrame {
            frame,
            events: if silent || watched { Vec::new() } else { events },
        }
    }

    /// How far the play is ahead of the best's ([`Scene::ghost`]) now:
    /// under DDI in points of its score and in hundredths of a percent,
    /// else in the score's own value; `None` without a ghost.
    pub fn ghost_lead(&self) -> Option<GhostLead> {
        let (g, ..) = self.ghost.as_ref()?;
        let (a, b) = (self.player.ruleset().score.view(), g.ruleset().score.view());
        Some(match (&a.ddi, &b.ddi) {
            (Some(a), Some(b)) => GhostLead::Ddi {
                points: a.score - b.score,
                hundredths: a.percent - b.percent,
            },
            _ => GhostLead::Value(value(&a) - value(&b)),
        })
    }

    /// The scene's sounds and when each falls, seconds into the loop: the
    /// assist clap on every row of notes judged by a press (as a play
    /// schedules it, `ddi_session::sounds::clap_rows`), the mine sound where
    /// a mine or a shock is stepped on (as the judge says, played through).
    pub fn sounds(&self) -> Vec<(f64, SceneSound)> {
        let mut out: Vec<(f64, SceneSound)> = Vec::new();
        let mut rows: Vec<f64> = self
            .player
            .judge()
            .notes()
            .iter()
            .filter(|n| n.note.kind.is_press_judged())
            .map(|n| n.seconds - self.from)
            .filter(|t| (0.0..self.length()).contains(t))
            .collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup();
        out.extend(rows.into_iter().map(|t| (t, SceneSound::Clap)));
        let (mut p, script) = start(
            &self.scene,
            &self.song,
            self.options,
            &self.rules,
            &self.scene.presses,
            self.from,
        );
        let end = self.from + self.length();
        for &(at, lane, pressed) in script.iter().filter(|e| e.0 < end) {
            let mut events = p.update_at(at);
            events.extend(p.input_at(lane, pressed, at));
            if events
                .iter()
                .any(|e| matches!(e.kind, JudgeEventKind::HitMine | JudgeEventKind::HitShock))
            {
                out.push((at - self.from, SceneSound::Mine));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// The play's frames at `times` seconds into its loop, in their order:
    /// a stage's opponents' fields, each at a moment of its own (round
    /// PX-H). Played through them from the loop's start, the earliest
    /// first, and left at the last.
    pub fn moments(&mut self, times: &[f64]) -> Vec<crate::frame::Frame> {
        let mut order: Vec<usize> = (0..times.len()).collect();
        order.sort_by(|&a, &b| times[a].total_cmp(&times[b]));
        self.rewind();
        let mut out: Vec<Option<crate::frame::Frame>> = vec![None; times.len()];
        for i in order {
            out[i] = Some(self.step(times[i]).frame);
        }
        out.into_iter().flatten().collect()
    }

    /// Starts the loop again: a fresh play, judged anew from its start,
    /// its events numbered on.
    pub fn rewind(&mut self) {
        let (player, script) = start(
            &self.scene,
            &self.song,
            self.options,
            &self.rules,
            &self.scene.presses,
            self.from,
        );
        self.player = player;
        self.player.set_autoplay(self.autoplay);
        self.script = script;
        self.next = 0;
        if let Some(p) = &self.scene.ghost {
            let (g, s) = start(&self.scene, &self.song, self.options, &self.rules, p, self.from);
            self.ghost = Some((g, s, 0));
        }
        self.seq_base += self.seq;
        self.seq = 0;
        self.at = 0.0;
    }
}

/// [`ScenePlay::ghost_lead`]'s answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GhostLead {
    /// DDI's: in points of its score, and in hundredths of a percent.
    Ddi { points: i64, hundredths: i64 },
    /// Another ruleset's score's value (a share of its most, or points).
    Value(f64),
}

/// A score's value as one number: its percent's share, else its points.
fn value(v: &ScoreView) -> f64 {
    match (v.percent, v.money, v.ex) {
        (_, Some(m), _) => m as f64,
        (Some(p), None, _) => p,
        (None, None, ex) => f64::from(ex.unwrap_or(0)),
    }
}

/// A fresh play of `song` with `presses` (their lanes turned as the play
/// turns the chart's), staged from song second `from`: the presses before
/// it judged at once; and its script from there on.
fn start(
    scene: &Scene,
    song: &Song,
    mut options: PlayOptions,
    rules: &RulesetKey,
    presses: &[ScenePress],
    from: f64,
) -> (Player, Vec<(f64, u8, bool)>) {
    options.clock = Default::default();
    options.seed = 0;
    let ruleset = rules.build(&song.charts[0]);
    let mut player = Player::new(song, 0, ruleset, options);
    player.set_frame_interval(1.0 / scene.fps.max(1.0));
    // The play's lane of each chart lane (`take_from[new] = old`).
    let map = player.lane_map().to_vec();
    let lane = |chart: u8| {
        map.iter()
            .position(|&old| old == chart)
            .map_or(chart, |p| p as u8)
    };
    let timing = &song.timing;
    let mut edges = autoplay::edges(presses.iter().map(|p| {
        let at = timing.seconds_at(Tick(p.tick)) + p.late;
        let release = if p.hold > 0 {
            timing.seconds_at(Tick(p.tick + p.hold)) + p.late
        } else {
            at + 0.05
        };
        autoplay::Press {
            press: at,
            release,
            lane: lane(p.lane),
        }
    }));
    autoplay::sort_edges(&mut edges);
    // A stage's easier chart (round PX-H): the ladder's rung below.
    if song.charts.len() > 1 {
        let _ = player.add_rung(song, 1);
    }
    // A stage's shocks (round PX-H), put in as an attack delivers them,
    // those from the loop's start on; a shock the play cannot take (in
    // its window already) is left out.
    if let Some(b) = &scene.battle {
        let shocks: Vec<crate::battle::Hazard> = b
            .shocks()
            .into_iter()
            .filter(|&(tick, _)| timing.seconds_at(Tick(tick)) > from + 0.25)
            .map(|(tick, l)| crate::battle::Hazard {
                tick: Tick(tick),
                lane: lane(l),
            })
            .collect();
        if !shocks.is_empty() {
            let _ = player.add_hazards(&shocks);
        }
    }
    player.clock_sample(ClockSample {
        context_time: 0.0,
        host_time: HostTime(0.0),
        output_latency: 0.0,
    });
    if from > 0.0 {
        let past: Vec<(f64, u8, bool)> = edges.iter().copied().filter(|e| e.0 < from).collect();
        player.start_staged(0.0, from, &past, 0);
    } else {
        player.start(0.0, 0.0);
    }
    let script = edges.into_iter().filter(|e| e.0 >= from).collect();
    (player, script)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::SkinEventKind;
    use crate::rules::{Judgement, presets};

    fn taps() -> Vec<SceneNote> {
        (0..4)
            .map(|i| SceneNote {
                tick: (i + 2) * BEAT,
                lane: i as u8,
                kind: SceneKind::Tap,
            })
            .collect()
    }

    fn field() -> Framing {
        Framing::Field {
            lane: 0.2,
            at: 0.5,
            receptors: 0.15,
            hud: true,
        }
    }

    #[test]
    fn a_scene_judges_its_presses_and_loops() {
        let notes = taps();
        let mut presses = Scene::hit_all(&notes, &[(4 * BEAT, 2)]);
        presses[1] = presses[1].late(0.06);
        let scene = Scene::new(120.0, notes, presses, 8 * BEAT, 4 * BEAT, field());
        let mut play =
            ScenePlay::new(&scene, "dance-single", PlayOptions::default(), &presets::ddi().key())
                .unwrap();
        let mut judged = Vec::new();
        let mut t = 0.0;
        while t < play.length() {
            for e in play.step(t).events {
                if let SkinEventKind::Tap { judgement, .. } = e.kind {
                    judged.push(judgement);
                }
            }
            t += 1.0 / 60.0;
        }
        assert_eq!(judged.len(), 3, "{judged:?}");
        assert_eq!(judged[0], Judgement::W1);
        assert_ne!(judged[1], Judgement::W1, "the late one");
        // A step back: the loop again, judged anew, numbered on.
        let again = play.step(2.9);
        assert!(again.events.iter().all(|e| e.seq >= 3), "{:?}", again.events);
        // Hit, late, missed, hit.
        assert_eq!(play.step(3.1).frame.combo, 1);
    }

    #[test]
    fn a_staged_scene_starts_with_what_came_before() {
        // Five misses before the loop (the life down), then a hit.
        let notes: Vec<SceneNote> = (0..6)
            .map(|i| SceneNote {
                tick: i * BEAT,
                lane: 0,
                kind: SceneKind::Tap,
            })
            .collect();
        let presses = vec![ScenePress::at(5 * BEAT, 0)];
        let mut scene = Scene::new(120.0, notes, presses, 4 * BEAT, 6 * BEAT, field());
        scene.from = 4 * BEAT + BEAT / 2;
        let practice = presets::ddi().with_ddi(&crate::rules::ddi::DdiOptions {
            practice: true,
            ..Default::default()
        });
        let mut play =
            ScenePlay::new(&scene, "dance-single", PlayOptions::default(), &practice.key())
                .unwrap();
        let at = play.step(0.0).frame;
        assert!(at.life < 0.1, "{}", at.life);
        assert_eq!(play.step(1.0).frame.combo, 1);
    }

    /// Round PX-H: a stage's attack placed by the engine's own placement
    /// comes into the scene's play as shocks, drawn numbered from the
    /// hazards' base (as a stage's are), and nothing of a scene without
    /// one.
    #[test]
    fn a_stage_scene_plays_its_attack_as_shocks() {
        let notes: Vec<SceneNote> = (0..40)
            .map(|i| SceneNote {
                tick: BEAT + i * BEAT / 2,
                lane: (i % 4) as u8,
                kind: SceneKind::Tap,
            })
            .collect();
        let presses = Scene::hit_all(&notes, &[]);
        let mut scene = Scene::new(150.0, notes, presses, 16 * BEAT, 6 * BEAT, Framing::Screen);
        let rules = presets::ddi().key();
        let cells = scene.placed("dance-single", &rules, 4, 4, 7);
        assert_eq!(cells.len(), 4, "{cells:?}");
        assert!(cells.windows(2).all(|w| w[0].0 <= w[1].0), "{cells:?}");
        scene.battle = Some(SceneBattle {
            attacks: vec![SceneAttack {
                from: 0,
                seen: BEAT,
                shocks: cells.clone(),
            }],
            ..SceneBattle::default()
        });
        let shocks = |scene: &Scene| {
            let mut play = ScenePlay::new(scene, "dance-single", PlayOptions::default(), &rules).unwrap();
            let mut seen = std::collections::BTreeSet::new();
            let mut t = 0.0;
            while t < play.length() {
                for n in play.step(t).frame.notes {
                    if n.note_index >= crate::battle::HAZARD_INDEX_BASE {
                        seen.insert(n.note_index);
                    }
                }
                t += 1.0 / 30.0;
            }
            seen.len()
        };
        assert_eq!(shocks(&scene), 4);
        scene.battle = None;
        assert_eq!(shocks(&scene), 0);
    }

    /// A stage watched (round PX-I, Play or watch): the play goes on
    /// unseen, its frame a spectator's (no notes, judgment, combo, score
    /// or life) and no events for the skin, past the moment it would
    /// have judged.
    #[test]
    fn a_watched_stage_s_frame_is_a_spectator_s() {
        let notes: Vec<SceneNote> = (0..16)
            .map(|i| SceneNote {
                tick: BEAT + i * BEAT / 2,
                lane: (i % 4) as u8,
                kind: SceneKind::Tap,
            })
            .collect();
        let presses = Scene::hit_all(&notes, &[]);
        let scene = Scene::new(150.0, notes, presses, 8 * BEAT, 2 * BEAT, Framing::Screen);
        let rules = presets::ddi().key();
        let run = |watched: bool| {
            let mut sc = scene.clone();
            sc.battle = Some(SceneBattle {
                watched,
                ..SceneBattle::default()
            });
            let mut play = ScenePlay::new(&sc, "dance-single", PlayOptions::default(), &rules).unwrap();
            let mut events = 0;
            let mut t = 0.0;
            while t < 2.0 {
                events += play.step(t).events.len();
                t += 1.0 / 30.0;
            }
            (play.step(2.0).frame, events)
        };
        let (played, played_events) = run(false);
        assert!(played.combo > 0 && !played.notes.is_empty() && played_events > 0);
        let (watched, watched_events) = run(true);
        assert_eq!((watched.combo, watched.life, watched_events), (0, 0.0, 0));
        assert!(watched.notes.is_empty() && watched.judgement.is_none());
        assert_eq!(watched.song_time, played.song_time);
    }

    /// A stage's easier chart is the play's ladder: its life run out, the
    /// play steps down as a stage's does, half the life back.
    #[test]
    fn a_stage_scene_steps_down_to_its_easier_chart() {
        let notes: Vec<SceneNote> = (0..60)
            .map(|i| SceneNote {
                tick: BEAT + i * BEAT / 2,
                lane: (i % 4) as u8,
                kind: SceneKind::Tap,
            })
            .collect();
        let easier: Vec<SceneNote> = (0..30)
            .map(|i| SceneNote {
                tick: i * BEAT,
                lane: (i % 4) as u8,
                kind: SceneKind::Tap,
            })
            .collect();
        // Nothing pressed: the life runs out.
        let mut scene = Scene::new(150.0, notes, Vec::new(), 28 * BEAT, 6 * BEAT, Framing::Screen);
        let rules = presets::ddi().key();
        let steps = |scene: &Scene| {
            let mut play = ScenePlay::new(scene, "dance-single", PlayOptions::default(), &rules).unwrap();
            let mut t = 0.0;
            let mut life_back = false;
            while t < play.length() {
                let f = play.step(t).frame;
                life_back |= !play.steps().is_empty() && (f.life - 0.5).abs() < 0.01;
                t += 0.05;
            }
            (play.steps().iter().map(|s| (s.at, s.boundary)).collect::<Vec<_>>(), life_back)
        };
        assert_eq!(steps(&scene).0, vec![]);
        scene.battle = Some(SceneBattle {
            easier,
            ..SceneBattle::default()
        });
        let (made, life_back) = steps(&scene);
        assert_eq!(made.len(), 1, "{made:?}");
        assert!(made[0].1 > made[0].0, "{made:?}");
        assert!(life_back);
    }

    #[test]
    fn a_scene_says_when_its_sounds_fall() {
        let mut notes = taps();
        notes.push(SceneNote {
            tick: 6 * BEAT + BEAT / 2,
            lane: 1,
            kind: SceneKind::Mine,
        });
        let mut presses = Scene::hit_all(&notes, &[]);
        presses.push(ScenePress::at(6 * BEAT + BEAT / 2, 1));
        let scene = Scene::new(120.0, notes, presses, 8 * BEAT, 4 * BEAT, field());
        let play =
            ScenePlay::new(&scene, "dance-single", PlayOptions::default(), &presets::ddi().key())
                .unwrap();
        let sounds = play.sounds();
        let claps: Vec<f64> = sounds
            .iter()
            .filter(|s| s.1 == SceneSound::Clap)
            .map(|s| s.0)
            .collect();
        assert_eq!(claps, vec![1.0, 1.5, 2.0, 2.5]);
        let mines: Vec<f64> = sounds
            .iter()
            .filter(|s| s.1 == SceneSound::Mine)
            .map(|s| s.0)
            .collect();
        assert_eq!(mines.len(), 1);
        assert!((mines[0] - 3.25).abs() < 1e-6, "{mines:?}");
    }

    #[test]
    fn the_ghosts_lead_is_the_difference_of_two_real_plays() {
        let notes = taps();
        let presses = Scene::hit_all(&notes, &[]);
        let mut worse = presses.clone();
        worse[0] = worse[0].late(0.08);
        let mut scene = Scene::new(120.0, notes, presses, 8 * BEAT, 4 * BEAT, field());
        scene.ghost = Some(worse);
        let mut play =
            ScenePlay::new(&scene, "dance-single", PlayOptions::default(), &presets::ddi().key())
                .unwrap();
        play.step(3.5);
        match play.ghost_lead() {
            Some(GhostLead::Ddi { points, hundredths }) => {
                assert!(points > 0, "{points}");
                assert!(hundredths > 0, "{hundredths}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn presses_follow_the_turn() {
        let notes = taps();
        let presses = Scene::hit_all(&notes, &[]);
        let scene = Scene::new(120.0, notes, presses, 8 * BEAT, 4 * BEAT, field());
        let options = PlayOptions {
            transform: crate::transform::TransformOptions {
                turn: crate::transform::Turn::Mirror,
                ..Default::default()
            },
            ..PlayOptions::default()
        };
        let mut play = ScenePlay::new(&scene, "dance-single", options, &presets::ddi().key()).unwrap();
        let mut hit = 0;
        let mut t = 0.0;
        while t < play.length() {
            hit += play
                .step(t)
                .events
                .iter()
                .filter(|e| matches!(e.kind, SkinEventKind::Tap { judgement: Judgement::W1, .. }))
                .count();
            t += 1.0 / 60.0;
        }
        assert_eq!(hit, 4);
    }
}
