//! The start prompt's play options open their choosers (round CH5,
//! `docs/plans/ui-levels.md`, section 20), as the window runs them
//! (`play::host` with the UI core's prompt): a song's prompt at Advanced,
//! on a wide screen and a phone held sideways and upright, its Arrows row
//! opened by Enter over the prompt (its countdown stopped: nothing starts
//! under it), the tiles filling in from the stills' preview (waited for as
//! a state), Back to the row with nothing changed, then a pick that is
//! this play's alone, all while the prompt is gameplay to drawing ahead
//! (round PA2: shut, its skin let go). On this machine's GPU offscreen, a fake clock and no
//! sound device; skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`chooser-prompt-<row>-<lang>-<w>x<h>.png`).

mod common;
use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_desktop::play::Request;
use ddi_desktop::play::host::{Device, Host};
use ddi_desktop::play::view::Formats;
use ddi_ui::event::{KeyEvent, UiEvent};
use ddi_ui::state::settings::{Level, Settings};
use ddi_ui::{Ui, UiRequest};

#[test]
fn the_prompts_rows_open_their_choosers_over_it() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    let langs: &[&str] = match std::env::var("DDI_CHOOSER_LANGS") {
        Ok(v) if v == "both" => &["en", "ja"],
        _ => &["en"],
    };
    for &lang in langs {
        assert!(ddi_l10n::set_language(lang));
        for (size, ratio) in [([1280, 720], 1.0), ([1688, 780], 2.0), ([780, 1688], 2.0)] {
            ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
            Settings {
                language: Some(lang.into()),
                announcer: None,
                level: Level::Advanced,
                ..Settings::default()
            }
            .save();
            let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
            let (mut ui, env, _) = ddi_desktop::shell::theme_ui("select", fold);
            let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
            ui.handle(UiEvent::Resize { size: css, ratio });
            ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
            ui.update(0.5);
            let mut host = Host::new(Rc::default(), None);
            common::rig::fake_clock(&mut host);
            let mut request = Request::song("beatucada", 2, false);
            request.countdown = true;
            *host.requested.borrow_mut() = Some(request);
            let apply = |gpu: &mut Gpu, requests: Vec<UiRequest>| {
                for r in requests {
                    if let UiRequest::Stills(w) = r {
                        gpu.want_stills(&w);
                    }
                }
            };
            // A frame of `dt` seconds of the UI.
            let frame = |ui: &mut Ui, gpu: &mut Gpu, host: &mut Host, dt: f32| {
                let dev = Device {
                    device: &gpu.device,
                    queue: &gpu.queue,
                    formats: Formats::of(format, true),
                };
                host.poll(ui, &env, Some(dev), 48_000);
                ui.update(dt);
                apply(gpu, ui.take_requests());
                // As the shell follows drawing ahead: the prompt is
                // gameplay (round PA2), which shuts it and lets go of the
                // skin it readied; the prompt's own choosers draw theirs.
                gpu.follow_ahead(true, host.gameplay(), ui, Some(&env));
                assert!(!gpu.chooser.ahead_wants_frames() || !host.gameplay());
                gpu.draw_offscreen(ui, size, format)
            };
            let step = |ui: &mut Ui, gpu: &mut Gpu, host: &mut Host| frame(ui, gpu, host, 1.0 / 60.0);
            let key = |ui: &mut Ui, gpu: &mut Gpu, code: &str| {
                for e in [KeyEvent::down(code, code), KeyEvent::up(code, code)] {
                    apply(gpu, ui.handle(UiEvent::Key(e)).requests);
                }
            };
            let prompt = |env: &ddi_ui::screens::Env| env.state.borrow().prompt.clone();
            // Ready, its rows in (the skins listed on a thread), the UI's
            // clock still meanwhile (`common::rig::WAIT_STEP`): the prompt
            // counts down to Start from its first frame, and a read slower
            // than its three seconds of frames started the play before
            // the test pressed anything ("never ready: []"), or as it
            // pressed (the focus gone from the Arrows row). The first time
            // the song's read is held for longer than that countdown's
            // frames, as on a loaded machine (`common::rig::SlowSong`).
            let mut slow = (size == [1280, 720]).then(common::rig::SlowSong::hold);
            let (mut polls, started) = (0, std::time::Instant::now());
            while !host.prompt_ready()
                || prompt(&env).is_none_or(|p| !p.options.iter().any(|o| o.starts_with("noteskin")))
            {
                if polls == 240 {
                    slow.take();
                }
                frame(&mut ui, &mut gpu, &mut host, common::rig::WAIT_STEP);
                std::thread::sleep(std::time::Duration::from_millis(5));
                polls += 1;
                assert!(
                    started.elapsed() < common::rig::HUNG,
                    "never ready: {:?}",
                    host.prompt_waiting()
                );
            }
            assert!(size != [1280, 720] || polls > 240, "the read was held");
            for _ in 0..30 {
                step(&mut ui, &mut gpu, &mut host);
            }
            // Up from Start to the Arrows row.
            for _ in 0..12 {
                if ui.focused() == Some("Opt.noteskin") {
                    break;
                }
                key(&mut ui, &mut gpu, "ArrowUp");
                step(&mut ui, &mut gpu, &mut host);
            }
            assert_eq!(ui.focused(), Some("Opt.noteskin"));
            key(&mut ui, &mut gpu, "Enter");
            step(&mut ui, &mut gpu, &mut host);
            let chooser = env.state.borrow().chooser.clone().expect("its chooser");
            assert_eq!(chooser.rows, ["noteskin"]);
            assert_eq!(prompt(&env).unwrap().countdown_state, "cancelled");
            // Its tiles in, its focused one live (a state, never a time).
            let mut frames = 0;
            let mut read = false;
            while env
                .state
                .borrow()
                .chooser
                .as_ref()
                .is_none_or(|c| c.drawn < c.tiles.len() || c.live < 1)
            {
                step(&mut ui, &mut gpu, &mut host);
                frames += 1;
                common::check_skin(&gpu, &mut read, "the prompt's chooser", frames);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            for _ in 0..20 {
                step(&mut ui, &mut gpu, &mut host);
            }
            let pixels = step(&mut ui, &mut gpu, &mut host);
            common::shot(
                &format!("chooser-prompt-noteskin-{lang}-{}x{}.png", size[0], size[1]),
                &pixels,
                size,
            );
            assert!(!host.playing(), "nothing started under the chooser");
            // Back: the row again, nothing changed; the live tile let go.
            key(&mut ui, &mut gpu, "Escape");
            for _ in 0..20 {
                step(&mut ui, &mut gpu, &mut host);
            }
            assert!(env.state.borrow().chooser.is_none());
            assert_eq!(ui.focused(), Some("Opt.noteskin"));
            assert_eq!(gpu.chooser.live(), 0);
            let before = prompt(&env).unwrap().options;
            // Again, and a pick: this play's, nothing stored.
            key(&mut ui, &mut gpu, "Enter");
            step(&mut ui, &mut gpu, &mut host);
            assert!(env.state.borrow().chooser.is_some());
            key(&mut ui, &mut gpu, "ArrowRight");
            key(&mut ui, &mut gpu, "Enter");
            for _ in 0..20 {
                step(&mut ui, &mut gpu, &mut host);
            }
            assert!(env.state.borrow().chooser.is_none());
            let after = prompt(&env).unwrap();
            assert_ne!(after.options, before, "the pick shown");
            assert!(after.options_differ);
            assert_eq!(Settings::load().noteskin, None, "nothing stored");
            assert_eq!(ui.focused(), Some("Opt.noteskin"));
            assert!(!host.playing());
        }
    }
}
