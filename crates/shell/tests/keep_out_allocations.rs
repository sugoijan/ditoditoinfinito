//! What a stage's opponents keep clear of, laid out by the one function
//! the play and Settings' Battle pictures share (cleanup round S5B), takes
//! the play's frame no more allocations than its own steps took: the same
//! list made the same way, counted here by an allocator of the test's own.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use ddi_render::scene::FieldGeometry;

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn counted<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = ALLOCATIONS.get();
    let out = f();
    (out, ALLOCATIONS.get() - before)
}

/// The play's steps before the round, as they were in its frame body.
fn as_before(
    geo: &FieldGeometry,
    span: f32,
    grid: bool,
    corner: [f32; 4],
    touch: &[[f32; 4]],
    volume: Option<[f32; 4]>,
    attacks: bool,
) -> (Vec<[f32; 4]>, usize) {
    let mut keep_out = if grid { Vec::new() } else { ddi_shell::opponents::hud_keep_out(geo, span) };
    keep_out.push(corner);
    if !touch.is_empty() {
        keep_out.extend(touch.iter().copied());
        if let Some(v) = volume {
            keep_out.push(v);
        }
    }
    let line_keep = keep_out.len();
    if attacks && !grid {
        keep_out.push(ddi_shell::battle_cue::place(geo, span));
    }
    (keep_out, line_keep)
}

#[test]
fn the_shared_keep_out_allocates_as_the_plays_own_did() {
    let geo = FieldGeometry::new(1280.0, 720.0, 4.0, false);
    let corner = [10.0, 10.0, 60.0, 60.0];
    let touch = [[0.0, 600.0, 100.0, 720.0], [100.0, 600.0, 200.0, 720.0], [200.0, 600.0, 300.0, 720.0]];
    let volume = Some([70.0, 10.0, 110.0, 50.0]);
    for grid in [false, true] {
        for attacks in [false, true] {
            for touched in [false, true] {
                let shown: &[[f32; 4]] = if touched { &touch } else { &[] };
                let (old, old_n) = counted(|| as_before(&geo, 4.0, grid, corner, shown, volume, attacks));
                let (new, new_n) = counted(|| {
                    ddi_shell::opponents::stage_keep_out(
                        &geo,
                        4.0,
                        grid,
                        Some(corner),
                        |k| {
                            if touched {
                                k.extend(touch.iter().copied());
                                k.extend(volume);
                            }
                        },
                        attacks,
                    )
                });
                println!("grid {grid}, attacks {attacks}, touch {touched}: {old_n} allocations before, {new_n} now");
                assert_eq!(old, new);
                assert_eq!(new_n, old_n);
            }
        }
    }
}
