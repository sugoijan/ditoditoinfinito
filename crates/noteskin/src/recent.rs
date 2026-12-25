//! Images a skin's load drew, kept a while for the next load of the same
//! skin (plan `shell-sharing`, item 1): the start prompt's
//! diagram and the play ready one skin twice, for two layouts and two
//! Lua environments, from the same documents drawn at the same sizes.
//! Each shell keeps its own kind of image (desktop's RGBA, the web's
//! bitmaps) by the drawn document's hash and its raster size; documents
//! drawn to the same pixels share one image where the shell says so.
//!
//! Bounded twice: by pixels, one skin's whole budget ([`MAX_PIXELS`]),
//! and by time, an image unused for [`RECENT_SECONDS`] let go. Room is
//! made from other skins' images, least recently used first, never from
//! the skin loading's own (one a key of its shares included): a skin
//! larger than the cap has its first images kept and the rest drawn each
//! time, where evicting its own would keep none of them for the next load
//! (which asks in the same order).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::build::MAX_PIXELS;

/// The pixels kept at most.
pub const RECENT_PIXELS: u64 = MAX_PIXELS;

/// How long an image unused is kept, seconds.
pub const RECENT_SECONDS: f64 = 30.0;

/// A drawn image: the document's hash (`report::hash`) and the raster's
/// size.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImageKey {
    pub hash: String,
    pub at: (u32, u32),
}

/// An image kept, for each key whose document draws it.
struct Image<T> {
    image: T,
    pixels: u64,
    /// Its pixels' hash (`report::pixels_hash`), where known.
    drawn: Option<u64>,
}

struct Recent<T> {
    image: Arc<Image<T>>,
    /// The skin that last used it.
    owner: String,
    used_at: f64,
    /// When it was last used, in uses.
    tick: u64,
}

/// Images kept by [`ImageKey`].
pub struct RecentImages<T> {
    cap: u64,
    age: f64,
    pixels: u64,
    tick: u64,
    entries: HashMap<ImageKey, Recent<T>>,
}

impl<T> Default for RecentImages<T> {
    fn default() -> RecentImages<T> {
        RecentImages::new(RECENT_PIXELS, RECENT_SECONDS)
    }
}

impl<T> RecentImages<T> {
    /// At most `cap` pixels, each kept `age` seconds after its last use.
    pub fn new(cap: u64, age: f64) -> RecentImages<T> {
        RecentImages {
            cap,
            age,
            pixels: 0,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    /// The image kept for `key`, now used by skin `owner` at `now`
    /// (seconds, on any clock the shell keeps).
    pub fn get(&mut self, owner: &str, key: &ImageKey, now: f64) -> Option<&T> {
        self.tick += 1;
        let e = self.entries.get_mut(key)?;
        e.used_at = now;
        e.tick = self.tick;
        if e.owner != owner {
            e.owner = owner.to_string();
        }
        Some(&e.image.image)
    }

    /// Lets go what `key` keeps: its image, where no other key has it.
    fn remove(&mut self, key: &ImageKey) -> Option<T> {
        let last = Arc::into_inner(self.entries.remove(key)?.image)?;
        self.pixels -= last.pixels;
        Some(last.image)
    }

    /// Keeps `image` of `pixels`, which hash to `drawn`, for `key`, drawn
    /// by skin `owner` at `now`; what was let go for it (too old, another
    /// skin's, one kept for the same key), or `image` itself when it is
    /// not kept (one of the same pixels is, for `key` too now; larger than
    /// the room other skins' images leave).
    pub fn insert(
        &mut self,
        owner: &str,
        key: ImageKey,
        image: T,
        drawn: Option<u64>,
        pixels: u64,
        now: f64,
    ) -> Vec<T> {
        let mut out = self.trim(now);
        out.extend(self.remove(&key));
        let image = match self.same(drawn) {
            Some(kept) => {
                out.push(image);
                kept
            }
            None if self.make_room(owner, pixels, &mut out) => {
                self.pixels += pixels;
                Arc::new(Image {
                    image,
                    pixels,
                    drawn,
                })
            }
            None => {
                out.push(image);
                return out;
            }
        };
        self.tick += 1;
        self.entries.insert(
            key,
            Recent {
                image,
                owner: owner.to_string(),
                used_at: now,
                tick: self.tick,
            },
        );
        out
    }

    /// The image kept whose pixels hash to `drawn`.
    fn same(&self, drawn: Option<u64>) -> Option<Arc<Image<T>>> {
        drawn?;
        let mut kept = self.entries.values().map(|e| &e.image);
        kept.find(|i| i.drawn == drawn).cloned()
    }

    /// Lets other skins' images go into `out`, each with every key it is
    /// kept for, until `pixels` more fit beside skin `owner`'s: whether
    /// they do (none let go where they never would). An image also kept
    /// for a key of `owner`'s stays, with its other keys: letting those go
    /// would free nothing.
    fn make_room(&mut self, owner: &str, pixels: u64, out: &mut Vec<T>) -> bool {
        if self.pixels + pixels <= self.cap {
            return true;
        }
        let mut own = HashSet::new();
        let held: u64 = self
            .entries
            .values()
            .filter(|e| e.owner == owner && own.insert(Arc::as_ptr(&e.image)))
            .map(|e| e.image.pixels)
            .sum();
        if held + pixels > self.cap {
            return false;
        }
        // The others, by their keys' last use.
        let mut used = HashMap::new();
        for e in self.entries.values() {
            let image = Arc::as_ptr(&e.image);
            if !own.contains(&image) {
                let tick = used.entry(image).or_insert(0);
                *tick = e.tick.max(*tick);
            }
        }
        let mut oldest: Vec<_> = used.into_iter().collect();
        oldest.sort_unstable_by_key(|&(_, tick)| tick);
        for (image, _) in oldest {
            if self.pixels + pixels <= self.cap {
                break;
            }
            let keys = self.entries.iter();
            let keys: Vec<ImageKey> = keys
                .filter(|(_, e)| Arc::as_ptr(&e.image) == image)
                .map(|(k, _)| k.clone())
                .collect();
            out.extend(keys.iter().filter_map(|k| self.remove(k)));
        }
        true
    }

    /// Lets go the images unused for longer than the age at `now`.
    pub fn trim(&mut self, now: f64) -> Vec<T> {
        let age = self.age;
        let old: Vec<ImageKey> = self
            .entries
            .iter()
            .filter(|(_, e)| now - e.used_at > age)
            .map(|(k, _)| k.clone())
            .collect();
        old.iter().filter_map(|k| self.remove(k)).collect()
    }

    /// Lets every image go.
    pub fn clear(&mut self) -> Vec<T> {
        self.pixels = 0;
        let kept = self
            .entries
            .drain()
            .filter_map(|(_, e)| Arc::into_inner(e.image));
        kept.map(|i| i.image).collect()
    }

    /// The pixels kept, an image several keys have counted once.
    pub fn pixels(&self) -> u64 {
        self.pixels
    }

    /// The keys an image is kept for.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u32) -> ImageKey {
        ImageKey {
            hash: format!("{n:016x}"),
            at: (10, 10),
        }
    }

    fn get(r: &mut RecentImages<u32>, owner: &str, n: u32, now: f64) -> Option<u32> {
        r.get(owner, &key(n), now).copied()
    }

    /// Skin `owner`'s image `image` of `pixels` put in for key `n`, its
    /// pixels' hash not known.
    fn put(
        r: &mut RecentImages<u32>,
        owner: &str,
        n: u32,
        image: u32,
        pixels: u64,
        now: f64,
    ) -> Vec<u32> {
        r.insert(owner, key(n), image, None, pixels, now)
    }

    #[test]
    fn an_image_is_kept_for_the_next_load() {
        let mut r = RecentImages::new(1000, 30.0);
        assert!(put(&mut r, "a", 1, 1, 100, 0.0).is_empty());
        assert_eq!(get(&mut r, "a", 1, 1.0), Some(1));
        assert_eq!(get(&mut r, "a", 2, 1.0), None);
        assert_eq!((r.len(), r.pixels()), (1, 100));
        // The same key again: the older let go.
        assert_eq!(put(&mut r, "a", 1, 11, 100, 2.0), [1]);
        assert_eq!((r.len(), r.pixels()), (1, 100));
    }

    #[test]
    fn other_skins_images_make_room_least_recently_used_first() {
        let mut r = RecentImages::new(300, 30.0);
        put(&mut r, "a", 1, 1, 100, 0.0);
        put(&mut r, "a", 2, 2, 100, 0.0);
        put(&mut r, "a", 3, 3, 100, 0.0);
        get(&mut r, "a", 1, 0.5);
        // Skin b: a's images go, 2 first (1 was used since).
        assert_eq!(put(&mut r, "b", 10, 10, 100, 1.0), [2]);
        assert_eq!(put(&mut r, "b", 11, 11, 100, 1.0), [3]);
        assert_eq!(r.pixels(), 300);
        assert_eq!(get(&mut r, "a", 1, 1.0), Some(1));
    }

    #[test]
    fn a_skin_larger_than_the_room_keeps_its_first_images() {
        let mut r = RecentImages::new(250, 30.0);
        put(&mut r, "a", 1, 1, 100, 0.0);
        put(&mut r, "a", 2, 2, 100, 0.0);
        // Its own are not let go for it: passed through.
        assert_eq!(put(&mut r, "a", 3, 3, 100, 0.0), [3]);
        // The next load finds the first ones, in the same order.
        assert_eq!(get(&mut r, "a", 1, 1.0), Some(1));
        assert_eq!(get(&mut r, "a", 2, 1.0), Some(2));
        assert_eq!(get(&mut r, "a", 3, 1.0), None);
        // An image larger than all the room.
        assert_eq!(put(&mut r, "b", 9, 9, 500, 1.0), [9]);
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn images_unused_a_while_go() {
        let mut r = RecentImages::new(1000, 30.0);
        put(&mut r, "a", 1, 1, 100, 0.0);
        put(&mut r, "a", 2, 2, 100, 20.0);
        assert_eq!(get(&mut r, "a", 1, 25.0), Some(1));
        // 2 last used at 20, 1 at 25.
        assert_eq!(r.trim(51.0), [2]);
        assert_eq!(r.trim(90.0), [1]);
        assert!(r.is_empty() && r.pixels() == 0);
        put(&mut r, "a", 3, 3, 100, 90.0);
        assert_eq!(r.clear(), [3]);
        assert_eq!(r.pixels(), 0);
    }

    /// An image the loading skin has too stays with its other keys when
    /// room is made: letting them go frees nothing.
    #[test]
    fn room_is_made_from_images_no_key_of_the_skin_has() {
        let mut r = RecentImages::new(300, 30.0);
        assert!(r.insert("a", key(1), 1, Some(7), 100, 0.0).is_empty());
        assert!(put(&mut r, "a", 2, 2, 100, 0.0).is_empty());
        // Skin b's drawing of the same pixels, then two of its own.
        assert_eq!(r.insert("b", key(3), 3, Some(7), 100, 1.0), [3]);
        assert!(put(&mut r, "b", 4, 4, 100, 1.0).is_empty());
        assert_eq!(put(&mut r, "b", 5, 5, 100, 1.0), [2]);
        assert_eq!(r.pixels(), 300);
        assert_eq!(get(&mut r, "a", 1, 2.0), Some(1));
        assert_eq!(get(&mut r, "a", 2, 2.0), None);
    }

    /// An image two other skins have is as recent as the later of their
    /// keys, and goes with both.
    #[test]
    fn an_image_of_two_keys_goes_whole_by_its_last_use() {
        let mut r = RecentImages::new(200, 30.0);
        assert!(r.insert("a", key(1), 1, Some(7), 100, 0.0).is_empty());
        assert!(put(&mut r, "a", 2, 2, 100, 0.0).is_empty());
        assert_eq!(r.insert("b", key(3), 3, Some(7), 100, 1.0), [3]);
        assert_eq!(put(&mut r, "c", 4, 4, 100, 2.0), [2]);
        assert_eq!((r.len(), r.pixels()), (3, 200));
        assert_eq!(put(&mut r, "c", 5, 5, 100, 2.0), [1]);
        assert_eq!((r.len(), r.pixels()), (2, 200));
    }

    /// Documents drawn to the same pixels keep one image, counted once
    /// and let go with the last of them.
    #[test]
    fn images_of_the_same_pixels_are_kept_once() {
        let mut r = RecentImages::new(250, 30.0);
        assert!(r.insert("a", key(1), 1, Some(7), 100, 0.0).is_empty());
        assert_eq!(r.insert("a", key(2), 2, Some(7), 100, 10.0), [2]);
        assert_eq!((r.len(), r.pixels()), (2, 100));
        // Room for one of other pixels, which three copies would fill.
        assert!(r.insert("a", key(3), 3, Some(8), 100, 10.0).is_empty());
        assert_eq!((r.len(), r.pixels()), (3, 200));
        assert_eq!(get(&mut r, "a", 2, 20.0), Some(1));
        // Two of unknown pixels are never taken for one.
        assert!(put(&mut r, "a", 4, 4, 20, 20.0).is_empty());
        assert!(put(&mut r, "a", 5, 5, 20, 20.0).is_empty());
        // The first unused too long, then every key of it.
        assert!(r.trim(31.0).is_empty());
        assert_eq!((r.len(), r.pixels()), (4, 240));
        assert_eq!(r.trim(45.0), [3]);
        let mut left = r.clear();
        left.sort();
        assert_eq!(left, [1, 4, 5]);
        // Another skin's need for room: gone once no key has it.
        r.insert("a", key(1), 1, Some(7), 200, 0.0);
        r.insert("a", key(2), 2, Some(7), 200, 0.0);
        assert_eq!(r.insert("b", key(9), 9, Some(9), 100, 1.0), [1]);
        assert_eq!((r.len(), r.pixels()), (1, 100));
    }
}
