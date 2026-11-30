//! A skin's Lua, run as StepMania runs it when a skin loads
//! (`docs/plans/lua.md`, step 3), in a [`ddi_lua::Vm`] of its own: the
//! `NoteSkin.lua` chain (`NoteSkinManager::LoadNoteSkinDataRecursive`),
//! `Load()` per element with its thread variables (`PushActorTemplate`),
//! the actor tables it returns turned into native actors
//! (`XmlFileUtil::XNodeFromTable`, `ActorUtil::LoadFromNode`,
//! `Sprite::LoadFromNode`, `ActorFrame::LoadChildrenFromNode`) and their
//! `Init` played through Lua. The stand-ins' own Lua is StepMania's
//! (`crate::builtin`); `prelude.lua` defines the rest of what skins call.
//!
//! Every command of such a skin is a Lua function (metrics strings are
//! compiled as `ParseCommandList` compiles them) kept in the VM by actor
//! id; methods a command calls act on the native actors in [`Stage`].
//!
//! During a play ([`LuaSkin::begin_frame`]) the play holds the trees it
//! draws ([`LuaSkin::reclaim`], once every element is loaded, so elements
//! can reach each other while they load) and lends them back while Lua
//! runs ([`LuaSkin::lend`]): the
//! engine's events play commands ([`LuaSkin::play`]) and each tree's
//! update ([`LuaSkin::update`]) plays its queued commands and calls its
//! update functions through Lua, all of a frame within one budget.
//!
//! A Lua error while an element loads makes that element the built-in
//! skin's, with a note (StepMania shows a blank one); a command or update
//! function that fails is reported and the play goes on, as in StepMania.
//! The memory limit, the deadline, the fuel or a host limit (too many
//! actors) end the skin's Lua: at load the caller falls back to the native
//! build ([`crate::build::build`]); during a play every later call
//! returns the same failure and the play draws the built-in skin, as the
//! plan's guarantees ask.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

mod convert;
mod host;
mod stage;

use std::cell::RefCell;
use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context as TaskContext, Poll, Waker};

use ddi_actor::{Actor, Clocks, Problems, TweenSteps};
use ddi_chart::timing::TimingMap;
use ddi_lua::lunita::{StashedFunction, StashedTable, Table, Value};
use ddi_lua::{Budget, Failure, Outcome, Settings, Vm};

use crate::build::{Built, Element, Images, Textures};
use crate::load::{Button, sprite_only};
use crate::skin::Skin;

pub use self::convert::song_text_style;
use self::stage::Stage;

/// The prelude (ours, after StepMania's `_fallback` scripts).
const PRELUDE: &str = include_str!("prelude.lua");

/// What a song's scripts read besides a skin's (`Skin::song`; run after
/// the prelude): StepMania's screen and the song's folder.
pub const SONG_PRELUDE: &str = include_str!("song.lua");

/// Actors one skin may make, over all its elements (and the copies of its
/// note elements per color, [`NOTE_COLORS`]).
pub const MAX_ACTORS: usize = 16384;

/// The play a skin loads for, as far as its Lua asks
/// (`GAMESTATE`, `PREFSMAN`).
#[derive(Clone, Debug, PartialEq)]
pub struct Env {
    /// The skin's game: `dance`, or `pump` for a pump skin. A dance skin
    /// is told `dance` on every layout: StepMania never loads one for
    /// another game, and skins that read the name switch to
    /// tables for that game's buttons (Dake), while the play passes dance
    /// buttons ([`dance_style`]).
    pub game: String,
    /// The style's name: `single`, `solo` or `double` (dance); `single`,
    /// `halfdouble` or `double` (pump).
    pub style: String,
    pub columns: u32,
    /// `GetPlayerOptionsString`.
    pub player_options: String,
    /// `Difficulty_Beginner` … `Difficulty_Edit`.
    pub difficulty: String,
    /// The steps' timing (`GetTimingData`, `GetSongBeat`, `GetCurBPS`).
    pub timing: TimingMap,
    pub first_beat: f64,
    pub last_beat: f64,
    /// Whether the field is upside down (`GAMESTATE:GetIsFieldReversed`,
    /// OutFox's).
    pub reversed: bool,
    /// Note every global and actor method a script reads that is not
    /// there (for finding what skins miss; scripts test for names too, so
    /// it is noise in a report).
    pub trace_missing: bool,
    /// StepMania's screen, width and height in its pixels, for a song's
    /// scripts (`SCREEN_WIDTH`, `SCREEN_HEIGHT`; [`SONG_PRELUDE`]).
    pub screen: [f64; 2],
    /// The values the player set for the skin's parameters (our
    /// extension, [`crate::params`]), as stored: what its declarations do
    /// not take is left out at load, and the rest defaulted.
    pub params: crate::params::Values,
    /// The play may be given a battle's shocks (a multiplayer stage whose
    /// match has attacks): `NOTESKIN:PlayHasShocks()`, our extension, so
    /// that a skin whose mines can look like its `Tap Shock` keeps the
    /// two apart.
    pub shocks: bool,
    /// The colors the play's ruleset shows its tiers in, by tier (`W0` …
    /// `W5`, `Miss`, `Boo`) as `#rrggbb`, where it has a set of its own
    /// (DDI's, `ddi_engine::rules::colors`): `NOTESKIN:GetJudgmentColor`,
    /// our extension. Empty: the skin's own art.
    pub judgment_colors: Vec<(String, String)>,
}

impl Default for Env {
    fn default() -> Env {
        Env {
            game: "dance".into(),
            style: "single".into(),
            columns: 4,
            player_options: String::new(),
            difficulty: "Difficulty_Medium".into(),
            timing: TimingMap::constant(120.0, 0.0),
            first_beat: 0.0,
            last_beat: 0.0,
            reversed: false,
            trace_missing: false,
            screen: [640.0, 480.0],
            params: crate::params::Values::new(),
            shocks: false,
            judgment_colors: Vec::new(),
        }
    }
}

/// The dance style a dance skin is told a layout is: `solo`, `double` for
/// the layouts on two pads (dance double, pump half-double and double),
/// else `single`.
pub fn dance_style(layout: &ddi_chart::Layout) -> &'static str {
    match layout.id.as_str() {
        "dance-solo" => "solo",
        _ if layout.pads() > 1 => "double",
        _ => "single",
    }
}

/// What a skin's Lua sees of the chart it is loaded for, and of the
/// play (whether the field is reversed).
pub fn chart_env(
    song: &ddi_chart::Song,
    chart: &ddi_chart::Chart,
    layout: &ddi_chart::Layout,
    reversed: bool,
) -> Env {
    let difficulty = chart.difficulty.name();
    let starts = || chart.notes.iter().map(|n| n.tick.beat());
    // Holds and rolls last to their ends.
    let ends = chart.notes.iter().map(|n| n.end_tick().beat());
    Env {
        style: dance_style(layout).into(),
        columns: layout.lanes.len() as u32,
        difficulty: format!("Difficulty_{difficulty}"),
        timing: chart.timing(song).clone(),
        first_beat: starts().reduce(f64::min).unwrap_or(0.0),
        last_beat: ends.reduce(f64::max).unwrap_or(0.0),
        reversed,
        ..Env::default()
    }
}

impl Env {
    /// What a skin of `game` is told on `layout`: its own game, and the
    /// style it plays.
    pub fn for_skin(self, game: &str, layout: &ddi_chart::Layout) -> Env {
        Env {
            game: game.to_string(),
            style: style_for(game, layout).into(),
            ..self
        }
    }

    /// The env with its timing moved as [`ddi_chart::Song::shift_notes`]
    /// moves the song's: what a skin sees of a play shifted by the song
    /// offset, whose positions it is given (StepMania's offset edit
    /// changes the song's own timing). Beats stay where they are.
    pub fn shifted(mut self, seconds: f64) -> Env {
        self.timing.offset_seconds -= seconds;
        self
    }
}

/// The style a skin of `game` is told a layout is: a pump skin the pump
/// style of a pump layout (`single`, `halfdouble`, `double`), a dance
/// skin [`dance_style`].
pub fn style_for(game: &str, layout: &ddi_chart::Layout) -> &'static str {
    if game.eq_ignore_ascii_case("pump") {
        match layout.id.as_str() {
            "pump-halfdouble" => "halfdouble",
            "pump-double" => "double",
            _ => "single",
        }
    } else {
        dance_style(layout)
    }
}

impl Env {
    /// `StyleType_*`, `StepsType_*` for the style.
    fn style_types(&self) -> (&'static str, &'static str) {
        match (self.game.as_str(), self.style.as_str()) {
            ("pump", "double") => ("StyleType_OnePlayerTwoSides", "StepsType_Pump_Double"),
            ("pump", "halfdouble") => ("StyleType_OnePlayerTwoSides", "StepsType_Pump_Halfdouble"),
            ("pump", _) => ("StyleType_OnePlayerOneSide", "StepsType_Pump_Single"),
            (_, "double") => ("StyleType_OnePlayerTwoSides", "StepsType_Dance_Double"),
            (_, "solo") => ("StyleType_OnePlayerOneSide", "StepsType_Dance_Solo"),
            _ => ("StyleType_OnePlayerOneSide", "StepsType_Dance_Single"),
        }
    }
}

/// What a skin's Lua may spend loading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadBudget {
    /// Fuel for the whole skin: what decides, the same on every device.
    pub fuel: u64,
    /// Seconds on the host's clock the whole skin's Lua may run: the
    /// backstop behind the fuel (the host's turns between slices do not
    /// count).
    pub seconds: f64,
}

impl Default for LoadBudget {
    fn default() -> LoadBudget {
        LoadBudget {
            fuel: LOAD_FUEL,
            seconds: LOAD_BACKSTOP,
        }
    }
}

/// Fuel one load of a skin's Lua may spend (each of a play's two passes;
/// `docs/plans/lua.md`, "Slowness is not the skin's"): what decides
/// whether it loads, the same on every device. Real skins load with
/// 0.25–0.45 million on dance single (StepMania's, ITGmania's, 345
/// community skins); the bundled ones, on every layout a play draws them
/// on (round LT, `bundled_skins_load_well_within_their_fuel` in
/// `ddi-render`): Infinito 0.18–0.45 million, Peters-DDR 0.29–0.66, the
/// CF skins up to 0.9, Dake 3.5 on dance single and 7.9 on nine lanes
/// (its notes loaded once for each of the nine colors), the most, 2.5
/// times under this. An endless loop spends it in about 2 s natively.
pub const LOAD_FUEL: u64 = 20_000_000;

/// Seconds of Lua a load may run before the clock stops it, whatever its
/// fuel: only a backstop, for a cost the fuel would not see. A stop of it
/// is never held against the skin (`crate::stops`); a load in turns
/// ([`Pause`]) holds the host for [`LOAD_TURN`] at a time whatever it
/// costs; so it is far past what an honest load takes on the slowest
/// device: [`LOAD_FUEL`] at the fork's dearest work (0.25 µs a fuel) is
/// 5 s on a desktop, under ten minutes on a device a hundred times
/// slower; the bundled skins' heaviest load is 65 ms of Lua natively
/// (Infinito's 7–19 ms). A day, so that a clock running a hundred
/// thousand times as fast as the work (the tests' seam, a machine that
/// much slower) still leaves Infinito's load more than ten times its
/// time on a busy machine.
pub const LOAD_BACKSTOP: f64 = 24.0 * 3600.0;

/// Seconds a load in turns ([`Pause`]) runs before it gives the host its
/// turn, whatever its fuel ([`LOAD_SLICE`] the other bound): the most a
/// load holds the host's thread at a time, and a step (a thousand fuel)
/// over.
pub const LOAD_TURN: f64 = 0.008;

/// What a skin's Lua may spend in one frame of a play, over all its
/// calls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameBudget {
    pub fuel: u64,
    /// Seconds on the host's clock: the backstop for slow machines.
    pub seconds: f64,
}

impl Default for FrameBudget {
    fn default() -> FrameBudget {
        // Measured on the local corpus (`docs/plans/lua.md`, step 4).
        FrameBudget {
            fuel: FRAME_FUEL,
            seconds: 0.05,
        }
    }
}

/// `Var "Color"` for each note type, 4ths to 192nds (`NoteTypeToString`),
/// in [`crate::notes::note_type`]'s order.
pub const NOTE_COLORS: [&str; 9] = [
    "4th", "8th", "12th", "16th", "24th", "32nd", "48th", "64th", "192nd",
];

/// Fuel for one frame of a play.
pub const FRAME_FUEL: u64 = 200_000;

/// Fuel a load runs between two turns of the host ([`Pause`]), over all
/// its calls (many small calls, one element each, add up to it too), or
/// less when [`LOAD_TURN`] passes first.
pub const LOAD_SLICE: u64 = 100_000;

/// Fuel every call into the VM costs on top of its instructions (starting
/// it, the clock): cheap calls many times a frame are not free.
const RUN_FEE: u64 = 200;

/// The song's position in a frame (`GAMESTATE:GetSongPosition()`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position {
    /// Music seconds (negative before the music starts).
    pub seconds: f64,
    pub beat: f64,
}

/// A parameter of a message's command (`Message::SetParam`).
#[derive(Clone, Debug, PartialEq)]
pub enum Param {
    Str(String),
    Int(i64),
    Bool(bool),
    /// Finite numeric presentation data, e.g. a hit's local coordinates.
    Float(f64),
}

/// Gives the host its turn between slices of a load (a loading screen
/// keeps drawing): resolves once the host has had it.
pub type Pause = dyn FnMut() -> Pin<Box<dyn Future<Output = ()>>>;

/// A movie a song's scripts show (`docs/plans/phase-8-gaps.md`, step 3):
/// its file and its one texture's state, shared by every sprite showing
/// it, as StepMania 5.1 keeps one movie texture per file
/// (`MovieTexture_Generic`: `m_fClock`, `m_fRate`, `m_bLoop`).
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptMovie {
    /// Relative to the song's folder.
    pub path: String,
    /// Its frames' size, pixels: its sprites' size before their zooms.
    pub size: [u32; 2],
    /// `GetTexture():rate` (1).
    pub rate: f64,
    /// `GetTexture():loop` (on).
    pub looping: bool,
    /// Seconds into the movie, before looping: each update of a sprite
    /// showing it adds its time at the rate (`UpdateMovie`); `position(0)`
    /// puts it back.
    pub clock: f64,
}

/// A movie's size when its file's header does not say: StepMania's 4:3
/// screen.
pub const UNKNOWN_MOVIE_SIZE: [u32; 2] = [640, 480];

/// The movies a song's scripts may show, at most (decoders are dear).
pub const MAX_SCRIPT_MOVIES: usize = 8;

/// What the host functions share with [`LuaSkin`].
pub(crate) struct Host {
    pub skin: Skin<'static>,
    pub env: Env,
    pub settings: Settings,
    pub warnings: Vec<String>,
    pub stage: Stage,
    /// Frames with an update function.
    pub updating: HashSet<u32>,
    /// A song's scripts' `Sound` actors: their file (relative to the
    /// song's folder) by actor id, and the files played since last asked
    /// ([`LuaSkin::take_sounds`]).
    pub sounds: std::collections::HashMap<u32, String>,
    pub played: Vec<String>,
    /// The frame's song position; `None` while loading.
    pub position: Option<Position>,
    /// A song's scripts' render targets (`ActorFrameTexture::Create`):
    /// each one's size, by its index, and the pixels they hold.
    pub targets: Vec<[u32; 2]>,
    pub target_pixels: u64,
    /// A song's scripts' movies, by the index their sprites' textures
    /// carry ([`ddi_actor::movie_texture`]).
    pub movies: Vec<ScriptMovie>,
    /// The skin's parameters (`NOTESKIN:GetParameter`), their values in
    /// [`Env::params`].
    pub declared: crate::params::Declared,
}

impl Host {
    /// The index of the song's movie `path` (relative to the song's
    /// folder), `size` pixels, added when new; `None` past
    /// [`MAX_SCRIPT_MOVIES`].
    pub fn movie(&mut self, path: &str, size: [u32; 2]) -> Option<u32> {
        if let Some(i) = self
            .movies
            .iter()
            .position(|m| m.path.eq_ignore_ascii_case(path))
        {
            return Some(i as u32);
        }
        if self.movies.len() >= MAX_SCRIPT_MOVIES {
            return None;
        }
        self.movies.push(ScriptMovie {
            path: path.to_string(),
            size,
            rate: 1.0,
            looping: true,
            clock: 0.0,
        });
        Some(self.movies.len() as u32 - 1)
    }

    pub fn warn(&mut self, w: String) {
        const MAX: usize = 64;
        let w: String = w.chars().take(400).collect();
        if self.warnings.len() < MAX && !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
    }
}

/// The VM's tables the converter fills.
struct Registries {
    /// Actor id → its userdata.
    actors: StashedTable,
    /// Actor id → `{ Name = function }`.
    commands: StashedTable,
    /// Actor id → `{ child ids }`.
    children: StashedTable,
    /// The userdata metatables: Actor, Sprite, ActorFrame, Model,
    /// ActorFrameTexture.
    metatables: [StashedTable; 5],
}

/// The prelude's entry points.
struct Driver {
    chain: StashedFunction,
    template: StashedFunction,
    init: StashedFunction,
    play: StashedFunction,
    update: StashedFunction,
    /// `LoadActor` of a path: a song's background or foreground.
    actor: StashedFunction,
}

/// What is left to spend: of the load, or of the current frame.
#[derive(Clone, Copy, Debug)]
struct Allowance {
    fuel: u64,
    /// Seconds spent in Lua count; the host's turns between slices do not.
    seconds: f64,
}

/// A skin with its Lua running.
pub struct LuaSkin {
    vm: Vm,
    host: Rc<RefCell<Host>>,
    registries: Registries,
    driver: Driver,
    left: Allowance,
    fuel_used: u64,
    /// Seconds spent in Lua so far, on the host's clock.
    seconds_used: f64,
    frame_fuel: u64,
    /// A load in turns: fuel since the host's last turn, and when that
    /// turn ended on the host's clock.
    turn_fuel: u64,
    turn_started: Option<f64>,
    /// The clock cut the current frame short (`crate::stops::FRAME_RULE`):
    /// the rest of its calls fail at once, and the next frame runs again.
    frame_cut: bool,
    clock: Box<dyn FnMut() -> f64>,
    /// Why the Lua stopped: every later call fails the same way.
    failed: Option<Failure>,
    /// The children still to update of each actor being updated (each
    /// actor's as they stood when its own update ended), deepest last.
    update_stack: Vec<u32>,
}

impl LuaSkin {
    /// Starts a VM for `skin`, runs the prelude and the `NoteSkin.lua`
    /// chain. `clock` is the host's, in seconds.
    pub fn new(
        skin: Skin<'static>,
        env: Env,
        settings: Settings,
        budget: LoadBudget,
        clock: Box<dyn FnMut() -> f64>,
    ) -> Result<LuaSkin, Failure> {
        now(LuaSkin::new_sliced(
            skin, env, settings, budget, clock, None,
        ))
    }

    /// [`LuaSkin::new`], giving the host a turn every [`LOAD_SLICE`] fuel.
    pub async fn new_sliced(
        skin: Skin<'static>,
        env: Env,
        settings: Settings,
        budget: LoadBudget,
        clock: Box<dyn FnMut() -> f64>,
        mut pause: Option<&mut Pause>,
    ) -> Result<LuaSkin, Failure> {
        let scripts: Vec<(String, String)> = skin
            .scripts()
            .into_iter()
            .filter_map(|dir| {
                let path = format!("{}NoteSkin.lua", skin.dir_path(dir));
                let file = skin.locate(&path)?;
                let text = match file.0 {
                    crate::skin::Dir::BuiltIn(b) => b.lua_source("NoteSkin.lua")?.to_string(),
                    _ => skin.folder(dir)?.text("NoteSkin.lua")?.to_string(),
                };
                Some((path, text))
            })
            .collect();
        // The parameters' values as the skin's declarations take them.
        let declared = crate::params::Declared::from_ini(&skin.metrics);
        let mut env = env;
        env.params = declared.resolve(&env.params);
        let host = Rc::new(RefCell::new(Host {
            skin,
            env,
            settings,
            warnings: Vec::new(),
            stage: Stage::default(),
            updating: HashSet::new(),
            sounds: std::collections::HashMap::new(),
            played: Vec::new(),
            position: None,
            targets: Vec::new(),
            target_pixels: 0,
            movies: Vec::new(),
            declared,
        }));
        // What its declarations left out, said as the Lua's warnings are.
        {
            let mut h = host.borrow_mut();
            for w in h.declared.warnings.clone() {
                h.warn(format!("metrics.ini: {w}"));
            }
        }
        let mut vm = Vm::new(settings);
        let (prelude, h, registries) = vm.lua().enter(|ctx| {
            let (h, registries) = host::table(ctx, &host);
            let prelude = ddi_lua::compile(ctx, &settings, "=prelude", PRELUDE.as_bytes());
            (prelude.map(|f| ctx.stash(f)), ctx.stash(h), registries)
        });
        let prelude = prelude?;
        let h_song = h.clone();
        let mut skin = LuaSkin {
            vm,
            host,
            registries,
            driver: Driver {
                // Replaced below.
                chain: prelude.clone(),
                template: prelude.clone(),
                init: prelude.clone(),
                play: prelude.clone(),
                update: prelude.clone(),
                actor: prelude.clone(),
            },
            left: Allowance {
                fuel: budget.fuel,
                seconds: budget.seconds,
            },
            fuel_used: 0,
            seconds_used: 0.0,
            frame_fuel: 0,
            turn_fuel: 0,
            turn_started: None,
            frame_cut: false,
            clock,
            failed: None,
            update_stack: Vec::new(),
        };
        let results = skin
            .run(
                &prelude,
                move |ctx| vec![Value::Table(ctx.fetch(&h))],
                pause.as_deref_mut(),
            )
            .await?;
        let driver = skin.vm.lua().enter(|ctx| {
            let Some(Value::Table(t)) = results.first().map(|v| ctx.fetch(v)) else {
                return None;
            };
            let f = |name: &'static str| match t.get_value(ctx, name) {
                Value::Function(f) => Some(ctx.stash(f)),
                _ => None,
            };
            Some(Driver {
                chain: f("chain")?,
                template: f("template")?,
                init: f("init")?,
                play: f("play")?,
                update: f("update")?,
                actor: f("actor")?,
            })
        });
        skin.driver = driver.ok_or_else(|| Failure::Error("the prelude did not load".into()))?;
        if skin.host.borrow().skin.is_song() {
            let song = skin.vm.lua().enter(|ctx| {
                ddi_lua::compile(ctx, &settings, "=song", SONG_PRELUDE.as_bytes())
                    .map(|f| ctx.stash(f))
            })?;
            skin.run(
                &song,
                move |ctx| vec![Value::Table(ctx.fetch(&h_song))],
                pause.as_deref_mut(),
            )
            .await?;
        }

        // The chain: each script compiled (one that does not compile is
        // skipped, as `RunScript` failing leaves the previous table), then
        // run in order.
        let mut compiled = Vec::new();
        for (path, text) in &scripts {
            let r = skin.vm.lua().enter(|ctx| {
                ddi_lua::compile(ctx, &settings, &format!("@{path}"), text.as_bytes())
                    .map(|f| ctx.stash(f))
            });
            match r {
                Ok(f) => compiled.push(f),
                Err(Failure::Limit(l)) => return Err(Failure::Limit(l)),
                Err(e) => skin.host.borrow_mut().warn(format!("{e}")),
            }
        }
        let chain = skin.driver.chain.clone();
        skin.run(
            &chain,
            move |ctx| {
                let t = Table::new(&ctx);
                for (i, f) in compiled.iter().enumerate() {
                    let _ = t.set(ctx, i as i64 + 1, ctx.fetch(f));
                }
                vec![Value::Table(t)]
            },
            pause,
        )
        .await?;
        Ok(skin)
    }

    /// What the Lua warned about (script errors it survived, `Warn`).
    pub fn warnings(&self) -> Vec<String> {
        let h = self.host.borrow();
        let mut w = h.warnings.clone();
        w.extend(h.skin.warnings());
        w
    }

    /// Whether the play it was loaded for may be given a battle's shocks
    /// ([`Env::shocks`]).
    pub fn shocks(&self) -> bool {
        self.host.borrow().env.shocks
    }

    /// The skin the Lua runs for.
    pub fn skin(&self) -> std::cell::Ref<'_, Skin<'static>> {
        std::cell::Ref::map(self.host.borrow(), |h| &h.skin)
    }

    /// Warnings after the first `seen` ([`LuaSkin::warnings`] keeps at
    /// most 64).
    pub fn warnings_since(&self, seen: usize) -> Vec<String> {
        self.host
            .borrow()
            .warnings
            .get(seen..)
            .map(<[String]>::to_vec)
            .unwrap_or_default()
    }

    /// Fuel spent so far.
    pub fn fuel_used(&self) -> u64 {
        self.fuel_used
    }

    /// Seconds spent in Lua so far, on the host's clock.
    pub fn seconds_used(&self) -> f64 {
        self.seconds_used
    }

    /// Whether the clock cut the current frame short
    /// (`crate::stops::FRAME_RULE`): its Lua did not all run, and the
    /// next frame's runs again.
    pub fn frame_cut(&self) -> bool {
        self.frame_cut
    }

    /// Bytes the VM holds.
    pub fn memory(&self) -> usize {
        self.vm.memory()
    }

    /// Fuel spent in the current frame (since [`LuaSkin::begin_frame`]).
    pub fn frame_fuel(&self) -> u64 {
        self.frame_fuel
    }

    /// The values of the skin's parameters its Lua reads
    /// (`NOTESKIN:GetParameter`), as its declarations took them.
    pub fn parameters(&self) -> crate::params::Values {
        self.host.borrow().env.params.clone()
    }

    /// Why the skin's Lua stopped, if it did.
    pub fn failure(&self) -> Option<&Failure> {
        self.failed.as_ref()
    }

    /// Runs `f` to the end within what is left of the allowance, in
    /// slices of [`LOAD_SLICE`] fuel with the host's turn between them
    /// when `pause` is given. Limits, fuel and the deadline end the skin's
    /// Lua; an error is returned as it is.
    /// The first of a chunk's `results` converted, when it is a table; a
    /// host limit met on the way ends the skin's Lua like the VM's own.
    fn convert_first(
        &mut self,
        results: &[ddi_lua::lunita::StashedValue],
        textures: &mut Textures,
        images: &dyn Images,
    ) -> Result<Option<convert::Converted>, Failure> {
        let host = self.host.clone();
        let registries = &self.registries;
        let converted = self.vm.lua().enter(|ctx| {
            let Some(Value::Table(t)) = results.first().map(|v| ctx.fetch(v)) else {
                return Ok(None);
            };
            let mut host = host.borrow_mut();
            convert::element(ctx, &mut host, registries, textures, images, t).map(Some)
        });
        if let Err(f) = &converted {
            self.failed = Some(f.clone());
        }
        converted
    }

    async fn run<A>(
        &mut self,
        f: &StashedFunction,
        args: A,
        mut pause: Option<&mut Pause>,
    ) -> Result<Vec<ddi_lua::lunita::StashedValue>, Failure>
    where
        A: for<'gc> FnOnce(ddi_lua::lunita::Context<'gc>) -> Vec<Value<'gc>>,
    {
        if let Some(f) = &self.failed {
            return Err(f.clone());
        }
        // The clock cut this frame short: nothing more of it runs.
        if self.frame_cut {
            return Err(Failure::Deadline);
        }
        // A load whose time the calls before spent (each of which ended
        // within a step of its deadline) goes no further. (A frame's
        // calls are as before: the next that takes more than a step ends
        // at its first.)
        if self.left.seconds <= 0.0 && self.host.borrow().position.is_none() {
            return Err(self.ended(Failure::Deadline));
        }
        if self.left.fuel <= RUN_FEE {
            self.failed = Some(Failure::Fuel);
            return Err(Failure::Fuel);
        }
        self.left.fuel -= RUN_FEE;
        self.fuel_used = self.fuel_used.saturating_add(RUN_FEE);
        self.frame_fuel = self.frame_fuel.saturating_add(RUN_FEE);
        self.turn_fuel = self.turn_fuel.saturating_add(RUN_FEE);
        let mut task = self.vm.start(f, args);
        let outcome = loop {
            // In turns: the host's turn once this one has run its fuel or
            // its time, over every call (what runs between calls, the
            // actors made from their tables, counts too).
            let (slice, pause_at) = match pause.as_deref_mut() {
                Some(p) => {
                    let now = (self.clock)();
                    let began = *self.turn_started.get_or_insert(now);
                    if self.turn_fuel >= LOAD_SLICE || now - began >= LOAD_TURN {
                        p().await;
                        self.turn_fuel = 0;
                        self.turn_started = Some((self.clock)());
                    }
                    let began = self.turn_started.unwrap_or(now);
                    let fuel = LOAD_SLICE.saturating_sub(self.turn_fuel).max(1);
                    (self.left.fuel.min(fuel), began + LOAD_TURN)
                }
                None => (self.left.fuel, f64::INFINITY),
            };
            let started = (self.clock)();
            let deadline = started + self.left.seconds.max(0.0);
            let before = task.fuel_used();
            let outcome = self.vm.run_until(
                &mut task,
                Budget {
                    fuel: slice,
                    deadline,
                },
                pause_at,
                &mut *self.clock,
            );
            let used = task.fuel_used().saturating_sub(before);
            let elapsed = ((self.clock)() - started).max(0.0);
            self.left.fuel = self.left.fuel.saturating_sub(used);
            self.left.seconds -= elapsed;
            self.seconds_used += elapsed;
            self.fuel_used = self.fuel_used.saturating_add(used);
            self.frame_fuel = self.frame_fuel.saturating_add(used);
            self.turn_fuel = self.turn_fuel.saturating_add(used);
            match outcome {
                Outcome::Paused if pause.is_some() && self.left.fuel > 0 => {}
                outcome => break outcome,
            }
        };
        let r = match outcome {
            Outcome::Done => return Ok(task.results().to_vec()),
            Outcome::Paused => Failure::Fuel,
            Outcome::Failed(f) => f,
        };
        Err(self.ended(r))
    }

    /// A call ended by `r`: anything but an error ends the skin's Lua,
    /// except that in a play's frame the clock only cuts the frame short
    /// (`crate::stops::FRAME_RULE`): the Lua goes on in the next.
    fn ended(&mut self, r: Failure) -> Failure {
        if r == Failure::Deadline && self.host.borrow().position.is_some() {
            self.frame_cut = true;
            return r;
        }
        if !matches!(r, Failure::Error(_) | Failure::Compile(_)) {
            self.failed = Some(r.clone());
        }
        r
    }

    /// `NOTESKIN:LoadActor(button, element)` as the engine calls it: the
    /// element's table from `Load()`, its actors, their `Init`. The tree
    /// is the caller's to draw; a play lends it back with
    /// [`LuaSkin::swap`].
    pub fn element(
        &mut self,
        button: Button,
        element: &str,
        textures: &mut Textures,
        images: &dyn Images,
    ) -> Result<Element, Failure> {
        now(self.element_sliced(button, element, textures, images, None))
    }

    /// [`LuaSkin::element`], giving the host a turn every [`LOAD_SLICE`]
    /// fuel.
    pub async fn element_sliced(
        &mut self,
        button: Button,
        element: &str,
        textures: &mut Textures,
        images: &dyn Images,
        pause: Option<&mut Pause>,
    ) -> Result<Element, Failure> {
        Ok(self
            .element_colored_sliced(button, element, NOTE_COLORS[0], textures, images, pause)
            .await?
            .0)
    }

    /// [`LuaSkin::element_sliced`] with `Var "Color"` set to `color` (one
    /// of [`NOTE_COLORS`]), and whether its Lua read it: then the element
    /// looks different per color and is loaded once for each, as ITGmania
    /// and OutFox load notes.
    pub async fn element_colored_sliced(
        &mut self,
        button: Button,
        element: &str,
        color: &str,
        textures: &mut Textures,
        images: &dyn Images,
        mut pause: Option<&mut Pause>,
    ) -> Result<(Element, bool), Failure> {
        let only_sprite = sprite_only(element);
        let template = self.driver.template.clone();
        let (b, e, c) = (
            button.name().to_string(),
            element.to_string(),
            color.to_string(),
        );
        let results = self
            .run(
                &template,
                move |ctx| {
                    vec![
                        Value::String(ctx.intern(b.as_bytes())),
                        Value::String(ctx.intern(e.as_bytes())),
                        Value::Boolean(only_sprite),
                        Value::String(ctx.intern(c.as_bytes())),
                    ]
                },
                pause.as_deref_mut(),
            )
            .await;
        // A Lua error loads nothing for the element (StepMania shows a
        // blank sprite and reports it); the built-in skin stands in.
        let results = match results {
            Err(Failure::Error(m)) if self.failed.is_none() => return Ok((built_in(m), false)),
            r => r?,
        };
        let colored = self.vm.lua().enter(|ctx| {
            matches!(
                results.get(1).map(|v| ctx.fetch(v)),
                Some(Value::Boolean(true))
            )
        });
        let converted = self.convert_first(&results, textures, images)?;
        let Some(converted) = converted else {
            return Ok((
                built_in(format!("{element}: Load did not return a table")),
                colored,
            ));
        };
        let mut notes = converted.notes;
        if let Some(lift) = converted.lift {
            if !element.eq_ignore_ascii_case("tap lift") {
                notes.push(format!("{element}: only a lift is a Lift"));
                return Ok((
                    Element {
                        built: Built::Blank,
                        notes,
                    },
                    colored,
                ));
            }
            return Ok((
                Element {
                    built: Built::Lift(lift),
                    notes,
                },
                colored,
            ));
        }
        if let Some(long_note) = converted.long_note {
            // A hold's or roll's body draws the whole long note.
            let body = element.to_ascii_lowercase();
            if !(body.starts_with("hold body") || body.starts_with("roll body")) {
                notes.push(format!(
                    "{element}: only a hold's or roll's body is a LongNote"
                ));
                return Ok((
                    Element {
                        built: Built::Blank,
                        notes,
                    },
                    colored,
                ));
            }
            return Ok((
                Element {
                    built: Built::LongNote(long_note),
                    notes,
                },
                colored,
            ));
        }
        if let Some(component) = converted.component {
            if only_sprite {
                notes.push(format!("{element} must be a Sprite, not a Component"));
                return Ok((
                    Element {
                        built: Built::Blank,
                        notes,
                    },
                    colored,
                ));
            }
            return Ok((
                Element {
                    built: Built::Component(component),
                    notes,
                },
                colored,
            ));
        }
        let Some((_, root_id)) = converted.root else {
            return Ok((
                Element {
                    built: Built::Blank,
                    notes,
                },
                colored,
            ));
        };
        let init = self.driver.init.clone();
        match self
            .run(
                &init,
                move |_| vec![Value::Integer(i64::from(root_id))],
                pause,
            )
            .await
        {
            Err(Failure::Error(m)) if self.failed.is_none() => return Ok((built_in(m), colored)),
            r => r?,
        };
        if converted.unsupported {
            return Ok((
                Element {
                    built: Built::BuiltIn,
                    notes,
                },
                colored,
            ));
        }
        // The stage keeps the tree until the play reclaims it.
        let tree = self
            .host
            .borrow()
            .stage
            .get(root_id)
            .cloned()
            .ok_or_else(|| Failure::Error("the element was lost".into()))?;
        if only_sprite && !matches!(tree.kind, ddi_actor::Kind::Sprite(_)) {
            // `NoteSkinManager::LoadActor`: "must be a Sprite", a blank one.
            notes.push(format!("{element} must be a Sprite"));
            return Ok((
                Element {
                    built: Built::Blank,
                    notes,
                },
                colored,
            ));
        }
        Ok((
            Element {
                built: Built::Actor(tree),
                notes,
            },
            colored,
        ))
    }

    /// A song's background or foreground ([`Skin::song`]): `LoadActor` of
    /// `path` (as Lua names it, `/Songs/<pack>/<song>/<folder>`), in the
    /// `UpperLeft` effect's frame tinted by `color1` for a background,
    /// itself for a foreground; converted and initialized as an element
    /// is. What is not drawn here (text, render targets) stays in the tree
    /// as actors that draw nothing, with a note: the rest still draws. A
    /// Lua error is [`Built::Blank`] with its message.
    pub fn actor_file(
        &mut self,
        path: &str,
        color1: Option<&str>,
        textures: &mut Textures,
        images: &dyn Images,
    ) -> Result<Element, Failure> {
        now(self.actor_file_sliced(path, color1, textures, images, None))
    }

    /// [`LuaSkin::actor_file`], giving the host a turn every
    /// [`LOAD_SLICE`] fuel.
    pub async fn actor_file_sliced(
        &mut self,
        path: &str,
        color1: Option<&str>,
        textures: &mut Textures,
        images: &dyn Images,
        mut pause: Option<&mut Pause>,
    ) -> Result<Element, Failure> {
        let actor = self.driver.actor.clone();
        let (p, c) = (path.to_string(), color1.map(str::to_string));
        let results = self
            .run(
                &actor,
                move |ctx| {
                    let mut args = vec![Value::String(ctx.intern(p.as_bytes()))];
                    args.extend(c.map(|c| Value::String(ctx.intern(c.as_bytes()))));
                    args
                },
                pause.as_deref_mut(),
            )
            .await;
        let blank = |m: String| Element {
            built: Built::Blank,
            notes: vec![m],
        };
        let results = match results {
            Err(Failure::Error(m)) if self.failed.is_none() => return Ok(blank(m)),
            r => r?,
        };
        let converted = self.convert_first(&results, textures, images)?;
        let Some(converted) = converted else {
            return Ok(blank(format!("{path}: did not return a table")));
        };
        let notes = converted.notes;
        let Some((_, root_id)) = converted.root else {
            return Ok(Element {
                built: Built::Blank,
                notes,
            });
        };
        let init = self.driver.init.clone();
        match self
            .run(
                &init,
                move |_| vec![Value::Integer(i64::from(root_id))],
                pause,
            )
            .await
        {
            Err(Failure::Error(m)) if self.failed.is_none() => return Ok(blank(m)),
            r => r?,
        };
        let tree = self
            .host
            .borrow()
            .stage
            .get(root_id)
            .cloned()
            .ok_or_else(|| Failure::Error("the actor was lost".into()))?;
        Ok(Element {
            built: Built::Actor(tree),
            notes,
        })
    }

    /// The files a song's scripts' `Sound` actors may play (relative to
    /// the song's folder), each once.
    pub fn sound_files(&self) -> Vec<String> {
        let mut files: Vec<String> = self.host.borrow().sounds.values().cloned().collect();
        files.sort();
        files.dedup();
        files
    }

    /// The render targets a song's scripts made (`ActorFrameTexture::Create`),
    /// each one's size by its index ([`ddi_actor::Target::index`]).
    pub fn render_targets(&self) -> Vec<[u32; 2]> {
        self.host.borrow().targets.clone()
    }

    /// The movies a song's scripts show, by the index their sprites'
    /// textures carry, with each one's clock, rate and looping now.
    pub fn movies(&self) -> Vec<ScriptMovie> {
        self.host.borrow().movies.clone()
    }

    /// Whether a song's scripts show any movie.
    pub fn has_movies(&self) -> bool {
        !self.host.borrow().movies.is_empty()
    }

    /// `f` of [`LuaSkin::movies`] as they are, without a copy (each frame
    /// of a play reads them).
    pub fn with_movies<R>(&self, f: impl FnOnce(&[ScriptMovie]) -> R) -> R {
        f(&self.host.borrow().movies)
    }

    /// Movie `index`'s sprites gave it `seconds` this frame
    /// ([`ddi_actor::Sprite::take_movie_seconds`]): its clock runs on at
    /// its rate (`MovieTexture_Generic::UpdateMovie`), never below 0.
    pub fn advance_movie(&mut self, index: u32, seconds: f64) {
        if let Some(m) = self.host.borrow_mut().movies.get_mut(index as usize) {
            let clock = m.clock + seconds * m.rate;
            if clock.is_finite() {
                m.clock = clock.max(0.0);
            }
        }
    }

    /// Every movie back to its start (a retry: StepMania loads the
    /// screen's movies again), with the rate and looping the scripts set.
    pub fn rewind_movies(&mut self) {
        for m in &mut self.host.borrow_mut().movies {
            m.clock = 0.0;
        }
    }

    /// The sounds the scripts played (`play` on a `Sound` actor) since
    /// last asked, in order.
    pub fn take_sounds(&mut self) -> Vec<String> {
        std::mem::take(&mut self.host.borrow_mut().played)
    }

    // The play.

    /// Starts a frame of a play: the song's position for the scripts, and
    /// a new allowance.
    pub fn begin_frame(&mut self, position: Position, budget: FrameBudget) {
        self.host.borrow_mut().position = Some(position);
        self.left = Allowance {
            fuel: budget.fuel,
            seconds: budget.seconds,
        };
        self.frame_fuel = 0;
        self.frame_cut = false;
    }

    /// Takes the stage's tree of an element [`LuaSkin::element`] built
    /// for the play, in exchange for `tree` (its copy): once every element
    /// is loaded, then after each [`LuaSkin::lend`]. False when `tree` is
    /// no element of this skin or the play holds it already.
    pub fn reclaim(&mut self, tree: &mut Box<Actor>) -> bool {
        self.host.borrow_mut().stage.reclaim(tree)
    }

    /// Lends a tree the play holds back to the skin's Lua while it runs.
    /// False when `tree` is no element of this skin or is lent already.
    pub fn lend(&mut self, tree: &mut Box<Actor>) -> bool {
        self.host.borrow_mut().stage.lend(tree)
    }

    /// `PlayCommand(name)` on actor `id` and its children (a message's
    /// command, `HandleMessage`, with `params`; an empty table without,
    /// as StepMania's `Message` always has one). The tree must be lent.
    /// A command that fails is reported ([`LuaSkin::warnings`]).
    pub fn play(&mut self, id: u32, name: &str, params: &[(&str, Param)]) -> Result<(), Failure> {
        let play = self.driver.play.clone();
        let r = now(self.run(
            &play,
            |ctx| {
                let t = Table::new(&ctx);
                for (k, v) in params {
                    let v = match v {
                        Param::Str(s) => Value::String(ctx.intern(s.as_bytes())),
                        Param::Int(i) => Value::Integer(*i),
                        Param::Bool(b) => Value::Boolean(*b),
                        Param::Float(n) => Value::Number(if n.is_finite() { *n } else { 0.0 }),
                    };
                    let _ = t.set(ctx, ctx.intern(k.as_bytes()), v);
                }
                let p = Value::Table(t);
                vec![
                    Value::Integer(i64::from(id)),
                    Value::String(ctx.intern(name.as_bytes())),
                    p,
                ]
            },
            None,
        ));
        self.soft(r)
    }

    /// `Actor::Update` of actor `id` and its children for `dt` seconds:
    /// the native update, with the commands its tweens queued and the
    /// frames' update functions played through Lua. The tree must be lent.
    pub fn update(&mut self, id: u32, dt: f32, clocks: &Clocks) -> Result<(), Failure> {
        self.update_stack.clear();
        self.update_depth(id, dt, clocks, 0)
    }

    fn update_depth(
        &mut self,
        id: u32,
        dt: f32,
        clocks: &Clocks,
        depth: u32,
    ) -> Result<(), Failure> {
        // As deep as an element can be.
        if depth > 40 {
            return Ok(());
        }
        let mut problems = Problems::default();
        let Some(dt) = self
            .host
            .borrow_mut()
            .stage
            .get_mut(id)
            .and_then(|a| a.update_begin(dt, clocks))
        else {
            return Ok(());
        };
        let mut steps = TweenSteps::new(dt);
        loop {
            let command = self
                .host
                .borrow_mut()
                .stage
                .get_mut(id)
                .and_then(|a| a.tween_step(&mut steps, &mut problems));
            let Some(command) = command else { break };
            self.play(id, &command, &[])?;
        }
        let start = self.update_stack.len();
        {
            let mut host = self.host.borrow_mut();
            if let Some(a) = host.stage.get_mut(id) {
                a.update_end(dt);
            }
            for p in problems.messages {
                host.warn(p);
            }
            host.stage.children_into(id, &mut self.update_stack);
        }
        for i in start..self.update_stack.len() {
            let c = self.update_stack[i];
            self.update_depth(c, dt, clocks, depth + 1)?;
        }
        self.update_stack.truncate(start);
        if self.host.borrow().updating.contains(&id) {
            let update = self.driver.update.clone();
            let r = now(self.run(
                &update,
                move |_| vec![Value::Integer(i64::from(id)), Value::Number(f64::from(dt))],
                None,
            ));
            self.soft(r)?;
        }
        Ok(())
    }

    /// An error the driver let through is reported; anything else ends
    /// the skin's Lua, and so does any failure once it has ended.
    fn soft<T>(&mut self, r: Result<T, Failure>) -> Result<(), Failure> {
        match r {
            Ok(_) => Ok(()),
            Err(Failure::Error(m) | Failure::Compile(m)) if self.failed.is_none() => {
                self.host.borrow_mut().warn(m);
                Ok(())
            }
            Err(f) => Err(f),
        }
    }
}

/// Runs a future that never waits (no [`Pause`]) to its end.
pub fn now<T>(f: impl Future<Output = Result<T, Failure>>) -> Result<T, Failure> {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(r) => r,
        Poll::Pending => Err(Failure::Error("the load waited without a pause".into())),
    }
}

fn built_in(message: String) -> Element {
    Element {
        built: Built::BuiltIn,
        notes: vec![message],
    }
}

/// Builds every element a skin's Lua defines, or says why its Lua could
/// not run (the caller then builds natively).
pub fn load(
    skin: Skin<'static>,
    env: Env,
    budget: LoadBudget,
    clock: Box<dyn FnMut() -> f64>,
) -> Result<LuaSkin, Failure> {
    LuaSkin::new(skin, env, Settings::default(), budget, clock)
}

#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]
mod tests;
