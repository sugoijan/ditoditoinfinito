//! Code review 3 (desktop-opening-logging, finding 1): a play's view made
//! ahead under the loader (`Host::ready_ahead`) is let go with the device
//! it was made on (`Host::device_lost`), so the first prompt after a lost
//! device makes its view on the new device rather than draw with the old
//! one's. Offscreen on this machine's GPU, without a sound device;
//! skipped where there is none (CI).

mod common;

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ddi_desktop::gpu;
use ddi_desktop::play::host::{Device, Host};

/// `host`'s view readied ahead on `device`, to the end.
fn ready_ahead(host: &mut Host, device: &wgpu::Device, queue: &wgpu::Queue, formats: ddi_desktop::play::view::Formats) {
    while !host.ready_ahead(
        Device {
            device,
            queue,
            formats,
        },
        Some(&[]),
    ) {
        // The pipelines compiled on their thread: looked at again.
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The view made ahead goes with its device, and the first prompt on a
/// new device draws without one error of the old device's objects.
#[test]
fn the_view_made_ahead_goes_with_a_lost_device() {
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (old, old_queue) = gpu::device(&adapter).unwrap();
    let formats = common::gpu::formats();
    let (mut ui, env) = common::ui::theme("select", common::ui::lowercase(), [960, 540], false);
    ui.update(0.5);
    let mut host = Host::new(Rc::default(), None);
    let clock = common::rig::fake_clock(&mut host);
    ready_ahead(&mut host, &old, &old_queue, formats);
    assert!(host.has_view_ahead());
    old.destroy();
    host.device_lost();
    assert!(!host.has_view_ahead(), "kept for the first prompt on a new device");

    let (device, queue) = gpu::device(&adapter).unwrap();
    let errors = Arc::new(AtomicUsize::new(0));
    {
        let errors = errors.clone();
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            if errors.fetch_add(1, Ordering::SeqCst) < 3 {
                eprintln!("uncaptured: {e}");
            }
        }));
    }
    let dev = || Device {
        device: &device,
        queue: &queue,
        formats,
    };
    let target = common::gpu::Target::new(&device, [960, 540]);
    *host.requested.borrow_mut() = Some(ddi_desktop::play::Request::song("beatucada", 2, true));
    let mut polls = 0;
    while !host.prompt_ready() {
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        ui.update(0.05);
        std::thread::sleep(std::time::Duration::from_millis(10));
        polls += 1;
        assert!(polls < 3000, "never ready: {:?}", host.prompt_step());
    }
    common::ui::key_step(&mut ui, "Enter", "Enter");
    host.poll(&mut ui, &env, Some(dev()), 48_000);
    for _ in 0..10 {
        let now = clock.fetch_add(1_000_000_000 / 60, Ordering::SeqCst) + 1_000_000_000 / 60;
        common::rig::draw(&mut host, &dev(), &target, &mut ui, &env, now);
    }
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    assert_eq!(errors.load(Ordering::SeqCst), 0, "drawn with the old device's view");
}
