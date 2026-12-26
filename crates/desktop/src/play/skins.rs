//! A play's noteskin readied natively (plan `desktop`, section
//! 3): the skin chosen in the settings (the bundled ones, those in the
//! song folders' `NoteSkins/`, `crate::library::noteskins`), built for the
//! chart's layout through its Lua when it has some (`ddi-noteskin`'s
//! loader, `lunita`) or natively, its images decoded (PNG and the rest
//! through `image`, SVG through `ddi_noteskin::raster`, several at once).
//! The web's `noteskins.rs` does the same with the browser's decoders and
//! its SVG worker, which draws as this does; the two passes (which images the
//! actors use, then the actors with the images' sizes) are its.

use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use ddi_chart::Layout;
use ddi_noteskin::build::{Images, MAX_IMAGE_SIDE, MAX_PIXELS, ProbeSizes};
use ddi_noteskin::said;
use ddi_noteskin::bundled::Index;
use ddi_noteskin::import::{MAX_TEXT, MAX_TEXTS};
use ddi_noteskin::lua::{Env, Pause};
use ddi_noteskin::recent::{ImageKey, RECENT_SECONDS, RecentImages};
use ddi_noteskin::report::{ImageCost, ImageReport, Outcome};
use ddi_noteskin::stops::LoadStop;
use ddi_noteskin::{Folder, Skin};
use ddi_render::noteskin::{NoteskinPlay, SameDocuments};

use super::view::Rgba;
use crate::library::noteskins::{DiskSkin, read_index};

/// A skin ready for a play.
pub struct Prepared {
    /// Authoring tools retain their last valid preview when Lua falls back after an error.
    pub load_error: Option<String>,
    pub key: String,
    /// What a Lua stop counts against ([`DiskSkin::strike_key`]).
    pub strike: String,
    pub play: NoteskinPlay,
    /// Its textures' images, by texture index (`None`: built-in art).
    pub images: Vec<Option<Rgba>>,
    /// What its images cost (plan `noteskin-svg`, step 3).
    pub report: ImageReport,
}

/// A skin's folder as the loader reads it: its files and bounded texts.
/// Authoring tools use the same listing for resolution and coverage reports.
pub fn folder(skin: &DiskSkin) -> Folder {
    let index = if skin.bundled { read_index() } else { None };
    folder_in(skin, index.as_ref())
}

/// The folders of `skins`, each as [`folder`] reads it, the bundled
/// skins' index read once.
pub fn folders(skins: &[DiskSkin]) -> Vec<Folder> {
    let index = if skins.iter().any(|s| s.bundled) {
        read_index()
    } else {
        None
    };
    skins.iter().map(|s| folder_in(s, index.as_ref())).collect()
}

/// [`folder`], with the bundled skins' `index` when it could be read.
fn folder_in(skin: &DiskSkin, index: Option<&Index>) -> Folder {
    // A bundled skin's are in the index.
    if skin.bundled
        && let Some(f) = index.and_then(|i| bundled_folder(i, skin))
    {
        return f;
    }
    let files: Vec<String> = crate::library::files::walk(&skin.dir)
        .listed
        .into_iter()
        .map(|l| l.path.into_string())
        .collect();
    let mut texts = Vec::new();
    let mut total = 0;
    for f in &files {
        if !ddi_noteskin::import::kept_text(f) {
            continue;
        }
        let Some(path) = ddi_library::path::RelPath::new(f).to_path(&skin.dir) else {
            continue;
        };
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.len() > MAX_TEXT || total + meta.len() > MAX_TEXTS {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            total += meta.len();
            texts.push((f.clone(), String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    Folder {
        game: skin.game.clone(),
        name: skin.name.clone(),
        files,
        texts,
    }
}

/// A bundled skin's folder from the index.
fn bundled_folder(index: &Index, skin: &DiskSkin) -> Option<Folder> {
    index
        .skins
        .iter()
        .find(|b| b.folder.game == skin.game && b.folder.name == skin.name)
        .map(|b| b.folder.clone())
}

/// Decodes an image of a skin: its RGBA and the size the skin sees (an
/// SVG's own, drawn at four times that).
pub fn decode_image(path: &Path) -> Result<(Rgba, (u32, u32)), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    decode_bytes(&bytes, is_svg(path))
}

fn is_svg(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
}

/// [`decode_image`] of a file's bytes.
fn decode_bytes(bytes: &[u8], svg: bool) -> Result<(Rgba, (u32, u32)), String> {
    if svg {
        return decode_svg(bytes);
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_SIDE * 4);
    limits.max_image_height = Some(MAX_IMAGE_SIDE * 4);
    limits.max_alloc = Some(512 << 20);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?;
    let size = (img.width(), img.height());
    let img = if size.0.max(size.1) > MAX_IMAGE_SIDE {
        let s = MAX_IMAGE_SIDE as f32 / size.0.max(size.1) as f32;
        img.resize(
            ((size.0 as f32 * s).round() as u32).max(1),
            ((size.1 as f32 * s).round() as u32).max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok((
        Rgba {
            size: [rgba.width(), rgba.height()],
            data: rgba.into_raw(),
        },
        size,
    ))
}

/// The scale skins' SVGs are drawn at ([`ddi_noteskin::build::svg_scale`]
/// for the window's screen, [`set_screen_height`]), as `f64` bits; four
/// times their size until a window says (tests, tools).
static SVG_SCALE_BITS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(ddi_noteskin::build::SVG_SCALE.to_bits());

/// The window's screen is `height` device pixels tall: skins loaded from
/// now on draw their SVGs for it (one already loaded keeps its own).
pub fn set_screen_height(height: u32) {
    SVG_SCALE_BITS.store(
        ddi_noteskin::build::svg_scale(height).to_bits(),
        std::sync::atomic::Ordering::Relaxed,
    );
}

fn svg_scale() -> f64 {
    f64::from_bits(SVG_SCALE_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

/// SVGs rasterised so far ([`decode_svg`]; tests).
static RASTERISED: AtomicUsize = AtomicUsize::new(0);

#[doc(hidden)]
pub fn rasterised() -> usize {
    RASTERISED.load(Ordering::Relaxed)
}

/// An SVG checked (`ddi_noteskin::svg`) and rasterised at the scale the
/// screen needs ([`set_screen_height`]), as the web's SVG worker draws it
/// (`ddi_noteskin::raster`).
pub fn decode_svg(bytes: &[u8]) -> Result<(Rgba, (u32, u32)), String> {
    RASTERISED.fetch_add(1, Ordering::Relaxed);
    let d = ddi_noteskin::raster::decode(bytes, svg_scale())?;
    Ok((
        Rgba {
            size: [d.size.0, d.size.1],
            data: d.pixels,
        },
        d.own,
    ))
}

/// An image decoded.
#[derive(Clone)]
struct Decoded {
    image: Rgba,
    /// The size the skin sees it at.
    own: (u32, u32),
    /// Its pixels' hash (`report::pixels_hash`).
    pixels: u64,
}

impl Decoded {
    /// Whether `other` is this very drawing: the pixels themselves are
    /// compared where the hashes agree, as a file can be made to hash as
    /// another skin's.
    fn same(&self, other: &Decoded) -> bool {
        self.pixels == other.pixels
            && self.own == other.own
            && self.image.size == other.image.size
            && self.image.data == other.image.data
    }

    /// Keeps it in `recent`, drawing `key` of skin `owner`.
    fn keep(self: Arc<Self>, recent: &mut Recent, owner: &str, key: ImageKey, now: f64) {
        let [w, h] = self.image.size.map(u64::from);
        recent.insert(owner, key, self, |a, b| a.same(b), w * h, now);
    }
}

type Recent = RecentImages<Arc<Decoded>>;

/// SVGs a skin's load drew, kept a while for the next load of the same
/// skin (the prompt's diagram's, then the play's), one for the documents
/// drawn to the same pixels and seen at the same size.
static RECENT: LazyLock<Mutex<Recent>> = LazyLock::new(Mutex::default);

/// Lets every drawing kept go (tests).
#[doc(hidden)]
pub fn forget_drawings() {
    if let Ok(mut r) = RECENT.lock() {
        r.clear();
    }
}

/// A trim of [`RECENT`] is waiting.
static TRIMMING: AtomicBool = AtomicBool::new(false);

/// [`decode_bytes`] of an image of skin `owner` whose bytes hash to
/// `hash`, an SVG drawn by a load of the same skin a moment ago taken
/// from [`RECENT`] (a decoder that panics fails that file only).
fn decode_kept(owner: &str, hash: &str, bytes: &[u8], svg: bool) -> Result<Decoded, String> {
    let decode = || {
        let (image, own) = std::panic::catch_unwind(|| decode_bytes(bytes, svg))
            .unwrap_or_else(|_| Err("its decoder failed".into()))?;
        let pixels = ddi_noteskin::report::pixels_hash(image.size, &image.data);
        Ok(Decoded { image, own, pixels })
    };
    let at = svg
        .then(|| std::str::from_utf8(bytes).ok())
        .flatten()
        .and_then(|text| ddi_noteskin::svg::check_svg(text).ok())
        .map(|c| c.raster_size(svg_scale()));
    let Some(at) = at else {
        return decode();
    };
    let key = ImageKey {
        hash: hash.to_string(),
        at,
    };
    let now = crate::clock::now().0;
    let kept = RECENT
        .lock()
        .ok()
        .and_then(|mut r| r.get(owner, &key, now).cloned());
    if let Some(kept) = kept {
        return Ok(kept.as_ref().clone());
    }
    let drawn = decode()?;
    let kept = Arc::new(drawn.clone());
    if let Ok(mut r) = RECENT.lock() {
        kept.keep(&mut r, owner, key, now);
    }
    Ok(drawn)
}

/// Lets [`RECENT`]'s images go once unused long enough: on a thread
/// that checks as each would expire, until none is left.
fn trim_later() {
    if TRIMMING.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = std::thread::Builder::new()
        .name("ddi-noteskin-trim".into())
        .spawn(|| {
            loop {
                std::thread::sleep(Duration::from_secs_f64(RECENT_SECONDS + 1.0));
                let left = RECENT.lock().map_or(0, |mut r| {
                    r.trim(crate::clock::now().0);
                    r.len()
                });
                if left > 0 {
                    continue;
                }
                TRIMMING.store(false, Ordering::Release);
                // A load that ended meanwhile found it set: on for it.
                let more = RECENT.lock().is_ok_and(|r| !r.is_empty());
                if !more || TRIMMING.swap(true, Ordering::AcqRel) {
                    return;
                }
            }
        });
    if started.is_err() {
        TRIMMING.store(false, Ordering::Release);
    }
}

/// The skins being read: a second read of one waits for the first, then
/// finds its drawings in [`RECENT`].
static READING: LazyLock<(Mutex<HashMap<String, u32>>, Condvar)> = LazyLock::new(Default::default);

/// How long a read waits for another of the same skin at most.
const READ_WAIT: Duration = Duration::from_secs(15);

/// A read of a skin under way ([`hold`]); dropped, the next may go.
struct Holding(String);

/// Waits for the reads of skin `key` under way to end (at most
/// [`READ_WAIT`]: then it reads anyway), and holds it.
fn hold(key: &str) -> Holding {
    let (lock, done) = &*READING;
    let deadline = std::time::Instant::now() + READ_WAIT;
    if let Ok(mut reading) = lock.lock() {
        while reading.get(key).is_some_and(|n| *n > 0) {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            match done.wait_timeout(reading, left) {
                Ok((r, _)) => reading = r,
                Err(_) => return Holding(key.to_string()),
            }
        }
        *reading.entry(key.to_string()).or_default() += 1;
    }
    Holding(key.to_string())
}

impl Drop for Holding {
    fn drop(&mut self) {
        let (lock, done) = &*READING;
        if let Ok(mut reading) = lock.lock()
            && let Some(n) = reading.get_mut(&self.0)
        {
            *n = n.saturating_sub(1);
            if *n == 0 {
                reading.remove(&self.0);
            }
        }
        done.notify_all();
        trim_later();
    }
}

/// The pixels decoding the image at `path` keeps ([`decode_image`]'s
/// size), read from its header or, for an SVG, its root; `None` when it
/// cannot be read (decoding it would fail too).
fn image_pixels(path: &Path) -> Option<u64> {
    let (w, h) = if is_svg(path) {
        let bytes = std::fs::read(path).ok()?;
        if bytes.len() > ddi_noteskin::svg::MAX_SVG {
            return None;
        }
        ddi_noteskin::svg::check_svg(std::str::from_utf8(&bytes).ok()?)
            .ok()?
            .raster_size(svg_scale())
    } else {
        let size = image::ImageReader::open(path)
            .ok()?
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok()?;
        ddi_noteskin::svg::raster_size(size, 1.0)
    };
    Some(u64::from(w) * u64::from(h))
}

/// Where an image to decode comes from: a file of the skin, or a
/// component's part made from one (`ddi_noteskin::component::part_svg`).
enum ImageSource {
    File(std::path::PathBuf),
    Svg(String),
}

/// A hash seed for a skin's VMs.
fn hash_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u8(0);
    h.finish()
}

/// The host clock for a load's Lua (a skin's, a song's scripts'),
/// seconds, as fast as [`scale_load_clock_for_tests`] makes it.
pub(crate) fn clock() -> Box<dyn FnMut() -> f64> {
    let scale = f64::from_bits(LOAD_CLOCK_SCALE.load(Ordering::Relaxed));
    if scale == 1.0 {
        return Box::new(|| crate::clock::now().0);
    }
    let start = crate::clock::now().0;
    Box::new(move || start + (crate::clock::now().0 - start) * scale)
}

/// The readings' threads refused ([`Reading::refuse_threads_for_tests`]).
static REFUSE_THREADS: AtomicBool = AtomicBool::new(false);

/// How fast a skin load's Lua sees time pass (1: as it does).
static LOAD_CLOCK_SCALE: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0x3FF0_0000_0000_0000);

/// TESTS ONLY: a load's Lua (a skin's, a song's scripts',
/// `crate::play::scripts`) sees time pass `scale` times as fast, so that
/// its clock (`ddi_noteskin::lua::LoadBudget`'s seconds, the backstop,
/// and `LOAD_TURN`, a turn's end) comes as it would on a machine that
/// much slower or busier, without loading the machine.
#[doc(hidden)]
pub fn scale_load_clock_for_tests(scale: f64) {
    LOAD_CLOCK_SCALE.store(scale.to_bits(), Ordering::Relaxed);
}

/// Builds skin `name` through its Lua for `layout` (the shells' way,
/// [`NoteskinPlay::load_lua`]), giving the host its turns with `pause`
/// (none: to its end on this thread); why it could not.
#[allow(clippy::too_many_arguments)]
async fn lua_play(
    folders: &[Folder],
    game: &str,
    name: &str,
    env: Env,
    seed: u64,
    layout: &Layout,
    images: &dyn Images,
    pause: Option<&mut Pause>,
) -> Result<Option<NoteskinPlay>, LoadStop> {
    NoteskinPlay::load_lua(
        folders,
        game,
        name,
        env,
        seed,
        layout,
        images,
        clock(),
        pause,
    )
    .await
}

/// A turn of the host in a load ([`Pause`]): the poll running the load
/// ends there ([`Building::poll`]).
fn host_turn() -> Pin<Box<dyn Future<Output = ()>>> {
    let mut paused = false;
    Box::pin(std::future::poll_fn(move |_| {
        if std::mem::replace(&mut paused, true) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }))
}

/// What readying a skin does off the UI thread ([`read`], `Send`): its
/// folders read, the images its actors use found (its Lua run once for
/// that), those decoded. [`build`] makes the skin from it on the UI
/// thread (a skin's Lua stays on the thread it was made on).
pub struct Read {
    key: String,
    strike: String,
    folders: Vec<Folder>,
    /// The folders on disk, in the same order.
    dirs: Vec<std::path::PathBuf>,
    names: Vec<String>,
    /// Each one's key, which a record says through `ddi_noteskin::said`
    /// (an imported skin's folder's name never).
    keys: Vec<String>,
    game: String,
    name: String,
    env: Env,
    seed: u64,
    with_lua: bool,
    lua_error: Option<LoadStop>,
    record_failures: bool,
    sizes: ProbeSizes,
    decoded: HashMap<(usize, String), Rgba>,
    /// Their pixels' hashes, made on the threads that decoded them
    /// (`ddi_noteskin::report::pixels_hash`).
    pixels_hashes: HashMap<(usize, String), u64>,
    /// Parts' documents drawn, each once.
    documents: SameDocuments,
    pixels: u64,
    report: ImageReport,
}

/// Reads skin `key` for `layout` (`env` for its Lua), among `skins`: its
/// files, and its images decoded; `None` when there is no such skin, it
/// does not load, or the layout's lanes are not its buttons. Any thread.
pub fn read(key: &str, layout: &Layout, env: Env, skins: &[DiskSkin]) -> Option<Read> {
    read_inner(key, layout, env, skins, true)
}

fn read_inner(
    key: &str,
    layout: &Layout,
    env: Env,
    skins: &[DiskSkin],
    record_failures: bool,
) -> Option<Read> {
    let _holding = hold(key);
    let mut stored: Vec<DiskSkin> = skins.to_vec();
    ddi_noteskin::skin::load_order(&mut stored, |s| s.key() == key, |s| s.bundled)?;
    let folders = folders(&stored);
    let chosen = &stored[0];
    // The skin its parameters pick (a color scheme's), loaded in its place
    // (`ddi_noteskin::params`).
    let skin = match ddi_noteskin::params::head(&folders, &chosen.game, &chosen.name, &env.params) {
        Ok(s) => s,
        Err(e) => {
            ddi_shell::records::skin_not_loaded(key, &e);
            return None;
        }
    };
    let head = skin.name.clone();
    // Its Lua stopped twice this run: drawn without it.
    let strike = chosen.strike_key();
    let lua_off = record_failures
        .then(|| crate::library::noteskins::lua_off(&strike))
        .flatten();
    if let Some(why) = &lua_off {
        ddi_shell::records::skin_lua_off(key, why);
    }
    let with_lua = lua_off.is_none() && skin.runs_lua();
    let env = env.for_skin(&chosen.game, layout);
    let seed = hash_seed();
    let mut lua_error = None;
    let sizes = ProbeSizes::probe();
    // First pass: which images the actors use (on this thread, the
    // reading's, to its end).
    if with_lua {
        match crate::block_on(lua_play(
            &folders,
            &chosen.game,
            &head,
            env.clone(),
            seed,
            layout,
            &sizes,
            None,
        )) {
            Ok(Some(_)) => {}
            Ok(None) => return None,
            Err(e) => lua_error = Some(e),
        }
    }
    if NoteskinPlay::native_fallback(with_lua, lua_error.as_ref())
        && NoteskinPlay::new(&skin, layout, &sizes, true).is_none()
    {
        // Built natively it is nothing (a skin of components drawn by its
        // Lua): no skin at all, and why.
        let why = match &lua_error {
            Some(e) => format!("its Lua stopped while reading ({e}) and it has nothing without it"),
            None => "it has nothing to draw without its Lua".to_string(),
        };
        crate::library::noteskins::load_failed(&strike, &why);
        return None;
    }
    drop(skin);
    let mut r = Read {
        key: key.to_string(),
        strike,
        game: chosen.game.clone(),
        name: head,
        dirs: stored.iter().map(|s| s.dir.clone()).collect(),
        names: stored.iter().map(|s| s.name.clone()).collect(),
        keys: stored.iter().map(|s| s.key()).collect(),
        folders,
        env,
        seed,
        with_lua,
        lua_error,
        record_failures,
        sizes,
        decoded: HashMap::new(),
        pixels_hashes: HashMap::new(),
        documents: SameDocuments::default(),
        pixels: 0,
        report: ImageReport::default(),
    };
    r.decode();
    Some(r)
}

impl Read {
    /// The images the last pass asked for, decoded (the skin's pixels
    /// capped): admitted in turn while the skin's pixels are under
    /// [`MAX_PIXELS`] (each one's from its header), then decoded on
    /// several threads.
    fn decode(&mut self) {
        // Component files: their components read, every part of those the
        // skin asked for drawn as an image of its own
        // (`ddi_noteskin::component`).
        let mut generated: Vec<(usize, String, String)> = Vec::new();
        for ((i, path), ids) in self.sizes.take_asked_components() {
            let read = self
                .dirs
                .get(i)
                .and_then(|dir| ddi_library::path::RelPath::new(&path).to_path(dir))
                .ok_or_else(|| "its path leaves its folder".to_string())
                .and_then(|file| std::fs::read_to_string(file).map_err(|e| e.to_string()));
            let found = read.and_then(|text| {
                let read = ddi_noteskin::component::part_documents(&path, &text)?;
                let mut asked = read.documents;
                asked.retain(|d| ids.contains(&d.component));
                generated.extend(asked.into_iter().map(|d| (i, d.path, d.document)));
                Ok(read.components)
            });
            if let Err(e) = &found {
                ddi_shell::records::skin_parts_unread(
                    self.keys.get(i).map_or("", String::as_str),
                    &path,
                    e,
                );
            }
            self.sizes.components.insert((i, path), found);
        }
        let mut admitted = Vec::new();
        // Parts whose documents another's is: `(part, that one's)`.
        let mut copies = Vec::new();
        let asked = self.sizes.take_asked();
        let generated = generated.into_iter().map(|(i, p, doc)| (i, p, Some(doc)));
        for (i, path, doc) in asked
            .into_iter()
            .map(|(i, p)| (i, p, None))
            .chain(generated)
        {
            if self.decoded.contains_key(&(i, path.clone())) || self.documents.is_copy(i, &path) {
                continue;
            }
            let (Some(dir), Some(name), Some(key)) =
                (self.dirs.get(i), self.names.get(i), self.keys.get(i))
            else {
                continue;
            };
            let mut cost = ImageCost::left_out(name, &path);
            // A part of a document drawn already costs nothing more.
            if let Some(first) = doc
                .as_ref()
                .and_then(|d| self.documents.first_of(i, &path, d))
            {
                cost.svg = true;
                self.report.images.push(cost);
                copies.push((i, path, first, self.report.images.len() - 1));
                continue;
            }
            if self.pixels >= MAX_PIXELS {
                ddi_shell::records::skin_too_large(key, &path);
                self.report.images.push(cost);
                continue;
            }
            // A gradient's ramp a material samples: drawn from its file.
            let doc = doc.or_else(|| {
                let (file, _) = ddi_noteskin::component::split_ramp_path(&path)?;
                let text = ddi_library::path::RelPath::new(file)
                    .to_path(dir)
                    .and_then(|f| std::fs::read_to_string(f).ok());
                match text.map(|t| ddi_noteskin::component::derived_svg(&path, &t)) {
                    Some(Some(Ok(doc))) => Some(doc),
                    other => {
                        let why = match other {
                            Some(Some(Err(e))) => e,
                            _ => "its file could not be read".into(),
                        };
                        ddi_log::warn!(
                            target: "ddi::skin",
                            skin = %said::skin(key),
                            file = %said::skin_file(key, &path),
                            why = %said::skin_text(key, &why),
                            "a ramp was not drawn"
                        );
                        None
                    }
                }
            });
            let source = match doc {
                Some(doc) => {
                    cost.svg = true;
                    if let Ok(c) = ddi_noteskin::svg::check_svg(&doc) {
                        let (w, h) = c.raster_size(svg_scale());
                        self.pixels += u64::from(w) * u64::from(h);
                    }
                    ImageSource::Svg(doc)
                }
                None => {
                    let Some(file) = ddi_library::path::RelPath::new(&path).to_path(dir) else {
                        ddi_log::warn!(
                            target: "ddi::skin",
                            skin = %said::skin(key),
                            file = %said::skin_file(key, &path),
                            "its path leaves its folder"
                        );
                        cost.outcome = Outcome::Failed("its path leaves its folder".into());
                        self.report.images.push(cost);
                        continue;
                    };
                    if let Some(pixels) = image_pixels(&file) {
                        self.pixels += pixels;
                    }
                    ImageSource::File(file)
                }
            };
            self.report.images.push(cost);
            admitted.push((i, path, source, self.report.images.len() - 1));
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let owner = self.key.as_str();
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, 8)
            .min(admitted.len());
        let drawn = format!(
            "skin {}: its {} images read, drawn and hashed on {threads} threads",
            said::skin(owner),
            admitted.len()
        );
        let mut decoded: Vec<_> = crate::start_log::span(&drawn, || std::thread::scope(|scope| {
            let workers: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut out = Vec::new();
                        loop {
                            let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some((_, _, source, _)) = admitted.get(n) else {
                                return out;
                            };
                            let (bytes, svg) = match source {
                                ImageSource::File(file) => (std::fs::read(file), is_svg(file)),
                                ImageSource::Svg(doc) => (Ok(doc.as_bytes().to_vec()), true),
                            };
                            let hash = bytes
                                .as_ref()
                                .map(|b| ddi_noteskin::report::hash(b))
                                .unwrap_or_default();
                            let result = bytes
                                .map_err(|e| e.to_string())
                                .and_then(|b| decode_kept(owner, &hash, &b, svg));
                            out.push((n, hash, result));
                        }
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap_or_default())
                .collect()
        }));
        decoded.sort_by_key(|(n, _, _)| *n);
        for (n, hash, result) in decoded {
            let (i, path, _, at) = &admitted[n];
            let cost = &mut self.report.images[*at];
            cost.hash = hash;
            match result {
                Ok(Decoded { image, own, pixels }) => {
                    cost.own = own;
                    cost.decoded = (image.size[0], image.size[1]);
                    cost.outcome = Outcome::Kept;
                    self.sizes.sizes.insert((*i, path.clone()), own);
                    self.pixels_hashes.insert((*i, path.clone()), pixels);
                    self.decoded.insert((*i, path.clone()), image);
                }
                Err(e) => {
                    ddi_shell::records::skin_image_unread(&self.keys[*i], path, &e);
                    cost.outcome = Outcome::Failed(e);
                }
            }
        }
        // A part of a document drawn already: as that one came out, its
        // image that one's (`NoteskinPlay::take_images`).
        for (i, path, first, at) in copies {
            let name = self.names.get(i).map_or("", String::as_str);
            if self.report.copy_outcome(at, name, &first)
                && let Some(size) = self.sizes.sizes.get(&(i, first)).copied()
            {
                self.sizes.sizes.insert((i, path), size);
            }
        }
        self.sizes.probe = false;
    }
}

/// The skin [`read`] read, made for `layout` on this thread (its Lua's
/// second pass, with the images' sizes), to its end: for tests and tools.
/// The UI thread makes it in turns instead ([`Building`]).
pub fn build(r: Read, layout: &Layout) -> Option<Prepared> {
    crate::block_on(build_in(r, layout, None))
}

/// The longest a [`Building`] runs in one poll (a turn of the load may
/// end past it, by at most `ddi_noteskin::lua::LOAD_TURN` and a step):
/// the loop draws between polls.
pub const BUILD_TURN: Duration = Duration::from_millis(6);

/// A skin [`read`] read, being made for its layout on the UI thread (a
/// skin's Lua stays on the thread it was made on) in turns: its Lua's
/// second pass gives the loop its turn every `ddi_noteskin::lua::LOAD_TURN`
/// or `LOAD_SLICE` fuel, and a poll runs for about [`BUILD_TURN`], so a
/// skin, however its Lua behaves, never holds the window for longer.
pub struct Building(
    Pin<Box<dyn Future<Output = Option<Prepared>>>>,
    /// The window's thread's time in it, its polls, and when it began
    /// (for the start's timeline).
    Duration,
    u32,
    Instant,
);

impl Building {
    pub fn new(r: Read, layout: &Layout) -> Building {
        let layout = layout.clone();
        Building(
            Box::pin(async move {
                let mut pause = host_turn;
                build_in(r, &layout, Some(&mut pause)).await
            }),
            Duration::ZERO,
            0,
            Instant::now(),
        )
    }

    /// Makes it on for about [`BUILD_TURN`]: the skin once made (`None`
    /// inside: none to draw with).
    pub fn poll(&mut self) -> Option<Option<Prepared>> {
        let started = Instant::now();
        let mut cx = Context::from_waker(Waker::noop());
        self.2 += 1;
        loop {
            match self.0.as_mut().poll(&mut cx) {
                Poll::Ready(p) => {
                    self.1 += started.elapsed();
                    if crate::start_log::early() {
                        crate::start_log::mark(&format!(
                            "a skin made on the window's thread: {:.1} ms in {} turns, over {:.0} ms",
                            self.1.as_secs_f64() * 1000.0,
                            self.2,
                            self.3.elapsed().as_secs_f64() * 1000.0
                        ));
                    }
                    return Some(p);
                }
                Poll::Pending if started.elapsed() >= BUILD_TURN => {
                    self.1 += started.elapsed();
                    return None;
                }
                Poll::Pending => {}
            }
        }
    }
}

/// A skin readied for the UI thread: read on a thread of its own
/// ([`Reading`]), then made in turns ([`Building`]).
pub struct Readying {
    reading: Reading,
    layout: Layout,
    building: Option<Building>,
}

impl Readying {
    pub fn new(reading: Reading, layout: &Layout) -> Readying {
        Readying {
            reading,
            layout: layout.clone(),
            building: None,
        }
    }

    /// Moves it on: the skin once ready (`None` inside: none to draw
    /// with).
    pub fn poll(&mut self) -> Option<Option<Prepared>> {
        if self.building.is_none() {
            match self.reading.poll()? {
                Some(read) => self.building = Some(Building::new(read, &self.layout)),
                None => return Some(None),
            }
        }
        self.building.as_mut()?.poll()
    }
}

/// [`build`], giving the host its turns with `pause`.
async fn build_in(mut r: Read, layout: &Layout, pause: Option<&mut Pause>) -> Option<Prepared> {
    let mut play = None;
    if r.with_lua && r.lua_error.is_none() {
        match lua_play(
            &r.folders,
            &r.game,
            &r.name,
            r.env.clone(),
            r.seed,
            layout,
            &r.sizes,
            pause,
        )
        .await
        {
            Ok(p) => play = p,
            Err(e) => {
                r.lua_error = Some(e);
                // Natively instead: its images found and decoded.
                r.sizes.probe = true;
                if let Ok(skin) = Skin::load(&r.folders, &r.game, &r.name) {
                    let _ = NoteskinPlay::new(&skin, layout, &r.sizes, true);
                }
                r.decode();
            }
        }
    }
    if let Some(e) = &r.lua_error
        && r.record_failures
    {
        // The shared rule: the clock alone is no strike
        // (`ddi_noteskin::stops`).
        crate::library::noteskins::lua_stopped(&r.strike, e.cause, &e.line());
    }
    if play.is_none() && NoteskinPlay::native_fallback(r.with_lua, r.lua_error.as_ref()) {
        let skin = Skin::load(&r.folders, &r.game, &r.name).ok()?;
        play = NoteskinPlay::new(&skin, layout, &r.sizes, true);
        // Built so for the clock alone: a stand-in, tried again at its
        // next readying.
        if let Some(p) = &mut play {
            p.mark_stand_in(r.lua_error.as_ref());
        }
    }
    let Some(mut play) = play else {
        let why = match &r.lua_error {
            Some(e) => format!("its Lua stopped while loading ({e}) and it has nothing without it"),
            None => "it has nothing to draw".to_string(),
        };
        crate::library::noteskins::load_failed(&r.strike, &why);
        return None;
    };
    let (mut images, same) = play.take_images(&mut r.decoded, &r.documents.same);
    // Each image's pixels' hash as its reading thread made it (round
    // PX-C: hashing 60 Mpx here held the window's thread 40 to 70 ms in
    // one turn); made here for any it did not.
    let hashes: Vec<Option<u64>> = play
        .texture_keys()
        .iter()
        .map(|k| match k {
            ddi_noteskin::build::TextureKey::Skin {
                dir: ddi_noteskin::Dir::Folder(f),
                path,
            } => {
                let key = (*f, path.clone());
                let source = match r.documents.same.get(&key) {
                    Some(first) => (key.0, first.clone()),
                    None => key,
                };
                r.pixels_hashes.get(&source).copied()
            }
            _ => None,
        })
        .collect();
    share_images(&mut play, &mut images, &hashes, &r.names, &mut r.report, same);
    for n in &play.notes {
        ddi_shell::records::skin_note(&r.key, n);
    }
    ddi_shell::records::skin_loaded(&r.key, &r.report.summary());
    Some(Prepared {
        load_error: r.lua_error.map(|e| e.why),
        key: r.key,
        strike: r.strike,
        play,
        images,
        report: r.report,
    })
}

/// Lets each image whose pixels an earlier one has go, its texture given
/// that one's (`NoteskinPlay::share_textures`), and says so in `report`
/// for those and for `same`, the textures of one document
/// (`NoteskinPlay::take_images`).
fn share_images(
    play: &mut NoteskinPlay,
    images: &mut [Option<Rgba>],
    hashes: &[Option<u64>],
    names: &[String],
    report: &mut ImageReport,
    same: Vec<(usize, usize)>,
) {
    // Each image's pixels' hash, kept on the play by the sharing: what
    // says another load's images are these (`ddi_render::skin_store`).
    let pixels = play.share_textures(
        |i| {
            let image = images.get(i)?.as_ref()?;
            Some(
                hashes
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or_else(|| ddi_noteskin::report::pixels_hash(image.size, &image.data)),
            )
        },
        |a, b| match (&images[a], &images[b]) {
            (Some(a), Some(b)) => a.size == b.size && a.data == b.data,
            _ => false,
        },
    );
    let keys = play.texture_keys();
    let path = |i: usize| match keys.get(i) {
        Some(ddi_noteskin::build::TextureKey::Skin {
            dir: ddi_noteskin::Dir::Folder(f),
            path,
        }) => Some((names.get(*f)?.as_str(), path.as_str())),
        _ => None,
    };
    for (i, with) in same.into_iter().chain(pixels) {
        images[i] = None;
        if let (Some((skin, path)), Some((_, with))) = (path(i), path(with)) {
            report.share(skin, path, with);
        }
    }
}

/// Readies skin `key` for `layout` (`env` for its Lua), among `skins`,
/// all on this thread ([`read`] then [`build`]): `None` when there is no
/// such skin, it does not load, or the layout's lanes are not its
/// buttons.
pub fn prepare(key: &str, layout: &Layout, env: Env, skins: &[DiskSkin]) -> Option<Prepared> {
    build(read(key, layout, env, skins)?, layout)
}

/// The authoring preview uses the same loader but retries corrected scripts without a play's
/// persistent strike count. `Prepared::load_error` reports a fallback instead of hiding it.
pub fn prepare_authoring(
    key: &str,
    layout: &Layout,
    env: Env,
    skins: &[DiskSkin],
) -> Option<Prepared> {
    build(read_inner(key, layout, env, skins, false)?, layout)
}

/// A skin read on a thread of its own; dropped, its answer is let go (a
/// pick passed over).
/// `DDI_SKIN_DELAY_MS`: a play's skin takes this much longer to read, a
/// testing aid for the start prompt's loading in the background
/// (plan `start-prompt`; the web's `__DDI_SKIN_DELAY_MS`).
fn test_delay() {
    if let Some(ms) = std::env::var("DDI_SKIN_DELAY_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        std::thread::sleep(std::time::Duration::from_millis(ms.min(60_000)));
    }
}

pub struct Reading {
    rx: std::sync::mpsc::Receiver<Option<Read>>,
}

impl Reading {
    /// Starts reading skin `key` for `layout` among the song folders'
    /// (taken here: the settings are this thread's) and the bundled
    /// skins; `wake` wakes the loop when it is done.
    pub fn start(
        key: &str,
        layout: &Layout,
        env: Env,
        wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    ) -> Reading {
        Reading::among(key, layout, env, crate::library::all_folders(), wake)
    }

    /// Starts reading the first of `wants` one can pick for `layout`
    /// ([`ddi_shell::first_there`]: a chosen skin no longer there is
    /// drawn as Options shows it), as [`Reading::start`]; none for the
    /// built-in arrows.
    pub fn first(
        wants: ddi_shell::SkinWants,
        layout: &Layout,
        wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    ) -> Reading {
        Reading::spawn(crate::library::all_folders(), layout, wake, |skins| {
            test_delay();
            Some(ddi_shell::first_there(
                wants,
                &crate::library::noteskins::choices(skins),
            ))
        })
    }

    /// [`Reading::start`] among the skins of `folders`.
    pub fn among(
        key: &str,
        layout: &Layout,
        env: Env,
        folders: Vec<std::path::PathBuf>,
        wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    ) -> Reading {
        let key = key.to_string();
        Reading::spawn(folders, layout, wake, |_| Some((key, env)))
    }

    /// TESTS ONLY: the next readings' threads do not start, as when the
    /// system refuses a thread (a machine at its limits).
    #[doc(hidden)]
    pub fn refuse_threads_for_tests(refuse: bool) {
        REFUSE_THREADS.store(refuse, Ordering::Relaxed);
    }

    /// Reads the skin `pick` picks among the skins of `folders` (with
    /// what its Lua is told), on a thread.
    fn spawn(
        folders: Vec<std::path::PathBuf>,
        layout: &Layout,
        wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
        pick: impl FnOnce(&[DiskSkin]) -> Option<(String, Env)> + Send + 'static,
    ) -> Reading {
        let (tx, rx) = std::sync::mpsc::channel();
        let layout = layout.clone();
        let refused = REFUSE_THREADS.load(Ordering::Relaxed);
        let started = std::thread::Builder::new()
            .name("ddi-noteskin".into())
            .spawn(move || {
                if refused {
                    // As if the system had refused the thread.
                    return;
                }
                let skins = crate::library::noteskins::all(&folders);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let (key, env) = pick(&skins)?;
                    crate::start_log::span(&format!("skin {} read on its thread", said::skin(&key)), || {
                        read(&key, &layout, env, &skins)
                    })
                }))
                .unwrap_or_else(|panic| {
                    let why = panic
                        .downcast_ref::<String>()
                        .map(String::as_str)
                        .or_else(|| panic.downcast_ref::<&str>().copied())
                        .unwrap_or("a panic");
                    crate::library::noteskins::load_failed(
                        "a skin",
                        &format!("its reading stopped: {why}"),
                    );
                    None
                });
                if tx.send(r).is_ok()
                    && let Some(w) = wake
                {
                    w();
                }
            });
        if let Err(e) = started {
            crate::library::noteskins::load_failed(
                "a skin",
                &format!("its reading thread could not start: {e}"),
            );
        }
        if refused {
            crate::library::noteskins::load_failed(
                "a skin",
                "its reading thread could not start (refused for a test)",
            );
        }
        Reading { rx }
    }

    /// The skin read, once it is (`Some(None)`: none to draw with).
    pub fn poll(&self) -> Option<Option<Read>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two documents drawn to the same pixels are kept as one image.
    #[test]
    fn drawings_of_the_same_pixels_are_kept_once() {
        let svg = |more: &str| {
            format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\">\
                 <rect width=\"8\" height=\"8\" fill=\"#123456\"/>{more}</svg>"
            )
        };
        let kept = |doc: &str| {
            let hash = ddi_noteskin::report::hash(doc.as_bytes());
            let drawn = decode_kept("kept once", &hash, doc.as_bytes(), true).expect("it draws");
            let checked = ddi_noteskin::svg::check_svg(doc).unwrap();
            let at = checked.raster_size(svg_scale());
            let now = crate::clock::now().0;
            let mut r = RECENT.lock().unwrap();
            let key = ImageKey { hash, at };
            (r.get("kept once", &key, now).cloned().expect("kept"), drawn)
        };
        let (one, _) = kept(&svg(""));
        let (other, drawn) = kept(&svg("<g/>"));
        assert!(Arc::ptr_eq(&one, &other));
        assert_eq!((drawn.own, drawn.pixels), (one.own, one.pixels));
        assert!(drawn.image.data == one.image.data);
    }

    /// Two images of one size whose pixels hash alike, as a file made to
    /// hash as another skin's does, are kept as two.
    #[test]
    fn drawings_that_only_hash_alike_are_kept_as_two() {
        let mut recent = Recent::default();
        let key = |hash: &str| ImageKey {
            hash: hash.into(),
            at: (1, 1),
        };
        let drawings = [("one", 0), ("other", 255)];
        for (skin, value) in drawings {
            let image = Rgba {
                size: [1, 1],
                data: vec![value; 4],
            };
            let drawn = Decoded {
                image,
                own: (1, 1),
                pixels: 7,
            };
            Arc::new(drawn).keep(&mut recent, skin, key(skin), 0.0);
        }
        assert_eq!(recent.pixels(), 2);
        for (skin, value) in drawings {
            let kept = recent.get(skin, &key(skin), 0.0).expect("kept");
            assert_eq!(kept.image.data, [value; 4], "{skin}'s own");
        }
    }
}
