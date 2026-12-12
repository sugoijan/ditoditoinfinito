//! The desktop shell (`docs/plans/ui-core.md`, step 3): a winit window
//! running the UI core, drawn by `ddi_render`'s painter with cosmic-text
//! and the system's fonts. It runs the developer screen
//! (`ddi_ui::dev`), the same code as the web's `#/ui-dev`, and the
//! theme's screens on sample data (song select by default, `--screen
//! select|results|options|credits|calibration` as `#/ui-dev?screen=…`; `--dev` for the
//! developer screen); audio, play and the library on disk come
//! with the rest of phase 9.
//!
//! - [`keys`]: winit's keys as the DOM names them.
//! - [`store`]: settings in a file, through `ddi_platform::storage`.
//! - [`instance`]: one app a data folder, by a lock on it.
//! - [`gpu`]: the painter over a surface or an offscreen texture, with
//!   the bundled faces (the HUD's, the theme's) and the system's.
//! - [`images`]: banners and backgrounds for the texture cache.
//! - [`os`]: links, file dialogs, the clipboard.
//! - [`plays`]: the play history, a file a play.
//! - [`shell`]: the window and its events; [`pacing`]: when a play's
//!   frames start.
//! - [`audio`]: sound (cpal, our mixer, the clock, the decoder thread);
//!   [`clock`]: the host clock everything stamps against; [`preview`]:
//!   song select's previews.

pub mod app_menu;
pub mod args;
pub mod audio;
pub mod boot;
pub mod bots;
pub mod cache;
pub mod calibrate;
pub mod chat;
pub mod chooser_music;
pub mod clock;
pub mod devices;
pub mod display_link;
pub mod editor;
pub mod editor_audio;
pub mod editor_field;
pub mod field_preview;
pub mod fonts;
pub mod gpu;
pub mod history;
pub mod images;
pub mod input;
pub mod instance;
pub mod keyboard;
pub mod keys;
pub mod library;
pub mod logging;
pub mod online;
pub mod options;
pub mod os;
pub mod pacing;
pub mod pads;
pub mod paths;
pub mod play;
pub mod play_history;
pub mod plays;
pub mod preview;
pub mod preview_movie;
pub mod quit;
pub mod ratings;
pub mod room;
pub mod share;
pub mod shell;
pub mod songs;
pub mod sources;
pub mod start_log;
pub mod store;
pub mod studio;
#[cfg(feature = "video")]
pub mod video;
pub mod window_os;
pub mod window_state;

/// `--video-check FILE [--reference REF.yuv] [--frames]
/// [--decoder auto|software|videotoolbox|mediafoundation|mediafoundation-auto|both]`: the exit code.
fn video_check(args: &[String], at: usize) -> i32 {
    let Some(file) = args.get(at + 1) else {
        eprintln!("--video-check needs a file");
        return 2;
    };
    #[cfg(feature = "video")]
    {
        let reference = args
            .iter()
            .position(|a| a == "--reference")
            .and_then(|i| args.get(i + 1))
            .map(std::path::PathBuf::from);
        let path = std::path::Path::new(file);
        let decoder = args
            .iter()
            .position(|a| a == "--decoder")
            .map(|i| args.get(i + 1).map(String::as_str).unwrap_or(""))
            .unwrap_or("auto");
        let both = decoder == "both";
        let backend = if both {
            video::Backend::diagnostic_native()
        } else if let Some(b) = video::Backend::parse(decoder) {
            b
        } else {
            eprintln!(
                "--decoder must be auto, software, videotoolbox, mediafoundation, mediafoundation-auto or both"
            );
            return 2;
        };
        let mut host = video::VideoHost::with_backend(video::helper_path(), backend);
        let mut report = video::check(&mut host, path, reference.as_deref());
        if both {
            let mut module = video::VideoHost::with_helper(video::helper_path());
            let expected = video::check(&mut module, path, reference.as_deref());
            report
                .failures
                .extend(expected.failures.iter().map(|e| format!("module: {e}")));
            if report.info != expected.info {
                report
                    .failures
                    .push("native decoder metadata differs from the module".into());
            }
            if report.frames != expected.frames {
                report
                    .failures
                    .push("native decoder timestamps or pixels differ from the module".into());
            }
            for line in expected.lines("module reference") {
                println!("{line}");
            }
        }
        let name = path
            .file_name()
            .map_or(file.clone(), |n| n.to_string_lossy().into_owned());
        for line in report.lines(&name) {
            println!("{line}");
        }
        // Each frame's time and planes' CRC-32, to compare with the web
        // module's under Node (`video/check.mjs --frames`).
        if args.iter().any(|a| a == "--frames") {
            for (i, (pts, crc)) in report.frames.iter().enumerate() {
                println!("frame {i} {pts:.6} {crc:08x}");
            }
        }
        i32::from(!report.failures.is_empty())
    }
    #[cfg(not(feature = "video"))]
    {
        eprintln!("{file}: this build has no video decoder (feature `video`)");
        2
    }
}

/// Windows: the console the game was started from, for what its flags
/// print. Outside debug builds the game is a GUI program (`crates/app`),
/// started with no console and, unless redirected, no standard handles,
/// so its output went nowhere. When neither stdout nor stderr was given
/// a file or a pipe, this attaches to the parent's console (cmd's,
/// PowerShell's; from Explorer there is none, and nothing changes):
/// attaching fills empty standard handles with the console's (one it
/// leaves unusable is opened here, `CONOUT$`), and std looks them up on
/// every write (`GetStdHandle`), so what follows reaches it. A run given
/// no flags (a player's) never attaches: an attached process ends with
/// its console's Ctrl+C or close, and a shell does not wait for a GUI
/// program, so its prompt is back while the game runs. A debug build is
/// a console program and has its handles already.
#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_UNKNOWN, GetFileType,
        OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
        STD_OUTPUT_HANDLE, SetStdHandle,
    };
    // SAFETY (the calls below): this process's standard handles, read and
    // set; the console's output opened once and kept as one of them.
    let unset = |id: STD_HANDLE| unsafe {
        let handle = GetStdHandle(id);
        handle.is_null()
            || handle == INVALID_HANDLE_VALUE
            || GetFileType(handle) == FILE_TYPE_UNKNOWN
    };
    let outputs = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
    if !outputs.into_iter().all(unset) || unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }
    for id in outputs.into_iter().filter(|&id| unset(id)) {
        let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
        let console = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if console != INVALID_HANDLE_VALUE {
            unsafe { SetStdHandle(id, console) };
        }
    }
}

/// How desktop folds text for the search: Unicode's tables (the web asks
/// the browser).
pub use ddi_library::search::Nfkd;

/// Polls a future to its end on this thread (wgpu's native requests are
/// ready at once or soon; no executor needed).
pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

/// Runs the desktop app: `ddi [--screen select|results|options|credits|calibration|announcer |
/// --dev | --widgets] [--seconds N] [--volume V] [--fake-pad SCRIPT]`,
/// the theme's screens on sample data in a window (options on the stored
/// settings), song select unless `--screen` names another (`--dev`: the
/// UI core's developer screen; `--widgets`: its widget screen); with
/// `--seconds`, it quits after that long and prints what it drew, how
/// the audio clock went and the input it had; `--volume` sets the master
/// volume (0–1, a gain) instead of the settings'; `--fake-pad` plays a
/// scripted standard controller instead of the real ones
/// (`input::script`: `1.0:13+,1.1:13-`). `--video-check FILE
/// [--reference REF.yuv]` decodes a movie through the software decoder
/// (feature `video`), seeks through it, prints what it found and quits.
/// `--play SONG [--chart N] [--auto | --auto=pad] [--start]` opens
/// that chart's start prompt over song select (charts are played from
/// song select too), `--start` starting it once the song is read;
/// `--edit SONG [--chart N]` opens the chart editor on that chart over
/// song select once the library has the song;
/// `--calibrate visual|audio|combined` opens that calibration test's
/// prompt (`--auto` autoplays it following the cue, `--bias MS` that
/// late; leaving it opens calibration's menu); `--silent` opens no sound device at all
/// (plays run on the host clock, silent). `--pacing block|late` paces a
/// play's frames one after another or each as late before its refresh as
/// it can start (`pacing`), `--in-flight 1|2` with that many frames in
/// flight (by default late with two where a display link runs, macOS,
/// else block with one); `--pacing-report` alternates
/// block and late with one and two in flight, four seconds each, and
/// prints what each did when the play ends. `--load-ms N` (a testing
/// aid) makes each play frame burn N ms of the main thread, for the
/// dancing hand's rule under load (`ddi_session::hand_load`). `--shared LINK|ID` opens
/// song select on a share's songs alone (`share`), `--sharing on|off`
/// flips the hidden sharing switch (`Settings::sharing`), `--multiplayer
/// on|off` is still taken and does nothing (multiplayer is always there
/// since 2026-11-14: `--screen multiplayer|room` opens its home or its
/// practice room; `--join LINK|INVITE` an online room's invite page), and `--share
/// ID[,ID…]|pack:NAME [--expires 1h|1d|1w|1m|never] [--pack NAME]`
/// uploads the library's songs as a share without a window and prints
/// its link (`never` an administrator's token alone: the server refuses
/// it from an uploader's, and the refusal is printed) (the token from the settings, or `DDI_SHARE_TOKEN`; the
/// server from `DDI_API_URL`, else the production one).
/// `--cpu FILE [--cpu-strength relaxed|easy|normal|strong|expert]
/// [--cpu-seed N]` plays a prepared tap-only keyboard CPU through the judge;
/// `--play SONG --cpu=1 [--cpu-skills PRESET_OR_VECTOR]` prepares automatically;
/// no fail, no personal history. Its artifact selects the chart.
/// `--play SONG --chart N --cpu=1` prepares an analytical CPU directly from
/// the library chart, on the multiplayer CPUs' absolute scale
/// (`CPU_LEVELS`, `cpu-levels-v2`): `--cpu-level N` (1 to 10; level 5 where none is
/// named), or `--cpu-strength relaxed|easy|normal|strong|expert`, levels 6
/// to 10 of it. `--source-check` lists the song source plugins installed
/// in the data folder's `plugins/` and starts each, printing what each
/// declared as JSON ([`sources`]). `--sources on|off` switches "This
/// computer" on or off, the tentative song source built in that searches
/// folders without adding them to the library (saved; song select's More
/// offers Find songs while it, or a plugin, is on).
///
/// A run that opens the window takes its data folder's lock first and
/// does not start where another app has it; the runs that open none
/// (`--danoni-bundle-info`, `--danoni-importer-check`, `--source-check`,
/// `--mp-bots`, `--video-check`, `--share`, `--shares`, `--delete-share`)
/// take none, run beside an open app, and only read the settings
/// ([`instance`]).
pub fn run() {
    // The player's own run: its folders the platform's where no
    // `DDI_HOME` moves them (a test's, an example's never are).
    paths::players_run();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Its window opens with the loader (`boot`), where it opens one (a
    // utility run's opens none, `instance::utility`); TESTS ONLY, its
    // steps held back by `DDI_HOLD`.
    if instance::utility(&args).is_none() {
        boot::set_window_run();
    }
    boot::hold::from_env();
    // The logging, before anything logs (`logging`; `DDI_LOG`).
    logging::install();
    // `DDI_START_LOG=1`: the start's timeline from here (`start_log`).
    start_log::init();
    // The importer staged beside the app kept while it runs (a rebuild's
    // pruning leaves it).
    #[cfg(danoni_importer)]
    start_log::span("importer's staged bundle held", danoni::hold_staged);
    let Some(Prepared {
        mut shell,
        probe,
        fake_pad,
    }) = prepare(&args)
    else {
        return;
    };
    // The text's fonts read on a thread of their own while the window is
    // made, matched for the language the settings chose (`fonts`).
    start_log::span(
        "fonts' thread started",
        || fonts::start(ddi_l10n::current()),
    );
    let event_loop = match start_log::span("event loop made", || {
        let mut builder = winit::event_loop::EventLoop::builder();
        // TESTING ONLY, `DDI_START_UNFOCUSED=1` (`start_log::unfocused`):
        // the app neither activated nor its window made key, so that a
        // measured start takes no focus from the person at the machine.
        #[cfg(target_os = "macos")]
        if start_log::unfocused() {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }
        builder.build()
    }) {
        Ok(l) => l,
        Err(e) => {
            ddi_log::error!(target: "ddi::shell", error = %e, "no event loop");
            logging::flush();
            std::process::exit(1);
        }
    };
    // Controllers on their thread, waking the loop with their news; with
    // `--fake-pad <script>`, a scripted standard pad instead
    // (`input::script`).
    let proxy = std::sync::Mutex::new(event_loop.create_proxy());
    start_beside(
        &mut shell,
        std::sync::Arc::new(move || {
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(());
            }
        }),
        fake_pad.as_deref(),
    );
    // The lines printed as the game quits, by the runs that measure or
    // test alone (`args::prints_report`, round QL); the process ends
    // after them, its window still open (`Shell::exit`, `quit.rs`), the
    // same way for every run.
    let prints = args::prints_report(args::Args(&args), start_log::on());
    shell.on_exit = Some(Box::new(move |shell: &shell::Shell| {
        if prints {
            report(shell, probe);
        }
    }));
    start_log::mark("event loop runs");
    if let Err(e) = event_loop.run_app(&mut *shell) {
        ddi_log::error!(target: "ddi::shell", error = %e, "the event loop failed");
    }
    if let Some(e) = &shell.error {
        ddi_log::error!(target: "ddi::shell", error = %e, "the game stopped");
    }
    let _ = ddi_platform::storage::flush();
    logging::flush();
    if shell.error.is_some() {
        std::process::exit(1);
    }
    // The loop ended without the shell's quit.
    if let Some(last) = shell.on_exit.take() {
        last(&shell);
    }
}

/// A timed run's samples of the audio clock: its thread and its stop.
pub type Probe = Option<(
    std::sync::Arc<std::sync::atomic::AtomicBool>,
    std::thread::JoinHandle<Vec<ddi_platform::ClockSample>>,
)>;

/// What [`prepare`] made for the window's run.
pub struct Prepared {
    /// The shell, its screens built, its window not made yet. On the
    /// heap: the window's thread runs the whole game under `run`'s frame,
    /// and its stack is 1 MiB on Windows (round FU).
    pub shell: Box<shell::Shell>,
    /// A timed run's samples of the audio clock (`--seconds`).
    pub probe: Probe,
    /// `--fake-pad`'s script.
    pub fake_pad: Option<String>,
}

/// What the window's loop has beside it from its start, woken by `wake`:
/// a play's song read, the library's scan (its cache's list first, on its
/// thread) and the controllers' thread (`fake`: `--fake-pad`'s script).
pub fn start_beside(
    shell: &mut shell::Shell,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    fake: Option<&str>,
) {
    // A song read for a play, its pictures: the loop wakes.
    shell.play.wake = Some(wake.clone());
    if let Some(songs) = &shell.songs {
        start_log::span("library's scan started", || songs.start(wake.clone()));
    }
    start_log::span("controllers' thread started", || {
        shell.input.start_pads(Box::new(move || wake()), fake)
    });
}

/// Everything the window's run does before its event loop, in order: the
/// arguments read (and the runs that open no window run and end here),
/// the data folder's lock, the settings, the library made, the shell and
/// its screens built. `None`: the run is over (it printed why). The
/// start's measurements run it too (`examples/start_timeline.rs`).
pub fn prepare(args: &[String]) -> Option<Prepared> {
    let args = args.to_vec();
    let a = args::Args(&args);
    #[cfg(windows)]
    if !args.is_empty() {
        attach_console();
    }
    let cpu_request = match play::cpu::arguments(&args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("CPU: {e}");
            return None;
        }
    };
    if a.has("--danoni-bundle-info") {
        #[cfg(danoni_importer)]
        let mut info = danoni::bundle_info();
        #[cfg(not(danoni_importer))]
        let mut info = serde_json::json!({"enabled":false});
        info["iconVariant"] = env!("DDI_ICON_VARIANT").into();
        println!("{info}");
        return None;
    }
    if a.has("--danoni-importer-check") {
        // The importer's cache folder in use by this run: an app open on
        // the same folder leaves it be (`cache::using`).
        #[cfg(danoni_importer)]
        let _using = paths::cache_dir().and_then(|c| cache::using(&c.join(cache::plan::DANONI)));
        #[cfg(danoni_importer)]
        match danoni::check() {
            Ok(songs) => println!(
                "{}",
                serde_json::json!({"ready":true,"songs":songs,"protocolVersion":1, "bundledSongs":library::bundled().len()})
            ),
            Err(e) => {
                eprintln!("DanOni importer check failed: {e}");
                std::process::exit(1);
            }
        }
        #[cfg(not(danoni_importer))]
        {
            eprintln!("This build has no supported DanOni importer");
            std::process::exit(2);
        }
        #[cfg(danoni_importer)]
        return None;
    }
    if a.has("--source-check") {
        // The plugins' caches in use by this run's plugins: an app open on
        // the same folder leaves them be (`cache::using`).
        let _using = paths::cache_dir().and_then(|c| cache::using(&c.join(cache::plan::PLUGINS)));
        std::process::exit(sources::check());
    }
    // One app a data folder: the window's run takes the folder's lock
    // before it reads its settings, and ends here where another app has
    // it. A run without a window takes none and may run beside the app,
    // so it reads the settings and never writes them.
    let utility = instance::utility(&args);
    start_log::span("data folder's lock taken", || instance::start(&args));
    clock::epoch();
    // Announcers' scripts: the clock behind their fuel, and a seed they
    // cannot know for their tables' hashing.
    {
        use std::hash::{BuildHasher, Hasher};
        static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        EPOCH.get_or_init(std::time::Instant::now);
        let mut seed = std::collections::hash_map::RandomState::new().build_hasher();
        seed.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        ddi_library::announcer::script::set_host(
            || EPOCH.get().map_or(0.0, |e| e.elapsed().as_secs_f64()),
            seed.finish(),
        );
    }
    match utility {
        Some(utility) => {
            store::install_reading();
            // Its level followed; no file (no lock held).
            logging::settings_read(&ddi_ui::state::settings::Settings::load(), true);
            for flag in [
                "--sharing",
                "--sources",
                "--mp-rules-first",
                "--mp-watch-link",
            ] {
                if a.has(flag) {
                    eprintln!(
                        "{flag} is not saved by a run that opens no window ({utility}): start the game with it"
                    );
                }
            }
        }
        None => {
            start_log::span("settings read", store::install);
            // The log's level from the settings, and this run's file
            // where it writes one (`logging::file_wanted`).
            logging::settings_read(&ddi_ui::state::settings::Settings::load(), a.has("--seconds"));
            if start_log::on() {
                start_log::context(
                    library::all_folders().len(),
                    library::cache_dir()
                        .and_then(|d| std::fs::metadata(d.join(library::CACHE_FILE)).ok())
                        .map(|m| m.len()),
                    history::plays_dir()
                        .and_then(|d| std::fs::read_dir(d).ok())
                        .map(Iterator::count),
                );
            }
            // The cache folder kept to its cap, on a thread of its own.
            start_log::span("cache folder's thread started", || {
                cache::start(ddi_ui::state::settings::Settings::load().cache_cap_bytes())
            });
            // Rooms' songs downloaded ahead by a run that ended in its
            // room (a crash, a quit there), and songs fetched then: the
            // folder's one app moves them aside at once and deletes them
            // on the cache's thread.
            start_log::span("rooms' and sources' stores moved aside", || {
                share::clear_stores();
                sources::clear_store();
            });
        }
    }
    // DEVELOPMENT TOOL: `--mp-bots …`, simulated players in a private
    // online room, played by the CPU (`bots`; no window, no sound device).
    if a.has("--mp-bots") {
        std::process::exit(bots::run(&args));
    }
    // Flags that would be misread: said before anything opens.
    if a.has("--calibrate")
        && !a
            .value("--calibrate")
            .is_some_and(|m| matches!(m, "visual" | "audio" | "combined"))
    {
        eprintln!("--calibrate takes a test: visual, audio or combined");
        std::process::exit(2);
    }
    if a.has("--bias") && !a.parsed::<f64>("--bias").is_some_and(f64::is_finite) {
        eprintln!("--bias takes milliseconds (a number)");
        std::process::exit(2);
    }
    let pacing = a.has("--pacing").then(|| {
        a.value("--pacing")
            .and_then(pacing::Mode::parse)
            .unwrap_or_else(|| {
                eprintln!("--pacing takes block or late");
                std::process::exit(2);
            })
    });
    let in_flight = a.has("--in-flight").then(|| match a.value("--in-flight") {
        Some("1") => 1,
        Some("2") => 2,
        _ => {
            eprintln!("--in-flight takes 1 or 2");
            std::process::exit(2);
        }
    });
    if let Some(i) = args.iter().position(|a| a == "--video-check") {
        std::process::exit(video_check(&args, i));
    }
    // No sound device at all: plays run on the host clock.
    if a.has("--silent") {
        audio::set_headless(true);
    }
    // `--lang TAG`: the UI's language for this run (`ja`, the
    // pseudo-languages `qps-ploc` and `qps-wide`), whatever the settings
    // say, until one is chosen in Options.
    if a.has("--lang") && !ddi_l10n::force(a.value("--lang").unwrap_or_default()) {
        let tags: Vec<&str> = ddi_l10n::all().map(|l| l.tag).collect();
        eprintln!("--lang takes one of {}", tags.join(", "));
        std::process::exit(2);
    }
    let screen: String = if a.has("--screen") {
        // Settings (round ST1), whose code keeps its old name, `options`,
        // still taken.
        let name = a.value("--screen").unwrap_or_default();
        let Some(screen) = args::screen(name) else {
            let names: Vec<&str> = args::SCREENS
                .iter()
                .copied()
                .filter(|s| *s != "options")
                .collect();
            eprintln!("--screen takes one of {}", names.join(", "));
            std::process::exit(2);
        };
        screen.into()
    } else if a.has("--join") {
        "multiplayer".into()
    } else if a.has("--widgets") {
        "widgets".into()
    } else if a.has("--dev") {
        "dev".into()
    } else if a.any(&args::OPENS_SELECT) {
        "select".into()
    } else {
        "start".into()
    };
    // `--sharing on|off`: the hidden switch of sharing by link, as the
    // web's `#/?share=1` (`docs/plans/shared-songs.md`).
    if let Some(on) = a.on_off("--sharing") {
        args::save_switch(on, |s| &mut s.sharing);
    }
    // `--sources on|off`: "This computer", the song source built in
    // (tentative, off by default; `docs/plans/source-plugins.md`, stage
    // 2), and with it song select's Find songs (`sources`).
    if let Some(on) = a.on_off("--sources") {
        sources::save_switch(on);
    }
    // `--multiplayer on|off`: once the multiplayer prototype's hidden
    // switch; multiplayer is always there now (2026-11-14), so the flag
    // is still taken and does nothing.
    if a.on_off("--multiplayer").is_some() {
        eprintln!("--multiplayer does nothing now: multiplayer is always there");
    }
    // `--mp-rules-first on|off`: a hidden option, off by default, as the
    // web's `mprules=1`: a room's Rules open by themselves
    // on entering, as M7b had it (`Settings::multiplayer_rules_first`).
    if let Some(on) = a.on_off("--mp-rules-first") {
        args::save_switch(on, |s| &mut s.multiplayer_rules_first);
    }
    // `--mp-watch-link on|off`: a hidden option, off by default, as the
    // web's `mpwatchlink=1`: More offers Copy watch-only
    // link in an online room (`Settings::multiplayer_watch_link`).
    if let Some(on) = a.on_off("--mp-watch-link") {
        args::save_switch(on, |s| &mut s.multiplayer_watch_link);
    }
    // DEVELOPMENT ONLY: `--mp-dev-cpus N`, practice against N CPUs beyond
    // the cap (`room::develop`; M6b's miniature fields).
    if a.has("--mp-dev-cpus") {
        let Some(n) = a.parsed::<u16>("--mp-dev-cpus") else {
            eprintln!("--mp-dev-cpus takes a number");
            std::process::exit(2);
        };
        room::develop(n);
    }
    // `--mp-attacks` (its old name `--mp-dev-attacks` still taken): the
    // practice room starts with its Attacks rule On, which it does by
    // default since 2026-11-12 (the rule is in Rules for anyone); kept so
    // that old commands and scripts go on working.
    // DEVELOPMENT ONLY (M8a): `--mp-dev-mines BEAT`, a section of battle
    // shocks put into each stage's play from that beat
    // (`ddi_ui::state::room::Development`).
    {
        let mut d = ddi_ui::state::room::development();
        if a.any(&["--mp-attacks", "--mp-dev-attacks"]) {
            d.attacks = Some(true);
        }
        if a.has("--mp-dev-mines") {
            let Some(beat) = a.parsed::<u32>("--mp-dev-mines") else {
                eprintln!("--mp-dev-mines takes a beat");
                std::process::exit(2);
            };
            d.mines_at_beat = Some(beat);
        }
        ddi_ui::state::room::set_development(d);
    }
    // TESTING ONLY (round TW2): `--mp-dev-chat FILE|NAME|live|live:LOGIN`, a scripted
    // chat beside every play, as the web's `mpfakechat` (`crate::chat`,
    // `ddi_chat::script`): a script's file, or a built-in one (`demo`,
    // `emotes`, `flood`) or a rate; the room's ceiling is its own line.
    // Shown where Options → Multiplayer's Twitch chat in rooms is on.
    // Round TW5: `--mp-dev-chat global` is the global-emotes demo (the
    // providers' real global sets, read now; `--mp-dev-chat-at BASE`
    // serves their addresses from a local folder or server instead).
    // Round TW6: the live chat's side on this shell (a room's stage, the
    // development script below); whether a play shows it is the
    // settings' and the room's, for a player only in an online room's
    // stage (round TW7); this opens nothing.
    // TESTING ONLY: `--mp-dev-chat-socket URL` a local fake socket in
    // place of Twitch's, `--mp-dev-chat-at BASE` the providers' addresses
    // served from a local base, `--mp-dev-chat-record DIR` every raw
    // socket frame written there.
    let chat_socket = a
        .value("--mp-dev-chat-socket")
        .map_or_else(|| ddi_chat::live::EVENTSUB_URL.to_string(), str::to_string);
    let chat_at = a.value("--mp-dev-chat-at").map(str::to_string);
    // Settings' pictures' emotes from there too (round EM).
    chat::set_picture_at(chat_at.clone());
    ddi_session::chat::set_live(Some(chat::live_setup(chat_socket, share::base(), chat_at)));
    // Round TW7: the live chat's report kept in the data folder too
    // (`chat-report.txt`, replaced each run), so it can be sent later.
    if let Some(dir) = paths::data_dir() {
        chat::report_into(dir);
    }
    if let Some(dir) = a.value("--mp-dev-chat-record") {
        chat::record_to(dir.into());
    }
    if a.value("--mp-dev-chat") == Some("live") {
        // TESTING ONLY (round TW6): the live chat's development script:
        // the signed-in person's own channel's chat in solo plays and CPU
        // practice's stages (a player's are online rooms' stages alone),
        // through the code a room's stage uses.
        let p = ddi_chat::live::LOG_PREFIX;
        match chat::own_channel(&share::base()) {
            Ok((id, login, scope)) => {
                eprintln!(
                    "{p} live chat: {login}'s own channel in solo plays and CPU practice's stages; turn on Options → Multiplayer → Twitch chat in rooms"
                );
                if !scope {
                    eprintln!(
                        "{p} live chat: your Twitch access lacks the chat's scope (user:read:chat): turning the option on asks for it"
                    );
                }
                ddi_ui::state::twitch::set_dev_live(Some(ddi_ui::state::twitch::DevLive::Own {
                    channel_id: id,
                    login,
                }));
            }
            Err(e) => eprintln!("{p} live chat: {e}"),
        }
    } else if let Some(login) = a
        .value("--mp-dev-chat")
        .and_then(|v| v.strip_prefix("live:"))
    {
        // TESTING ONLY (round TW7): the live chat's development script
        // with another channel named, for the maintainer to test with a
        // busy channel: that channel's live chat in solo plays and CPU
        // practice's stages, and in an online room's stage in the room's
        // channel's place on this device alone (never what the room's
        // other members see). Our server reads it with the signed-in
        // person's own Twitch access, for administrators only.
        let p = ddi_chat::live::LOG_PREFIX;
        let Some(login) = ddi_ui::state::twitch::named_login(login) else {
            eprintln!(
                "--mp-dev-chat live:<login> takes a Twitch login (letters, digits, underscores)"
            );
            std::process::exit(2);
        };
        eprintln!(
            "{p} live chat: {login}'s channel (the development override; our server allows it for administrators only) in solo plays, CPU practice's stages and an online room's stages on this device; turn on Options → Multiplayer → Twitch chat in rooms"
        );
        ddi_ui::state::twitch::set_dev_live(Some(ddi_ui::state::twitch::DevLive::Channel {
            login,
        }));
    } else if a.value("--mp-dev-chat") == Some("global") {
        let from = ddi_ui::state::settings::Settings::load().chat_emotes_from;
        let at = a.value("--mp-dev-chat-at").map(str::to_string);
        let script = chat::global_script(from, share::base(), at);
        ddi_session::chat::set_scripted(Some(script));
    } else if let Some(what) = a.value("--mp-dev-chat") {
        match chat::load_script(what) {
            Ok(script) => ddi_session::chat::set_scripted(Some(script)),
            Err(e) => {
                eprintln!("--mp-dev-chat: {e}");
                std::process::exit(2);
            }
        }
    }
    // TESTING ONLY (round TW5): `--mp-dev-chat-look NAME`, the chat drawn
    // in one of the looks shown to the maintainer (`as-built`, `larger`,
    // `scattered`; `ddi_chat::overlay::LOOKS`), as the web's
    // `mpfakechatlook`.
    if let Some(name) = a.value("--mp-dev-chat-look") {
        match ddi_chat::overlay::look_named(name) {
            Some(look) => ddi_shell::chat::set_look(Some(look)),
            None => {
                eprintln!("--mp-dev-chat-look: as-built, larger or scattered");
                std::process::exit(2);
            }
        }
    }
    // `--join LINK|INVITE`: an online room's invite page over the
    // multiplayer home (`crate::online`).
    if a.has("--join") && !online::set_join(a.value("--join").unwrap_or_default()) {
        eprintln!("--join takes an invite link or an invite");
        std::process::exit(2);
    }
    // `--share ID[,ID…]|pack:NAME [--expires 1h|1d|1w|1m|never]`: the
    // library's songs uploaded as a share, the link printed (the token
    // from the settings, or `DDI_SHARE_TOKEN`; no window).
    if let Some(ids) = a.value("--share") {
        std::process::exit(share_from_command_line(a, ids));
    }
    // `--shares`: the shares the token may see, listed; `--delete-share
    // ID`: one deleted (an admin's token any, an uploader's its own).
    if a.has("--shares") {
        std::process::exit(shares_from_command_line(None));
    }
    if let Some(id) = a.value("--delete-share") {
        std::process::exit(shares_from_command_line(Some(id)));
    }
    let volume = a.parsed::<f32>("--volume").map(|v| v.clamp(0.0, 1.0));
    // The screens on the library on disk (the bundled songs and the song
    // folders: song select, options, the multiplayer's), unless `--sample`
    // asks for the sample data; `--songs <dir>` adds a folder for this run.
    let songs = shell::opens_on_library(&screen, a.has("--sample")).then(|| {
        let songs = start_log::span("library's state made", || {
            songs::Songs::new(a.values("--songs").map(std::path::PathBuf::from).collect())
        });
        // The song sources, where any is on (`sources`).
        start_log::span("song sources made", || songs.with_sources())
    });
    // A play or a test opened from here: no first start's offer over it.
    if let Some(s) = &songs
        && a.any(&args::OPENS_SELECT)
    {
        s.skip_offer();
    }
    // `--shared <link or id>`: song select on that share's songs alone.
    if let Some(arg) = a.value("--shared") {
        match ddi_library::share::parse_link(arg) {
            Some(id) => {
                if let Some(s) = &songs {
                    s.open_share(id);
                }
            }
            None => {
                eprintln!("--shared takes a share's link or id");
                std::process::exit(2);
            }
        }
    }
    // What an earlier run left half extracted (an hour old at least, so
    // never what this run writes), on a thread: the window never waits
    // for a folder of many files on a busy disk.
    start_log::span("half-extracted files' cleaning started", || {
        let _ = std::thread::Builder::new()
            .name("ddi-clean-parts".into())
            .spawn(play::load::clean_stale_parts);
    });
    let mut shell = start_log::span("shell and its screens made", || {
        Box::new(shell::Shell::named_with(&screen, volume, songs, true))
    });
    shell.play.master = volume;
    shell.play.start_when_ready = a.has("--start");
    // `--bias MS`: autoplay presses that late (negative: early), as the
    // web's `&bias=`.
    // (Checked above.)
    let bias = a.parsed::<f64>("--bias").map_or(0.0, |ms| ms / 1000.0);
    let auto = a.has("--auto");
    if let Some(songs) = &shell.songs {
        songs.testing.set((auto, bias));
    }
    // `--chart N`, for `--play` and `--edit`.
    let chart = a.parsed("--chart").unwrap_or(0);
    // `--play <song> [--chart N] [--auto | --auto=pad]`: that chart's
    // prompt at once (song select under it).
    if let Some(song) = a.value("--play") {
        let auto_pad = a.has("--auto=pad");
        let mut r = play::Request::song(song, chart, auto_pad || auto);
        r.auto_pad = auto_pad;
        r.bias = bias;
        *shell.play.requested.borrow_mut() = Some(r);
    }
    // `--edit <song> [--chart N]`: the chart editor on it (song select
    // under it), once the library has the song.
    if let Some(song) = a.value("--edit")
        && let Some(songs) = &shell.songs
    {
        *songs.edit.borrow_mut() = Some((song.to_string(), chart));
    }
    if let Some(request) = cpu_request {
        *shell.play.requested.borrow_mut() = Some(request);
    }
    // `--replay <play id> [--results]`: a kept play's replay (its
    // prompt at once), or its results (`docs/plans/play-history.md`).
    if let Some(id) = a.value("--replay")
        && let Some(plays) = shell.play.plays.clone()
    {
        let results = a.has("--results");
        *shell.play.requested.borrow_mut() = Some(play::replays::request(&plays, id, results));
    }
    // `--calibrate visual|audio|combined [--auto [--bias MS]]`: that
    // test's prompt at once (leaving it opens calibration's menu).
    if let Some(mode) = a.value("--calibrate") {
        // (Checked above.)
        let mode = ddi_session::calibration::CalMode::parse(mode);
        let mut r = play::Request::calibration(mode, auto);
        r.bias = bias;
        *shell.play.requested.borrow_mut() = Some(r);
    }
    // `--lose-device-after S`: the GPU device lost on purpose, to see the
    // window recover (as the web's `__DDI_LOSE_DEVICE`).
    shell.lose_device_after = a.parsed("--lose-device-after");
    // `--pacing block|late`, `--in-flight 1|2`: how a play's frames
    // are paced (`pacing`; the defaults follow the display link, set
    // once the window is open); `--pacing-report`: block and late with one
    // and two in flight, four seconds each in turn, what each did
    // printed when the play ends.
    shell.pacing_flag = pacing;
    shell.in_flight_flag = in_flight;
    // `--load-ms N`, a testing aid: each play frame burns N ms of the
    // main thread, as a busy machine would take it (the dancing hand's
    // rule under load, `ddi_session::hand_load`).
    if let Some(ms) = a.parsed::<f64>("--load-ms") {
        shell.play.load_ms = ms.clamp(0.0, 50.0);
    }
    if a.has("--pacing-report") {
        shell.pacing_report = Some(pacing::Report::alternating(4.0, &pacing::COLUMNS));
    }
    if a.has("--seconds") {
        shell.quit_after = a.parsed("--seconds");
    }
    // The window as it was left, but for a timed run (`window_state`).
    shell.window_saves = window_state::remembers(a);
    // TESTING ONLY, `DDI_WINDOW_RESTORE=1`: a timed run (`--seconds`)
    // opens as the saved window says, fullscreen included, and saves
    // nothing, so that its timeline includes the restore (round DS-A,
    // phase 3).
    shell.window_memory = shell.window_saves || window_state::restore_for_testing();
    // A timed run samples the audio clock every millisecond.
    let probe = shell.quit_after.and_then(|_| {
        let probe = shell.sound.borrow().audio.probe()?;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut samples = Vec::new();
            while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                if let Some(s) = probe.now() {
                    samples.push(s);
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            samples
        });
        Some((stop, thread))
    });
    Some(Prepared {
        shell,
        probe,
        fake_pad: a.value("--fake-pad").map(str::to_string),
    })
}

/// The run's snapshot, printed as it quits by the runs that measure or
/// test (`args::REPORTS`: the summary `--seconds` runs are read by): the
/// state it ended in, with the audio clock's samples of a timed run. A
/// player's run prints none of it, and no run prints what happened
/// during it (round QL): those moments are records as they happen.
fn report(shell: &shell::Shell, probe: Probe) {
    // A play still running when the window closed.
    if let Some(text) = shell.pacing_text() {
        println!("{text}");
    }
    println!(
        "frames {} · redraws asked {} · skipped while occluded {} · devices lost {} · status {:?}",
        shell.frames,
        shell.asked,
        shell.occluded_skips,
        shell.devices_lost,
        shell.dev.borrow().status,
    );
    if let Some((env, _)) = &shell.theme {
        let s = env.state.borrow();
        println!(
            "theme: screen {} · song {:?} · style {} · chart {:?} · compact {}",
            s.screen, s.song, s.style, s.chart, s.compact
        );
    }
    let layers: Vec<String> = shell.ui.layers().into_iter().map(|l| l.name).collect();
    println!("layers: {}", layers.join(" › "));
    let player = shell.sound.borrow();
    println!("{}", shell.input.summary());
    if let Some(songs) = &shell.songs
        && let Some(l) = songs.library.borrow().as_ref()
    {
        let r = &l.report;
        println!(
            "library: {} songs from {} folders{} and {} bundled · listed from the cache in {} · scan {:.0} ms, {} parsed, {} from the cache · {} not read, {} duplicate packs, {} missing",
            l.songs.len(),
            songs.folders().len(),
            if l.scanning { " (still reading)" } else { "" },
            songs.bundled.len(),
            r.cached_ms
                .map_or("—".to_string(), |ms| format!("{ms:.0} ms")),
            r.ms,
            r.parsed,
            r.reused,
            r.failed.len(),
            r.duplicates.len(),
            r.missing.len(),
        );
    }
    if let Some(songs) = &shell.songs {
        let found = library::announcers::all(&songs.folders());
        let named: Vec<String> = found
            .iter()
            .map(|a| format!("{} ({} lines)", a.kept.name, a.kept.lines.len()))
            .collect();
        println!(
            "announcers: {}",
            if named.is_empty() {
                "none".to_string()
            } else {
                named.join(", ")
            }
        );
    }
    if let Some(songs) = &shell.songs
        && let Some(line) = songs.share_line()
    {
        println!("{line}");
    }
    println!("{}", player.audio.status_line());
    if let Some(info) = player.audio.info() {
        println!("audio: {info:?}");
    }
    println!(
        "play: {}",
        if shell.play.playing() {
            "playing".to_string()
        } else if shell.play.prompting() {
            format!("prompt {:?}", shell.play.prompt_step())
        } else if shell.play.idle() {
            "none".to_string()
        } else {
            "results".to_string()
        }
    );
    // The devices as last seen.
    if let Some(d) = &shell.play.watcher.last {
        println!("devices: {} · {}", d.audio.id, d.display.id);
    }
    if let Some((stop, thread)) = probe {
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Ok(samples) = thread.join() {
            // The first half second settles (the anchor, the lead).
            let skip = samples.len().min(500);
            let s = audio::ClockStats::of(&samples[skip..]);
            println!(
                "audio clock: {} samples · jitter sd {:.1} µs, max {:.1} µs · drift {:+.1} ppm · latency {:.2} ms ({:.2}–{:.2})",
                s.samples,
                s.jitter_sd * 1e6,
                s.jitter_max * 1e6,
                s.drift_ppm,
                s.latency_mean * 1e3,
                s.latency_min * 1e3,
                s.latency_max * 1e3,
            );
        }
    }
}

#[cfg(danoni_importer)]
pub mod danoni;

/// `--shares` and `--delete-share ID`: the listing printed, one a line
/// (`id pack songs size time-left mine`), after a deletion; the exit code.
fn shares_from_command_line(delete: Option<&str>) -> i32 {
    let token = std::env::var("DDI_SHARE_TOKEN")
        .ok()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| ddi_ui::state::settings::Settings::load().share_token);
    if let Some(id) = delete
        && let Err(e) = share::delete(&token, id)
    {
        eprintln!("share: {e}");
        return 1;
    }
    match share::list(&token) {
        Ok(view) => {
            let now = clock::epoch_ms() / 1000.0;
            println!(
                "shares ({}): {}",
                if view.admin { "every one" } else { "yours" },
                view.shares.len()
            );
            for r in &view.shares {
                let s = &r.summary;
                println!(
                    "{}\t{}\t{} {}\t{}\t{}\t{}",
                    s.id,
                    s.pack,
                    s.songs,
                    if s.songs == 1 { "song" } else { "songs" },
                    ddi_library::share::size_text(s.bytes),
                    if s.finished {
                        ddi_library::share::expires_in(s.expires_at.map(|t| t as f64), now)
                            .unwrap_or_else(|| "never expires".into())
                    } else {
                        "never finished".into()
                    },
                    if s.mine { "mine" } else { "another's" }
                );
            }
            0
        }
        Err(e) => {
            eprintln!("share: {e}");
            1
        }
    }
}

/// `--share ID[,ID…]|pack:NAME [--expires W] [--pack NAME]`: the library
/// read (the song folders and `--songs`), the songs uploaded, the link
/// printed; the exit code.
fn share_from_command_line(a: args::Args, ids: &str) -> i32 {
    let expires = a.value("--expires").unwrap_or("1w");
    if !ddi_library::share::EXPIRIES.contains(&expires) {
        eprintln!("--expires takes 1h, 1d, 1w, 1m or never (never: an administrator's token)");
        return 2;
    }
    let pack = a.value("--pack").map(str::to_string);
    let songs = songs::Songs::new(a.values("--songs").map(std::path::PathBuf::from).collect());
    songs.start(std::sync::Arc::new(|| {}));
    if let Some(l) = songs.library.borrow_mut().as_mut() {
        l.wait();
    }
    let ids: Vec<String> = match ids.strip_prefix("pack:") {
        // A whole pack's songs, by title.
        Some(name) => {
            let mut songs: Vec<library::LibSong> = songs
                .library
                .borrow()
                .as_ref()
                .map(|l| {
                    l.songs
                        .iter()
                        .filter(|s| ddi_ui::state::place::same_pack(&s.pack, name))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            songs.sort_by_cached_key(|s| s.entry.title.to_lowercase());
            songs.into_iter().map(|s| s.entry.id).collect()
        }
        None => ids
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
    };
    if ids.is_empty() {
        eprintln!("share: no songs to share");
        return 1;
    }
    let pack = pack.unwrap_or_else(|| {
        let packs: Vec<String> = ids
            .iter()
            .filter_map(|id| library::song(id).map(|s| s.pack))
            .collect();
        match packs.first() {
            Some(p) if packs.iter().all(|q| q == p) => p.clone(),
            _ => "Shared songs".into(),
        }
    });
    let token = std::env::var("DDI_SHARE_TOKEN")
        .ok()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| ddi_ui::state::settings::Settings::load().share_token);
    let mut last = 0.0;
    let mut progress = |v: &ddi_ui::screens::data::ShareView| {
        if v.done_bytes != last {
            last = v.done_bytes;
            eprintln!(
                "share: {} of {} songs, {:.1} of {:.1} MB",
                v.done_songs,
                v.songs,
                v.done_bytes / 1e6,
                v.bytes / 1e6
            );
        }
    };
    match share::upload(&pack, &ids, expires, &token, &mut progress) {
        Ok(link) => {
            println!("{link}");
            0
        }
        Err(e) => {
            eprintln!("share: {e}");
            1
        }
    }
}
