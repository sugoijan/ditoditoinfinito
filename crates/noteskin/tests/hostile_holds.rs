//! How long a hostile skin's Lua can hold the thread it runs on in one
//! go (round LT, `docs/plans/lua.md`, "Slowness is not the skin's"): at
//! load, run straight through (a thread of its own, a test) or in turns
//! (the web's page, desktop's window: `ddi_noteskin::lua::Pause`), and in
//! a play's frame. What is held to is counted in work (the fuel run
//! between two of the host's turns, the same on every machine); the time
//! it took here is printed (`--nocapture`) for the plan's table.
//!
//! The skins: one whose tap note loops forever as it loads, one whose
//! every element costs a little under a slice of fuel (many small calls,
//! which a turn per call's slice never gave the host a turn between), and
//! one whose receptor's update function loops forever in a frame.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ddi_lua::{Failure, Settings};
use ddi_noteskin::build::{Images, Textures};
use ddi_noteskin::load::ENGINE_ELEMENTS;
use ddi_noteskin::lua::{
    Env, FrameBudget, LOAD_SLICE, LoadBudget, LuaSkin, Pause, Position, load, now,
};
use ddi_noteskin::{Button, Dir, Folder, Skin};

struct AnySize;

impl Images for AnySize {
    fn size(&self, _: Dir, _: &str) -> Option<(u32, u32)> {
        Some((64, 64))
    }
    fn max_size(&self) -> u32 {
        4096
    }
}

fn skin(name: &str, files: &[(&str, &str)]) -> Skin<'static> {
    let folders = vec![Folder {
        game: "dance".into(),
        name: name.into(),
        files: files.iter().map(|(n, _)| n.to_string()).collect(),
        texts: files
            .iter()
            .map(|(n, t)| (n.to_string(), t.to_string()))
            .collect(),
    }];
    Skin::load(&folders, "dance", name).unwrap().into_owned()
}

/// A skin whose `Load` spends a loop of `n` steps on every element.
fn busy(n: u32) -> Skin<'static> {
    let chain = format!(
        "local ret = ... or {{}}\n\
         local oldLoad = ret.Load\n\
         ret.Load = function()\n\
           local x = 0\n\
           for i = 1, {n} do x = x + i end\n\
           return oldLoad()\n\
         end\n\
         return ret\n"
    );
    skin(
        "busy",
        &[
            ("metrics.ini", "[Global]\nFallbackNoteSkin=default\n"),
            ("NoteSkin.lua", &chain),
        ],
    )
}

fn looping() -> Skin<'static> {
    skin(
        "loop",
        &[
            ("metrics.ini", "[Global]\nFallbackNoteSkin=default\n"),
            ("Down Tap Note.lua", "while true do end\n"),
        ],
    )
}

/// What a load held: the most of the VM's steps (a thousand fuel each,
/// `ddi_lua::Settings::step_fuel`, counted by the clock's readings, one a
/// step and a few a call) and the longest time between two of the host's
/// turns (from the start and to the end too), and how it ended.
#[derive(Debug)]
struct Held {
    steps: u64,
    time: Duration,
    turns: u32,
    total: Duration,
    fuel: u64,
    ended: Result<(), Failure>,
}

/// Loads `skin`'s every element on the four dance buttons, round after
/// round until it stops (eight rounds at most), in turns when
/// `turns`, on the real clock.
fn hold(skin: Skin<'static>, turns: bool) -> Held {
    let start = Instant::now();
    let readings = Rc::new(Cell::new(0u64));
    let counted = readings.clone();
    let clock = Box::new(move || {
        counted.set(counted.get() + 1);
        start.elapsed().as_secs_f64()
    });
    // At each turn: the readings and the time since the last, the most
    // of each kept.
    let marks = Rc::new(RefCell::new((0u64, Instant::now(), 0u64, Duration::ZERO, 0u32)));
    let (r, m) = (readings.clone(), marks.clone());
    let mut pause = move || -> Pin<Box<dyn Future<Output = ()>>> {
        let mut m = m.borrow_mut();
        let now = r.get();
        m.2 = m.2.max(now - m.0);
        m.3 = m.3.max(m.1.elapsed());
        m.0 = now;
        m.1 = Instant::now();
        m.4 += 1;
        Box::pin(std::future::ready(()))
    };
    let mut pause_ref: Option<&mut Pause> = turns.then_some(&mut pause as &mut Pause);
    let began = Instant::now();
    let lua = now(LuaSkin::new_sliced(
        skin,
        Env::default(),
        Settings::default(),
        LoadBudget::default(),
        clock,
        pause_ref.as_deref_mut(),
    ));
    let mut ended = Ok(());
    let mut fuel = 0;
    match lua {
        Err(e) => ended = Err(e),
        Ok(mut lua) => {
            let mut textures = Textures::default();
            // Round after round (eight at most) until the fuel runs out.
            let buttons = [Button::Left, Button::Down, Button::Up, Button::Right];
            'all: for button in buttons.iter().cycle().take(32).copied() {
                for element in ENGINE_ELEMENTS {
                    let r = now(lua.element_sliced(
                        button,
                        element,
                        &mut textures,
                        &AnySize,
                        pause_ref.as_deref_mut(),
                    ));
                    if let Err(e) = r {
                        ended = Err(e);
                        break 'all;
                    }
                }
            }
            fuel = lua.fuel_used();
        }
    }
    let total = began.elapsed();
    let m = marks.borrow();
    // From the last turn to the end.
    Held {
        steps: m.2.max(readings.get() - m.0),
        time: m.3.max(m.1.elapsed().min(total)),
        turns: m.4,
        total,
        fuel,
        ended,
    }
}

/// A little under a slice of fuel an element, as `busy` spends it.
fn under_a_slice() -> u32 {
    let mut lua = load(
        busy(10_000),
        Env::default(),
        LoadBudget::default(),
        Box::new(|| 0.0),
    )
    .unwrap();
    let before = lua.fuel_used();
    let mut textures = Textures::default();
    now(lua.element_sliced(Button::Down, "Receptor", &mut textures, &AnySize, None)).unwrap();
    let per = (lua.fuel_used() - before).max(1);
    // 10,000 steps cost `per`; aim at nine tenths of a slice.
    (10_000 * LOAD_SLICE * 9 / 10 / per) as u32
}

#[test]
fn a_hostile_load_in_turns_holds_the_host_for_a_slice_at_most() {
    let n = under_a_slice();
    let step = u64::try_from(Settings::default().step_fuel).unwrap();
    for what in ["loops", "busy"] {
        let skin = || match what {
            "loops" => looping(),
            _ => busy(n),
        };
        let straight = hold(skin(), false);
        let held = hold(skin(), true);
        println!(
            "{what}: straight through {:?} ({} steps, {} fuel), ended {:?}; \
             in turns at most {} steps and {:?} at a time, {} turns, {:?} in all, ended {:?}",
            straight.time,
            straight.steps,
            straight.fuel,
            straight.ended,
            held.steps,
            held.time,
            held.turns,
            held.total,
            held.ended
        );
        // Stopped, and by the fuel: what the skin did, counted against it.
        assert_eq!(straight.ended, Err(Failure::Fuel), "{what}");
        assert_eq!(held.ended, Err(Failure::Fuel), "{what}");
        // In turns: a slice of fuel at a time (a step over, and a few
        // readings a call), however the work is cut into calls.
        assert!(
            held.steps <= LOAD_SLICE / step + 30,
            "{what}: {} steps in one go",
            held.steps
        );
        assert!(held.turns > 100, "{what}: {} turns", held.turns);
    }
}

#[test]
fn a_hostile_frame_ends_within_the_frames_fuel() {
    let skin = skin(
        "frame",
        &[
            ("metrics.ini", "[Global]\nFallbackNoteSkin=default\n"),
            (
                "Down Receptor.lua",
                "return Def.ActorFrame {\n\
                   InitCommand = function(self)\n\
                     self:SetUpdateFunction(function(s) while true do end end)\n\
                   end;\n\
                 }\n",
            ),
        ],
    );
    let start = Instant::now();
    let mut lua = load(
        skin,
        Env::default(),
        LoadBudget::default(),
        Box::new(move || start.elapsed().as_secs_f64()),
    )
    .unwrap();
    let mut textures = Textures::default();
    let built = lua
        .element(Button::Down, "Receptor", &mut textures, &AnySize)
        .unwrap();
    let ddi_noteskin::build::Built::Actor(tree) = built.built else {
        panic!("{:?}", built.built);
    };
    let mut tree = Box::new(tree);
    assert!(lua.reclaim(&mut tree));
    lua.begin_frame(Position::default(), FrameBudget::default());
    assert!(lua.lend(&mut tree));
    let t = Instant::now();
    let r = lua.update(tree.id, 1.0 / 60.0, &ddi_actor::Clocks::default());
    let took = t.elapsed();
    assert!(lua.reclaim(&mut tree));
    println!(
        "frame: ended {r:?} after {took:?}, {} fuel",
        lua.frame_fuel()
    );
    // Stopped by its fuel, counted against the skin.
    assert_eq!(r, Err(Failure::Fuel));
    assert!(lua.frame_fuel() <= FrameBudget::default().fuel + 2_000);
}
