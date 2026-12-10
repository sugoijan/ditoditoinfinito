//! What the first screens need, loaded under the boot shell so they
//! come whole and the first transitions are instant: the theme's
//! essential images (`ddi_ui::screens::essential_images`: the title,
//! the rain, the wordmark, the hint atlases) into the painter's texture
//! cache at the sides the screens draw them, the song manifest and the
//! bundled skins' index into their caches, and the skin the settings
//! name readied for their style on the app's one field preview
//! (`field_preview`), so the first prompt and the first play have it.
//! The shell's bar runs its last stretch on them (`crate::opening`:
//! each texture, the three others as units, each weighted by the
//! milliseconds it should take, so the bar keeps one pace: a round trip
//! for the manifest and the index; for the skin its bytes on the link
//! as the shell measured it downloading the game, and its drawings at
//! what the last load of it took, remembered in `localStorage`) and
//! the shell fades once every one is in. A skin that should take
//! longer than the shell waits for one is not waited for at all: it
//! loads on behind the menu. At the fade the app phase's bytes and its
//! own time are left for the shell (`ddi.boot.v1`), which sizes the
//! download's share of the bar from them next time. What is per song or
//! per choice (banners, other skins, movies) loads when it is drawn, as
//! before.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ddi_actor::screen::VirtualScreen;
use ddi_chart::Layout;
use ddi_render::texture_cache::TextureKey;
use ddi_ui::screens::prompt_controls::Controls;

use crate::opening::PreloadIn;
use crate::settings::Settings;
use crate::web::gfx::Gfx;
use ddi_ui::screens::Env as ThemeEnv;

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
    /// Which skin for which style the preload readies (`style:skin`):
    /// what its load's memory is of.
    static NAME: RefCell<String> = const { RefCell::new(String::new()) };
    /// The skin's load, put off to the fade where the skin is not
    /// waited for, so its files do not take the link from what is.
    static DEFERRED: RefCell<Option<Deferred>> = const { RefCell::new(None) };
}

/// A skin's load put off to the fade: the device and the controls the
/// preview readies it for, and the bundled skin to ask the files of.
type Deferred = (Rc<Gfx>, Controls, Option<(String, Layout)>);

/// `localStorage`'s key for this skin's last load: `name;draws;bytes`.
const MEMORY_KEY: &str = "ddi.preload.v1";
/// `localStorage`'s key for the shell's plan of the app's phase:
/// `bytes;ms` (its own time, the bytes' apart).
const PLAN_KEY: &str = "ddi.boot.v1";

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn remembered(name: &str) -> Option<(u32, u64)> {
    let value = local_storage()?.get_item(MEMORY_KEY).ok()??;
    let (rest, bytes) = value.rsplit_once(';')?;
    let (kept, draws) = rest.rsplit_once(';')?;
    (kept == name).then(|| Some((draws.parse().ok()?, bytes.parse().ok()?)))?
}

fn remember(name: &str, draws: u32, bytes: u64) {
    if let Some(storage) = local_storage() {
        let _ = storage.set_item(MEMORY_KEY, &format!("{name};{draws};{bytes}"));
    }
}

/// The skin's load came in (`crate::opening`): its drawings and bytes,
/// remembered for the next load of the same skin.
pub(crate) fn remember_load(draws: u32, bytes: u64) {
    NAME.with_borrow(|name| remember(name, draws, bytes));
}

/// Starts the loads, once: from the first UI host's first frame on a
/// device (`vp` its virtual screen, for the title's side). `warm`: the
/// skin is readied on the preview here (a page's host; the play route's
/// prompt readies the chart's own on it, and a second load of the same
/// skin would double the drawing).
pub(crate) fn start(env: &ThemeEnv, vp: VirtualScreen, gfx: &Rc<Gfx>, warm: bool) {
    if STARTED.with(|s| s.replace(true)) {
        return;
    }
    // The images, asked of the painter as a draw would: the next
    // frame's `prepare_textures` fetches and decodes them.
    let dpr = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio()) as f32;
    let images = ddi_ui::screens::essential_images(env, vp);
    crate::web::screen::with_painter(gfx, |p| {
        for (source, side) in &images {
            p.load_texture(TextureKey::drawn(source.as_str(), side * dpr));
        }
    });
    // The preload's steps as the logging's spans (`ddi_log`; with `log=`
    // on the Performance panel's timeline).
    let manifest = ddi_log::info_span!(target: "ddi::boot", "song manifest");
    wasm_bindgen_futures::spawn_local(async move {
        let _ = crate::songs::load_manifest().await;
        drop(manifest);
        crate::boot::manifest_in();
    });
    // The skin the settings name, for their style (`crate::opening`
    // reports it), its files all asked for as soon as the index names
    // them.
    let settings = Settings::load();
    let want =
        ddi_shell::field_preview_skin(&settings, &ddi_shell::field_preview_options(&settings));
    let name = format!(
        "{}:{}",
        settings.style,
        settings.noteskin.as_deref().unwrap_or_default()
    );
    let wait = crate::boot::preload(PreloadIn {
        bandwidth: crate::boot::bandwidth(),
        remembered: remembered(&name),
        bytes_at: crate::noteskins::fetches().0,
        draws_at: crate::web::svg::counts().0,
        texture_bytes_at: crate::web::textures::bytes(),
    });
    NAME.with_borrow_mut(|n| *n = name);
    let layout = Layout::builtin(&settings.style).unwrap_or_else(Layout::dance_single);
    let controls = Controls::new(&layout, &settings);
    let skin = want.key.clone().map(|key| (key, want.layout()));
    if wait {
        if warm {
            warm_preview(gfx, &controls);
        }
    } else {
        let deferred = warm.then(|| (gfx.clone(), controls, skin.clone()));
        DEFERRED.with_borrow_mut(|d| *d = deferred);
    }
    let index = ddi_log::info_span!(target: "ddi::boot", "skins' index");
    wasm_bindgen_futures::spawn_local(async move {
        let _ = crate::noteskins::bundled().await;
        drop(index);
        // The skins one can pick, for the prompt's options' first frame.
        wasm_bindgen_futures::spawn_local(async {
            let _ = crate::noteskins::choices().await;
        });
        let prefetched = match &skin {
            Some((key, layout)) if wait => Some(crate::noteskins::prefetch(key, layout)),
            _ => None,
        };
        crate::boot::index_in(prefetched);
    });
}

/// Readies the skin for `controls` on the app's field preview.
fn warm_preview(gfx: &Rc<Gfx>, controls: &Controls) {
    let slot = crate::field_preview::slot();
    let mut s = slot.borrow_mut();
    if s.as_ref().is_none_or(|f| !f.on(gfx)) {
        *s = Some(crate::field_preview::FieldPreviewHost::new(gfx));
    }
    if let Some(f) = s.as_mut() {
        f.warm(gfx, &Rc::downgrade(&slot), controls);
    }
}

/// The shell fades: what the app's phase took is left for the shell's
/// next plan (`crate::opening` says what, and whether).
pub(crate) fn finished() {
    let (_, fetched) = crate::noteskins::fetches();
    if let Some((bytes, own)) = crate::boot::plan(fetched, crate::web::textures::bytes())
        && let Some(storage) = local_storage()
    {
        let _ = storage.set_item(PLAN_KEY, &format!("{bytes};{own:.0}"));
    }
    // The skin put off: its files asked for together now, and readied
    // on the preview once the screen's entrance is done (a load parses
    // the skin's components on the main thread).
    if let Some((gfx, controls, skin)) = DEFERRED.with_borrow_mut(Option::take) {
        if let Some((key, layout)) = skin {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = crate::noteskins::bundled().await;
                crate::noteskins::prefetch(&key, &layout);
            });
        }
        gloo::timers::callback::Timeout::new(DEFERRED_WARM_MS, move || {
            warm_preview(&gfx, &controls)
        })
        .forget();
    }
}

/// How long after the shell's fade a skin put off is readied on the
/// preview: after the first screen's entrance.
const DEFERRED_WARM_MS: u32 = 1000;
