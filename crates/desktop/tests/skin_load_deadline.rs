//! Options' preview's skin load on a machine at its limits, made so
//! without loading the machine (round CH4, after `choosers_offscreen` and
//! `options_levels_offscreen` waited for Infinito in vain at a load
//! average of about 90; round LT, after which slowness no longer costs a
//! skin its Lua):
//!
//! - its reading thread refused (`Reading::refuse_threads_for_tests`):
//!   the preview ends with no skin and nothing reading, which is the state
//!   those tests were stuck in, and the run says why;
//! - its Lua's clock running a hundred thousand times as fast
//!   (`scale_load_clock_for_tests`, a machine that much slower or busier):
//!   the load's limit is its fuel, the clock only a backstop
//!   (`ddi_noteskin::lua::LOAD_BACKSTOP`), so Infinito loads with its Lua,
//!   its components and all;
//! - its clock a billion times as fast, past even the backstop: Infinito
//!   is built without its Lua, a stand-in (`NoteskinPlay::stand_in`), never
//!   held against it however often (`ddi_noteskin::stops`), and its next
//!   readying, on a clock as it is, has its Lua again.
//!
//! One test, the cases in turn (the seams are the process's). Skipped
//! where there is no GPU adapter (CI).

mod common;

use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_desktop::play::skins::{Reading, scale_load_clock_for_tests};
use ddi_ui::state::settings::Settings;

/// What the preview showed once its load was over.
struct Shown {
    name: Option<String>,
    lua: bool,
    stand_in: bool,
}

/// A GPU with Options' preview asked for Infinito, drawn a frame at a
/// time until its load is over: what it shows.
fn load(adapter: &wgpu::Adapter) -> Shown {
    let (device, queue) = gpu::device(adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    gpu.field.set_rect(Some([0.0, 0.0, 320.0, 180.0]));
    gpu.field.set_settings(&Settings::load());
    for frame in 0..3000 {
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        gpu.field
            .draw(&gpu.device, &gpu.queue, &mut encoder, &mut gpu.painter);
        gpu.queue.submit(Some(encoder.finish()));
        if frame > 0 && !gpu.field.reading() {
            let skin = gpu.field.noteskin();
            return Shown {
                name: gpu.field.skin_name(),
                lua: skin.is_some_and(|n| n.runs_lua()),
                stand_in: skin.is_some_and(|n| n.stand_in()),
            };
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the load never ended: {}", common::skin_trouble());
}

#[test]
fn a_skin_load_on_a_slow_machine_keeps_its_lua() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    Settings::default().save();
    // The reading's thread refused: no skin, nothing reading.
    Reading::refuse_threads_for_tests(true);
    let shown = load(&adapter);
    Reading::refuse_threads_for_tests(false);
    assert_eq!(shown.name, None);
    let trouble = common::skin_trouble();
    assert!(trouble.contains("could not start"), "{trouble}");
    // A hundred thousand times as slow: Infinito with its Lua.
    scale_load_clock_for_tests(1e5);
    let shown = load(&adapter);
    scale_load_clock_for_tests(1.0);
    assert_eq!(shown.name.as_deref(), Some("Infinito"));
    assert!(
        shown.lua && !shown.stand_in,
        "built without its Lua: {}",
        common::skin_trouble()
    );
    // Past the backstop, three times over: a stand-in each time, never a
    // strike.
    for _ in 0..3 {
        scale_load_clock_for_tests(1e9);
        let shown = load(&adapter);
        scale_load_clock_for_tests(1.0);
        assert_eq!(shown.name.as_deref(), Some("Infinito"));
        assert!(!shown.lua && shown.stand_in);
    }
    let trouble = common::skin_trouble();
    assert!(
        trouble.to_lowercase().contains("infinito")
            && trouble.contains("on the clock alone")
            && !trouble.contains("off for the run"),
        "{trouble}"
    );
    // Its next readying, the clock as it is: its Lua again.
    let shown = load(&adapter);
    assert!(shown.lua && !shown.stand_in, "{}", common::skin_trouble());
}
