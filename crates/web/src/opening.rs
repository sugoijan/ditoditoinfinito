//! The web's opening under the page's loader (AGENTS.md, "Deployment"):
//! what the game reports to the page's bar after the download, and when
//! the page's shell may fade. Pure, on a clock it is given (ms), so that
//! its tests run natively (`cargo test -p ddi-web`); `crate::boot` is the
//! glue to the page (`site/boot.js`), `crate::app` and `crate::preload`
//! report into it.
//!
//! The rule is the shells' own, `ddi_ui::loader` (round LD), given the
//! web's parts, weights and caps as data: the bar as reported is its
//! [`Loader::target`] (never back), the fade its [`Loader::ready`] (all
//! in, a cap, or no screen to come). The parts: the fonts and the
//! device, a step each, then the first screen's stretch,
//! [`SCREEN_WEIGHT`] steps' worth and in once all of it is, its share
//! the same rule's [`ddi_ui::loader::ratio`] over the textures it asked
//! for, the preload's units (the song manifest, the skins' index, the
//! settings' skin, each weighted by the milliseconds it should take) and
//! the screen's rest. The caps: [`APP_CAP_MS`] from the app's start, and
//! [`SETTLE_CAP_MS`] ([`PROMPT_CAP_MS`] where a play route's prompt is
//! expected) from the screen's stretch's start ([`Loader::cap_at`]).
//!
//! The web's own, beside the rule: the preload's units are one ledger
//! here, a single part of the screen's stretch, since a skin's unit sized
//! again by the skins' index after its wait ran out moves the ledger's
//! total as separate parts would not (the pinned cases "skin's wait out
//! before the index"); and so the skin's wait, [`SKIN_WAIT_MS`]
//! ([`PROMPT_SKIN_WAIT_MS`]) from the preload's start, after which its
//! unit counts as in, stays here, the skin waited for at all only where
//! it should take at most that. The page draws the bar (its pacing, the
//! share held back until ready, the fill and the fade, `site/boot-art.js`)
//! and measures the download's share (`site/boot.js`).

use ddi_ui::loader::{Bound, Loader, Part};

/// The first screen's stretch against a face's or the device's: it
/// takes the longest (the skin among it), and its progress is told.
pub(crate) const SCREEN_WEIGHT: f64 = 6.0;
/// Never longer than this from the app's start, should the adapter not
/// answer or a face crawl in.
pub(crate) const APP_CAP_MS: f64 = 8000.0;
/// Never longer than this from the first screen's stretch's start,
/// should a texture never come; the prompt waits longer for its skin.
pub(crate) const SETTLE_CAP_MS: f64 = 8000.0;
pub(crate) const PROMPT_CAP_MS: f64 = 12_000.0;
/// What a texture of the first screen is expected to take, ms (a fetch
/// and a decode, several at once), and the screen's rest after.
pub(crate) const TEXTURE_MS: f64 = 120.0;
pub(crate) const SETTLE_MS: f64 = 150.0;
/// A round trip (the manifest's, the index's), ms.
pub(crate) const RTT_MS: f64 = 150.0;
/// What a skin's first load is measured against before its counts are
/// known: about what the bundled skins take for one layout, rounded
/// up, so the bar runs short of the mark rather than past it.
pub(crate) const GUESS_DRAWS: u32 = 600;
pub(crate) const GUESS_BYTES: u64 = 8_000_000;
/// What a drawing of the SVG workers costs, ms of wall time, several
/// workers drawing at once.
pub(crate) const DRAW_MS: f64 = 1.2;
/// How much of the link as the shell measured it is counted on: its
/// measure runs high (a burst, no round trips in it), and a bar short
/// of the mark looks better than one past it.
pub(crate) const PESSIMISM: f64 = 0.7;
/// The link where the shell measured none, bytes a millisecond
/// (20 Mbit/s).
pub(crate) const DEFAULT_BANDWIDTH: f64 = 2500.0;
/// How long the shell waits for the skin at most, ms, after the preload
/// began, and how long the skin may be expected to take for the shell
/// to wait for it at all: on a slow link a skin's files take longer
/// than the menu should wait (it goes on loading behind the menu, on
/// the preview). Under the menu, the skin is needed seconds later.
pub(crate) const SKIN_WAIT_MS: f64 = 4000.0;
/// The same for the play route's start prompt, which shows the skin
/// from its first frame (its diagram), so a longer wait is worth it.
pub(crate) const PROMPT_SKIN_WAIT_MS: f64 = 10_000.0;

/// What the glue does after a call, in this order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Out {
    /// The bar's report, 0 to 1 of the stretch after the download (the
    /// page's `setStartProgress`, which never goes back).
    pub progress: Option<f64>,
    /// The skin's load came in: its drawings and bytes since the preload
    /// began, remembered for the next load (`ddi.preload.v1`).
    pub remember: Option<(u32, u64)>,
    /// The shell fades now ([`Loader::ready`]), once.
    pub ready: bool,
    /// A cap to arm, ms from now: its timer calls [`Opening::cap`] with
    /// its time.
    pub arm: Option<f64>,
}

/// The preload's start: the link as the page measured it (bytes a
/// second), the skin's last load remembered (drawings, bytes), and the
/// counters where the load begins.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PreloadIn {
    pub bandwidth: Option<f64>,
    pub remembered: Option<(u32, u64)>,
    pub bytes_at: u64,
    pub draws_at: u32,
    pub texture_bytes_at: u64,
}

/// A frame of the first screen's host while the shell waits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FrameIn {
    /// The skin readied on the field preview.
    pub skin_in: bool,
    /// The skins' file fetches: bytes begun and fetched, all told.
    pub fetch_begun: u64,
    pub fetched: u64,
    /// The SVG workers' drawings, all told.
    pub drawn: u32,
    /// The painter's textures asked for and decoded.
    pub requested: usize,
    pub decoded: usize,
    /// The screen at rest (`Ui::settled`).
    pub settled: bool,
}

/// The settings' skin's load as the preload measures it.
#[derive(Clone, Copy, Debug)]
struct Skin {
    /// When the preload began, ms.
    began: f64,
    /// Bytes a millisecond, as the shell measured the link, less
    /// [`PESSIMISM`].
    bandwidth: f64,
    /// The fetch and SVG draw counters where the load began, and the
    /// textures' bytes.
    bytes_at: u64,
    draws_at: u32,
    texture_bytes_at: u64,
    /// What the load should take: drawings (the last load's, or a
    /// guess) and bytes (the files asked for at once, once the index
    /// names them; the last load's or a guess before).
    draws: u32,
    bytes: u64,
    /// The skin's unit, ms, as added to the bar: `None` where the skin
    /// is not waited for.
    unit: Option<f64>,
    /// The skin came in.
    is_in: bool,
    /// The unit was reported done (the skin in, or the deadline).
    reported: bool,
    /// How long the shell waits for the skin at most, ms.
    wait_ms: f64,
}

impl Skin {
    fn bytes_ms(&self) -> f64 {
        self.bytes as f64 / self.bandwidth
    }

    fn draws_ms(&self) -> f64 {
        f64::from(self.draws) * DRAW_MS
    }
}

/// The web's opening ([module](self)).
pub(crate) struct Opening {
    /// The rule: its parts the steps and the screen's stretch.
    loader: Loader,
    /// The steps before the first screen's stretch (the faces and the
    /// device), and those done.
    steps: usize,
    steps_done: usize,
    /// A UI host is coming (the play route's prompt, once its song is
    /// loaded): the shell waits for it rather than fading with none up.
    expected: bool,
    /// The first screen's stretch began: frames poll it.
    waiting: bool,
    /// The first screen's stretch as last polled: how far it is in, and
    /// whether all of it is.
    screen: (f64, bool),
    /// The preload's units, each weighted by the milliseconds it is
    /// expected to take: asked for, and done; part of a unit's weight
    /// in already (the skin's files so far), cleared when a unit is done.
    units: (f64, f64),
    partial: f64,
    skin: Option<Skin>,
}

impl Default for Opening {
    fn default() -> Opening {
        Opening {
            // Its motion is the page's: reduced or not, the rule's
            // decisions are the same.
            loader: Loader::new(false),
            steps: 0,
            steps_done: 0,
            expected: false,
            waiting: false,
            screen: (0.0, false),
            units: (0.0, 0.0),
            partial: 0.0,
            skin: None,
        }
    }
}

/// A step's weight (a face's, the device's), against the screen's.
const STEP_WEIGHT: f64 = 1.0;

impl Opening {
    /// The app starts at `now` with `steps` before the screen's stretch
    /// (the faces and the device): the cap to arm.
    pub(crate) fn begin(&mut self, now: f64, steps: usize) -> f64 {
        self.steps = steps;
        self.loader.cap_at(now + APP_CAP_MS);
        APP_CAP_MS
    }

    /// The rule's parts: the steps, and the first screen's stretch.
    fn parts(&self) -> [Part; 2] {
        let (share, all) = self.screen;
        [
            Part {
                id: "steps",
                expected_ms: STEP_WEIGHT,
                asked: self.steps,
                done: self.steps_done,
                bound: Bound::Waited,
                partial: 0.0,
            },
            Part::one("screen", SCREEN_WEIGHT, all, Bound::Waited).with_partial(share),
        ]
    }

    /// The rule's step at `now` (`playing`: no screen comes, the shell
    /// fades at once); whether the shell is to fade now, once.
    fn step(&mut self, now: f64, playing: bool) -> bool {
        let was = self.loader.ready();
        self.loader.step(now, &self.parts(), playing);
        let now_ready = !was && self.loader.ready();
        if now_ready {
            self.waiting = false;
        }
        now_ready
    }

    /// A UI host is coming (the play route's prompt).
    pub(crate) fn expect_host(&mut self) {
        self.expected = true;
    }

    /// Whether the shell waits for a settled first screen (frames poll
    /// it, [`Opening::frame`]).
    pub(crate) fn waiting(&self) -> bool {
        self.waiting
    }

    /// Whether the shell is still up: not told to fade.
    pub(crate) fn shown(&self) -> bool {
        !self.loader.ready()
    }

    /// A step done at `now` (a face, the device); `hosts`: the UI hosts
    /// up. Once the steps are done the shell waits for the first screen
    /// (its cap armed), or fades now where no UI host draws (a plain
    /// page, a play) and none is expected.
    pub(crate) fn step_done(&mut self, now: f64, hosts: usize) -> Out {
        self.steps_done += 1;
        let settle = self.steps_done == self.steps && !self.loader.ready();
        let none = settle && hosts == 0 && !self.expected;
        let mut out = Out {
            ready: self.step(now, none),
            progress: Some(self.loader.target()),
            ..Out::default()
        };
        if settle && !none {
            self.waiting = true;
            let cap = if self.expected {
                PROMPT_CAP_MS
            } else {
                SETTLE_CAP_MS
            };
            self.loader.cap_at(now + cap);
            out.arm = Some(cap);
        }
        out
    }

    /// A cap's timer, armed for `at`, fired at `now`.
    pub(crate) fn cap(&mut self, now: f64, at: f64) -> Out {
        Out {
            ready: self.step(now.max(at), false),
            ..Out::default()
        }
    }

    /// No screen comes (the play route's song failed to load): the shell
    /// shows the page as it is.
    pub(crate) fn fail(&mut self, now: f64) -> Out {
        Out {
            ready: self.step(now, true),
            ..Out::default()
        }
    }

    fn add_unit(&mut self, ms: f64) {
        let (total, done) = self.units;
        self.units = (total + ms.max(0.0), done);
    }

    fn resize_unit(&mut self, from: f64, to: f64) {
        let (total, done) = self.units;
        self.units = ((total - from + to).max(done), done);
    }

    fn unit_done(&mut self, ms: f64) {
        let (total, done) = self.units;
        self.units = (total, (done + ms).min(total));
        self.partial = 0.0;
    }

    /// The preload starts at `now` (the first UI host's first frame): the
    /// manifest's and the index's units, and the skin's where it should
    /// take at most what the shell waits for it. Whether the skin is
    /// waited for.
    pub(crate) fn preload(&mut self, now: f64, p: PreloadIn) -> bool {
        self.add_unit(RTT_MS);
        self.add_unit(RTT_MS);
        let (draws, bytes) = p.remembered.unwrap_or((GUESS_DRAWS, GUESS_BYTES));
        let mut skin = Skin {
            began: now,
            bandwidth: p
                .bandwidth
                .map_or(DEFAULT_BANDWIDTH, |b| b * PESSIMISM / 1000.0),
            bytes_at: p.bytes_at,
            draws_at: p.draws_at,
            texture_bytes_at: p.texture_bytes_at,
            draws,
            bytes,
            unit: None,
            is_in: false,
            reported: false,
            wait_ms: if self.expected {
                PROMPT_SKIN_WAIT_MS
            } else {
                SKIN_WAIT_MS
            },
        };
        let expected = skin.bytes_ms() + skin.draws_ms();
        let wait = expected <= skin.wait_ms;
        if wait {
            self.add_unit(expected);
            skin.unit = Some(expected);
        } else {
            skin.reported = true;
        }
        self.skin = Some(skin);
        wait
    }

    /// The song manifest is in.
    pub(crate) fn manifest_in(&mut self) {
        self.unit_done(RTT_MS);
    }

    /// The skins' index is in; `prefetched`: the bytes of the waited
    /// skin's files, all asked for now.
    pub(crate) fn index_in(&mut self, prefetched: Option<u64>) {
        self.unit_done(RTT_MS);
        let Some(bytes) = prefetched else {
            return;
        };
        let resize = self.skin.as_mut().and_then(|l| {
            if bytes == 0 {
                return None;
            }
            l.bytes = bytes;
            let unit = l.unit?;
            let now = l.bytes_ms() + l.draws_ms();
            l.unit = Some(now);
            Some((unit, now))
        });
        if let Some((from, to)) = resize {
            self.resize_unit(from, to);
        }
    }

    /// A frame of the first screen's host at `now`: while the shell
    /// waits, the skin's unit (in, or past its wait) and its progress,
    /// then the bar's last stretch; ready once all is in.
    pub(crate) fn frame(&mut self, now: f64, f: FrameIn) -> Out {
        let mut out = Out::default();
        if !self.waiting {
            return out;
        }
        self.poll(now, f, &mut out);
        let screen = [
            Part {
                id: "images",
                expected_ms: TEXTURE_MS,
                asked: f.requested,
                done: f.decoded,
                bound: Bound::Waited,
                partial: 0.0,
            },
            self.units_part(),
            Part::one("settle", SETTLE_MS, f.settled, Bound::Waited),
        ];
        self.screen = (
            ddi_ui::loader::ratio(&screen),
            screen.iter().all(Part::is_in),
        );
        out.ready = self.step(now, false);
        out.progress = Some(self.loader.target());
        out
    }

    /// The preload's units as one part, weighted by their total: in once
    /// every unit is, short of that how far they are (the skin's files
    /// and drawings so far among them).
    fn units_part(&self) -> Part {
        let (units, units_done) = self.units;
        let all = units_done >= units;
        let partial = self.partial.min(units - units_done);
        let share = if all {
            0.0
        } else {
            (units_done + partial) / units
        };
        Part::one("units", units, all, Bound::Waited).with_partial(share)
    }

    /// The skin's unit, once the skin is in, or once its wait passed (the
    /// skin loads on); how far it is meanwhile, its bytes and its
    /// drawings against what it should take.
    fn poll(&mut self, now: f64, f: FrameIn, out: &mut Out) {
        let Some(l) = self.skin.as_mut() else {
            return;
        };
        if f.skin_in && !l.is_in {
            l.is_in = true;
            out.remember = Some((f.drawn - l.draws_at, f.fetched - l.bytes_at));
        }
        if l.reported {
            return;
        }
        let Some(unit) = l.unit else {
            return;
        };
        if f.skin_in || now - l.began >= l.wait_ms {
            l.reported = true;
            self.unit_done(unit);
            return;
        }
        let bytes = (f.fetched - l.bytes_at) as f64 / (f.fetch_begun - l.bytes_at).max(1) as f64;
        let draws = f64::from(f.drawn - l.draws_at) / f64::from(l.draws.max(1));
        let partial = l.bytes_ms() * bytes.min(1.0) + l.draws_ms() * draws.min(1.0);
        self.partial = partial.min(unit * 0.98).max(0.0);
    }

    /// What the app's phase took, for the page's next plan
    /// (`ddi.boot.v1`: its bytes and its own time, ms), as the shell
    /// fades at `now`: only where the skin came in or was not waited for
    /// (a deadline's cut would make the next plan short).
    pub(crate) fn plan(&self, now: f64, fetched: u64, texture_bytes: u64) -> Option<(u64, f64)> {
        let l = self.skin.as_ref()?;
        if !(l.is_in || l.unit.is_none()) {
            return None;
        }
        let bytes = fetched - l.bytes_at + texture_bytes - l.texture_bytes_at;
        let own = (now - l.began - bytes as f64 / l.bandwidth).max(300.0);
        Some((bytes, own))
    }
}

/// The page's shell as the game looks at it once it has drawn under it,
/// to let its art go (`crate::boot`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shell {
    /// None of it shows: its art may go.
    Faded,
    /// Some of it still shows: looked at again.
    Fading,
    /// There is none, or it shows the box that says the page cannot go on,
    /// its art hidden: nothing to wait for.
    Gone,
}

impl Shell {
    /// What the page says of its shell: whether it shows the box, and its
    /// opacity (`""` without a style); `None` where there is none.
    pub(crate) fn seen(look: Option<(bool, &str)>) -> Shell {
        match look {
            None | Some((true, _) | (_, "")) => Shell::Gone,
            Some((_, "0")) => Shell::Faded,
            Some(_) => Shell::Fading,
        }
    }
}

#[cfg(test)]
mod tests;
