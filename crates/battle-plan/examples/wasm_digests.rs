//! The plans `tests/digests.tsv` pins, made on `wasm32-unknown-unknown`,
//! the target the room's server and the web run (the test runs natively
//! and under WASI, whose standard library is another; round R3M). No
//! imports, no files: the songs are compiled in, and the one export says
//! how many lines moved.
//!
//! ```sh
//! cargo build -p ddi-battle-plan --example wasm_digests --target wasm32-unknown-unknown
//! node crates/battle-plan/examples/wasm_digests.mjs \
//!     target/wasm32-unknown-unknown/debug/examples/wasm_digests.wasm
//! ```

#[path = "../tests/digests/fixture.rs"]
mod fixture;

/// The lines of `digests.tsv` whose plan's digest moved, or `u32::MAX`
/// where as many plans were not made: 0 is every plan as pinned.
#[unsafe(no_mangle)]
pub extern "C" fn moved() -> u32 {
    match fixture::moved() {
        (n, true) => n as u32,
        (_, false) => u32::MAX,
    }
}
