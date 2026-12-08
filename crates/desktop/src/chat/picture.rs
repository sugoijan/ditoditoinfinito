//! Settings' pictures' emotes on desktop (round EM,
//! `ddi_shell::picture_emotes`): the bundled ones read in place from the
//! assets' `emotes/` folders, the providers' global sets and images read
//! as the chat's are ([`super::read`], [`super::decode`]: a thread each,
//! the image probed before it is decoded under `anim-limits-v0`), each
//! answer from a provider kept in the cache folder's `emotes/` for a day
//! ([`DISK_FRESH`]; a kind of its own there, `crate::cache::plan::EMOTES`,
//! least recently used first, never during a play).
//!
//! Only the player's own run asks the providers, where "Twitch chat in
//! rooms" is on (never a test, an example or a tool); TESTING ONLY,
//! `DDI_PICTURE_EMOTES_AT=<a folder or a local address>` or
//! `--mp-dev-chat-at` serves every provider's address from there instead
//! (`ddi_chat::global::local`, our server's proxy at its `api/` too) and
//! asks them whatever the setting says, and `DDI_PICTURE_EMOTES_SIGNED_IN=1`
//! asks as a signed-in device does; `DDI_PICTURE_EMOTES_DELAY_MS=N` holds
//! each answer from there that long (a clip of their arrival).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};

use ddi_chat::cache::{Fetch, Via};
use ddi_chat::global::SetRead;
use ddi_chat::picture::{Index, SAMPLES};
use ddi_shell::picture_emotes::{Back, Io, Setup};

/// How long a provider's answer kept in the cache folder is used.
pub const DISK_FRESH: Duration = Duration::from_secs(24 * 3600);

/// TESTING ONLY: `--mp-dev-chat-at`'s base, for the pictures too.
static AT: OnceLock<String> = OnceLock::new();

/// TESTING ONLY: every provider's address served from `at` for the
/// pictures' emotes (`--mp-dev-chat-at`).
pub fn set_at(at: Option<String>) {
    if let Some(at) = at {
        let _ = AT.set(at);
    }
}

/// A testing base: a folder, or an address on this machine, its host
/// read whole (`http://localhost.example.com` is not this machine).
fn local(at: &str) -> bool {
    let Some((scheme, rest)) = at.split_once("://") else {
        return true;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.contains(['@', '\\']) {
        return false;
    }
    if scheme.eq_ignore_ascii_case("file") {
        return authority.is_empty() || authority.eq_ignore_ascii_case("localhost");
    }
    if !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => match v6.split_once(']') {
            Some((h, after)) => (h, after.strip_prefix(':')),
            None => return false,
        },
        None => match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        },
    };
    let port_ok = port.is_none_or(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    port_ok && (host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost") || host == "::1")
}

/// The testing base, if one is given (and local).
fn testing_at() -> Option<String> {
    let at = std::env::var("DDI_PICTURE_EMOTES_AT")
        .ok()
        .filter(|a| !a.is_empty())
        .or_else(|| AT.get().cloned())?;
    if local(&at) {
        Some(at)
    } else {
        // Said once a run, not at every read and fetch (code review 3).
        static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            ddi_log::warn!(
                target: "ddi::chat",
                "picture emotes: the base given is not on this machine; not taken"
            );
        }
        None
    }
}

/// The reads and fetches in flight and what came back.
pub struct PictureIo {
    tx: Sender<Back>,
    rx: Receiver<Back>,
}

impl Default for PictureIo {
    fn default() -> PictureIo {
        let (tx, rx) = channel();
        PictureIo { tx, rx }
    }
}

impl PictureIo {
    fn spawn(&self, name: &str, work: impl FnOnce() -> Back + Send + 'static) {
        let tx = self.tx.clone();
        let delay = testing_at().and_then(|_| {
            std::env::var("DDI_PICTURE_EMOTES_DELAY_MS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
        });
        let _ = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let back = work();
                if let Some(ms) = delay
                    && !matches!(back, Back::Index(_))
                {
                    std::thread::sleep(Duration::from_millis(ms));
                }
                let _ = tx.send(back);
            });
    }
}

impl Io for PictureIo {
    fn setup(&mut self) -> Setup {
        let settings = ddi_ui::state::settings::Settings::load();
        let at = testing_at();
        let shows = settings.twitch_chat != ddi_chat::Level::Off;
        let signed_in = if at.is_some() {
            std::env::var("DDI_PICTURE_EMOTES_SIGNED_IN").is_ok_and(|v| v == "1")
                || crate::online::session_token().is_some()
        } else {
            crate::online::session_token().is_some()
        };
        Setup {
            // TESTING ONLY: with a testing base, asked whatever the
            // setting says (the gallery's pictures of real emotes).
            asks: (shows && crate::paths::is_players_run()) || at.is_some(),
            from: settings.chat_emotes_from,
            api: signed_in.then(crate::share::base),
            at,
        }
    }

    fn base(&self) -> String {
        format!("{}/", crate::images::assets().join("emotes").display())
    }

    fn index(&mut self) {
        let dir = crate::images::assets().join("emotes");
        self.spawn("ddi-picture-emotes", move || Back::Index(index_of(&dir)));
    }

    fn read(&mut self, read: &SetRead) {
        let read = read.clone();
        self.spawn("ddi-picture-set", move || {
            let got = kept_read(&read.url, read.via == Via::Proxy);
            let bytes = got.as_ref().map_or(0, |(b, from_disk)| if *from_disk { 0 } else { b.len() });
            let answer = got.map(|(b, _)| String::from_utf8_lossy(&b).into_owned());
            ddi_log::debug!(
                target: "ddi::chat",
                provider = ddi_chat::global::provider_name(read.provider),
                via = ?read.via,
                answer = %answer.as_ref().map_or_else(
                    |e| crate::logging::without_addresses(e),
                    |t| format!("{} bytes", t.len())
                ),
                "picture emotes: a global set read"
            );
            Back::Set {
                provider: read.provider,
                via: read.via,
                answer,
                bytes,
            }
        });
    }

    fn fetch(&mut self, fetch: &Fetch) {
        let fetch = fetch.clone();
        self.spawn("ddi-picture-emote", move || {
            let got = kept_read(&fetch.url, fetch.via == Via::Proxy).map_err(|e| {
                ddi_log::warn!(
                    target: "ddi::chat",
                    via = ?fetch.via,
                    error = %crate::logging::without_addresses(&e),
                    "picture emotes: an emote was not fetched"
                );
            });
            let bytes = got.as_ref().map_or(0, |(b, from_disk)| if *from_disk { 0 } else { b.len() });
            let decoded = got.ok().and_then(|(b, _)| super::decode(&b));
            Back::Image { fetch, decoded, bytes }
        });
    }

    fn take(&mut self) -> Vec<Back> {
        self.rx.try_iter().collect()
    }
}

/// The bundled emotes' index from the folders under `dir`, read in place
/// (as `xtask gen-emotes` makes the web's); none without them.
pub fn index_of(dir: &Path) -> Option<Index> {
    let list = |sub: &str| -> Result<Vec<String>, std::convert::Infallible> {
        let Ok(entries) = std::fs::read_dir(dir.join(sub)) else {
            return Ok(Vec::new());
        };
        Ok(entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect())
    };
    // A sample too large to decode read as nothing (skipped by the index
    // with why), one that cannot be read left out.
    let read = |n: &str| -> Result<Option<Vec<u8>>, std::convert::Infallible> {
        let path = dir.join(SAMPLES).join(n);
        let small = std::fs::metadata(&path).is_ok_and(|m| m.len() <= ddi_chat::anim::MOST_BYTES as u64);
        Ok(if small { std::fs::read(&path).ok() } else { Some(Vec::new()) })
    };
    if !dir.is_dir() {
        return None;
    }
    let Ok((index, skipped)) = Index::from_folders(list, read, ddi_chat::picture::SAMPLES_MOST * 2);
    for s in skipped {
        ddi_log::warn!(
            target: "ddi::chat",
            file = %s.file,
            why = %s.why,
            "picture emotes: a sample left out"
        );
    }
    Some(index)
}

/// The bytes at `url` ([`super::read`]), a provider's kept in the cache
/// folder for [`DISK_FRESH`], and whether they came from there.
fn kept_read(url: &str, proxy: bool) -> Result<(Vec<u8>, bool), String> {
    let web = url.starts_with("http://") || url.starts_with("https://");
    let path = web.then(|| disk_path(url)).flatten();
    if let Some(p) = &path
        && let Some(bytes) = fresh(p)
    {
        return Ok((bytes, true));
    }
    let bytes = super::read(url, proxy)?;
    if let Some(p) = &path
        && let Err(e) = crate::paths::write_whole(p, &bytes)
    {
        ddi_log::warn!(
            target: "ddi::chat",
            file = %crate::logging::relative(p),
            error = %e,
            "picture emotes: an emote was not kept"
        );
    }
    Ok((bytes, false))
}

/// Where an answer from `url` is kept: the cache folder's `emotes/`, by
/// the address's hash.
pub fn disk_path(url: &str) -> Option<PathBuf> {
    let dir = crate::paths::cache_dir()?.join(crate::cache::plan::EMOTES);
    Some(dir.join(format!("{:016x}", ddi_library::pack::fnv1a64(url.as_bytes()))))
}

/// A kept answer still fresh, within the chat's bound.
fn fresh(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > ddi_chat::anim::MOST_BYTES as u64 {
        return None;
    }
    let age = SystemTime::now().duration_since(meta.modified().ok()?).ok()?;
    (age < DISK_FRESH).then(|| std::fs::read(path).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bundled folders read in place: the emoji alone while the
    /// samples' folder holds no picture; none without the folder.
    #[test]
    fn the_bundled_emotes_read_in_place() {
        let dir = crate::images::assets().join("emotes");
        let index = index_of(&dir).expect("the bundled emotes");
        assert!(index.emotes.len() >= 8, "{}", index.emotes.len());
        assert!(index.emotes.iter().all(|e| e.kind == ddi_chat::picture::Kind::Emoji));
        assert!(index_of(&dir.join("no such folder")).is_none());
    }

    #[test]
    fn a_testing_base_is_this_machines_alone() {
        assert!(local("/tmp/x/"));
        assert!(local("http://127.0.0.1:8099/x/"));
        assert!(local("http://localhost:8099/"));
        assert!(!local("https://cdn.7tv.app/"));
        assert!(!local("http://example.com/"));
        // The host itself, never a name that starts as it does (code
        // review 3).
        for not in [
            "http://localhost.example.com/",
            "http://127.0.0.1.example.com/",
            "http://localhost@example.com/",
            "http://127.0.0.1:8099@example.com/",
            "http://localhost:80x/",
            "file://example.com/x",
        ] {
            assert!(!local(not), "{not}");
        }
        assert!(local("http://[::1]:8099/x/"));
        assert!(local("file:///tmp/x/"));
        assert!(local("http://localhost"));
    }
}
