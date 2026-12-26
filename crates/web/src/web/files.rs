//! Getting user files in: `<input type="file">` (with or without
//! `webkitdirectory`), drag and drop of files and folders, and reading
//! `Blob`s back. Paths are `/`-separated and relative to what the user
//! picked, e.g. `My Pack/Song/song.ssc`.

use std::cell::{Cell, RefCell};

use gloo::events::EventListener;
use js_sys::{Array, Function, Promise, Reflect, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, DataTransfer, DragEvent, Element, File, FileList,
    FileSystemDirectoryEntry, FileSystemEntry, FileSystemFileEntry, HtmlElement, HtmlInputElement,
};

use super::js_err;

/// A picked file and its path relative to the picked root.
#[derive(Clone)]
pub(crate) struct PickedFile {
    pub(crate) path: String,
    pub(crate) file: File,
}

/// A fetch's body's reader (`no reader` where it has none of the
/// default kind).
pub(crate) fn body_reader(
    body: &web_sys::ReadableStream,
) -> Result<web_sys::ReadableStreamDefaultReader, String> {
    body.get_reader().dyn_into().map_err(|_| "no reader".to_string())
}

/// `reader`'s pieces of bytes in turn, each handed to `each`, until the
/// stream ends (`Continue`) or `each` says to stop (`Break`: the caller
/// ends the read its own way); a read's failure as the browser said it.
/// A piece that is not bytes is passed over.
pub(crate) async fn each_chunk(
    reader: &web_sys::ReadableStreamDefaultReader,
    mut each: impl FnMut(Uint8Array) -> std::ops::ControlFlow<()>,
) -> Result<std::ops::ControlFlow<()>, String> {
    loop {
        let chunk = JsFuture::from(reader.read()).await.map_err(|e| format!("{e:?}"))?;
        if Reflect::get(&chunk, &"done".into())
            .ok()
            .and_then(|d| d.as_bool())
            .unwrap_or(true)
        {
            return Ok(std::ops::ControlFlow::Continue(()));
        }
        if let Ok(value) = Reflect::get(&chunk, &"value".into())
            && let Ok(piece) = value.dyn_into::<Uint8Array>()
            && each(piece).is_break()
        {
            return Ok(std::ops::ControlFlow::Break(()));
        }
    }
}

pub(crate) async fn blob_bytes(blob: &Blob) -> Result<Vec<u8>, String> {
    let buffer = JsFuture::from(blob.array_buffer())
        .await
        .map_err(|e| js_err("reading a file", e))?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

thread_local! {
    /// Whether the page is being left ([`page_shown`]).
    static LEFT: Cell<bool> = const { Cell::new(false) };
    /// How often it was, so far.
    static LEAVINGS: Cell<u32> = const { Cell::new(0) };
    /// What waits for it to be come back to.
    static WAITING: RefCell<Vec<Function>> = const { RefCell::new(Vec::new()) };
    /// What keeps [`LEFT`], from the first read on: the only listeners,
    /// however many wait.
    static WATCHED: [EventListener; 3] = {
        let window = gloo::utils::window();
        let document = gloo::utils::document();
        let seen = document.clone();
        [
            EventListener::new(&window, "pagehide", |_| {
                LEFT.set(true);
                LEAVINGS.set(LEAVINGS.get() + 1);
            }),
            EventListener::new(&window, "pageshow", |_| come_back()),
            EventListener::new(&document, "visibilitychange", move |_| {
                if seen.visibility_state() == web_sys::VisibilityState::Visible {
                    come_back();
                }
            }),
        ]
    };
}

/// The page is no longer being left: what waited goes on.
fn come_back() {
    LEFT.set(false);
    for wake in WAITING.take() {
        let _ = wake.call0(&JsValue::UNDEFINED);
    }
}

/// Once the page is shown: at once, but where it is being left, when it is
/// come back to (never, if it is not). It is come back to at its
/// `pageshow`, or once it is visible again: by the standard every
/// `pagehide` of a page that lives on has a `pageshow` after it, but a
/// browser that left one out would keep every later read waiting until a
/// reload, and a page that is seen is not being left (one that is goes
/// hidden after its `pagehide`, never visible).
async fn page_shown() {
    WATCHED.with(|_| ());
    while LEFT.get() {
        let shown = Promise::new(&mut |wake, _| WAITING.with_borrow_mut(|w| w.push(wake)));
        let _ = JsFuture::from(shown).await;
    }
}

/// `blob`'s text, read while the page is shown: WebKit refuses a read once
/// the page is being left, and cuts off one under way, which is no fault of
/// the file's. A read that failed is tried again, once the page is shown,
/// where the page was left since it began: it may be come back to by the
/// time the failure is seen.
pub(crate) async fn blob_text(blob: &Blob) -> Result<String, String> {
    loop {
        page_shown().await;
        let leavings = LEAVINGS.get();
        let e = match JsFuture::from(blob.text()).await {
            Ok(text) => return text.as_string().ok_or_else(|| "not text".into()),
            Err(e) => e,
        };
        // (WebKit's refusal can be seen in the middle of the `pagehide`,
        // before [`WATCHED`] is told: the task it is told in goes first.)
        gloo::timers::future::TimeoutFuture::new(0).await;
        if LEAVINGS.get() == leavings {
            return Err(js_err("reading a file", e));
        }
    }
}

/// `URL.createObjectURL`; pair with [`revoke_object_url`].
pub(crate) fn object_url(blob: &Blob) -> Option<String> {
    web_sys::Url::create_object_url_with_blob(blob).ok()
}

pub(crate) fn revoke_object_url(url: &str) {
    let _ = web_sys::Url::revoke_object_url(url);
}

/// `blob` downloaded as `name` (inside the press: a link clicked); its
/// URL let go a minute later, the download having read it.
pub(crate) fn save_blob(blob: &Blob, name: &str) -> Result<(), &'static str> {
    let url = object_url(blob).ok_or("no object URL")?;
    let clicked = (|| {
        let doc = web_sys::window()?.document()?;
        let a: HtmlElement = doc.create_element("a").ok()?.dyn_into().ok()?;
        a.set_attribute("href", &url).ok()?;
        a.set_attribute("download", name).ok()?;
        doc.body()?.append_child(&a).ok()?;
        a.click();
        a.remove();
        Some(())
    })();
    gloo::timers::callback::Timeout::new(60_000, move || revoke_object_url(&url)).forget();
    clicked.ok_or("no link")
}

/// Whether a drag brings files.
pub(crate) fn carries_files(e: &DragEvent) -> bool {
    e.data_transfer()
        .is_some_and(|dt| dt.types().includes(&"Files".into(), 0))
}

/// An `<input type="file">` in `parent`, out of the keyboard's way, for
/// a screen's button to click inside its press: taking `accept`'s kinds
/// of file, or a folder (`None`).
pub(crate) fn file_input(
    parent: &Element,
    accept: Option<&str>,
    multiple: bool,
) -> HtmlInputElement {
    let input: HtmlInputElement = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.create_element("input").ok())
        .and_then(|e| e.dyn_into().ok())
        .expect("an input");
    let _ = parent.append_child(&input);
    input.set_type("file");
    input.set_multiple(multiple);
    let _ = input.set_attribute("tabindex", "-1");
    match accept {
        Some(kinds) => input.set_accept(kinds),
        None => {
            let _ = input.set_attribute("webkitdirectory", "");
        }
    }
    input
}

/// Wraps bytes produced in wasm (an inflated zip entry) in a `Blob` of the
/// given content type (empty for none).
pub(crate) fn bytes_blob(bytes: &[u8], mime: &str) -> Result<Blob, String> {
    let parts = Array::of1(&Uint8Array::from(bytes));
    let options = BlobPropertyBag::new();
    options.set_type(mime);
    Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(|e| js_err("Blob", e))
}

/// Files chosen in an `<input type="file">`. With `webkitdirectory` every
/// file carries its path below the chosen folder (`webkitRelativePath`,
/// which includes the folder's own name); plain picks use the file name.
pub(crate) fn from_input(input: &HtmlInputElement) -> Vec<PickedFile> {
    input
        .files()
        .map(|l| from_file_list(&l))
        .unwrap_or_default()
}

fn from_file_list(list: &FileList) -> Vec<PickedFile> {
    (0..list.length())
        .filter_map(|i| list.get(i))
        .map(|file| {
            let relative = Reflect::get(&file, &JsValue::from_str("webkitRelativePath"))
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            let path = if relative.is_empty() {
                file.name()
            } else {
                relative
            };
            PickedFile { path, file }
        })
        .collect()
}

/// Top-level entries of a drop. Must be called synchronously inside the
/// `drop` handler: the data transfer is emptied once the handler returns.
pub(crate) fn drop_entries(dt: &DataTransfer) -> DropEntries {
    let items = dt.items();
    let entries: Vec<FileSystemEntry> = (0..items.length())
        .filter_map(|i| items.get(i))
        .filter(|item| item.kind() == "file")
        .filter_map(|item| item.webkit_get_as_entry().ok().flatten())
        .collect();
    if entries.is_empty() {
        // No entry API (or not files): plain file list, no folders.
        return DropEntries::Files(dt.files().map(|l| from_file_list(&l)).unwrap_or_default());
    }
    DropEntries::Entries(entries)
}

pub(crate) enum DropEntries {
    Entries(Vec<FileSystemEntry>),
    Files(Vec<PickedFile>),
}

impl DropEntries {
    pub(crate) fn is_empty(&self) -> bool {
        match self {
            DropEntries::Entries(e) => e.is_empty(),
            DropEntries::Files(f) => f.is_empty(),
        }
    }

    /// Walks dropped folders recursively.
    pub(crate) async fn collect(self) -> Result<Vec<PickedFile>, String> {
        let entries = match self {
            DropEntries::Files(files) => return Ok(files),
            DropEntries::Entries(entries) => entries,
        };
        let mut out = Vec::new();
        // Depth-first with an explicit stack: (entry, path of its parent).
        let mut stack: Vec<(FileSystemEntry, String)> = entries
            .into_iter()
            .rev()
            .map(|e| (e, String::new()))
            .collect();
        while let Some((entry, parent)) = stack.pop() {
            let path = if parent.is_empty() {
                entry.name()
            } else {
                format!("{parent}/{}", entry.name())
            };
            if entry.is_directory() {
                let dir: FileSystemDirectoryEntry = entry.unchecked_into();
                let children = read_directory(&dir).await?;
                stack.extend(children.into_iter().rev().map(|c| (c, path.clone())));
            } else if entry.is_file() {
                let file = entry_file(entry.unchecked_ref()).await?;
                out.push(PickedFile { path, file });
            }
        }
        Ok(out)
    }
}

/// Runs a callback-style API as a future. The callbacks free themselves
/// when called; the one that never fires stays allocated, which is a few
/// bytes per directory or file read.
async fn callback_future(
    call: impl FnOnce(&Function, &Function) -> Result<(), JsValue>,
) -> Result<JsValue, JsValue> {
    let mut issued = Ok(());
    let mut call = Some(call);
    let promise = Promise::new(&mut |resolve: Function, reject: Function| {
        let ok = Closure::once_into_js(move |v: JsValue| {
            let _ = resolve.call1(&JsValue::NULL, &v);
        });
        let fail = Closure::once_into_js(move |e: JsValue| {
            let _ = reject.call1(&JsValue::NULL, &e);
        });
        if let Some(call) = call.take() {
            issued = call(ok.unchecked_ref(), fail.unchecked_ref());
        }
    });
    issued?;
    JsFuture::from(promise).await
}

/// `readEntries` returns at most ~100 entries per call; repeat until empty.
async fn read_directory(dir: &FileSystemDirectoryEntry) -> Result<Vec<FileSystemEntry>, String> {
    let reader = dir.create_reader();
    let mut out = Vec::new();
    loop {
        let batch =
            callback_future(|ok, fail| reader.read_entries_with_callback_and_callback(ok, fail))
                .await
                .map_err(|e| js_err("reading a dropped folder", e))?;
        let batch: Array = batch.unchecked_into();
        if batch.length() == 0 {
            return Ok(out);
        }
        out.extend(batch.iter().map(|e| e.unchecked_into::<FileSystemEntry>()));
    }
}

async fn entry_file(entry: &FileSystemFileEntry) -> Result<File, String> {
    callback_future(|ok, fail| {
        entry.file_with_callback_and_callback(ok, fail);
        Ok(())
    })
    .await
    .map(|f| f.unchecked_into())
    .map_err(|e| js_err("reading a dropped file", e))
}
