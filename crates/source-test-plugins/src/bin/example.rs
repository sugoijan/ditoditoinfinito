//! A well-behaved source over generated songs, written on the SDK
//! (`ddi_source_test_plugins::example`): the host's tests' model plugin,
//! and an example of every capability.
//!
//! - 24 songs, `song-1` to `song-24`, in two packs; searched by title
//!   with a level range, a style choice and an artist filter, a page at a
//!   time;
//! - browsed by pack; opened from a link (`https://songs.invalid/<pack>`);
//! - fetched as streamed files, `pack-a.zip` as a zip, `big-song` into the
//!   cache folder the game gives (its size is past the memory budget), and
//!   `local` where it is, a folder in the plugin's data folder;
//! - `slow-song` takes a while, telling progress and checking for a
//!   cancel;
//! - how far a song may go, each step named by an item for itself:
//!   `song-22` kept (imported) too, `song-23` added to online rooms but
//!   not kept, `song-24` played on this computer only.
//!
//! Installed under another name (its executable's file stem), it says it
//! is that plugin (`ExampleAs`): a fixed build put in a misbehaving
//! plugin's place, say; under a name ending in `-without-details`, that
//! plugin without song details (`ExampleWithoutDetails`).

fn main() {
    let stem = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_default();
    match stem.as_str() {
        "" | "example" | "ddi-example-source" => {
            ddi_source_sdk::main(ddi_source_test_plugins::example::Example)
        }
        id if id.ends_with("-without-details") => ddi_source_sdk::main(
            ddi_source_test_plugins::example::ExampleWithoutDetails(Box::leak(
                id.to_string().into_boxed_str(),
            )),
        ),
        id => ddi_source_sdk::main(ddi_source_test_plugins::example::ExampleAs(Box::leak(
            id.to_string().into_boxed_str(),
        ))),
    }
}
