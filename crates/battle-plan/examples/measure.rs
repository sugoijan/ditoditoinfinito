//! What a plan from a shared song costs (round SP): the time and the peak
//! heap of `ddi_battle_plan::share::plan_from_share` for each bundled song,
//! a large chart made here and the worst files within the bounds. Run it
//! natively and built for the server's architecture:
//!
//! ```text
//! cargo run --release -p ddi-battle-plan --example measure
//! cargo run --release -p ddi-battle-plan --example measure --target wasm32-wasip1
//! ```
//!
//! (the second under Node's WASI, `tools/wasi-run`: V8's wasm, as the
//! Worker's runtime runs it). Times are wall time on one thread, which on
//! an idle machine is the CPU time; heap is what the allocator handed out
//! at most beyond what was held before.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use ddi_battle_plan::PlanRules;
use ddi_battle_plan::share;
use ddi_chart::Song;
use ddi_library::manifest::{EntryMeta, summarize};
use ddi_room::{ChartKey, Charts, ContentId, MatchRules, SongKey};
use ddi_share_protocol::{ShareFileDoc, ShareSongDoc};

struct Counting;

static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            let now = NOW.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        NOW.fetch_sub(layout.size(), Ordering::Relaxed);
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn doc(song: &Song, chart: &str, len: usize) -> ShareSongDoc {
    let entry = summarize(
        EntryMeta {
            id: "x".into(),
            title: song.title.clone(),
            chart: chart.into(),
            music: "music.ogg".into(),
            ..Default::default()
        },
        song,
    );
    ShareSongDoc {
        record: ddi_library::share::record_of(&entry, "", 1.0, 2.0),
        files: vec![ShareFileDoc {
            path: ddi_library::share::share_path(chart),
            bytes: len as f64,
            url: String::new(),
        }],
    }
}

fn rules(adaptive: bool) -> PlanRules {
    let mut r = MatchRules::hosted();
    if adaptive {
        r.charts = Charts::Adaptive;
    }
    PlanRules::of(&r)
}

/// One plan of `bytes` (named `name`) for chart `chart` of `song`: the
/// time (ms) and the peak heap (bytes) of the whole way, from the
/// share's listing to the plan checked, and what it came to.
fn measure(name: &str, bytes: &[u8], song: &Song, chart: usize, adaptive: bool) -> (f64, usize, String) {
    let d = doc(song, name, bytes.len());
    let content = ContentId {
        song: SongKey::new("s1:0"),
        chart: ChartKey::new(song.chart_digest(chart).to_string()),
    };
    let r = rules(adaptive);
    let base = NOW.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let t = Instant::now();
    let got = share::plan_from_share(&d, &mut |_, _| Some(bytes.to_vec()), &content, &r, 7);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let peak = PEAK.load(Ordering::Relaxed) - base;
    let what = match got {
        Ok(p) => format!("plan: {} checkpoints, {} slots, {} B JSON", p.checkpoints_us.len(), p.schedule.slots.len(), serde_json::to_string(&p).map_or(0, |s| s.len())),
        Err(e) => format!("refused: {e}"),
    };
    (ms, peak, what)
}

fn report(what: &str, (ms, peak, came): (f64, usize, String)) {
    println!("{what:<58} {ms:>9.2} ms {:>8.2} MiB  {came}", peak as f64 / (1024.0 * 1024.0));
}

/// A simfile of `charts` dance-single charts (difficulties rising, meters
/// 1 to 19, so that Adaptive's ladder has every rung), the `k`th of
/// `notes * (k + 1) / charts` notes (`notes` the last's; all of them
/// together `notes * (charts + 1) / 2`), sixteenths at 180 BPM, with
/// `bpms` BPM changes.
fn simfile(charts: usize, notes: usize, bpms: usize) -> String {
    simfile_of(charts, notes, bpms, false)
}

/// [`simfile`], two notes a row where `jumps` (`notes` then counts rows).
fn simfile_of(charts: usize, notes: usize, bpms: usize, jumps: bool) -> String {
    let mut bpm = String::from("0=180");
    for k in 1..bpms {
        bpm.push_str(&format!(",{}={}", k * 2, 150 + (k * 37) % 90));
    }
    let mut s = format!("#TITLE:Made;#BPMS:{bpm};\n");
    let diffs = ["Beginner", "Easy", "Medium", "Hard", "Challenge", "Edit"];
    let rows: [&str; 4] = if jumps { ["1001", "0110", "1100", "0011"] } else { ["1000", "0100", "0010", "0001"] };
    for k in 0..charts {
        let n = notes * (k + 1) / charts;
        let mut data = String::new();
        let mut left = n;
        let measures = n.div_ceil(16).max(1);
        for m in 0..measures {
            if m > 0 {
                data.push_str(",\n");
            }
            for r in 0..16 {
                data.push_str(if left > 0 { rows[(r + m) % rows.len()] } else { "0000" });
                data.push('\n');
                left = left.saturating_sub(1);
            }
        }
        s.push_str(&format!(
            "#NOTES:\n dance-single:\n k{k}:\n {}:\n {}:\n 0,0,0,0,0:\n{data};\n",
            diffs[k % diffs.len()],
            1 + (k * 18) / charts.max(1),
        ));
    }
    s
}

/// Where one plan's time and heap go: reading the song, finding the
/// chart, Adaptive's ladder, the plan.
fn parts(what: &str, text: &str, chart: usize) {
    let step = |name: &str, f: &mut dyn FnMut()| {
        let base = NOW.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let t = Instant::now();
        f();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        println!("  {what}: {name:<12} {ms:>9.2} ms {:>8.2} MiB", (PEAK.load(Ordering::Relaxed) - base) as f64 / 1048576.0);
    };
    let mut song = None;
    step("read", &mut || song = ddi_library::scan::parse_simfile(text, "sm").ok());
    let song = song.unwrap();
    let mut found = None;
    step("find", &mut || found = share::chart_of(&song, &song.chart_digest(chart).to_string()));
    let mut ladder = Vec::new();
    step("ladder", &mut || ladder = ddi_engine::cpu::planned_ladder(&song, chart).into_iter().map(|r| r.chart).collect());
    println!("  {what}: {} charts, ladder of {}", song.charts.len(), ladder.len());
    step("plan", &mut || {
        let _ = ddi_battle_plan::plan(&song, chart, &rules(true), 7);
    });
}

fn main() {
    if std::env::args().any(|a| a == "--parts") {
        parts("400 charts", &simfile(400, 200, 1), 399);
        parts("12 charts", &simfile(12, 30_000, 1), 11);
        parts("6 charts", &simfile(6, 10_000, 1), 5);
        return;
    }
    println!("{:<58} {:>12} {:>12}", "case", "time", "peak heap");
    for (name, file, bytes) in [
        ("beatucada", "Beatucada.ssc", &include_bytes!("../../../assets/songs/beatucada/Beatucada.ssc")[..]),
        ("into-my-dream", "Into My Dream.ssc", &include_bytes!("../../../assets/songs/into-my-dream/Into My Dream.ssc")[..]),
        (
            "some-things-must",
            "Some Things Must (OutFox Edit).ssc",
            &include_bytes!("../../../assets/songs/some-things-must/Some Things Must (OutFox Edit).ssc")[..],
        ),
        ("sweeteners", "Sweeteners.ssc", &include_bytes!("../../../assets/songs/sweeteners/Sweeteners.ssc")[..]),
    ] {
        let song = ddi_library::scan::parse_simfile(&String::from_utf8_lossy(bytes), "ssc").unwrap();
        // Every chart, both chart rules: the slowest and the heaviest.
        let mut worst = (0.0, 0, String::new());
        let mut total = 0.0;
        for c in 0..song.charts.len() {
            for adaptive in [false, true] {
                let m = measure(file, bytes, &song, c, adaptive);
                total += m.0;
                if m.0 > worst.0 {
                    worst = (m.0, worst.1.max(m.1), format!("chart {c}{}: {}", if adaptive { " adaptive" } else { "" }, m.2));
                } else {
                    worst.1 = worst.1.max(m.1);
                }
            }
        }
        report(
            &format!("{name} ({} charts, {} KB; slowest of {})", song.charts.len(), bytes.len() / 1024, 2 * song.charts.len()),
            worst,
        );
        println!("{:<58} {total:>9.2} ms", "  every chart under both rules, together");
    }
    let cases: Vec<(String, String, usize, bool)> = vec![
        ("10,000-note chart, 5 rungs (35,000 notes), Adaptive".into(), simfile(6, 10_000, 1), 5, true),
        ("10,000-note chart, 6 charts, As picked".into(), simfile(6, 10_000, 1), 5, false),
        ("10,000-note chart, 5 rungs, 2,000 BPM changes, Adaptive".into(), simfile(6, 10_000, 2_000), 5, true),
        // At the bounds: every note the planner takes, over the most rungs.
        ("bound: 17 charts, 16 rungs, 39,996 notes, Adaptive".into(), simfile(17, 4_444, 1), 16, true),
        ("one chart of 40,000 notes, one BPM (refused)".into(), simfile_of(1, 20_000, 1, true), 0, true),
        ("one chart of 10,000 notes, one BPM".into(), simfile_of(1, 5_000, 1, true), 0, true),
        // At the plan's work: notes x (checkpoints + timing events).
        ("bound: one chart of 26,000 notes over 813 checkpoints".into(), simfile_of(1, 13_000, 1, true), 0, true),
        ("bound: one chart of 7,800 notes, 2,048 BPM changes".into(), simfile(1, 7_800, 2_048), 0, true),
        ("bound: one chart of 36,000 notes, 220 BPM changes".into(), simfile_of(1, 9_000, 220, false), 0, true),
        ("bound: 17 charts, 16 rungs, 39,996 notes, 300 BPMs".into(), simfile(17, 4_444, 300), 16, true),
        ("hostile: one chart of 40,000 notes, 30,000 BPM changes".into(), simfile(1, 40_000, 30_000), 0, true),
        ("hostile: 100,000 notes, 12 charts (refused)".into(), simfile(12, 30_000, 1), 11, true),
        ("hostile: 400 charts of 200 notes (refused)".into(), simfile(400, 200, 1), 399, true),
    ];
    for (what, text, chart, adaptive) in cases {
        let song = ddi_library::scan::parse_simfile(&text, "sm").unwrap();
        let chart = (0..song.charts.len())
            .filter(|&c| song.charts[c].derivation.is_none())
            .nth(chart)
            .unwrap_or(0);
        report(&format!("{what} ({} KB)", text.len() / 1024), measure("made.sm", text.as_bytes(), &song, chart, adaptive));
    }
    // The bound's size of junk, of a chart padded with comments, and of
    // the densest notes a byte can carry (refused once read: too many).
    let max = share::MAX_CHART_BYTES as usize;
    let mut junk = Vec::with_capacity(max);
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    while junk.len() < max {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        junk.push(x as u8);
    }
    let dummy = ddi_library::scan::parse_simfile(&simfile(1, 16, 1), "sm").unwrap();
    report("hostile: the bound's size of random bytes as a simfile", measure("made.sm", &junk, &dummy, 0, true));
    let padded = simfile(6, 10_000, 1) + &"//\n".repeat((max - 400_000) / 3);
    let song = ddi_library::scan::parse_simfile(&padded, "sm").unwrap();
    report(&format!("hostile: 10,000-note charts padded to {} KB", padded.len() / 1024), measure("made.sm", padded.as_bytes(), &song, 5, true));
    for kb in [512usize, 1024, 2048, max / 1024] {
        let rows = (kb * 1024 - 100) / 5;
        let dense = format!("#BPMS:0=120;#NOTES:dance-single:a:Hard:9:0,0,0,0,0:\n{};", "1111\n".repeat(rows));
        report(&format!("hostile: {kb} KB of jumps, {} notes (refused)", rows * 4), measure("made.sm", dense.as_bytes(), &dummy, 0, true));
    }
    // A chart's shortest rows, one note each; the smallest charts, and the
    // smallest pieces (counted before the file is read, `share::census`).
    let rows = format!("#BPMS:0=120;#NOTES:dance-single:a:Hard:9:0,0,0,0,0:\n{};", "1\n".repeat((max - 100) / 2));
    report("hostile: the bound's size of one-note rows (refused)", measure("made.sm", rows.as_bytes(), &dummy, 0, true));
    let tiny = "#NOTES:pump-single::Hard:1::10000;".repeat(max / 34);
    report(&format!("hostile: {} charts of one note (refused)", max / 34), measure("made.sm", tiny.as_bytes(), &dummy, 0, true));
    let tags = "#X;".repeat(max / 3);
    report("hostile: the bound's size of empty tags (refused)", measure("made.sm", tags.as_bytes(), &dummy, 0, true));
    let changes = format!("#BGCHANGES:{};", "1=a,".repeat(share::MAX_SIMFILE_PIECES - 10));
    report("hostile: background changes at the pieces' bound", measure("made.sm", changes.as_bytes(), &dummy, 0, true));
    // An FFR level at its bound, as stored and in place, made of the
    // smallest values (refused: no notes).
    let level = share::MAX_LEVEL_BYTES as usize;
    for (name, text) in [
        ("chart.beatbox", format!(r#"{{"musicFrame":0,"beatBox":[{}0]}}"#, "0,".repeat((level - 40) / 2))),
        ("my beatbox.txt", format!("[{}0]", "0,".repeat((level - 4) / 2))),
    ] {
        report(&format!("hostile: an FFR level of zeros at its bound, {name}"), measure(name, text.as_bytes(), &dummy, 0, true));
    }
    // A SWF whose zlib inflates to the reader's own bound (256 MiB), read
    // as a device reads a level in place: why the server reads none.
    let bomb = {
        let mut out = b"CWS\x0a".to_vec();
        out.extend_from_slice(&(ddi_library::swf::MAX_SIZE as u32 + 8).to_le_bytes());
        out.extend_from_slice(&miniz_oxide::deflate::compress_to_vec_zlib(&vec![0u8; ddi_library::swf::MAX_SIZE], 10));
        out
    };
    let base = NOW.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let t = Instant::now();
    let got = ddi_library::ffr::chart_song(ddi_library::path::RelPath::new("level.swf"), &bomb, "t").map(|s| s.charts.len());
    report(
        &format!("SWF level, {} KB inflating to 256 MiB (not read on the server)", bomb.len() / 1024),
        (t.elapsed().as_secs_f64() * 1e3, PEAK.load(Ordering::Relaxed) - base, format!("{got:?}")),
    );
    // A Dancing☆Onigiri work stored with its fields: one song, a long
    // chart of each of its keys' lanes.
    let notes: Vec<String> = (0..20_000).map(|i| (300 + 12 * i).to_string()).collect();
    let lanes = ["left", "down", "up", "right", "space"];
    let mut dos = String::from("|musicTitle=A,x|musicUrl=a.ogg|musicNo=0|difData=5,E|");
    let notes: Vec<String> = notes[..7_500].to_vec();
    for l in lanes {
        dos.push_str(&format!("{l}_data={}|", notes.join(",")));
    }
    let fields = ddi_chart::formats::danoni::Dos::parse(&dos, Default::default());
    let (_, json) = ddi_library::danoni::SharedWork::new(&fields).stored().unwrap();
    let text = format!(r#"{{"music":0,"fields":{}}}"#, &json[10..json.len() - 1]);
    let song = ddi_library::danoni::StoredWork::parse(&text).unwrap().song(None).unwrap();
    report(
        &format!("stored work at its bound, 37,500 notes ({} KB)", text.len() / 1024),
        measure("chart.danoni", text.as_bytes(), &song, 0, true),
    );
}
