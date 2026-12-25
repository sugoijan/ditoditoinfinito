//! Loads the 2D pass's textures (plan `ui-core`, P9): a
//! texture's source is a path of the site (bundled songs and art) or
//! `files:<key>`, a file kept in the library's IndexedDB `files` store
//! (an imported banner). The browser decodes it off the main thread and
//! scales it down to the size it is drawn at (`createImageBitmap`,
//! decision 16); the screen puts it on the device at the next frame.
//!
//! A source can also be a file already in memory, kept under a name
//! ([`keep`]): the play's background, which its results draw again.
//!
//! `window.__DDI_TEXTURE_DELAY_MS` (testing) holds every decoded image
//! back that long, so a test sees the placeholder first.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use ddi_render::texture_cache::{TextureId, TextureKey};
use wasm_bindgen::JsCast;
use web_sys::{Blob, ImageBitmap};

thread_local! {
    /// Files already in memory, by the source they stand for: the play's
    /// background, which its results draw again without reading it twice.
    static KEPT: RefCell<HashMap<String, Blob>> = RefCell::new(HashMap::new());
    /// Textures asked for, and of them decoded (or failed), since the
    /// page loaded: the boot shell's bar runs its last stretch on them
    /// and stays until the first screen's are in ([`counts`]).
    static REQUESTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static DONE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The bytes textures were fetched from the site for, since the page
    /// loaded (the boot shell's plan, `crate::preload`).
    static BYTES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many textures were asked for and how many of them are in.
pub(crate) fn counts() -> (usize, usize) {
    (
        REQUESTED.with(std::cell::Cell::get),
        DONE.with(std::cell::Cell::get),
    )
}

/// The bytes textures were fetched from the site for.
pub(crate) fn bytes() -> u64 {
    BYTES.with(std::cell::Cell::get)
}

/// Keeps `blob` as the file of `source` (replacing any before), or lets
/// it go with `None`.
pub(crate) fn keep(source: &str, blob: Option<Blob>) {
    KEPT.with(|k| match blob {
        Some(b) => {
            k.borrow_mut().insert(source.to_string(), b);
        }
        None => {
            k.borrow_mut().remove(source);
        }
    });
}

/// The file kept for `source`, if any.
pub(crate) fn kept(source: &str) -> Option<Blob> {
    KEPT.with(|k| k.borrow().get(source).cloned())
}

/// Whether a file is kept for `source`.
pub(crate) fn is_kept(source: &str) -> bool {
    KEPT.with(|k| k.borrow().contains_key(source))
}

/// Starts loading the textures of `requests`, each source read and decoded
/// once for all the sizes asked of it here; the screen gets the results.
pub(crate) fn load(requests: Vec<(TextureId, TextureKey)>, limit: u32) {
    let mut sources: Vec<(Arc<str>, Sizes)> = Vec::new();
    for (id, key) in requests {
        // Options' field preview is drawn, not loaded (`crate::field_preview`
        // puts it in the cache itself): no fetch, no failure.
        if &*key.source == ddi_ui::screens::options::FIELD_PREVIEW {
            continue;
        }
        REQUESTED.with(|p| p.set(p.get() + 1));
        let side = match key.max_side {
            0 => limit,
            s => s.min(limit),
        };
        match sources.iter_mut().find(|(s, _)| *s == key.source) {
            Some((_, sizes)) => sizes.push((id, side)),
            None => sources.push((key.source, vec![(id, side)])),
        }
    }
    for (source, sizes) in sources {
        wasm_bindgen_futures::spawn_local(load_source(source, sizes));
    }
}

/// An image's file, read.
enum File {
    /// Decoded by the browser.
    Image(Blob),
    /// An SVG's text and what its check found, drawn at each size.
    Drawing(String, ddi_noteskin::svg::Checked),
}

/// The textures one source is loaded for, each with its longest side.
type Sizes = Vec<(TextureId, u32)>;

/// Loads `source` for `sizes`.
async fn load_source(source: Arc<str>, sizes: Sizes) {
    let whole = match (read(&source).await, &sizes[..]) {
        (Ok(File::Drawing(text, checked)), _) => {
            for (id, side) in sizes {
                let scale = f64::from(side) / f64::from(checked.size.0.max(checked.size.1));
                let (text, size) = (text.clone(), checked.raster_size(scale));
                wasm_bindgen_futures::spawn_local(
                    async move { done(id, draw(text, size).await).await },
                );
            }
            return;
        }
        (Ok(File::Image(blob)), &[(id, side)]) => {
            return done(id, super::image::decode(&blob, side).await).await;
        }
        (Ok(File::Image(blob)), _) => super::image::whole(&blob).await,
        (Err(e), _) => Err(e),
    };
    for (id, side) in sizes {
        let result = match &whole {
            Ok(whole) => super::image::scaled(whole, side).await,
            Err(e) => Err(e.clone()),
        };
        done(id, result).await;
    }
    if let Ok(whole) = whole {
        whole.close();
    }
}

/// Texture `id` is in, or failed: the screen's.
async fn done(id: TextureId, result: Result<ImageBitmap, String>) {
    if let Some(ms) = delay_ms() {
        gloo::timers::future::TimeoutFuture::new(ms).await;
    }
    super::screen::texture_decoded(id, result);
    DONE.with(|p| p.set(p.get() + 1));
}

/// The file of `source`: kept in memory, from the library, else the site's.
async fn read(source: &str) -> Result<File, String> {
    let blob = match (kept(source), source.strip_prefix("files:")) {
        (Some(kept), _) => kept,
        (_, Some(file)) => {
            let db = super::idb::Db::open().await?;
            db.get("files", file)
                .await?
                .ok_or_else(|| format!("no file {file}"))?
                .dyn_into::<Blob>()
                .map_err(|_| format!("{file} is not a file"))?
        }
        _ => {
            let bytes = crate::songs::fetch_bytes(source).await?;
            BYTES.with(|b| b.set(b.get() + bytes.len() as u64));
            super::files::bytes_blob(&bytes, "")?
        }
    };
    if source.to_ascii_lowercase().ends_with(".svg") || blob.type_() == "image/svg+xml" {
        if blob.size() > ddi_noteskin::svg::MAX_SVG as f64 {
            return Err("the SVG is too large".into());
        }
        let bytes = super::files::blob_bytes(&blob).await?;
        let text = String::from_utf8(bytes).map_err(|_| "the SVG is not text")?;
        let checked = ddi_noteskin::svg::check_svg(&text)?;
        return Ok(File::Drawing(text, checked));
    }
    Ok(File::Image(blob))
}

/// The SVG `text`, checked, drawn at `size`.
async fn draw(text: String, size: (u32, u32)) -> Result<ImageBitmap, String> {
    if let Ok(value) =
        wasm_bindgen_futures::JsFuture::from(super::svg::rasterise(text.clone(), size)).await
        && let Some((bitmap, _)) = super::svg::drawn(&value)
    {
        return Ok(bitmap);
    }
    super::image::rasterise_svg(&text, size).await
}

fn delay_ms() -> Option<u32> {
    super::testing_number("__DDI_TEXTURE_DELAY_MS")
        .filter(|ms| *ms > 0.0)
        .map(|ms| ms.min(60_000.0) as u32)
}
