//! What the tests of Find songs, its plugins and the songs it finds share:
//! a scratch folder, a song's silence, this test executable installed as
//! a plugin, and a person's presses on the page with the waits for what
//! the sources' threads bring.

use std::path::{Path, PathBuf};

use ddi_ui::PointerKind;
use ddi_ui::screens::Env;
use ddi_ui::testing::Harness;

/// The capabilities of the example plugin's manifest, every one.
pub const EVERY_CAPABILITY: &str =
    "[\"input\", \"search\", \"filters\", \"browse\", \"metadata\", \"fetch\"]";

/// A folder of the build's scratch folder named `name`, emptied.
pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scratch")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Two seconds of silence: 8 kHz, mono, 16-bit.
pub fn silence() -> Vec<u8> {
    ddi_platform::wav::write_pcm16(&[vec![0.0f32; 16_000]], 8000)
}

/// A plugin's manifest: `id`, its English name `Test <id>`,
/// `capabilities` and `inputs` (TOML arrays), then `extra` lines.
pub fn manifest(id: &str, capabilities: &str, inputs: &str, extra: &str) -> String {
    format!(
        "id = \"{id}\"\nname = {{ en = \"Test {id}\" }}\npublisher = \"Tests\"\nversion = \"1.0.0\"\nprotocol = [1]\nexecutable = \"{id}\"\ncapabilities = {capabilities}\ninputs = {inputs}\n{extra}"
    )
}

/// This executable installed as plugin `id` in `plugins` for `platform`,
/// its manifest `manifest`.
pub fn install_as(plugins: &Path, id: &str, platform: &str, manifest: &str) {
    let dir = plugins.join(id);
    let bin = dir.join("bin").join(platform);
    std::fs::create_dir_all(&bin).unwrap();
    let exe = bin.join(format!("{id}{}", std::env::consts::EXE_SUFFIX));
    let me = std::env::current_exe().unwrap();
    if std::fs::hard_link(&me, &exe).is_err() {
        std::fs::copy(&me, &exe).unwrap();
    }
    std::fs::write(dir.join("plugin.toml"), manifest).unwrap();
}

/// This executable installed as plugin `id` in `plugins` for this
/// system, with its [`manifest`].
pub fn install(plugins: &Path, id: &str, capabilities: &str, inputs: &str, extra: &str) {
    install_as(
        plugins,
        id,
        &ddi_source_host::installed::platform(),
        &manifest(id, capabilities, inputs, extra),
    );
}

/// Whether a text shown contains `text`.
pub fn shows(h: &Harness, text: &str) -> bool {
    h.texts().iter().any(|t| t.contains(text))
}

/// Frames (real time between, for the sources' threads) until `done`.
pub fn until(h: &mut Harness, what: &str, done: impl Fn(&Harness) -> bool) {
    let started = std::time::Instant::now();
    while !done(h) {
        assert!(
            started.elapsed().as_secs() < 60,
            "never {what}: {:?} {:?}",
            h.ui.layers(),
            h.texts()
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run(0.05);
    }
}

/// The page's item `key` (`button:play:0`) tapped, once a tap would do
/// something to it (`super::ui::page_item`: not off while a search
/// runs).
pub fn press(h: &mut Harness, env: &Env, key: &str) {
    until(
        h,
        &format!("{key} on (at first {})", super::ui::page_items(env)),
        |_| super::ui::page_item(env, key).is_some(),
    );
    let i = super::ui::page_item(env, key).unwrap();
    h.tap(PointerKind::Mouse, &format!("Item{i}"));
    h.run(0.1);
}

/// The library's songs' ids from the keeper plugin, sorted.
pub fn kept_ids(songs: &ddi_desktop::songs::Songs) -> Vec<String> {
    let library = songs.library.borrow();
    let mut ids: Vec<String> = library
        .as_ref()
        .map(|l| {
            l.songs
                .iter()
                .filter(|s| s.pack == ddi_source_test_plugins::keeper::PACK)
                .map(|s| s.entry.id.clone())
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    ids
}

/// The kept songs looked at until their ids are `want` (the plugin's
/// process and the store's read run on threads of their own), the page
/// of `h` run on between looks where given.
pub fn until_kept(mut h: Option<&mut Harness>, songs: &ddi_desktop::songs::Songs, want: &[&str]) {
    let started = std::time::Instant::now();
    loop {
        songs.poll_kept();
        if kept_ids(songs) == want {
            return;
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(60),
            "never {want:?}: {:?}",
            kept_ids(songs)
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        if let Some(h) = h.as_deref_mut() {
            h.run(0.05);
        }
    }
}
