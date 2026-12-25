//! What the web's opening decides, pinned over a table of cases
//! (`cases.txt`, written again with `DDI_WRITE_OPENING=1`): each case a
//! run of the glue's calls as the page makes them (the app's steps, the
//! first UI host's frames at 60 Hz from its first, the preload's
//! loads, the caps' timers), traced as the page sees it: the bar as
//! reported (never back: the page keeps the highest), the caps armed,
//! whether the skin is waited for, when the shell is told to fade and
//! why, what is remembered, and when the screens come in (the page's
//! fill after).

use super::*;

const FRAME: f64 = 1000.0 / 60.0;
/// The end of a run, ms.
const END: f64 = 20_000.0;

#[derive(Clone, Copy, Debug)]
enum Ev {
    /// The play route's prompt is expected (`boot::expect_host`).
    Expect,
    /// A face or the device in.
    Step,
    /// The first UI host's first frame: the preload begins, frames run.
    Host,
    Manifest,
    /// The skins' index in, the waited skin's files' bytes then asked for.
    Index(u64),
    SkinIn,
    Fetched {
        begun: u64,
        fetched: u64,
    },
    Drawn(u32),
    Textures {
        requested: usize,
        decoded: usize,
    },
    Settled(bool),
    /// The play route's song failed: no prompt comes.
    Fail,
}

#[derive(Clone, Debug)]
struct Case {
    name: String,
    /// The faces and the device.
    steps: usize,
    /// UI hosts up when the steps are done.
    hosts: usize,
    bandwidth: Option<f64>,
    remembered: Option<(u32, u64)>,
    /// The page's fill once told to fade (0 under reduced motion).
    fill: f64,
    events: Vec<(f64, Ev)>,
}

impl Case {
    fn new(name: impl Into<String>, events: Vec<(f64, Ev)>) -> Case {
        Case {
            name: name.into(),
            steps: 3,
            hosts: 1,
            bandwidth: None,
            remembered: None,
            fill: 240.0,
            events,
        }
    }
}

/// A case's trace as it is written: the bar as the page keeps it (the
/// highest reported, to a millionth), and the caps' timers.
struct Trace {
    lines: Vec<String>,
    bar: f64,
    timers: Vec<f64>,
    ready: bool,
}

impl Trace {
    /// What a call decided at `t`, the fade's reason `why`.
    fn out(&mut self, o: &Opening, t: f64, why: &str, r: Out, c: &Case, f: &FrameIn) {
        if let Some(p) = r.progress {
            let shown = (p * 1e6).round() / 1e6;
            if shown > self.bar {
                self.bar = shown;
                self.lines.push(format!("{t:.1} bar {shown:.6}"));
            }
        }
        if let Some((d, b)) = r.remember {
            self.lines.push(format!("{t:.1} remember {d} {b}"));
        }
        if let Some(ms) = r.arm {
            self.lines.push(format!("{t:.1} arm {ms}"));
            self.timers.push(t + ms);
        }
        if r.ready {
            let plan = match o.plan(t, f.fetched, 0) {
                Some((b, own)) => format!("plan {b} {own:.0}"),
                None => "no plan".into(),
            };
            self.lines.push(format!("{t:.1} ready {why} {plan}"));
            self.lines.push(format!("{:.1} revealed", t + c.fill));
            self.ready = true;
        }
    }
}

/// The trace of a case: its events in their order, then at an equal
/// time the caps' timers, then the host's frame.
fn run(c: &Case) -> String {
    let mut o = Opening::default();
    let mut tr = Trace {
        lines: Vec::new(),
        bar: -1.0,
        timers: vec![o.begin(0.0, c.steps)],
        ready: false,
    };
    let mut f = FrameIn::default();
    let mut host: Option<f64> = None;
    let mut waited = None;
    let mut events = c.events.clone();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut next_event = 0;
    let mut frame_n = 0u32;
    loop {
        let te = events.get(next_event).map(|e| e.0);
        let tt = tr.timers.iter().copied().reduce(f64::min);
        let tf = host
            .filter(|_| !tr.ready || waited.is_none())
            .map(|h| h + f64::from(frame_n) * FRAME);
        let Some(t) = [te, tt, tf].into_iter().flatten().reduce(f64::min) else {
            break;
        };
        if t > END {
            break;
        }
        if te == Some(t) {
            let (_, ev) = events[next_event];
            next_event += 1;
            match ev {
                Ev::Expect => o.expect_host(),
                Ev::Step => {
                    let r = o.step_done(t, c.hosts);
                    tr.out(&o, t, "at once", r, c, &f);
                }
                Ev::Host => {
                    if host.is_none() {
                        host = Some(t);
                    }
                }
                Ev::Manifest => o.manifest_in(),
                Ev::Index(bytes) => o.index_in(waited.filter(|w| *w).map(|_| bytes)),
                Ev::SkinIn => f.skin_in = true,
                Ev::Fetched { begun, fetched } => {
                    f.fetch_begun = begun;
                    f.fetched = fetched;
                }
                Ev::Drawn(n) => f.drawn = n,
                Ev::Textures { requested, decoded } => {
                    f.requested = requested;
                    f.decoded = decoded;
                }
                Ev::Settled(s) => f.settled = s,
                Ev::Fail => {
                    let r = o.fail(t);
                    tr.out(&o, t, "failed", r, c, &f);
                }
            }
            continue;
        }
        if tt == Some(t) {
            let i = tr.timers.iter().position(|x| *x == t).unwrap();
            let at = tr.timers.swap_remove(i);
            let r = o.cap(t, at);
            tr.out(&o, t, "cap", r, c, &f);
            continue;
        }
        // A frame of the first host: the preload on the first, then the
        // shell's wait while it lasts.
        frame_n += 1;
        if waited.is_none() {
            let p = PreloadIn {
                bandwidth: c.bandwidth,
                remembered: c.remembered,
                bytes_at: f.fetched,
                draws_at: f.drawn,
                texture_bytes_at: 0,
            };
            let w = o.preload(t, p);
            let word = if w { "waited" } else { "not waited" };
            tr.lines.push(format!("{t:.1} skin {word}"));
            waited = Some(w);
        }
        if o.waiting() {
            let r = o.frame(t, f);
            tr.out(&o, t, "settled", r, c, &f);
        }
    }
    if !tr.ready {
        tr.lines.push("never ready".into());
    }
    tr.lines.join("\n")
}

/// A case's events from `Host` on, shifted by `at`.
fn after(at: f64, evs: &[(f64, Ev)]) -> Vec<(f64, Ev)> {
    evs.iter().map(|(t, e)| (at + t, *e)).collect()
}

/// The menu's ordinary start: two faces and the device, then the first
/// host's frame; the preload's parts as listed.
fn menu(parts: &[(f64, Ev)]) -> Vec<(f64, Ev)> {
    let mut v = vec![
        (20.0, Ev::Step),
        (30.0, Ev::Step),
        (40.0, Ev::Step),
        (50.0, Ev::Host),
        (
            50.0,
            Ev::Textures {
                requested: 9,
                decoded: 0,
            },
        ),
    ];
    v.extend(after(50.0, parts));
    v
}

/// The five parts the first screen waits for, each at its time.
fn five(times: [f64; 5]) -> Vec<(f64, Ev)> {
    let [m, i, s, x, r] = times;
    let mut v = Vec::new();
    if m.is_finite() {
        v.push((m, Ev::Manifest));
    }
    if i.is_finite() {
        v.push((i, Ev::Index(3_000_000)));
    }
    if s.is_finite() {
        v.push((s, Ev::SkinIn));
    }
    if x.is_finite() {
        v.push((
            x,
            Ev::Textures {
                requested: 9,
                decoded: 9,
            },
        ));
    }
    if r.is_finite() {
        v.push((r, Ev::Settled(true)));
    }
    v
}

const NAMES: [&str; 5] = ["manifest", "index", "skin", "textures", "settled"];

fn permutations(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for p in permutations(n - 1) {
        for i in 0..=p.len() {
            let mut q = p.clone();
            q.insert(i, n - 1);
            out.push(q);
        }
    }
    out
}

fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    // Each order of the five parts, 100 ms apart.
    let mut orders = permutations(5);
    orders.sort();
    for order in orders {
        let mut times = [0.0; 5];
        for (k, part) in order.iter().enumerate() {
            times[*part] = 100.0 * (k as f64 + 1.0);
        }
        let name = order
            .iter()
            .map(|p| NAMES[*p])
            .collect::<Vec<_>>()
            .join(",");
        cases.push(Case::new(format!("order {name}"), menu(&five(times))));
    }
    // Each part late (past the skin's wait, past the app's cap) or never.
    for (k, part) in NAMES.iter().enumerate() {
        for (word, late) in [
            ("late 5s", 5000.0),
            ("late 9s", 9000.0),
            ("never", f64::INFINITY),
        ] {
            let mut times = [100.0, 200.0, 300.0, 400.0, 500.0];
            times[k] = late;
            cases.push(Case::new(format!("{part} {word}"), menu(&five(times))));
        }
    }
    // A face or the device late or never; the steps after the host's
    // first frame; no device at all.
    let parts = five([100.0, 200.0, 300.0, 400.0, 500.0]);
    for (word, late) in [
        ("late 2s", 2000.0),
        ("late 9s", 9000.0),
        ("never", f64::INFINITY),
    ] {
        let mut evs = menu(&parts);
        evs.retain(|(t, e)| !(matches!(e, Ev::Step) && *t == 30.0));
        if late.is_finite() {
            evs.push((late, Ev::Step));
        }
        cases.push(Case::new(format!("a face {word}"), evs));
    }
    let mut evs = vec![
        (50.0, Ev::Host),
        (
            50.0,
            Ev::Textures {
                requested: 9,
                decoded: 0,
            },
        ),
        (400.0, Ev::Step),
        (900.0, Ev::Step),
        (1200.0, Ev::Step),
    ];
    evs.extend(after(50.0, &parts));
    cases.push(Case::new("steps after the host", evs));
    let mut evs = menu(&parts);
    evs.retain(|(_, e)| !matches!(e, Ev::Step));
    evs.push((20.0, Ev::Step));
    evs.push((30.0, Ev::Step));
    cases.push(Case::new("no device", evs));
    // Faces: none, one, three.
    for faces in [0usize, 1, 3] {
        let mut evs: Vec<(f64, Ev)> = (0..=faces)
            .map(|k| (10.0 * (k as f64 + 1.0), Ev::Step))
            .collect();
        evs.push((50.0, Ev::Host));
        evs.push((
            50.0,
            Ev::Textures {
                requested: 9,
                decoded: 0,
            },
        ));
        evs.extend(after(50.0, &parts));
        let mut c = Case::new(format!("{faces} faces"), evs);
        c.steps = faces + 1;
        cases.push(c);
    }
    // The skin's load measured on its way: its files and drawings.
    let progress = [
        (100.0, Ev::Manifest),
        (200.0, Ev::Index(3_000_000)),
        (
            250.0,
            Ev::Textures {
                requested: 9,
                decoded: 9,
            },
        ),
        (
            300.0,
            Ev::Fetched {
                begun: 3_000_000,
                fetched: 1_000_000,
            },
        ),
        (
            500.0,
            Ev::Fetched {
                begun: 3_000_000,
                fetched: 3_000_000,
            },
        ),
        (700.0, Ev::Drawn(200)),
        (900.0, Ev::Drawn(500)),
        (950.0, Ev::Settled(true)),
        (1100.0, Ev::SkinIn),
    ];
    cases.push(Case::new("skin on its way", menu(&progress)));
    let mut c = Case::new("skin on its way remembered", menu(&progress));
    c.remembered = Some((520, 2_900_000));
    cases.push(c);
    // A slow link: the skin not waited for (a guess, then remembered).
    for (word, bw, remembered) in [
        ("slow link", 200_000.0, None),
        (
            "slow link remembered",
            200_000.0,
            Some((300u32, 1_000_000u64)),
        ),
        ("fast link", 50_000_000.0, None),
        ("link at the edge", 2_900_000.0, None),
    ] {
        let mut c = Case::new(word, menu(&five([100.0, 900.0, 6000.0, 400.0, 500.0])));
        c.bandwidth = Some(bw);
        c.remembered = remembered;
        cases.push(c);
    }
    // The skin's wait running out before the index, which then sizes it
    // larger or smaller than the guess.
    for (word, bytes) in [("larger", 9_000_000u64), ("smaller", 1_000_000)] {
        let evs = vec![
            (100.0, Ev::Manifest),
            (
                200.0,
                Ev::Textures {
                    requested: 9,
                    decoded: 9,
                },
            ),
            (300.0, Ev::Settled(true)),
            (4500.0, Ev::Index(bytes)),
            (6000.0, Ev::SkinIn),
        ];
        cases.push(Case::new(
            format!("skin's wait out before the index, {word}"),
            menu(&evs),
        ));
    }
    // Textures asked for after the first (the bar's report going back).
    let evs = vec![
        (100.0, Ev::Manifest),
        (200.0, Ev::Index(3_000_000)),
        (
            300.0,
            Ev::Textures {
                requested: 9,
                decoded: 9,
            },
        ),
        (
            350.0,
            Ev::Textures {
                requested: 14,
                decoded: 9,
            },
        ),
        (500.0, Ev::SkinIn),
        (600.0, Ev::Settled(true)),
        (
            700.0,
            Ev::Textures {
                requested: 14,
                decoded: 14,
            },
        ),
    ];
    cases.push(Case::new("textures asked for later", menu(&evs)));
    // The screen moving again after it rested.
    let evs = vec![
        (100.0, Ev::Manifest),
        (200.0, Ev::Index(3_000_000)),
        (300.0, Ev::Settled(true)),
        (350.0, Ev::Settled(false)),
        (500.0, Ev::SkinIn),
        (
            600.0,
            Ev::Textures {
                requested: 9,
                decoded: 9,
            },
        ),
        (800.0, Ev::Settled(true)),
    ];
    cases.push(Case::new("unsettled again", menu(&evs)));
    // Reduced motion: the page's fill none.
    let mut c = Case::new("reduced motion", menu(&parts));
    c.fill = 0.0;
    cases.push(c);
    // A plain page: no UI host, none expected.
    let mut c = Case::new(
        "no host",
        vec![(20.0, Ev::Step), (30.0, Ev::Step), (40.0, Ev::Step)],
    );
    c.hosts = 0;
    cases.push(c);
    // The play route: a prompt expected, its host after the song loads.
    for (word, host_at, skin_at) in [
        ("prompt", 300.0, 1500.0),
        ("prompt slow skin", 300.0, 7000.0),
        ("prompt skin past the app's cap", 300.0, 9500.0),
        ("prompt late", 6000.0, 6500.0),
    ] {
        let mut evs = vec![
            (0.0, Ev::Expect),
            (20.0, Ev::Step),
            (30.0, Ev::Step),
            (40.0, Ev::Step),
            (host_at, Ev::Host),
            (
                host_at,
                Ev::Textures {
                    requested: 12,
                    decoded: 0,
                },
            ),
        ];
        evs.extend(after(
            host_at,
            &[
                (100.0, Ev::Manifest),
                (200.0, Ev::Index(5_000_000)),
                (
                    300.0,
                    Ev::Textures {
                        requested: 12,
                        decoded: 12,
                    },
                ),
                (400.0, Ev::Settled(true)),
            ],
        ));
        evs.push((skin_at, Ev::SkinIn));
        let mut c = Case::new(word, evs);
        c.hosts = 0;
        cases.push(c.clone());
        // The same on a slow link: the skin not waited for.
        let mut slow = c;
        slow.name = format!("{word} slow link");
        slow.bandwidth = Some(300_000.0);
        cases.push(slow);
    }
    // The play route's song failing: no prompt comes.
    let mut c = Case::new(
        "prompt fails",
        vec![
            (0.0, Ev::Expect),
            (20.0, Ev::Step),
            (30.0, Ev::Step),
            (40.0, Ev::Step),
            (900.0, Ev::Fail),
        ],
    );
    c.hosts = 0;
    cases.push(c);
    let mut c = Case::new(
        "fails before the steps",
        vec![
            (0.0, Ev::Expect),
            (10.0, Ev::Fail),
            (20.0, Ev::Step),
            (30.0, Ev::Step),
            (40.0, Ev::Step),
        ],
    );
    c.hosts = 0;
    cases.push(c);
    cases
}

fn traces() -> String {
    cases()
        .iter()
        .map(|c| format!("== {}\n{}\n", c.name, run(c)))
        .collect()
}

/// The table: what the web's opening decided when it was pinned
/// (`cases.txt`).
#[test]
fn the_opening_decides_as_pinned() {
    let now = traces();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/opening/cases.txt");
    if std::env::var_os("DDI_WRITE_OPENING").is_some() {
        std::fs::write(path, &now).unwrap();
        return;
    }
    let pinned = std::fs::read_to_string(path).unwrap();
    for (a, b) in pinned.split("\n== ").zip(now.split("\n== ")) {
        assert_eq!(a, b, "a case decides otherwise");
    }
    assert_eq!(pinned, now);
}

/// Every case: the bar as reported never past 1, the shell told to fade
/// once, by the app's cap at the latest wherever the app started.
#[test]
fn every_case_fades_once_by_the_cap() {
    for c in cases() {
        let t = run(&c);
        let ready: Vec<&str> = t.lines().filter(|l| l.contains(" ready ")).collect();
        assert!(ready.len() <= 1, "{}: {t}", c.name);
        if let Some(line) = ready.first() {
            let at: f64 = line.split(' ').next().unwrap().parse().unwrap();
            assert!(at <= APP_CAP_MS, "{}: {line}", c.name);
        } else {
            panic!("{}: never ready\n{t}", c.name);
        }
        for l in t.lines().filter(|l| l.contains(" bar ")) {
            let v: f64 = l.rsplit(' ').next().unwrap().parse().unwrap();
            assert!((0.0..=1.0).contains(&v), "{}: {l}", c.name);
        }
    }
}

/// The shell is looked at again only while it fades: never where the page
/// has none or no style of it, nor under the box that says the page
/// cannot go on, whatever its opacity.
#[test]
fn the_shell_is_looked_at_again_only_while_it_fades() {
    assert_eq!(Shell::seen(Some((false, "1"))), Shell::Fading);
    assert_eq!(Shell::seen(Some((false, "0.0164932"))), Shell::Fading);
    assert_eq!(Shell::seen(Some((false, "0"))), Shell::Faded);
    for gone in [
        None,
        Some((false, "")),
        Some((true, "1")),
        Some((true, "0")),
    ] {
        assert_eq!(Shell::seen(gone), Shell::Gone, "{gone:?}");
    }
}
