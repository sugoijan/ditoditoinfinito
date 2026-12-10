//! The web's opening under the page's loader (AGENTS.md, "Deployment"):
//! what the game reports to the page's bar after the download, and when
//! the page's shell may fade. Pure, on a clock it is given (ms), so that
//! its tests run natively (`cargo test -p ddi-web`); `crate::boot` is the
//! glue to the page (`site/boot.js`), `crate::app` and `crate::preload`
//! report into it.
//!
//! The bar's stretch after the download is in two parts: the fonts and
//! the device, a step each, then the first screen's stretch,
//! [`SCREEN_WEIGHT`] steps' worth, over the textures it asked for, the
//! preload's units (the song manifest, the skins' index, the settings'
//! skin, each weighted by the milliseconds it should take) and the
//! screen's rest. The shell fades once the first screen is at rest with
//! all of it in, or at a cap: [`APP_CAP_MS`] from the app's start, and
//! [`SETTLE_CAP_MS`] ([`PROMPT_CAP_MS`] where a play route's prompt is
//! expected) from the screen's stretch's start; at once where no screen
//! comes. The skin is waited for only where it should take at most
//! [`SKIN_WAIT_MS`] ([`PROMPT_SKIN_WAIT_MS`]), and then at most that
//! long from the preload's start.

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
    /// The shell fades now (`crate::boot::ready`), once.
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
#[derive(Debug, Default)]
pub(crate) struct Opening {
    /// The steps before the first screen's stretch (the faces and the
    /// device), and those done.
    steps: usize,
    steps_done: usize,
    /// A UI host is coming (the play route's prompt, once its song is
    /// loaded): the shell waits for it rather than fading with none up.
    expected: bool,
    /// The first screen's stretch began: frames poll it.
    waiting: bool,
    /// The shell was told to fade.
    ready: bool,
    /// The bar's progress when the screen's stretch began.
    base: f64,
    /// The preload's units, each weighted by the milliseconds it is
    /// expected to take: asked for, and done; part of a unit's weight
    /// in already (the skin's files so far), cleared when a unit is done.
    units: (f64, f64),
    partial: f64,
    skin: Option<Skin>,
}

impl Opening {
    /// The app starts with `steps` before the screen's stretch (the
    /// faces and the device): the cap to arm.
    pub(crate) fn begin(&mut self, _now: f64, steps: usize) -> f64 {
        self.steps = steps;
        APP_CAP_MS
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
        !self.ready
    }

    /// The shell fades now, once.
    fn make_ready(&mut self) -> bool {
        if std::mem::replace(&mut self.ready, true) {
            return false;
        }
        self.waiting = false;
        true
    }

    /// A step done (a face, the device); `hosts`: the UI hosts up.
    pub(crate) fn step_done(&mut self, _now: f64, hosts: usize) -> Out {
        self.steps_done += 1;
        let ratio = self.steps_done as f64 / (self.steps as f64 + SCREEN_WEIGHT);
        let mut out = Out {
            progress: Some(ratio),
            ..Out::default()
        };
        if self.steps_done == self.steps {
            self.settle_from(ratio, hosts, &mut out);
        }
        out
    }

    /// The steps are done: the shell waits for the first screen, or fades
    /// now where no UI host draws (a plain page, a play) and none is
    /// expected.
    fn settle_from(&mut self, base: f64, hosts: usize, out: &mut Out) {
        if self.ready {
            return;
        }
        if hosts == 0 && !self.expected {
            out.ready = self.make_ready();
            return;
        }
        self.base = base.clamp(0.0, 1.0);
        self.waiting = true;
        out.arm = Some(if self.expected {
            PROMPT_CAP_MS
        } else {
            SETTLE_CAP_MS
        });
    }

    /// A cap's timer, armed for `at`, fired at `now`.
    pub(crate) fn cap(&mut self, _now: f64, _at: f64) -> Out {
        Out {
            ready: self.make_ready(),
            ..Out::default()
        }
    }

    /// No screen comes (the play route's song failed to load): the shell
    /// shows the page as it is.
    pub(crate) fn fail(&mut self, _now: f64) -> Out {
        Out {
            ready: self.make_ready(),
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
        let (requested, decoded) = (f.requested, f.decoded);
        let (units, units_done) = self.units;
        let total = requested as f64 * TEXTURE_MS + units + SETTLE_MS;
        let partial = self.partial.min(units - units_done);
        let done = decoded.min(requested) as f64 * TEXTURE_MS
            + units_done
            + partial
            + if f.settled { SETTLE_MS } else { 0.0 };
        let base = self.base;
        out.progress = Some(base + (1.0 - base) * (done / total).clamp(0.0, 1.0));
        if f.settled && decoded >= requested && units_done >= units {
            out.ready = self.make_ready();
        }
        out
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

#[cfg(test)]
mod tests;
