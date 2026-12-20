//! The app's start measured without a window (`DDI_START_LOG=1`,
//! `ddi_desktop::start_log`; plan `desktop`, "The app's
//! opening"): the window's run's own steps before its event loop
//! (`ddi_desktop::prepare`, `start_beside`), then an offscreen device in
//! the window's place and frames drawn as a window's are (never waiting
//! for an image), on the wall clock at 60 a second, the loop's turn
//! between them, for `--for S` seconds (10). What a window adds (the
//! window, its surface, its present, the display link) is not here: the
//! app's own run logs it with the same variable.
//!
//! ```text
//! DDI_HOME=… DDI_START_LOG=1 cargo run -p ddi-desktop --example start_timeline -- --silent [--for S] [--select-at S] [--probe-fonts] [app flags…]
//! DDI_HOME=… cargo run -p ddi-desktop --example start_timeline -- --make-plays N
//! ```
//!
//! `--select-at S` presses Enter twice S seconds in (the first press
//! focuses Freeplay, the second opens song select), to see the list come.
//! `--probe-fonts`, after the run: the bundled faces and the system's
//! read apart. `--probe-audio`, after the run: the system's default output
//! device and its configuration asked for, as the sound's opening does
//! first; no stream is opened and nothing is heard (the stream's own
//! opening is left to a run with sound). `--make-plays N` writes N kept plays of a bundled song
//! into the home's history (judged now, as a long history would be) and
//! ends. A `DDI_HOME` is required: never the player's folders.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ddi_desktop::{Prepared, gpu, start_log};

fn main() {
    start_log::init();
    if std::env::var_os("DDI_HOME").is_none_or(|h| h.is_empty()) {
        eprintln!("start_timeline: set DDI_HOME (a scratch folder)");
        std::process::exit(2);
    }
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |flag: &str, value: bool| -> Option<String> {
        let i = args.iter().position(|a| a == flag)?;
        let v = if value { args.get(i + 1).cloned() } else { Some(String::new()) };
        args.drain(i..(i + 1 + usize::from(value)).min(args.len()));
        v
    };
    if let Some(n) = take("--make-plays", true) {
        let n: usize = n.parse().expect("--make-plays takes a number");
        make_plays(n);
        return;
    }
    let seconds: f64 = take("--for", true).map_or(10.0, |s| s.parse().expect("--for takes seconds"));
    let select_at: Option<f64> = take("--select-at", true).map(|s| s.parse().expect("--select-at takes seconds"));
    let probe_fonts = take("--probe-fonts", false).is_some();
    let probe_audio = take("--probe-audio", false).is_some();
    let Some(Prepared { mut shell, .. }) = ddi_desktop::prepare(&args) else {
        return;
    };
    // The fonts' thread, as the app's run starts it after its settings.
    ddi_desktop::fonts::start(ddi_l10n::current());
    let woke = Arc::new(AtomicBool::new(false));
    {
        let woke = woke.clone();
        ddi_desktop::start_beside(
            &mut shell,
            Arc::new(move || woke.store(true, Ordering::Relaxed)),
            None,
        );
    }
    start_log::mark("(harness) the window would be made here");
    let instance = start_log::span("GPU instance made", gpu::instance);
    let Some(adapter) = start_log::span("GPU adapter found (no surface)", || {
        gpu::adapter(&instance, None)
    }) else {
        eprintln!("start_timeline: no GPU adapter");
        std::process::exit(1);
    };
    let (device, queue) = start_log::span("GPU device made", || gpu::device(&adapter))
        .expect("a GPU device");
    start_log::span("offscreen target, painter and fonts made", || {
        shell.offscreen(device, queue, [1280, 720])
    });
    shell.offscreen_waits = false;
    let frame = Duration::from_secs_f64(1.0 / 60.0);
    let began = Instant::now();
    let mut last = began;
    let mut next = began;
    let mut pressed = false;
    while began.elapsed().as_secs_f64() < seconds {
        let turn = Instant::now();
        woke.store(false, Ordering::Relaxed);
        shell.offscreen_poll();
        start_log::end("turn of the loop", turn);
        if let Some(at) = select_at
            && !pressed
            && began.elapsed().as_secs_f64() >= at
        {
            pressed = true;
            start_log::mark("(harness) Enter pressed twice");
            shell.offscreen_key("Enter", "Enter");
            shell.offscreen_key("Enter", "Enter");
        }
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(0.25);
        last = now;
        let clock = ddi_desktop::clock::epoch_ms() / 1000.0;
        shell.offscreen_frame(clock, ddi_desktop::clock::now(), dt, false);
        next += frame;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
    start_log::mark("(harness) done");
    let layers: Vec<String> = shell.ui.layers().into_iter().map(|l| l.name).collect();
    eprintln!("layers: {}", layers.join(" › "));
    if let Some(songs) = &shell.songs
        && let Some(l) = songs.library.borrow().as_ref()
    {
        eprintln!(
            "library: {} songs{}, scan {:.0} ms ({} parsed, {} from the cache)",
            l.songs.len(),
            if l.scanning { " (still scanning)" } else { "" },
            l.report.ms,
            l.report.parsed,
            l.report.reused
        );
    }
    if probe_audio {
        use cpal::traits::{DeviceTrait, HostTrait};
        let host = start_log::span("(probe) sound: the system's host", cpal::default_host);
        let device = start_log::span("(probe) sound: the default output found", || {
            host.default_output_device()
        });
        if let Some(device) = device {
            let config = start_log::span("(probe) sound: its configuration read", || {
                device.default_output_config()
            });
            eprintln!("(probe) sound: {:?}", config.map(|c| c.sample_rate()));
        }
    }
    if probe_fonts {
        use ddi_render::cosmic::CosmicRasterizer;
        start_log::span("(probe) bundled faces alone", || {
            CosmicRasterizer::with_families(&gpu::faces(), false)
        });
        start_log::span("(probe) the system's fonts alone", || {
            CosmicRasterizer::new(&[], true)
        });
        start_log::span("(probe) both, as the painter's", || {
            CosmicRasterizer::with_families(&gpu::faces(), true)
        });
    }
}

/// `n` kept plays of the first bundled song's first chart, autoplayed a
/// little late and judged now, written into the home's history.
fn make_plays(n: usize) {
    use ddi_engine::player::{PlayOptions, Player};
    use ddi_platform::history::{PlayStore, play_id};
    use ddi_ui::state::history::{
        ChartKey, Ending, JUDGE_VERSION, LoggedInput, PlayLog, PlayRecord, PlaySetup,
        RECORD_VERSION, new_entry, replay,
    };
    let entry = ddi_desktop::library::bundled()
        .into_iter()
        .next()
        .expect("the bundled songs' index (`cargo run -p xtask -- gen-songs`)");
    let song = ddi_desktop::play::load::read_chart(&entry.id).expect("its chart");
    let rules = ddi_engine::rules::presets::ddi().key();
    let digest = song.chart_digest(0);
    let player = Player::new(&song, 0, rules.build(&song.charts[0]), PlayOptions::default());
    let mut inputs = Vec::new();
    for p in ddi_engine::autoplay::script(player.judge().notes(), 0.012) {
        for (time, pressed) in [(p.press, true), (p.release, false)] {
            inputs.push(LoggedInput {
                time,
                lane: p.lane,
                pressed,
            });
        }
    }
    inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
    let log = PlayLog {
        start: 0.0,
        inputs,
        ..Default::default()
    };
    let results = replay(&song, 0, &rules, &PlayOptions::default(), &log);
    let dir = ddi_desktop::history::plays_dir().expect("a data folder");
    let store = ddi_desktop::plays::FilePlayStore::new(dir.clone());
    for i in 0..n {
        let record = PlayRecord {
            version: RECORD_VERSION,
            chart: ChartKey {
                song: entry.id.clone(),
                digest,
                index: 0,
            },
            ruleset: rules.clone(),
            options: PlayOptions::default(),
            song_offset: 0.0,
            setup: PlaySetup::default(),
            settings: serde_json::Value::Null,
            ended: Ending::Finished,
            autoplay: None,
            time: 1_700_000_000_000.0 + i as f64 * 60_000.0,
            app_version: "0.1.0".into(),
            judge_version: JUDGE_VERSION,
            origin: None,
            announcer: None,
            remarks: None,
        };
        let (entry, _) = new_entry(play_id(record.time, i as u32), &record, &log, &results)
            .expect("a play's entry");
        store.append(entry, Box::new(|r| r.expect("a play written")));
    }
    eprintln!("{n} plays written to {}", dir.display());
}
