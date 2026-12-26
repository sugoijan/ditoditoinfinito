//! The play history on the web (plan `play-history`, step 5):
//! the plays in IndexedDB ([`IdbPlayStore`]: the stores `plays` and
//! `play_summaries` of `ddi-library`), the model over them
//! (`ddi_ui::state::history::Plays`, one for the page), the summaries
//! read at start, plays recorded as they end, stale summaries worked out
//! again (a song's when its chart loads, the rest in the background from
//! their charts alone, a few at a time and never during a play), the
//! export and the import of an export (plan `phase-10`), and
//! `window.__DDI_DEBUG.history`.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_chart::{ChartDigest, Song};
use ddi_platform::history::{PlayEntry, PlayStore, Reply};
use ddi_ui::state::history::{
    FOCUS_STEP_MS, ImportReport, Imported, PASS_STEP_MS, PlayImport, Plays, REWORK_BATCH,
    ReworkStep, Reworker, score_value,
};
use js_sys::{Array, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;

use crate::web::idb::{self, Db, Write};
use crate::web::json;

/// Plays read and written out at a time by the export.
const EXPORT_BATCH: usize = 100;
/// The part of an imported file read at a time, bytes.
const IMPORT_PART: f64 = (1 << 20) as f64;
/// Plays kept at a time by an import (one IndexedDB transaction).
const IMPORT_BATCH: usize = 200;
/// The first wait before reading the summaries again after a failure,
/// ms (doubled each time, up to a minute).
const RETRY_MS: u32 = 2000;

/// The plays in the song library's database.
pub(crate) struct IdbPlayStore;

fn raw_value(e: &PlayEntry) -> JsValue {
    let o = Object::new();
    let _ = Reflect::set(&o, &"record".into(), &JsValue::from_str(&e.record));
    let _ = Reflect::set(&o, &"log".into(), &Uint8Array::from(&e.log[..]).into());
    let _ = Reflect::set(
        &o,
        &"timing".into(),
        &Uint8Array::from(&e.timing[..]).into(),
    );
    o.into()
}

/// A stored play, whatever shape it is in: what is not as written is
/// kept as text (the record), never dropped.
fn from_raw(id: String, summary: Option<String>, raw: &JsValue) -> PlayEntry {
    let get = |k: &str| Reflect::get(raw, &k.into()).ok();
    let bytes = |k: &str| {
        get(k)
            .and_then(|v| v.dyn_into::<Uint8Array>().ok())
            .map(|a| a.to_vec())
            .unwrap_or_default()
    };
    let record = get("record")
        .and_then(|r| r.as_string())
        .unwrap_or_else(|| {
            js_sys::JSON::stringify(raw)
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_default()
        });
    PlayEntry {
        id,
        summary,
        record,
        log: bytes("log"),
        timing: bytes("timing"),
    }
}

async fn append(e: PlayEntry) -> Result<(), String> {
    append_all(vec![e]).await
}

async fn append_all(entries: Vec<PlayEntry>) -> Result<(), String> {
    let db = Db::open().await?;
    let mut writes = Vec::with_capacity(entries.len() * 2);
    for e in &entries {
        writes.push(Write::Put {
            store: idb::PLAYS,
            key: e.id.clone(),
            value: raw_value(e),
        });
        if let Some(summary) = &e.summary {
            writes.push(Write::Put {
                store: idb::PLAY_SUMMARIES,
                key: e.id.clone(),
                value: JsValue::from_str(summary),
            });
        }
    }
    db.write(writes).await
}

/// Every play's summary, and the plays with none (`None`, as a summary
/// that is not text).
async fn summaries() -> Result<Vec<(String, Option<String>)>, String> {
    let db = Db::open().await?;
    let mut all: std::collections::BTreeMap<String, Option<String>> = db
        .entries(idb::PLAY_SUMMARIES)
        .await?
        .into_iter()
        .map(|(id, v)| (id, v.as_string()))
        .collect();
    for id in db.keys_with_prefix(idb::PLAYS, "").await? {
        all.entry(id).or_insert(None);
    }
    Ok(all.into_iter().collect())
}

async fn records(ids: Vec<String>) -> Result<Vec<PlayEntry>, String> {
    let db = Db::open().await?;
    let raws = db.get_many(idb::PLAYS, &ids).await?;
    let sums = db.get_many(idb::PLAY_SUMMARIES, &ids).await?;
    Ok(ids
        .into_iter()
        .zip(raws.into_iter().zip(sums))
        .filter_map(|(id, (raw, sum))| {
            let summary = sum.and_then(|s| s.as_string());
            Some(from_raw(id, summary, &raw?))
        })
        .collect())
}

async fn replace_summaries(changes: Vec<(String, String)>) -> Result<(), String> {
    let db = Db::open().await?;
    let ids: Vec<String> = changes.iter().map(|(id, _)| id.clone()).collect();
    // Only plays still kept (one removed meanwhile stays removed).
    let kept = db.get_many(idb::PLAYS, &ids).await?;
    let writes = changes
        .into_iter()
        .zip(kept)
        .filter(|(_, k)| k.is_some())
        .map(|((id, summary), _)| Write::Put {
            store: idb::PLAY_SUMMARIES,
            key: id,
            value: JsValue::from_str(&summary),
        })
        .collect();
    db.write(writes).await
}

async fn remove(ids: Vec<String>) -> Result<(), String> {
    let db = Db::open().await?;
    db.write(
        ids.into_iter()
            .flat_map(|id| {
                [
                    Write::Delete {
                        store: idb::PLAYS,
                        key: id.clone(),
                    },
                    Write::Delete {
                        store: idb::PLAY_SUMMARIES,
                        key: id,
                    },
                ]
            })
            .collect(),
    )
    .await
}

/// Every play, a batch at a time (each batch its own transaction): the
/// whole history is never in memory at once, and the page gets its turn
/// between batches.
async fn export_batches(
    batch: usize,
    mut each: Box<dyn FnMut(Vec<PlayEntry>)>,
) -> Result<usize, String> {
    let db = Db::open().await?;
    let mut after: Option<String> = None;
    let mut n = 0;
    loop {
        let raws = db
            .entries_after(idb::PLAYS, after.as_deref(), batch as u32)
            .await?;
        let Some((last, _)) = raws.last() else {
            break;
        };
        after = Some(last.clone());
        let ids: Vec<String> = raws.iter().map(|(id, _)| id.clone()).collect();
        let sums = db.get_many(idb::PLAY_SUMMARIES, &ids).await?;
        let entries: Vec<PlayEntry> = raws
            .into_iter()
            .zip(sums)
            .map(|((id, raw), sum)| from_raw(id, sum.and_then(|s| s.as_string()), &raw))
            .collect();
        n += entries.len();
        each(entries);
    }
    Ok(n)
}

fn answer<T: 'static>(
    done: Reply<T>,
    f: impl std::future::Future<Output = Result<T, String>> + 'static,
) {
    spawn_local(async move { done(f.await) });
}

impl PlayStore for IdbPlayStore {
    fn append(&self, entry: PlayEntry, done: Reply<()>) {
        answer(done, append(entry));
    }

    /// An import's batch in one transaction: all kept, or none.
    fn append_all(&self, entries: Vec<PlayEntry>, done: Reply<()>) {
        if entries.is_empty() {
            return done(Ok(()));
        }
        answer(done, append_all(entries));
    }

    fn summaries(&self, done: Reply<Vec<(String, Option<String>)>>) {
        answer(done, summaries());
    }

    fn records(&self, ids: Vec<String>, done: Reply<Vec<PlayEntry>>) {
        if ids.is_empty() {
            return done(Ok(Vec::new()));
        }
        answer(done, records(ids));
    }

    fn replace_summaries(&self, summaries: Vec<(String, String)>, done: Reply<()>) {
        if summaries.is_empty() {
            return done(Ok(()));
        }
        answer(done, replace_summaries(summaries));
    }

    fn remove(&self, ids: Vec<String>, done: Reply<()>) {
        if ids.is_empty() {
            return done(Ok(()));
        }
        answer(done, remove(ids));
    }

    fn export(&self, batch: usize, each: Box<dyn FnMut(Vec<PlayEntry>)>, done: Reply<usize>) {
        answer(done, export_batches(batch, each));
    }
}

thread_local! {
    static PLAYS: RefCell<Option<Rc<Plays>>> = const { RefCell::new(None) };
    /// Why the summaries could not be read, if they could not (they are
    /// read again a while later).
    static LOAD_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
    static RETRY: RefCell<Option<gloo::timers::callback::Timeout>> = const { RefCell::new(None) };
    static WATCH: RefCell<Option<gloo::timers::callback::Interval>> = const { RefCell::new(None) };
    /// The song the play screen is on, and its charts' digests once its
    /// chart is loaded (the debug state's bests).
    static CURRENT: RefCell<Option<(String, Vec<ChartDigest>)>> = const { RefCell::new(None) };
    /// Which stale plays are worked out when (`Reworker`: a song's whose
    /// chart is at hand first, never during a play).
    static REWORKER: RefCell<Reworker<Rc<Song>>> = RefCell::new(Reworker::default());
    static STEP: RefCell<Option<gloo::timers::callback::Timeout>> = const { RefCell::new(None) };
    /// The last import's report (the debug state's `import`).
    static LAST_IMPORT: RefCell<Option<ImportReport>> = const { RefCell::new(None) };
    /// Which song's trouble spots are worked out, and when (round S6a).
    static SPOTS: RefCell<ddi_ui::state::history::spots::Finder> = RefCell::new(Default::default());
    /// The spots' job being judged, a play a turn, with its song
    /// (`spots_turn`), and its next turn.
    static SPOTS_WORK: RefCell<Option<(ddi_ui::state::history::spots::Working, Rc<Song>)>> =
        const { RefCell::new(None) };
    static SPOTS_TURN: RefCell<Option<gloo::timers::callback::Timeout>> = const { RefCell::new(None) };
}

/// The page's plays.
pub(crate) fn plays() -> Rc<Plays> {
    PLAYS.with(|p| {
        p.borrow_mut()
            .get_or_insert_with(|| Plays::new(Rc::new(IdbPlayStore)))
            .clone()
    })
}

/// Reads the summaries (at start), then works out stale ones in the
/// background. A failure (the library unavailable) is tried again later.
pub(crate) fn start() {
    load(RETRY_MS);
}

fn load(next_wait: u32) {
    // While the library is not open (another tab holding it), the debug
    // state says so.
    let watch = gloo::timers::callback::Interval::new(1000, publish);
    WATCH.with(|w| *w.borrow_mut() = Some(watch));
    plays().load(move |r| {
        WATCH.with(|w| w.borrow_mut().take());
        match r {
            Ok(()) => {
                LOAD_ERROR.with(|l| l.borrow_mut().take());
                // The settings moved from ITG to DDI: the ITG plays kept
                // are judged again under DDI, by the steps that follow.
                plays().rejudge_asked();
                // The song song select showed before the history was in:
                // its trouble spots asked for now (code review 5, spots
                // L1).
                spots_again();
                schedule(PASS_STEP_MS);
            }
            Err(e) => {
                ddi_shell::play_log::history_unread(&ddi_session::said::js_error(&e));
                LOAD_ERROR.with(|l| *l.borrow_mut() = Some(e));
                let t = gloo::timers::callback::Timeout::new(next_wait, move || {
                    load((next_wait * 2).min(60_000))
                });
                RETRY.with(|r| *r.borrow_mut() = Some(t));
            }
        }
        publish();
    });
}

/// Judges every kept play again under `rules`, those chosen now
/// (Options → Rules → Kept plays): marked as waiting, then worked out
/// by the steps, a few at a time.
pub(crate) fn rejudge(rules: &ddi_ui::state::settings::RuleChoice) {
    plays().rejudge(rules, None, |r| {
        if let Err(e) = r {
            ddi_log::warn!(target: "ddi::history", error = %ddi_session::said::js_error(&e), "the kept plays were not asked to be judged again");
        }
        publish();
    });
    REWORKER.with(|r| r.borrow_mut().retry_skipped());
    schedule(FOCUS_STEP_MS);
    publish();
}

/// A song's play is on (re-working waits) or over (it goes on).
pub(crate) fn set_playing(on: bool) {
    // Chart ratings wait too (`crate::ratings`).
    ddi_ui::state::ratings::set_playing(on);
    // And the player's level for the experimental remarks.
    crate::expected::set_playing(on);
    if let Some(ms) = REWORKER.with(|r| r.borrow_mut().set_playing(on)) {
        schedule(ms);
    }
    // The trouble spots too (code review 5, spots M3): no job begins and
    // no play is judged while a play runs; over, they go on.
    let p = plays();
    let job = SPOTS.with(|f| f.borrow_mut().set_playing(&p.history(), p.loaded(), on));
    if on {
        SPOTS_TURN.with(|t| t.borrow_mut().take());
    } else {
        spots_turn_soon();
    }
    if let Some(job) = job {
        find_spots(job);
    }
}

/// The song the play screen is on, for the debug state's bests.
pub(crate) fn set_current(song: Option<&str>) {
    CURRENT.with(|c| *c.borrow_mut() = song.map(|s| (s.to_string(), Vec::new())));
    if song.is_none() {
        REWORKER.with(|r| r.borrow_mut().clear_focus());
    }
    publish();
}

/// A song's chart is at hand: its stale plays are worked out first, a
/// few at a time (until its play starts).
pub(crate) fn chart_loaded(id: &str, song: &Song) {
    let digests = (0..song.charts.len())
        .map(|i| song.chart_digest(i))
        .collect();
    CURRENT.with(|c| *c.borrow_mut() = Some((id.to_string(), digests)));
    let next = REWORKER.with(|r| {
        r.borrow_mut()
            .chart_loaded(&plays(), id, || Rc::new(song.clone()))
    });
    if let Some(ms) = next {
        schedule(ms);
    }
    publish();
}

/// Song select shows song `song` (`None`: none): its trouble spots are
/// worked out where they are not kept for its plays now (round S6a,
/// `spots::Finder`), off the frame: the chart and the records read
/// asynchronously, the plays judged once they are in.
pub(crate) fn spots_for(song: Option<&str>) {
    let p = plays();
    let job = SPOTS.with(|f| f.borrow_mut().select(&p.history(), p.loaded(), song));
    if let Some(job) = job {
        find_spots(job);
    }
}

/// The song shown's trouble spots made again where its plays changed (a
/// play kept).
fn spots_again() {
    let p = plays();
    let job = SPOTS.with(|f| {
        f.borrow_mut()
            .changed(&p.history(), p.loaded(), p.generation())
    });
    if let Some(job) = job {
        find_spots(job);
    }
}

/// `job` run: its chart and records read, then its plays judged a play a
/// turn (`spots_turn`); the next job after it.
fn find_spots(job: ddi_ui::state::history::spots::Job) {
    use ddi_ui::state::history::spots;
    spawn_local(async move {
        let mut loaded = crate::songs::load_chart(&job.song).await;
        if loaded.is_err()
            && let Some(other) = crate::songs::find_by_digest(&job.digests).await
        {
            loaded = crate::songs::load_chart(&other).await;
        }
        let read = match loaded {
            Ok(song) => records(job.ids()).await.map(|entries| (song, entries)),
            Err(e) => Err(e.said().to_string()),
        };
        match read {
            Ok((song, entries)) => {
                let working = spots::Working::new(job, entries);
                SPOTS_WORK.with(|w| *w.borrow_mut() = Some((working, Rc::new(song))));
                spots_turn_soon();
            }
            Err(e) => {
                ddi_log::debug!(target: "ddi::announcer", song = %ddi_session::said::song(&job.song), error = %ddi_session::said::other(&e), "no trouble spots: the song or its plays did not read");
                // Nothing kept: asked again when the song shows again.
                let p = plays();
                let next = SPOTS.with(|f| f.borrow_mut().failed(&job, &p.history(), p.loaded()));
                if let Some(next) = next {
                    find_spots(next);
                }
            }
        }
    });
}

/// The spots' next turn, a turn of its own (the page draws between two),
/// where a job is being judged and no play runs.
fn spots_turn_soon() {
    let held = SPOTS.with(|f| f.borrow().playing());
    let working = SPOTS_WORK.with(|w| w.borrow().is_some());
    if held || !working {
        return;
    }
    let t = gloo::timers::callback::Timeout::new(0, spots_turn);
    SPOTS_TURN.with(|s| *s.borrow_mut() = Some(t));
}

/// One play of the spots' job judged again, at most (never a frame held
/// by more: code review 5, spots M3); its spots kept once every play is.
fn spots_turn() {
    SPOTS_TURN.with(|t| t.borrow_mut().take());
    if SPOTS.with(|f| f.borrow().playing()) {
        return;
    }
    let done = SPOTS_WORK.with(|w| {
        let mut w = w.borrow_mut();
        let (working, song) = w.as_mut()?;
        let made = working.step(song)?;
        let song_id = working.job().song.clone();
        w.take();
        Some((song_id, made))
    });
    match done {
        Some((song, made)) => {
            for m in &made {
                ddi_log::debug!(target: "ddi::announcer", song = %ddi_session::said::song(&song), spots = %m.spots, "trouble spots made");
            }
            spots_done(made);
        }
        None => spots_turn_soon(),
    }
}

/// A job's spots made (kept now), and the next job, if one is due.
fn spots_done(made: Vec<ddi_ui::state::history::spots::Made>) {
    let p = plays();
    let next = SPOTS.with(|f| f.borrow_mut().done(&p.history(), p.loaded(), made));
    if let Some(next) = next {
        find_spots(next);
    }
}

/// The next re-working step in `ms` (sooner replaces later).
fn schedule(ms: u32) {
    let t = gloo::timers::callback::Timeout::new(ms, step);
    STEP.with(|s| *s.borrow_mut() = Some(t));
}

/// Works out a few stale plays (`Reworker::step`): the focused song's,
/// else a song's in the background (its chart read alone). Never during a
/// play; stops when nothing is stale.
fn step() {
    STEP.with(|s| s.borrow_mut().take());
    let next = REWORKER.with(|r| r.borrow_mut().step(&plays()));
    match next {
        ReworkStep::Wait | ReworkStep::Done => {}
        ReworkStep::Rework {
            song,
            chart,
            next_ms,
        } => rework(song, chart, next_ms),
        ReworkStep::Read { song, digests } => spawn_local(async move {
            // Where the song is gone (a pack imported again from another
            // folder), its charts are looked for by content.
            let mut loaded = crate::songs::load_chart(&song).await;
            if loaded.is_err()
                && let Some(other) = crate::songs::find_by_digest(&digests).await
            {
                loaded = crate::songs::load_chart(&other).await;
            }
            let ms = REWORKER.with(|r| r.borrow_mut().read(song, loaded.map(Rc::new)));
            schedule(ms);
        }),
    }
}

fn rework(id: String, song: Rc<Song>, next: u32) {
    plays().rework_song(&id, song, REWORK_BATCH, move |r| {
        REWORKER.with(|w| w.borrow_mut().worked());
        if let Err(e) = r {
            ddi_log::warn!(target: "ddi::history", error = %ddi_session::said::js_error(&e), "a song's plays were not judged again");
        }
        publish();
        schedule(next);
    });
}

/// Keeps a play that reached its results, and awards the goals it earns
/// (`Plays::record_played`); `done` hears whether it was kept, with its id
/// (a play the library could not keep is not kept in memory either).
pub(crate) fn record(
    record: &ddi_ui::state::history::PlayRecord,
    log: &ddi_ui::state::history::PlayLog,
    results: &ddi_engine::Results,
    done: impl FnOnce(Result<String, String>) + 'static,
) {
    let random = (js_sys::Math::random() * 4_294_967_296.0) as u32;
    let id = ddi_platform::history::play_id(record.time, random);
    let kept = id.clone();
    let r = plays().record_played(id, record, log, results, move |r| {
        if let Err(e) = &r {
            ddi_shell::play_log::not_kept(&ddi_session::said::js_error(e));
        }
        publish();
        // Its chart's trouble spots made again (round S6a).
        spots_again();
        done(r.map(|()| kept))
    });
    if let Err(e) = r {
        ddi_shell::play_log::not_kept(&ddi_session::said::js_error(&e));
    }
    publish();
}

/// Downloads every play kept, one JSON object a line
/// (`ddi_ui::state::history::export_lines`), built a batch at a time into
/// the file's parts. Answers with how many.
pub(crate) fn export(done: impl FnOnce(Result<usize, String>) + 'static) {
    let parts = Array::new();
    let p = parts.clone();
    plays().export(
        EXPORT_BATCH,
        move |chunk| {
            // Each batch leaves wasm memory at once, as its own blob.
            if let Ok(blob) = web_sys::Blob::new_with_str_sequence(&Array::of1(&chunk.into())) {
                p.push(&blob);
            }
        },
        move |r| {
            let r = r.and_then(|count| {
                let options = web_sys::BlobPropertyBag::new();
                options.set_type("application/x-ndjson");
                let blob = web_sys::Blob::new_with_blob_sequence_and_options(&parts, &options)
                    .map_err(|_| "no file")?;
                let date = js_sys::Date::new_0();
                let name = format!(
                    "ditoditoinfinito-plays-{:04}-{:02}-{:02}.jsonl",
                    date.get_full_year(),
                    date.get_month() + 1,
                    date.get_date()
                );
                crate::web::files::save_blob(&blob, &name)?;
                Ok(count)
            });
            done(r)
        },
    );
}

/// Imports the plays of an export (Options' Data → Play history →
/// Import, or the file dropped on Options): the file read a part at a
/// time and its plays kept a batch at a time (each batch one
/// transaction), so neither is ever in memory whole; plays kept already
/// left, lines that are not plays counted (`ddi_ui::state::history::
/// PlayImport`). The new plays are judged again in the background.
/// `progress` hears how many are kept so far.
pub(crate) async fn import(file: web_sys::Blob, progress: impl Fn(usize)) -> ImportReport {
    let mut reader = PlayImport::new(plays().history().ids());
    let size = file.size();
    let mut at = 0.0;
    let mut kept = 0;
    let mut failed = None;
    while at < size && !reader.is_full() && failed.is_none() {
        let end = (at + IMPORT_PART).min(size);
        let part = match file.slice_with_f64_and_f64(at, end) {
            Ok(part) => crate::web::files::blob_bytes(&part).await,
            Err(_) => Err("the file could not be read".into()),
        };
        match part {
            Ok(bytes) => reader.push(&bytes),
            Err(e) => failed = Some(e),
        }
        at = end;
        if reader.ready() >= IMPORT_BATCH {
            keep_imported(&mut reader, &mut failed).await;
            kept = reader.report().imported;
            progress(kept);
        }
    }
    if failed.is_none() {
        reader.finish();
        keep_imported(&mut reader, &mut failed).await;
    }
    let mut report = reader.report().clone();
    report.error = failed;
    if report.imported > kept {
        progress(report.imported);
    }
    LAST_IMPORT.with(|l| *l.borrow_mut() = Some(report.clone()));
    if report.imported > 0 {
        // The new plays are stale: the background pass takes them.
        schedule(FOCUS_STEP_MS);
    }
    publish();
    report
}

/// The plays read so far kept (`Plays::import`), counted in the report.
async fn keep_imported(reader: &mut PlayImport, failed: &mut Option<String>) {
    let batch = reader.take();
    if batch.is_empty() {
        return;
    }
    match keep_batch(batch).await {
        Ok((new, already)) => {
            let r = reader.report_mut();
            r.imported += new;
            r.duplicates += already;
        }
        Err(e) => *failed = Some(e),
    }
    publish();
}

/// Plays new and kept already, or why they could not be kept.
type Kept = Result<(usize, usize), String>;

/// `Plays::import`'s answer, awaited.
async fn keep_batch(batch: Vec<Imported>) -> Kept {
    let out: Rc<RefCell<Option<Kept>>> = Rc::new(RefCell::new(None));
    let mut batch = Some(batch);
    let o = out.clone();
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let o = o.clone();
        plays().import(batch.take().unwrap_or_default(), move |r| {
            *o.borrow_mut() = Some(r);
            let _ = resolve.call0(&JsValue::NULL);
        });
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    out.borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the play history did not answer".into()))
}

/// A kept play as stored (its replay); `done` hears it, or why not.
pub(crate) fn entry(
    id: &str,
    done: impl FnOnce(Result<ddi_platform::history::PlayEntry, ddi_ui::state::history::Refusal>)
    + 'static,
) {
    plays().entry(id, done);
}

/// Forgets one play (song select's plays list).
pub(crate) fn remove_play(id: &str) {
    plays().remove_play(id, |r| {
        if let Err(e) = r {
            ddi_shell::play_log::not_removed(&ddi_session::said::js_error(&e));
        }
        publish();
    });
}

/// Minutes east of UTC at a time (ms since the epoch), as this browser
/// keeps the player's time.
pub(crate) fn tz_minutes(ms: f64) -> i32 {
    -(js_sys::Date::new(&ms.into()).get_timezone_offset() as i32)
}

/// Forgets every play (Options' Data → Play history → Reset).
pub(crate) fn remove_all(done: impl FnOnce(Result<(), String>) + 'static) {
    plays().remove_all(move |r| {
        publish();
        done(r)
    });
}

fn set(o: &Object, k: &str, v: JsValue) {
    let _ = Reflect::set(o, &JsValue::from_str(k), &v);
}

/// `__DDI_DEBUG.history`: `count`, `loaded`, `error`, `blocked` (the
/// library waits for another tab), `stale` (plays waiting to be worked
/// out again), `unreadable`, `import` (the last import's report:
/// `imported`, `duplicates`, `invalid`, `newer`, `cut`, `problems`,
/// `error`, `notice`), `last` (the latest play's summary with its
/// `id`), `song` and `bests` (the play screen's song's charts, once its
/// chart is loaded: digest, ruleset, assist, score, its value, grade,
/// lamp, plays, lastPlayed, pending).
pub(crate) fn debug_into(obj: &Object) {
    let Some(p) = PLAYS.with(|p| p.borrow().clone()) else {
        return;
    };
    let h = p.history();
    let o = Object::new();
    set(&o, "count", (h.len() as f64).into());
    set(&o, "loaded", p.loaded().into());
    if let Some(e) = LOAD_ERROR.with(|l| l.borrow().clone()) {
        set(&o, "error", e.into());
    }
    set(&o, "blocked", idb::blocked().into());
    set(&o, "stale", (h.stale_count() as f64).into());
    set(&o, "unreadable", (h.unreadable().len() as f64).into());
    if let Some(r) = LAST_IMPORT.with(|l| l.borrow().clone()) {
        let i = Object::new();
        set(&i, "imported", (r.imported as f64).into());
        set(&i, "duplicates", (r.duplicates as f64).into());
        set(&i, "invalid", (r.invalid as f64).into());
        set(&i, "newer", (r.newer as f64).into());
        set(&i, "cut", r.cut.into());
        let problems = Array::new();
        for (line, why) in &r.problems {
            problems.push(&format!("{line}: {why}").into());
        }
        set(&i, "problems", problems.into());
        if let Some(e) = &r.error {
            set(&i, "error", e.as_str().into());
        }
        set(&i, "notice", r.notice().into());
        set(&o, "import", i.into());
    }
    if let Some((id, s)) = h.last() {
        let last = json(s);
        if last.is_object() {
            set(&Object::from(last.clone()), "id", id.as_str().into());
        }
        set(&o, "last", last);
    }
    let bests = Array::new();
    if let Some((song, digests)) = CURRENT.with(|c| c.borrow().clone())
        && !digests.is_empty()
    {
        set(&o, "song", song.as_str().into());
        let d = Array::new();
        for x in &digests {
            d.push(&x.to_string().into());
        }
        set(&o, "digests", d.into());
        let mut all: Vec<_> = h.bests_of_charts(&digests).into_iter().collect();
        all.sort_by_key(|(k, _)| (k.digest.to_string(), k.ruleset.id.clone(), k.assist));
        for (k, b) in all {
            let e = Object::new();
            set(&e, "digest", k.digest.to_string().into());
            set(&e, "ruleset", json(&k.ruleset));
            set(&e, "assist", k.assist.into());
            set(&e, "score", json(&b.score));
            set(&e, "value", score_value(&b.score).into());
            set(&e, "grade", b.grade.as_str().into());
            set(&e, "lamp", json(&b.lamp));
            set(&e, "plays", b.plays.into());
            set(&e, "lastPlayed", b.last_played.into());
            set(&e, "pending", b.pending.into());
            bests.push(&e);
        }
    }
    set(&o, "bests", bests.into());
    set(obj, "history", o.into());
}

thread_local! {
    /// The page shown that follows the history (song select's bests).
    static WATCHER: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Follows the history's changes (`None`: no more).
pub(crate) fn watch(watcher: Option<Rc<dyn Fn()>>) {
    WATCHER.with(|w| *w.borrow_mut() = watcher);
}

/// Writes `__DDI_DEBUG.history` now (pages that do not draw keep it too),
/// and tells the page that follows.
pub(crate) fn publish() {
    // A play kept: its chart's curve, where the player's level wants it.
    crate::expected::make_level();
    if let Some(w) = WATCHER.with(|w| w.borrow().clone()) {
        w();
    }
    let Some(obj) = crate::web::debug_object() else {
        return;
    };
    debug_into(&obj);
}
