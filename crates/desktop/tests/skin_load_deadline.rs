//! Options' preview's skin load failing as it may on a machine at its
//! limits, made so without loading the machine (round CH4, after
//! `choosers_offscreen` and `options_levels_offscreen` waited for
//! Infinito in vain at a load average of about 90):
//!
//! - its reading thread refused (`Reading::refuse_threads_for_tests`):
//!   the preview ends with no skin and nothing reading, which is the state
//!   those tests were stuck in, and the run now says why;
//! - its Lua out of its time (`ddi_noteskin::lua::LoadBudget`'s seconds,
//!   a wall clock's: the load's Lua seeing time pass a hundred thousand
//!   times as fast, `scale_load_clock_for_tests`): Infinito is built
//!   without its Lua, a skin of a few fallback images with no components,
//!   what a slow device shows today, and the run says why.
//!
//! One test, the two cases in turn (the seams are the process's).
//! Skipped where there is no GPU adapter (CI).

mod common;

use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_desktop::play::skins::{Reading, scale_load_clock_for_tests};
use ddi_ui::state::settings::Settings;

/// A GPU with Options' preview asked for Infinito, drawn a frame at a
/// time until its load is over: its skin's name.
fn load(adapter: &wgpu::Adapter) -> Option<String> {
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
            return gpu.field.skin_name();
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the load never ended: {}", common::skin_trouble());
}

#[test]
fn a_skin_load_failing_under_load_says_why() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    Settings::default().save();
    // The reading's thread refused: no skin, nothing reading.
    Reading::refuse_threads_for_tests(true);
    let name = load(&adapter);
    Reading::refuse_threads_for_tests(false);
    assert_eq!(name, None);
    let trouble = common::skin_trouble();
    assert!(trouble.contains("could not start"), "{trouble}");
    // Its Lua out of time: Infinito without its Lua.
    scale_load_clock_for_tests(1e5);
    let name = load(&adapter);
    scale_load_clock_for_tests(1.0);
    assert_eq!(name.as_deref(), Some("Infinito"));
    let trouble = common::skin_trouble();
    assert!(
        trouble.to_lowercase().contains("infinito") && trouble.contains("took too long"),
        "{trouble}"
    );
}
