//! Settings' pictures' emotes on the web (round EM,
//! `ddi_shell::picture_emotes`): the bundled ones from `emotes/` beside
//! the page (its index, `xtask gen-emotes`, read the first time a chat
//! picture is wanted; nothing in the page's first bytes), the providers'
//! global sets and images read and decoded as the chat's are
//! (`crate::chat::read`, `decode_counted`: the browser's fetch, then its
//! decoders off the frame, under `anim-limits-v0`). Kept in memory for the
//! session; the browser's own HTTP cache keeps the answers between
//! sessions as their providers allow (the proxy says a day), so nothing
//! is stored of our own.
//!
//! Only where "Twitch chat in rooms" is on are the providers asked, and
//! never from a browser a test drives (`navigator.webdriver`, as desktop
//! asks only in the player's own run); our server (its proxy, Twitch's
//! set) only where this session knows the person signed in. TESTING ONLY,
//! `mpfakechatimg=<a local path>` serves every provider's address from
//! there instead (asked from a driven browser too).

use std::cell::RefCell;

use ddi_chat::cache::Fetch;
use ddi_chat::global::SetRead;
use ddi_chat::picture::Index;
use ddi_shell::picture_emotes::{Back, Io, Setup};

thread_local! {
    static BACK: RefCell<Vec<Back>> = const { RefCell::new(Vec::new()) };
    static AT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// TESTING ONLY: the providers' addresses served from `at`
/// (`mpfakechatimg`, already held to this machine or the page).
pub(crate) fn set_at(at: Option<&str>) {
    AT.with(|a| *a.borrow_mut() = at.map(str::to_string));
}

fn back(b: Back) {
    BACK.with(|q| q.borrow_mut().push(b));
}

/// The web's side.
pub(crate) struct WebPictureIo;

impl Io for WebPictureIo {
    fn setup(&mut self) -> Setup {
        let settings = crate::settings::Settings::load();
        let signed_in = crate::online::signed_in_name().is_some();
        Setup {
            // As desktop's: never from a browser a test drives
            // (`navigator.webdriver`) but where a testing base says where
            // (code review 3: a test with Twitch chat on reached the
            // providers).
            asks: settings.twitch_chat != ddi_chat::Level::Off
                && (!crate::web::automated() || AT.with(|a| a.borrow().is_some())),
            from: settings.chat_emotes_from,
            api: signed_in.then(crate::share::base),
            at: AT.with(|a| a.borrow().clone()),
        }
    }

    fn base(&self) -> String {
        "emotes/".into()
    }

    fn index(&mut self) {
        wasm_bindgen_futures::spawn_local(async {
            let index = crate::chat::read("emotes/index.json")
                .await
                .ok()
                .and_then(|b| Index::read(&String::from_utf8_lossy(&b)));
            back(Back::Index(index));
        });
    }

    fn read(&mut self, read: &SetRead) {
        let read = read.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let got = crate::chat::read(&read.url).await;
            let bytes = got.as_ref().map_or(0, Vec::len);
            let answer = got.map(|b| String::from_utf8_lossy(&b).into_owned());
            ddi_log::debug!(
                target: "ddi::chat",
                provider = ddi_chat::global::provider_name(read.provider),
                via = ?read.via,
                answer = %answer.as_ref().map_or_else(
                    |e| ddi_session::said::js_error(e).to_string(),
                    |t| format!("{} bytes", t.len())
                ),
                "picture emotes: a global set read"
            );
            back(Back::Set {
                provider: read.provider,
                via: read.via,
                answer,
                bytes,
            });
        });
    }

    fn fetch(&mut self, fetch: &Fetch) {
        let fetch = fetch.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let (decoded, bytes) = crate::chat::decode_counted(&fetch.url).await;
            let decoded = decoded
                .map_err(|e| {
                    ddi_log::warn!(
                        target: "ddi::chat",
                        via = ?fetch.via,
                        error = %ddi_session::said::js_error(&e.to_string()),
                        "picture emotes: an emote was not fetched"
                    );
                })
                .ok();
            back(Back::Image { fetch, decoded, bytes });
        });
    }

    fn take(&mut self) -> Vec<Back> {
        BACK.with(|q| std::mem::take(&mut *q.borrow_mut()))
    }
}
