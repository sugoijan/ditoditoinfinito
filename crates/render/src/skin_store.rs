//! One copy of a skin's textures a device (round CH4, the code review's
//! design note): a renderer that installs a skin whose images another
//! renderer on the same device has uploaded and packed already adopts
//! them, making only its own bind groups ([`crate::Renderer::adopt_noteskin`]);
//! the first one to install it shares what it uploaded once it is packed,
//! by its first frame or as it is readied ahead of any
//! ([`crate::Renderer::share_noteskin`]). Options'
//! field preview, a chooser's stills and live tiles, the editor's field
//! and a play draw one skin from one copy where their textures are made
//! alike (the same format choices: [`ShareKey`]).
//!
//! The store keeps no texture alive: it holds each skin weakly, so a
//! skin's textures go once the last renderer using them lets go (another
//! skin installed, which looks here first, or the renderer dropped). It is per device (a lost
//! device's renderers are made again on the new one, and its entries die
//! with them), on the thread that draws.
//!
//! What a skin's images are is said by their pixels' hashes, as the
//! loaders computed them to share textures within a skin
//! ([`crate::noteskin::NoteskinPlay::share_textures`]): a skin whose
//! images are not all known shares nothing, and is only counted among
//! what the device holds ([`stats`]).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// What makes two renderers' copies of a skin the same: its content (its
/// textures, their images' pixels and which lie in atlas pages) and how
/// this renderer makes its textures (sRGB or plain, with a plain view or
/// not).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShareKey {
    pub content: u64,
    pub srgb: bool,
    pub plain_textures: bool,
    pub plain_view: bool,
}

/// One of a shared skin's renderer textures.
#[derive(Clone, Debug)]
pub enum SharedTexture {
    /// A texture of its own (mipmapped, too large for a page).
    Alone(wgpu::Texture),
    /// A place in one of the skin's atlas pages: the page's index among
    /// [`SharedSkin::pages`], its rectangle there (texture fractions).
    Packed { page: usize, uv: [f32; 4] },
}

/// A skin's textures as uploaded and packed once, for every renderer on
/// the device that installs the same skin.
#[derive(Debug)]
pub struct SharedSkin {
    /// The atlas pages.
    pub pages: Vec<wgpu::Texture>,
    /// The renderer textures, in the order they were made.
    pub textures: Vec<SharedTexture>,
    /// Per skin texture (the play's index), the one of `textures` it is
    /// drawn with.
    pub by_index: Vec<Option<usize>>,
    /// Their size on the GPU (each page and lone texture, its mipmaps
    /// counted).
    pub bytes: u64,
}

impl SharedSkin {
    /// What it takes on the GPU, `textures` and `pages` counted once.
    pub fn measure(pages: &[wgpu::Texture], textures: &[SharedTexture]) -> u64 {
        let size = |t: &wgpu::Texture| {
            let mut bytes = 0u64;
            let (mut w, mut h) = (u64::from(t.width()), u64::from(t.height()));
            for _ in 0..t.mip_level_count() {
                bytes += w * h * 4;
                w = (w / 2).max(1);
                h = (h / 2).max(1);
            }
            bytes
        };
        pages.iter().map(size).sum::<u64>()
            + textures
                .iter()
                .map(|t| match t {
                    SharedTexture::Alone(t) => size(t),
                    SharedTexture::Packed { .. } => 0,
                })
                .sum::<u64>()
    }
}

/// What the store holds on a device: skins alive, the renderers using
/// them, their bytes, and since the device came, the skins uploaded and
/// the ones adopted instead (the debug view's and the tests' counter).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Copies of skins' textures held now.
    pub skins: usize,
    /// Renderers drawing them.
    pub users: usize,
    pub bytes: u64,
    /// Skins uploaded (each shared where its images are known), and
    /// skins adopted instead of uploaded.
    pub shared: u64,
    pub adopted: u64,
}

#[derive(Default)]
struct Store {
    /// Each key's copies alive, the first shared first: two renderers
    /// that put one skin on together each uploaded their own (neither had
    /// shared yet), and neither copy is forgotten while it lives (code
    /// review 3, round R3X: the second replaced the first, which then went
    /// uncounted and was never adopted again).
    skins: HashMap<ShareKey, Vec<Weak<SharedSkin>>>,
    /// Skins kept apart while sharing is off (counted all the same).
    apart: Vec<Weak<SharedSkin>>,
    shared: u64,
    adopted: u64,
}

impl Store {
    fn prune(&mut self) {
        self.skins.retain(|_, copies| {
            copies.retain(|w| w.strong_count() > 0);
            !copies.is_empty()
        });
        self.apart.retain(|w| w.strong_count() > 0);
    }
}

thread_local! {
    static STORES: RefCell<Vec<(wgpu::Device, Store)>> = const { RefCell::new(Vec::new()) };
    static SHARING: Cell<bool> = const { Cell::new(true) };
}

fn with_store<T>(device: &wgpu::Device, f: impl FnOnce(&mut Store) -> T) -> T {
    STORES.with_borrow_mut(|stores| {
        // A device's store goes once nothing of it is alive (a lost one's
        // renderers made again on a new device).
        stores.retain_mut(|(d, s)| {
            s.prune();
            d == device || !s.skins.is_empty() || !s.apart.is_empty()
        });
        let at = match stores.iter().position(|(d, _)| d == device) {
            Some(at) => at,
            None => {
                stores.push((device.clone(), Store::default()));
                stores.len() - 1
            }
        };
        f(&mut stores[at].1)
    })
}

/// Turns the sharing off (`false`: each renderer keeps its own copy, as
/// before round CH4) or on, on this thread: TESTS AND MEASUREMENTS ONLY
/// (the costs of copies held both ways).
pub fn set_sharing(on: bool) {
    SHARING.with(|s| s.set(on));
}

pub fn sharing() -> bool {
    SHARING.with(Cell::get)
}

/// The skin `key` on `device`, where another renderer has it (the
/// earliest copy shared that is still alive).
pub fn find(device: &wgpu::Device, key: &ShareKey) -> Option<Rc<SharedSkin>> {
    if !sharing() {
        return None;
    }
    with_store(device, |s| {
        let found = s
            .skins
            .get(key)
            .and_then(|copies| copies.iter().find_map(Weak::upgrade));
        if found.is_some() {
            s.adopted += 1;
        }
        found
    })
}

/// Shares `skin` as `key` on `device`; with no key (an image's pixels
/// not known), or while sharing is off, it is only counted, kept apart.
/// A copy of a skin already shared (two renderers that uploaded it at
/// once) is kept beside the one before, never in its place.
pub fn share(device: &wgpu::Device, key: Option<ShareKey>, skin: &Rc<SharedSkin>) {
    with_store(device, |s| {
        s.shared += 1;
        match key.filter(|_| sharing()) {
            Some(key) => {
                s.skins.entry(key).or_default().push(Rc::downgrade(skin));
            }
            None => s.apart.push(Rc::downgrade(skin)),
        }
    });
}

/// What `device`'s store holds now.
pub fn stats(device: &wgpu::Device) -> Stats {
    with_store(device, |s| {
        let alive: Vec<Rc<SharedSkin>> = s
            .skins
            .values()
            .flatten()
            .chain(&s.apart)
            .filter_map(Weak::upgrade)
            .collect();
        Stats {
            skins: alive.len(),
            // Less the one each `alive` holds here.
            users: alive.iter().map(|a| Rc::strong_count(a) - 1).sum(),
            bytes: alive.iter().map(|a| a.bytes).sum(),
            shared: s.shared,
            adopted: s.adopted,
        }
    })
}

/// What every device's store on this thread holds, together (the web's
/// debug view, which has one device at a time).
pub fn stats_all() -> Stats {
    let devices: Vec<wgpu::Device> =
        STORES.with_borrow(|stores| stores.iter().map(|(d, _)| d.clone()).collect());
    devices.iter().fold(Stats::default(), |a, d| {
        let s = stats(d);
        Stats {
            skins: a.skins + s.skins,
            users: a.users + s.users,
            bytes: a.bytes + s.bytes,
            shared: a.shared + s.shared,
            adopted: a.adopted + s.adopted,
        }
    })
}
