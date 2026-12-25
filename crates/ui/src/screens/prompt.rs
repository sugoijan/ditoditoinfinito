//! The start prompt (plan `ui-core`, step 6.4), one screen for
//! both shells: the song, its chart and the mods it will play with over
//! its picture, until the player starts or goes back; or the linked folder
//! the browser asks about again, the devices not calibrated yet, an
//! interrupted play or why the song cannot play. Start never waits for
//! what the play needs: the shell readies it behind the prompt, and a
//! Start that comes first shows the loading screen ([`PromptStep::Loading`]:
//! "Loading" over the play's own background, whose entrance runs there)
//! until the play begins (plan `start-prompt`).
//!
//! The shell says what to show through [`PromptState`] (shared, its
//! `version` bumped on every change: the screen builds itself again) and
//! hears what the player chose through a [`PromptFn`], called inside the
//! input's handler: on the web the key, click or tap that starts the song
//! is still the user gesture the audio context must be made in
//! (`AGENTS.md`), and asking for a linked folder needs one too
//! ([`Cx::in_gesture`] says whether this one is: a pad's press is not in
//! WebKit).
//!
//! The cached song-list base stays visible while loading. A second copy
//! contracts into the background frame over 450 ms, easing toward the
//! configured brightness and a softer Gaussian blur. Start samples its
//! position so the play renderer can finish the unblur over 300 ms, even
//! when started early. Reduced motion shows the settled states. Shared
//! geometry and progress live in `ddi_actor::background`; this is visual
//! time only and never delays the synchronous audio gesture.
//!
//! The volume sits in the card's top right corner on every card
//! but the arrows-only calibration's (the quick volume,
//! [`crate::widgets::volume`], the same component as song select's), with
//! a quiet "Sound is muted" left of it while the volume is muted or at
//! zero, so that nobody starts a song or a sound test in silence without
//! knowing (plan `start-prompt`, "The music's volume").
//!
//! Components: `Dialog` (the card, `Panel`'s fallback), `PlayButton`,
//! `Button` and `Volume`; colors `Play.Field` (the play's own, under the picture),
//! `Text`, `Muted`, `Faint`, `Accent`, `Danger`,
//! `Difficulty.<name>`; metric `Prompt.Width` (the card's), and
//! `Backdrop.Side` for the cached Gaussian-blurred copy.

use ddi_engine::MenuInput as HintAction;
use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::{Actor, Kind, Sprite};
use ddi_l10n::{UiText, msg};

use super::dialog::wrap_lines;
use super::{Env, footer, frame, left, right};
use crate::gesture::Gesture;
use crate::look::{self, Spec, call, named, quad, quad_at};
use crate::nav::{Focusable, MenuAction};
use crate::screen::{Cx, Handled, Input, Screen, Waiting};

#[path = "prompt_room.rs"]
mod room_mode;
#[cfg(test)]
#[path = "prompt_chooser_tests.rs"]
mod chooser_tests;

/// A room's stage as its start prompt says it
/// ([`PromptInfo::set_stage`], [`PromptInfo::set_watched_stage`];
/// `StageOrder::line`).
#[derive(Clone, Copy, Debug)]
pub struct StageLine<'a> {
    /// The stage, from 1, and the match's stages.
    pub number: u16,
    pub stages: u16,
    /// The CPUs and the other people starting it.
    pub cpus: usize,
    pub others: u16,
    pub rules: &'a crate::state::room::StageRules,
    /// The match's Attacks rule where the room offers attacks.
    pub attacks: Option<bool>,
    /// The room offers Adaptive charts (`RoomClient::adaptive_offered`):
    /// where it does not, As picked is no choice and is not said.
    pub adaptive_offered: bool,
}

/// What the prompt names: the song and its chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PromptInfo {
    pub title: String,
    /// The artist (or a calibration's hint).
    pub artist: String,
    /// "Hard 13 · Single" ([`chart_line`]); empty for none.
    pub chart: String,
    /// The difficulty's name for its color (`Difficulty.Hard`); empty:
    /// the text's.
    pub difficulty: String,
    /// The mods it will be played with ([`mods_line`]); empty for none.
    pub mods: String,
    /// REPLAY for a replay, AUTOPLAY when autoplayed.
    pub badge: Badge,
    /// The quiet suggestion to calibrate ([`timing_hint`]): `None`, no
    /// row (a replay, a test); `Some`, a row below the modifiers kept
    /// at one height, empty or with the line and its Calibrate link.
    pub timing: Option<String>,
    /// A stage this device watches ([`PromptInfo::set_watched_stage`]):
    /// no controls diagram, key bindings or this play's options, which
    /// mean nothing to someone watching; the song's card, the watching
    /// line with the rules, the volume and the buttons stay. Set from the
    /// prompt's first frame, before its song is read (both shells).
    pub watched: bool,
}

/// [`timing_hint`] for the devices `ids` (the play's probe; else those
/// seen last, with none known not calibrated), under the settings `s`,
/// from the kept plays `history` (none: nothing to go on).
pub fn timing_hint_for(
    s: &crate::state::settings::Settings,
    ids: Option<(String, String)>,
    history: Option<&crate::state::history::History>,
) -> String {
    use crate::state::history::timing::{Verdict, timing_verdict};
    let nothing = Verdict::Inconclusive { plays: 0, hits: 0 };
    let Some((audio_id, display_id)) = ids.or_else(|| s.last_devices()) else {
        return timing_hint(&nothing, false);
    };
    let audio = s.audio_profile(&audio_id);
    let display = s.display_profile(&display_id);
    let calibrated = audio.is_some_and(|p| p.calibrated) && display.is_some_and(|p| p.calibrated);
    let offset = audio.map_or(s.audio_offset, |p| p.offset);
    let verdict = history.map_or(nothing, |h| {
        timing_verdict(h, &audio_id, &display_id, offset)
    });
    timing_hint(&verdict, calibrated)
}

/// The suggestion's line for `verdict`, what the kept plays say of the
/// timing on the devices in use, and `calibrated`, whether both have a
/// calibrated profile (plan `quiet-calibration`): a consistent
/// shift names its direction, calibrated or not; an uncalibrated setup
/// with nothing to go on gets the neutral line; empty otherwise (noise
/// around zero, or calibrated with nothing to go on), the row left
/// blank. The shells go through [`timing_hint_for`].
pub fn timing_hint(verdict: &crate::state::history::timing::Verdict, calibrated: bool) -> String {
    use crate::state::history::timing::Verdict;
    use ddi_l10n::msg::prompt;
    match verdict {
        Verdict::Shift { ms, .. } if *ms > 0.0 => prompt::timing_late(ms.abs().round()).into(),
        Verdict::Shift { ms, .. } => prompt::timing_early(ms.abs().round()).into(),
        Verdict::Inconclusive { .. } if !calibrated => prompt::timing_not_calibrated().into(),
        _ => String::new(),
    }
}

/// The song's picture behind the prompt, as the play shows it before the
/// first change.
#[derive(Clone, Debug, PartialEq)]
pub struct PromptPicture {
    /// The image's texture source (the shell's: a file it keeps).
    pub source: String,
    /// Its width over its height.
    pub aspect: f32,
    /// The background frame's shape (width over height), `None`: the
    /// whole screen.
    pub frame: Option<f32>,
    /// The backgrounds' perceived brightness, `0..=1`.
    pub brightness: f32,
    /// The field's filter: its band's middle and width (fractions of the
    /// screen's width) and how dark, `0..=1` of the brightness removed.
    pub filter: Option<([f32; 2], f32)>,
}

/// What the prompt is at.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PromptStep {
    /// The loading screen: Start was pressed before everything the play
    /// needs was ready (tests read it as "loading…"); the card gives way
    /// to "Loading" over the play's background, whose entrance runs
    /// here. Back leaves.
    Loading,
    /// Start plays (or shows the loading screen first: the shell says),
    /// whatever still loads in the background ([`PromptState::waiting`]).
    #[default]
    Ready,
    /// A linked song's folder needs the browser's permission again
    /// (asked from a gesture: [`PromptChoice::Allow`]); why the last ask
    /// failed.
    Access {
        folder: String,
        refused: Option<String>,
    },
    /// The play was cut off (the tab hidden, the audio suspended).
    Interrupted,
    /// What came of it (a calibration's outcome): a heading, lines with
    /// their colors' names, and actions (id, label), the first focused.
    Card {
        heading: String,
        lines: Vec<(String, String)>,
        actions: Vec<(String, String)>,
    },
    /// The song cannot play, and why.
    Error(String),
}

/// What the player chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptChoice {
    /// Start the song (also while loading: a press meant to start it).
    Start,
    Back,
    /// Ask for the linked folder.
    Allow,
    /// After an interruption.
    Retry,
    /// The timing line's link: calibration's menu.
    Calibrate,
    /// A card's action, by its id.
    Action(String),
    /// A play option to value `index`, for this play
    /// (`super::prompt_options::PlayOptions::change`).
    Option {
        id: String,
        index: usize,
    },
    /// Keep the play options as the defaults.
    SaveOptions,
    /// A multiplayer room's stage: Ready pressed (or counted down to),
    /// inside the press where it was one: the shell readies what the play
    /// will start without another press (the web's audio context). The
    /// room starts the stage later; the prompt then chooses Start.
    Ready,
}

/// What the prompt shows, for tests (`ThemeState::prompt`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PromptView {
    /// The loading screen is up, and says "Loading" (past its delay).
    pub loading: bool,
    pub label: bool,
    /// The countdown's seconds left while it runs, and where it is
    /// (`off`, `running`, `cancelled`, `done`).
    pub countdown: Option<f32>,
    pub countdown_state: String,
    /// The play options (`id=value`), whether they differ from the
    /// stored settings, and whether they were just saved.
    pub options: Vec<String>,
    pub options_differ: bool,
    pub options_saved: bool,
    /// What the shell said still loads ([`PromptState::waiting`]).
    pub waiting: Vec<String>,
    pub bindings: Vec<String>,
    pub active_lane: Option<usize>,
    /// The quiet line suggesting calibrating or not
    /// ([`PromptInfo::timing`]; none where the play's purpose has none).
    pub timing: Option<String>,
    /// The volume control's level in percent while the card has
    /// it, and whether its "Sound is muted" line shows.
    pub volume: Option<u32>,
    pub music_muted: bool,
    /// A watched stage's prompt ([`PromptInfo::watched`]).
    pub watched: bool,
}

/// What the shell shows; `version` goes up with every change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PromptState {
    /// The song (its name may come after the prompt is up).
    pub info: PromptInfo,
    pub step: PromptStep,
    /// Lines under the song (the video decoder's download, "this browser
    /// needs a tap…").
    pub notes: Vec<String>,
    /// A touch screen: taps, not keys, and the ✕ button to quit.
    pub touch: bool,
    pub picture: Option<PromptPicture>,
    /// Cached song-list base, carried over before the play's pictures finish loading.
    pub base: Option<String>,
    /// Current visual position, sampled by Start to continue an early entrance.
    pub reveal: f32,
    /// How far the loading screen took the last unblur (0 → 1): the play
    /// continues from here with [`PromptState::entrance`].
    pub clarity: f32,
    /// What still loads, by the shell's names (`song`, `noteskin`,
    /// `audio`, `pictures`, `scripts`), for tests; empty: all is ready.
    /// Not shown, so a change does not bump the version.
    pub waiting: Vec<String>,
    /// Nothing to read before the play (the announcer studio's scene of a
    /// line said long after this screen has gone): no card, the backdrop
    /// alone, Start pressed at once. A step that needs reading still shows
    /// one.
    pub no_card: bool,
    /// The shell started the play: the screen closes itself at its next
    /// frame (desktop, where the prompt is a screen over song select).
    pub done: bool,
    /// Seconds the prompt counts down from when it offers Start, then
    /// presses it for the player (a play chosen in song select,
    /// `Settings::start_countdown`); `None`: it waits for Start. Enter
    /// skips it, any other input cancels it ([`countdown_input`]).
    pub countdown: Option<f32>,
    /// The play options this play runs with (`super::prompt_options`),
    /// whether they differ from the stored settings, and whether they were
    /// just saved as the defaults; none: not offered (a replay, a test).
    pub bindings: Option<Rc<super::prompt_controls::Controls>>,
    pub options: Vec<super::data::OptionDef>,
    pub options_differ: bool,
    pub options_saved: bool,
    /// The rows among `options` that open a chooser
    /// (`super::options_choosers`), as Options' do.
    pub option_choosers: Vec<String>,
    /// No volume on the card (the arrows-only calibration's prompt,
    /// muted by design; the sound tests' cards have it: their click track
    /// plays at the volume, round AD).
    pub without_volume: bool,
    /// The check of a sound output the game asked for
    /// (`super::sound_check`): what to press is said for the input in use,
    /// and Back is Skip.
    pub sound_check: bool,
    /// Seconds the step's card shows before its first action is taken by
    /// itself (nothing on it to decide); `None`: it waits.
    pub card_ends: Option<f32>,
    pub version: u64,
}

impl PromptState {
    /// The chart's controls on `layout` under `settings`, and the room's
    /// stage it is, if any (`super::prompt_controls::Controls::stage`).
    pub fn set_bindings(
        &mut self,
        layout: Option<&ddi_chart::Layout>,
        settings: &crate::state::settings::Settings,
        stage: Option<bool>,
    ) {
        if let (Some(layout), Some(old)) = (layout, self.bindings.as_ref())
            && old.layout == *layout
            && old.settings == *settings
            && old.stage == stage
        {
            return;
        }
        let fresh = layout
            .map(|l| Rc::new(super::prompt_controls::Controls::new(l, settings).on_stage(stage)));
        if self.bindings != fresh {
            self.bindings = fresh;
            self.version += 1;
        }
    }

    pub fn set_info(&mut self, info: PromptInfo) {
        if self.info != info {
            self.info = info;
            self.version += 1;
        }
    }

    pub fn set_step(&mut self, step: PromptStep) {
        if self.step != step {
            self.step = step;
            self.card_ends = None;
            self.version += 1;
        }
    }

    pub fn set_notes(&mut self, notes: Vec<String>) {
        if self.notes != notes {
            self.notes = notes;
            self.version += 1;
        }
    }

    pub fn set_touch(&mut self, touch: bool) {
        if self.touch != touch {
            self.touch = touch;
            self.version += 1;
        }
    }

    pub fn set_base(&mut self, source: Option<String>) {
        if self.base != source {
            self.base = source;
            self.version += 1;
        }
    }

    pub fn set_options(&mut self, rows: Vec<super::data::OptionDef>, differ: bool, saved: bool) {
        if self.options != rows || self.options_differ != differ || self.options_saved != saved {
            self.options = rows;
            self.options_differ = differ;
            self.options_saved = saved;
            self.version += 1;
        }
    }

    /// See [`PromptState::option_choosers`].
    pub fn set_option_choosers(&mut self, ids: Vec<String>) {
        if self.option_choosers != ids {
            self.option_choosers = ids;
            self.version += 1;
        }
    }

    pub fn set_countdown(&mut self, seconds: Option<f32>) {
        let seconds = seconds.filter(|s| *s > 0.0);
        if self.countdown != seconds {
            self.countdown = seconds;
            self.version += 1;
        }
    }

    /// See [`PromptState::without_volume`].
    pub fn set_without_volume(&mut self, without: bool) {
        if self.without_volume != without {
            self.without_volume = without;
            self.version += 1;
        }
    }

    /// See [`PromptState::no_card`].
    pub fn set_no_card(&mut self, no_card: bool) {
        if self.no_card != no_card {
            self.no_card = no_card;
            self.version += 1;
        }
    }

    pub fn set_waiting(&mut self, waiting: Vec<String>) {
        self.waiting = waiting;
    }

    /// The play started: the screen goes.
    pub fn finish(&mut self) {
        if !self.done {
            self.done = true;
            self.version += 1;
        }
    }

    /// Where the backdrop's entrance is, for the play to continue it
    /// (`ddi_actor::background::Entrance::resume`).
    pub fn entrance(&self) -> ddi_actor::background::Reveal {
        ddi_actor::background::Reveal {
            position: self.reveal,
            clarity: self.clarity,
        }
    }

    pub fn set_picture(&mut self, picture: Option<PromptPicture>) {
        if self.picture != picture {
            if self.base.is_none() {
                self.base = picture.as_ref().map(|p| p.source.clone());
            }
            self.picture = picture;
            self.version += 1;
        }
    }
}

pub type SharedPrompt = Rc<RefCell<PromptState>>;

/// The shell's answer to a choice, inside the input's handler (the
/// gesture, when it is one: [`Cx::in_gesture`]). It may close the screen
/// ([`Cx::close`]) or leave it to show what comes next.
pub type PromptFn = Rc<dyn Fn(PromptChoice, &mut Cx)>;

/// A play option's chooser by its row's id, as the settings for this play
/// are now (`super::prompt_options::PlayOptions::chooser`); `None` where
/// the row has none.
pub type ChooserSource = Rc<dyn Fn(&str) -> Option<super::chooser::Spec>>;

/// The card's mark of a play no one plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Badge {
    #[default]
    None,
    Auto,
    Replay,
    Cpu,
}

impl Badge {
    /// A replay's (watched, so never autoplayed), else autoplay's.
    pub fn new(replay: bool, auto: bool) -> Badge {
        if replay {
            Badge::Replay
        } else if auto {
            Badge::Auto
        } else {
            Badge::None
        }
    }

    /// Its mark, the same in every language (`locales/ja/GLOSSARY.md`).
    pub fn text(self) -> &'static str {
        match self {
            Badge::None => "",
            Badge::Auto => "AUTOPLAY",
            Badge::Replay => "REPLAY",
            Badge::Cpu => "CPU",
        }
    }
}

/// A chart as the card names it.
#[derive(Clone, Debug, PartialEq)]
pub struct PromptChart {
    pub layout: String,
    pub difficulty: ddi_chart::Difficulty,
    pub meter: u32,
    /// The game's rating in the number's place, where Chart ratings shows
    /// one (MSD to a tenth, the DDI estimate's level:
    /// `crate::state::ratings::shown_number`).
    pub rating: Option<String>,
    /// Its layout's name.
    pub style: String,
}

impl PromptChart {
    /// `song`'s chart `chart`, its style its layout's name.
    pub fn of(song: &ddi_chart::Song, chart: usize) -> Option<PromptChart> {
        let c = song.charts.get(chart)?;
        Some(PromptChart {
            layout: c.layout.clone(),
            difficulty: c.difficulty,
            meter: c.meter,
            rating: crate::state::ratings::shown_number(song, chart),
            style: song.layout_of(c).map(|l| l.name).unwrap_or_default(),
        })
    }
}

/// Frozen CPU controls, shown on both the prompt and results. The seed stays
/// a string so even a full 64-bit value is preserved without number grouping.
pub fn cpu_description(level: usize, seed: u64) -> String {
    msg::prompt::cpu_description(
        UiText::data(seed.to_string()),
        ddi_engine::cpu::STRENGTHS[level],
    )
    .into()
}

pub fn cpu_description_with_skills(
    level: usize,
    seed: u64,
    skills: ddi_engine::cpu::Skills,
) -> String {
    cpu_description_at(level, None, seed, skills)
}

/// [`cpu_description_with_skills`], or where `absolute` names one, the
/// level of the opponents' scale it plays at instead of its strength
/// (`--cpu-level`, `level=`: from 0, shown from 1).
pub fn cpu_description_at(
    level: usize,
    absolute: Option<usize>,
    seed: u64,
    skills: ddi_engine::cpu::Skills,
) -> String {
    let base = match absolute {
        None => cpu_description(level, seed),
        Some(l) => msg::prompt::cpu_description_level(
            UiText::data(seed.to_string()),
            (l + 1) as i64,
            ddi_engine::cpu::LEVELS as i64,
        )
        .into(),
    };
    if skills == ddi_engine::cpu::Skills::default() {
        return base;
    }
    let detail: String = msg::prompt::cpu_skills(UiText::data(skills.vector())).into();
    format!("{base} · {detail}")
}

impl PromptInfo {
    /// Marks this as an automated demonstration at a named strength (a
    /// prepared profile's: tap-only), never calibration.
    pub fn set_cpu(&mut self, level: usize, seed: u64) {
        self.set_cpu_with_skills(level, seed, ddi_engine::cpu::Skills::default());
    }

    pub fn set_cpu_with_skills(
        &mut self,
        level: usize,
        seed: u64,
        skills: ddi_engine::cpu::Skills,
    ) {
        self.set_cpu_at(level, None, seed, skills);
    }

    /// [`PromptInfo::set_cpu_with_skills`] at a level of the opponents'
    /// scale where `absolute` names one ([`cpu_description_at`]).
    pub fn set_cpu_at(
        &mut self,
        level: usize,
        absolute: Option<usize>,
        seed: u64,
        skills: ddi_engine::cpu::Skills,
    ) {
        self.badge = Badge::Cpu;
        self.mods = cpu_description_at(level, absolute, seed, skills);
        self.timing = None;
    }

    /// A multiplayer stage's prompt (plan `multiplayer-prototype-progress`,
    /// M3): stage `number` of `stages` against its CPUs and other people,
    /// what running out of life does (out, or under Adaptive an easier
    /// chart), under the match's rules
    /// (`rules`, everyone's: the ruleset, its difficulty where not Normal,
    /// Boos where on; `attacks`, the match's Attacks rule where its room
    /// offers attacks, said where it is Off, `StageOrder::attacks_rule`),
    /// before the mods; no timing line (a stage is no time to calibrate).
    pub fn set_stage(&mut self, line: StageLine) {
        let StageLine {
            number,
            stages,
            cpus,
            others,
            rules,
            attacks,
            adaptive_offered,
        } = line;
        // Against whom: the CPUs, the other people (an online room's), or
        // both.
        let who: String = match (others, cpus) {
            (0, cpus) => msg::room::prompt_stage_cpus(number, stages, cpus).into(),
            (others, 0) => msg::room::prompt_stage_people(number, stages, others).into(),
            (others, cpus) => msg::room::prompt_stage_mixed(number, stages, others, cpus).into(),
        };
        // What running out of life does: out, or failed and playing on
        // (When life runs out, round AC); or, under Adaptive, that the
        // chart changes with the player's skill (the maintainer,
        // 2026-11-15: no word of life running out there, nor of how).
        let adapts = adaptive_offered && rules.charts == ddi_room::Charts::Adaptive;
        let life: String = if adapts {
            msg::room::prompt_chart_adapts().into()
        } else if rules.plays_on_failed() {
            msg::room::prompt_life_play_on().into()
        } else {
            msg::room::prompt_life_out().into()
        };
        // The rules' words, When life runs out not again where the line
        // before said it.
        let said = crate::state::room::StageRules {
            easiest: if adapts { rules.easiest } else { ddi_room::AtEasiest::PlayOn },
            ..rules.clone()
        };
        let rules: String = msg::room::prompt_ruleset(super::room::rules_words_in(
            &said,
            attacks,
            adaptive_offered,
        ))
        .into();
        let note = format!("{who} · {life} · {rules}");
        self.mods = if self.mods.is_empty() {
            note
        } else {
            format!("{note} · {}", self.mods)
        };
        self.timing = None;
    }

    /// A stage this device watches (a member who chose Watch, or someone
    /// watching with the room's audience): its place in the match, how
    /// many play it, its rules; nothing said of playing against them.
    pub fn set_watched_stage(&mut self, line: StageLine) {
        let players = line.cpus + usize::from(line.others);
        let note: String =
            msg::room::prompt_stage_watched(line.number, line.stages, players).into();
        let rules: String = msg::room::prompt_ruleset(super::room::rules_words_in(
            line.rules,
            line.attacks,
            line.adaptive_offered,
        ))
        .into();
        self.mods = format!("{note} · {rules}");
        self.timing = None;
        self.watched = true;
    }

    /// A stage with attacks plays faster than the player's speed (an
    /// extreme slow setting raised so that attacks can warn in time).
    pub fn set_speed_raised(&mut self) {
        let note: String = msg::room::prompt_speed_raised().into();
        self.mods = if self.mods.is_empty() {
            note
        } else {
            format!("{} · {note}", self.mods)
        };
    }

    /// A song's card: its title and artist (data, as read from its
    /// files), its chart's line and difficulty, the mods, the badge (the
    /// timing line stays the caller's).
    pub fn for_chart(
        title: String,
        artist: String,
        chart: Option<PromptChart>,
        settings: &crate::state::settings::Settings,
        badge: Badge,
    ) -> PromptInfo {
        let options = settings.play_options(None);
        let (chart, difficulty) = chart.map_or_else(Default::default, |c| {
            (
                chart_line_rated(
                    c.difficulty,
                    c.meter,
                    c.rating,
                    &super::data::style_name(&c.layout, &c.style),
                ),
                c.difficulty.name().to_string(),
            )
        });
        PromptInfo {
            title: UiText::data(title).into(),
            artist: UiText::data(artist).into(),
            chart,
            difficulty,
            mods: super::play::options_line(&options),
            badge,
            timing: None,
            watched: false,
        }
    }

    /// A test's card (or a song's before it is read): its title and hint,
    /// the badge.
    pub fn for_test(title: String, hint: String, badge: Badge) -> PromptInfo {
        PromptInfo {
            title,
            artist: hint,
            badge,
            ..PromptInfo::default()
        }
    }
}

/// "Hard 13 · Single": a chart's difficulty and meter (data: difficulty
/// names are never translated) and its style as shown (the caller's,
/// `super::data::style_name`).
pub fn chart_line(difficulty: ddi_chart::Difficulty, meter: u32, style: &str) -> String {
    chart_line_rated(difficulty, meter, None, style)
}

/// [`chart_line`] with the game's rating in its number's place where
/// Chart ratings shows one (`crate::state::ratings::shown_number`).
pub fn chart_line_rated(
    difficulty: ddi_chart::Difficulty,
    meter: u32,
    rating: Option<String>,
    style: &str,
) -> String {
    let number = rating.unwrap_or_else(|| meter.to_string());
    let difficulty = UiText::data(format!("{} {number}", difficulty.name()));
    format!("{difficulty} · {style}")
}

/// A stage's chart line where its charts step (a match's "Charts:
/// Adaptive", round LO): chart `start` of `song`, the one the player
/// started on (their own), and where they finished on another, that one
/// after it ("Easy 3 → Medium 7 · Single"), each as [`chart_line_rated`]
/// names it.
pub fn chart_line_played(song: &ddi_chart::Song, (start, end): (usize, usize), style: &str) -> String {
    let named = |i: usize| {
        song.charts.get(i).map(|c| {
            let number = crate::state::ratings::shown_number(song, i).unwrap_or_else(|| c.meter.to_string());
            UiText::data(format!("{} {number}", c.difficulty.name()))
        })
    };
    let charts: String = match (named(start), named(end)) {
        (Some(s), Some(e)) if start != end => ddi_l10n::msg::room::table_started_moved(s, e).into(),
        (Some(s), _) => s.into(),
        (None, Some(e)) => e.into(),
        (None, None) => return style.to_string(),
    };
    format!("{charts} · {style}")
}

/// The quiet line on a shared song's files coming down, `done` of `total`
/// bytes (0: not known yet), on the prompt and in song select's notices.
pub fn download_line(done: f64, total: f64) -> String {
    use super::data::size_text;
    use ddi_l10n::msg::prompt;
    if total > 0.0 {
        prompt::download_progress(size_text(done), size_text(total)).into()
    } else if done > 0.0 {
        prompt::download_done(size_text(done)).into()
    } else {
        prompt::download().into()
    }
}

/// The mods a play will run with, as the settings have them: the speed,
/// Reverse, then every option off its default ([`super::play::options_line`]).
pub fn mods_line(settings: &crate::state::settings::Settings) -> String {
    super::play::options_line(&settings.play_options(None))
}

/// The prompt's screen.
pub struct PromptScreen {
    env: Env,
    state: SharedPrompt,
    act: PromptFn,
    /// The state's version built.
    built: u64,
    /// The kind of step built.
    built_step: Option<std::mem::Discriminant<PromptStep>>,
    screen: [f32; 2],
    /// The viewport it was built for, and the zoom onto it (a phone
    /// upright: laid out 480 wide, zoomed to the width).
    vp: [f32; 2],
    zoom: f32,
    /// The buttons of the step built, the one focused first first.
    buttons: Vec<String>,
    /// Over song select (desktop): counted in [`super::ThemeState::over`].
    over: bool,
    /// The fade in started (at the first frame).
    reveal_time: f32,
    picture_source: Option<String>,
    /// The loading screen: how long it has shown, and its backdrop's
    /// entrance (from where the prompt's was, again from the start for a
    /// picture that comes meanwhile).
    loading: Option<Loading>,
    /// The last card built, which the loading screen fades out.
    card_shown: Option<Actor>,
    countdown: Countdown,
    /// A press that cancelled the countdown: its tap does not start.
    swallow_tap: bool,
    /// The play options' rows (`Opt.<id>`) and their `SaveOptions`, as
    /// built.
    controls: Vec<String>,
    demo_time: f32,
    preview_ready: Rc<std::cell::Cell<bool>>,
    demo_config: Option<Rc<super::prompt_controls::Controls>>,
    preview_size: std::cell::Cell<Option<[f32; 2]>>,
    /// A room's Ready card under its diagram (a phone upright): the
    /// players' part's height for a second layout that fills the card,
    /// and its height in the first.
    list_room: std::cell::Cell<Option<f32>>,
    list_used: std::cell::Cell<f32>,
    preview_told: Option<super::prompt_controls::Picture>,
    /// When the diagram's picture came in (the screen's time): it fades
    /// in from then, over [`RECEPTORS_FADE`] s, through rebuilds.
    receptors_fade_at: Option<f64>,
    /// The focus the rows were last lit for (built again: none).
    lit: Option<Option<String>>,
    /// The diagram's caps as built, and the lane its keys last showed
    /// pressed (built again: none).
    caps: RefCell<Vec<Option<crate::keycaps::Keycap>>>,
    keys_active: Option<Option<usize>>,
    /// The diagram was built for a touch screen (the touch controls under
    /// the receptors, plan `touch-controls`): built again when
    /// the input source changes between touch and the rest.
    touch_built: bool,
    /// The view's strings are to be made again (the state or the hints
    /// changed: a rebuild).
    view_dirty: bool,
    /// A multiplayer room's stage (M7b, `prompt_room.rs`): Start is Ready.
    room: Option<room_mode::PromptRoom>,
    /// The volume (`Settings::volume`), in the card's corner.
    volume: crate::widgets::volume::Volume,
    /// The card built has it, and whether its muted line.
    volume_built: std::cell::Cell<bool>,
    built_muted: std::cell::Cell<bool>,
    /// Up or Down pressed with the volume focused: its held key's repeats
    /// step it (those of the press that brought the focus there do not).
    volume_keys: bool,
    /// The play options' choosers (round CH5): where they come from, the
    /// flag that closes the one open as the play starts, and where it goes.
    choosers: Option<ChooserSource>,
    chooser_dismiss: Rc<std::cell::Cell<bool>>,
    chooser_place: super::chooser::ChooserArea,
}

/// The volume's name, and its button's side.
const VOLUME: &str = "Volume";
const VOLUME_SIZE: f32 = 36.0;

/// Where the countdown is (plan `start-prompt`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Countdown {
    /// Not begun (begins when Start is first offered, if asked for).
    Off,
    /// Seconds left, of how many.
    Running(f32, f32),
    /// Something other than Start was pressed: Start waits.
    Cancelled,
    /// It pressed Start, or Start was pressed.
    Done,
}

/// What an input does to a running countdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownInput {
    /// Starts now (Enter, a pad's Start, Start tapped).
    Skip,
    /// Start waits (any other fresh press, a tap elsewhere, navigation).
    Cancel,
    /// Not the player's choice (releases, repeats, hover, the wheel,
    /// focus changes, Back, which leaves anyway).
    Ignore,
}

/// Keys that alone are no choice (switching windows, a shortcut begun).
pub(crate) fn modifier_only(key: &str) -> bool {
    matches!(
        key,
        "Shift"
            | "Control"
            | "Alt"
            | "AltGraph"
            | "Meta"
            | "OS"
            | "Super"
            | "Hyper"
            | "Fn"
            | "FnLock"
            | "CapsLock"
            | "NumLock"
            | "ScrollLock"
    )
}

/// How `input` counts for a running countdown: Enter, Space, a pad's
/// confirm or Start (the menu's Start) and a tap or click on Start skip it;
/// any other fresh key (but a modifier alone), a menu direction or Select,
/// a press, tap, long press or drag anywhere but on Start, and any other
/// button cancel it; releases, the OS's and our own repeats, hover, the
/// wheel (a trackpad's inertia from song select's list), focus changes and
/// Back (which leaves) do neither. The press that chose the song was song
/// select's: only its release and repeats can reach the prompt.
pub fn countdown_input(input: &Input) -> CountdownInput {
    use CountdownInput::*;
    match input {
        Input::Menu { repeat: true, .. } => Ignore,
        Input::Menu {
            action: MenuAction::Start,
            ..
        } => Skip,
        Input::Menu {
            action: MenuAction::Back,
            ..
        } => Ignore,
        Input::Menu { .. } => Cancel,
        Input::Key(k) if k.down && !k.repeat && !modifier_only(&k.key) => Cancel,
        Input::Key(_) => Ignore,
        Input::Pointer {
            target,
            gesture: Gesture::Press | Gesture::Tap | Gesture::LongPress | Gesture::DragStart,
            ..
        } => {
            if target.as_ref().is_some_and(|t| t.within("Start")) {
                Ignore
            } else {
                Cancel
            }
        }
        Input::Pointer { .. } => Ignore,
        Input::Activate { name } if name == "Start" => Skip,
        Input::Activate { name } if name == "Back" => Ignore,
        Input::Activate { .. } => Cancel,
        Input::Raw(e) if e.pressed => Cancel,
        _ => Ignore,
    }
}

/// The mark of a play option's row that opens a chooser, at `at` in the
/// row: four small tiles (as Options' rows' mark); a tap on it opens it.
fn chooser_mark(env: &Env, row: &str, at: [f32; 2]) -> Actor {
    let color = env.color("Muted");
    let mut parts = vec![quad("", [20.0, OPTION_ROW - 4.0], [0.0, 0.0, 0.0, 0.004])];
    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let mut q = quad("", [5.0, 5.0], color);
        call(&mut q, "cornerradius", &[1.2]);
        call(&mut q, "xy", &[dx * 3.75, dy * 3.75]);
        parts.push(q);
    }
    let mut mark = frame(&format!("{row}.Chooser"), parts);
    call(&mut mark, "xy", &at);
    mark
}

/// The loading screen's clocks.
#[derive(Clone, Copy, Debug)]
struct Loading {
    shown: f32,
    entrance: f32,
    from: f32,
}

/// The card's text sizes.
const TITLE: f32 = 28.0;
const BODY: f32 = 15.0;
const SMALL: f32 = 13.0;
/// A play option's row's height.
const OPTION_ROW: f32 = 28.0;

/// What leaves the prompt: Back, or the asked check's Skip.
fn back_label(state: &PromptState) -> UiText {
    if state.sound_check {
        msg::pages::sound_check_skip()
    } else {
        msg::common::back()
    }
}

/// The prompt's play options as tests read them (`id=value`).
fn st_options(st: &PromptState) -> Vec<String> {
    st.options
        .iter()
        .map(|o| format!("{}={}", o.id, o.value()))
        .collect()
}

impl PromptScreen {
    pub fn new(env: Env, state: SharedPrompt, act: PromptFn) -> PromptScreen {
        state.borrow_mut().reveal = if env.reduced() { 1.0 } else { 0.0 };
        PromptScreen {
            env,
            state,
            act,
            built: u64::MAX,
            built_step: None,
            screen: super::DESIGN,
            vp: [0.0, 0.0],
            zoom: 1.0,
            buttons: Vec::new(),
            over: false,
            reveal_time: 0.0,
            picture_source: None,
            loading: None,
            card_shown: None,
            countdown: Countdown::Off,
            swallow_tap: false,
            controls: Vec::new(),
            demo_time: 0.0,
            preview_ready: Rc::default(),
            demo_config: None,
            preview_size: std::cell::Cell::new(None),
            list_room: std::cell::Cell::new(None),
            list_used: std::cell::Cell::new(0.0),
            preview_told: None,
            receptors_fade_at: None,
            lit: None,
            caps: RefCell::default(),
            keys_active: None,
            touch_built: false,
            view_dirty: true,
            room: None,
            volume: {
                let gain = crate::state::settings::Settings::load().volume;
                let mut v = crate::widgets::volume::Volume::new(VOLUME, gain);
                v.size = [VOLUME_SIZE, VOLUME_SIZE];
                v
            },
            volume_built: std::cell::Cell::new(false),
            built_muted: std::cell::Cell::new(false),
            volume_keys: false,
            choosers: None,
            chooser_dismiss: Rc::default(),
            chooser_place: Default::default(),
        }
    }

    /// Its play options' rows open their choosers, as Options' rows do
    /// (plan `ui-levels`, round CH5): each made by `source`, a
    /// pick this play's option (`PromptChoice::Option`).
    pub fn with_choosers(mut self, source: ChooserSource) -> PromptScreen {
        self.choosers = Some(source);
        self
    }

    /// Whether play option `id`'s row opens a chooser.
    fn row_has_chooser(&self, id: &str) -> bool {
        self.choosers.is_some() && self.state.borrow().option_choosers.iter().any(|c| c == id)
    }

    /// A chooser covers the prompt.
    fn covered(&self) -> bool {
        self.env.state.borrow().chooser.is_some()
    }

    /// Where a chooser goes over the prompt: the whole screen but a
    /// margin (the prompt has no header nor footer), down over the
    /// prompt's hints, which are not the chooser's.
    fn chooser_area(&self) -> super::chooser::Area {
        let [w, h] = self.screen;
        let upright = w < h;
        let m = if upright || h < 480.0 { 12.0 } else { 32.0 };
        super::chooser::Area {
            screen: self.screen,
            zoom: self.zoom,
            panel: [m, m, w - 2.0 * m, h - m - 8.0],
            upright,
        }
    }

    /// Opens play option `id`'s chooser where its row has one: whether it
    /// did. The countdown stops first, as for any other choice: a chooser
    /// open never lets the automatic Start take the play from under it.
    fn open_chooser(&mut self, id: &str, root: &mut Actor, cx: &mut Cx) -> bool {
        if !self.row_has_chooser(id) || self.state.borrow().step != PromptStep::Ready {
            return false;
        }
        let Some(source) = self.choosers.clone() else {
            return false;
        };
        let Some(spec) = source(id) else {
            return false;
        };
        if self.countdown != Countdown::Cancelled && self.countdown != Countdown::Done {
            self.countdown = Countdown::Cancelled;
            self.rebuild(root, cx);
            self.publish_view(cx.hints());
        }
        let act = self.act.clone();
        let pick: super::chooser::ChoosePick = Rc::new(move |id: &str, index, cx: &mut Cx| {
            act(
                PromptChoice::Option {
                    id: id.to_string(),
                    index,
                },
                cx,
            )
        });
        let respec: super::chooser::RespecFn = {
            let (source, id) = (source.clone(), id.to_string());
            Rc::new(move || source(&id))
        };
        self.chooser_place.0.set(self.chooser_area());
        let dismiss = Rc::new(std::cell::Cell::new(false));
        self.chooser_dismiss = dismiss.clone();
        cx.overlay(
            super::chooser::ChooserDialog::new(
                self.env.clone(),
                spec,
                self.chooser_place.0.get(),
                super::chooser::Host {
                    pick,
                    respec,
                    sound: None,
                    clock: None,
                },
            )
            .following(self.chooser_place.clone())
            .dismissed_by(dismiss),
            true,
        );
        true
    }

    /// The focused play option's row lit, the others not.
    fn light(&self, root: &mut Actor, focused: Option<&str>) {
        let [r, g, b, _] = self.env.color("Text");
        for name in self.controls.iter().filter(|n| n.starts_with("Opt.")) {
            let a = if focused == Some(name.as_str()) {
                0.08
            } else {
                0.004
            };
            if let Some(l) = crate::hit::find_mut(root, &format!("{name}.Light")) {
                call(l, "diffuse", &[r, g, b, a]);
            }
        }
    }

    /// Whether a target is on one of the prompt's controls (a button, a
    /// row, Save).
    fn on_control(&self, target: Option<&crate::hit::Target>) -> bool {
        target.is_some_and(|t| {
            self.buttons
                .iter()
                .chain(&self.controls)
                .any(|b| t.within(b))
                || (self.volume_built.get() && t.within(VOLUME))
        })
    }

    /// Whether `state`'s card has the volume: every card but the
    /// arrows-only calibration's.
    fn volume_shown(state: &PromptState) -> bool {
        !state.without_volume
    }

    /// The volume's part of an input: its hover, focus, presses,
    /// wheel and keys (none of them a choice the countdown hears); `None`:
    /// not its. With the focus, Up and Down (and the menu's pair, Previous
    /// and Next) step it, Start mutes or brings the level back, Back takes
    /// the focus back to the first button (as song select's Back from its
    /// volume goes back to the list).
    fn volume_input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Option<Handled> {
        if !self.volume_built.get() {
            return None;
        }
        let focused = cx.focused() == Some(VOLUME);
        if !focused {
            self.volume_keys = false;
        }
        let mapped;
        let input = match input {
            Input::Menu {
                action: MenuAction::Back,
                ..
            } if focused => {
                if let Some(first) = self.buttons.first() {
                    cx.focus(first.clone());
                }
                return Some(Handled::Yes);
            }
            Input::Menu { repeat: true, .. } if focused && !self.volume_keys => {
                return Some(Handled::Yes);
            }
            Input::Menu {
                action: action @ (MenuAction::Previous | MenuAction::Next),
                repeat,
            } if focused => {
                mapped = Input::Menu {
                    action: if *action == MenuAction::Next {
                        MenuAction::Up
                    } else {
                        MenuAction::Down
                    },
                    repeat: *repeat,
                };
                &mapped
            }
            Input::Activate { name } if name == VOLUME => {
                if let Some(c) = self.volume.toggle_mute(root) {
                    self.volume_changed(c, root, cx);
                }
                return Some(Handled::Yes);
            }
            i => i,
        };
        if focused
            && let Input::Menu {
                action: MenuAction::Up | MenuAction::Down,
                repeat: false,
            } = input
        {
            self.volume_keys = true;
        }
        let pinned = self.volume.pinned();
        let reduced = self.env.reduced();
        let (handled, change) = self.volume.input(input, root, cx, reduced);
        if let Some(c) = change {
            self.volume_changed(c, root, cx);
        }
        // A press elsewhere that closed what a tap opened is only that:
        // its tap starts nothing.
        if pinned
            && !self.volume.pinned()
            && handled == Handled::No
            && matches!(
                input,
                Input::Pointer {
                    gesture: Gesture::Press,
                    ..
                }
            )
        {
            self.swallow_tap = true;
            return Some(Handled::Yes);
        }
        (handled == Handled::Yes).then_some(Handled::Yes)
    }

    /// The volume moved: kept once it settles (the play reads it
    /// as it starts); the muted line comes or goes with it.
    fn volume_changed(
        &mut self,
        c: crate::widgets::volume::VolumeChange,
        root: &mut Actor,
        cx: &mut Cx,
    ) {
        if !c.commit {
            return;
        }
        let mut s = crate::state::settings::Settings::load();
        if s.volume != c.gain {
            s.volume = c.gain;
            s.save();
        }
        if self.volume.muted() != self.built_muted.get() {
            self.rebuild(root, cx);
        }
        self.view_dirty = true;
    }

    /// A play option changed by `by` (Left, Right, ◀ ▶), or cycled (a tap
    /// on its row); clamped as Options' rows are.
    fn change_option(&self, id: &str, by: i32, wrap: bool, cx: &mut Cx) {
        let Some(o) = self
            .state
            .borrow()
            .options
            .iter()
            .find(|o| o.id == id)
            .cloned()
        else {
            return;
        };
        let to = o.stepped(by, wrap);
        if to != o.index {
            self.choose(
                PromptChoice::Option {
                    id: id.to_string(),
                    index: to,
                },
                cx,
            );
        }
    }

    /// The countdown's seconds left, while it runs.
    fn counting(&self) -> Option<(f32, f32)> {
        match self.countdown {
            Countdown::Running(left, of) => Some((left, of)),
            _ => None,
        }
    }

    /// Fill Start's background as the countdown advances. Reduced motion
    /// uses whole-second steps instead of a continuous wipe. In a room,
    /// while ready, Start's and Back's as their deliberate gesture is held
    /// (`room_mode::Undo`).
    fn update_countdown_fill(&self, root: &mut Actor) {
        let start = self
            .counting()
            .map(|(left, total)| {
                let left = if self.env.reduced() {
                    left.ceil().min(total)
                } else {
                    left
                };
                (1.0 - left / total).clamp(0.0, 1.0)
            })
            .or_else(|| self.room_fill(room_mode::Undo::Unready));
        fill_button(root, "Start", start);
        if self.room.is_some() {
            fill_button(root, "Back", self.room_fill(room_mode::Undo::Leave));
        }
    }
    /// Shown over song select, as its other screens are (it says what it
    /// does again once none is).
    pub fn over_select(mut self) -> PromptScreen {
        self.over = true;
        self
    }

    fn choose(&self, choice: PromptChoice, cx: &mut Cx) {
        // A room's Start is Ready (toggled).
        if choice == PromptChoice::Start && self.room_ready(None, cx) {
            return;
        }
        // Started or left: a chooser open over the prompt goes with it.
        if matches!(choice, PromptChoice::Start | PromptChoice::Back) {
            self.chooser_dismiss.set(true);
        }
        if matches!(
            choice,
            PromptChoice::Start | PromptChoice::Back | PromptChoice::Retry
        ) {
            cx.request(crate::UiRequest::ReceptorPreview(None));
        }
        (self.act)(choice, cx);
    }

    fn tree(&mut self, cx: &mut Cx) -> Actor {
        let vp = cx.viewport().screen;
        self.vp = [vp.width, vp.height];
        // A phone upright: 480 wide (as options, results and song select
        // are), zoomed to the width; else the screen as it is.
        (self.screen, self.zoom, _) = super::compact_fit(&self.env, vp);
        self.preview_size.set(None);
        self.volume_built.set(false);
        let state = self.state.borrow().clone();
        self.built = state.version;
        self.built_step = Some(std::mem::discriminant(&state.step));
        let env = self.env.clone();
        let screen = self.screen;
        // The play's own field color (`Play.Field`): a song without a
        // picture opens on it.
        let field = quad_at(
            "Ground",
            [screen[0] + 8.0, screen[1] + 8.0],
            env.color("Play.Field"),
            [screen[0] / 2.0, screen[1] / 2.0],
        );
        let mut children = vec![field];
        children.push(picture(&env, screen, &state, self.band(&state), cx));
        if matches!(state.step, PromptStep::Loading) {
            // The loading screen: the card fading out (while it does),
            // then the label alone.
            self.buttons = Vec::new();
            self.controls = Vec::new();
            let shown = self.loading.map_or(0.0, |l| l.shown);
            if let Some(card) = &self.card_shown
                && shown < LOADING_FADE
                && !self.env.reduced()
            {
                children.push(card.clone());
            }
            children.push(loading_label(&env, screen));
            // A room's stage begun: Back's hint over the label, shown by
            // a press (`room_mode::Undo::Leave`).
            if self.room_loading_armed() {
                let margin = env.metric("Margin", 32.0);
                let at = room_mode::HintAt::Right(screen[0] - margin);
                if let Some((hint, _)) = self.room_hint_row(screen[1] - margin - 26.0, at) {
                    children.extend(hint);
                }
            }
            env.state.borrow_mut().hints = Vec::new();
        } else if state.no_card && state.step == PromptStep::Ready {
            self.buttons = Vec::new();
            self.controls = Vec::new();
            env.state.borrow_mut().hints = Vec::new();
        } else {
            let (card, buttons, controls) = self.card(&state, cx);
            self.buttons = buttons;
            self.controls = controls;
            self.card_shown = Some(card.clone());
            children.push(card);
        }
        if !state.touch && state.step == PromptStep::Ready && !state.no_card {
            // A room's ready player: what Enter and Esc do, and how (the
            // deliberate gesture, `room_mode::Undo`).
            let (start, back, activate) = if self.room_armed() && !self.room_may_take_back() {
                // An online room's committed start: Enter does nothing.
                let starting = msg::room::prompt_starting();
                (starting.clone(), msg::room::prompt_footer_leave(), starting)
            } else if self.room_armed() {
                let unready = msg::room::prompt_footer_unready();
                (unready.clone(), msg::room::prompt_footer_leave(), unready)
            } else {
                (
                    self.room_start_label().unwrap_or_else(msg::prompt::start),
                    back_label(&state),
                    msg::prompt::hint_activate(),
                )
            };
            let hints: &[(&[&str], &str)] =
                &[(&["ENTER"], start.as_str()), (&["ESC"], back.as_str())];
            children.push(footer(
                &env,
                screen,
                hints,
                &[
                    (&[HintAction::Confirm, HintAction::Start], activate.as_str()),
                    (&[HintAction::Back], back.as_str()),
                ],
                "",
                &[],
                cx,
            ));
        } else if !matches!(state.step, PromptStep::Loading) {
            env.state.borrow_mut().hints = Vec::new();
        }
        let mut root = Actor::new(Kind::Frame(children));
        if !matches!(state.step, PromptStep::Loading) {
            // The card fades in as the screen comes in (taking keys at
            // once, as every screen does; held under the web's loader as
            // any screen's entrance), and goes at once: on Back, and
            // before the play's first frame.
            super::transitions(&mut root, &env, &[("Prompt", super::Edge::None)]);
            if let Some(card) = crate::hit::find_mut(&mut root, "Prompt") {
                look::command_of(card, "Off", "");
                look::command_of(card, "Cancel", "");
            }
        }
        if self.zoom != 1.0 {
            call(&mut root, "zoom", &[self.zoom]);
        }
        root
    }

    /// The card in the middle, its buttons (the first focused), and the
    /// play options' rows and their Save.
    fn card(&self, state: &PromptState, cx: &mut Cx) -> (Actor, Vec<String>, Vec<String>) {
        let env = &self.env;
        let [sw, sh] = self.screen;
        // A phone sideways: wider, so fewer lines and buttons lie on it.
        let mut w = if sh < 480.0 {
            (sw - 32.0).min(780.0)
        } else {
            env.metric("Prompt.Width", 560.0).min(sw - 32.0)
        };
        // A room's stage's Ready card (`ready-card-v1`, the feedback round
        // I): most of the screen with a margin on a desktop, the whole
        // safe area on a phone, its plate translucent over the song's
        // backdrop; the players in columns beside the rest where the
        // card is wide enough (the rest in the classic card's width), else
        // under the diagram filling the card's height.
        let roomy = self.room_card() && state.step == PromptStep::Ready;
        let footer_h = if state.touch { 0.0 } else { 40.0 };
        let (full_w, full_h) = if sw > 600.0 && sh >= 480.0 {
            let (share, least, most) = room_mode::CARD_MARGIN;
            let m = (share * sw).clamp(least, most);
            (sw - 2.0 * m, sh - footer_h - 2.0 * m.min(32.0))
        } else {
            let m = room_mode::CARD_PHONE_MARGIN;
            (sw - 2.0 * m, sh - footer_h - 2.0 * m)
        };
        let beside = room_mode::LIST_BESIDE + 24.0;
        let split = roomy && full_w - beside >= 480.0;
        if split {
            w = w.min(full_w - beside);
        } else if roomy {
            w = full_w;
        }
        let inner = w - 48.0;
        let mut c: Vec<Actor> = Vec::new();
        let mut y = 24.0;
        // The volume in the top right corner (of the classic
        // part, beside a room's players), and while the music is muted or
        // at zero its quiet line left of it: the first line (the title)
        // is cut shorter for them, nothing moves.
        let volume = Self::volume_shown(state);
        let muted = volume && self.volume.muted();
        let muted_text: String = msg::prompt::sound_muted().into();
        let muted_w = if muted {
            look::mono_width(&muted_text, SMALL).min(inner / 2.0) + 10.0
        } else {
            0.0
        };
        let corner = if volume { VOLUME_SIZE + 8.0 + muted_w } else { 0.0 };
        let corner_mid = 24.0 + TITLE * 0.6;
        let corner_bottom = corner_mid + VOLUME_SIZE / 2.0;
        // The room a line has: narrower beside the corner.
        let room_at = |y: f32| if y < corner_bottom { inner - corner } else { inner };
        let line = |c: &mut Vec<Actor>,
                    name: &str,
                    text: &str,
                    size: f32,
                    weight: u16,
                    color: &str,
                    y: &mut f32| {
            for (i, l) in wrap_lines(text, room_at(*y), size)
                .into_iter()
                .enumerate()
            {
                let mut t = env.text(&format!("{name}{i}"), &l, size, weight, color);
                look::ellipsized(&mut t, room_at(*y));
                *y += size * 0.65;
                c.push(left(t, 24.0, *y));
                *y += size * 0.65;
            }
        };
        let i = &state.info;
        // The song, on every step (once its name is known; asking for its
        // folder before it is read, the folder's name).
        let title = match &state.step {
            PromptStep::Access { folder, .. } if i.title.is_empty() => UiText::data(folder).into(),
            _ => i.title.clone(),
        };
        if !title.is_empty() {
            let mut title = env.text("SongTitle", &title, TITLE, 700, "Text");
            look::ellipsized(&mut title, room_at(y));
            y += TITLE * 0.6;
            c.push(left(title, 24.0, y));
            y += TITLE * 0.6 + 4.0;
        }
        // The sound check's result says it all.
        let result = state.sound_check && matches!(state.step, PromptStep::Card { .. });
        if state.sound_check {
            if !result {
                let what = super::sound_check::what(cx.hints().source());
                line(&mut c, "Artist", &what, BODY, 400, "Text", &mut y);
            }
        } else if !i.artist.is_empty() {
            line(&mut c, "Artist", &i.artist, BODY, 400, "Muted", &mut y);
        }
        if !i.chart.is_empty() {
            y += 6.0;
            // A room's stage under Adaptive: the chart this player starts
            // on (round OC), not the pick's.
            let own = self.room_own_chart(&i.chart);
            let (chart, difficulty) = match &own {
                Some((text, d)) => (text.as_str(), d.as_str()),
                None => (i.chart.as_str(), i.difficulty.as_str()),
            };
            let color = if difficulty.is_empty() {
                "Text".to_string()
            } else {
                format!("Difficulty.{difficulty}")
            };
            line(&mut c, "Chart", chart, BODY, 700, &color, &mut y);
        }
        if i.badge != Badge::None {
            line(
                &mut c,
                "Badge",
                &UiText::data(i.badge.text()),
                SMALL,
                700,
                "Accent",
                &mut y,
            );
        }
        // A watched stage has no options: its watching line shows instead.
        let watched = i.watched;
        if !i.mods.is_empty()
            && !result
            && (state.step != PromptStep::Ready || state.options.is_empty() || watched)
        {
            line(&mut c, "Mods", &i.mods, SMALL, 400, "Muted", &mut y);
        }
        // A room's status: what it waits for, or why the prompt goes.
        for (k, (text, color)) in self.room_lines().iter().enumerate() {
            line(
                &mut c,
                &format!("Room.Status{k}."),
                text,
                BODY,
                600,
                color,
                &mut y,
            );
        }
        // The play options (while Start is offered): this play's,
        // Options' own rows.
        let mut controls: Vec<String> = Vec::new();
        if state.step == PromptStep::Ready
            && !watched
            && let Some(binding) = &state.bindings
        {
            y += 12.0;
            let (actors, height, size, caps) =
                super::prompt_controls::draw(env, binding, inner, y, sh < 480.0, cx);
            c.extend(actors);
            y += height;
            if roomy && !split {
                // A narrow card (a phone upright): the players under it.
                let room_h = self.list_room.get().unwrap_or(0.0);
                let (list, list_h) = self.room_list([24.0, y + 6.0, inner, room_h]);
                self.list_used.set(list_h);
                c.extend(list);
                y += list_h + if list_h > 0.0 { 6.0 } else { 0.0 };
            }
            self.preview_size.set(Some(size));
            *self.caps.borrow_mut() = caps;
        } else if roomy && !split {
            // No diagram (the layout not known yet, or watched): the
            // players alone.
            y += 12.0;
            let room_h = self.list_room.get().unwrap_or(0.0);
            let (list, list_h) = self.room_list([24.0, y, inner, room_h]);
            self.list_used.set(list_h);
            c.extend(list);
            y += list_h;
        }
        if state.step == PromptStep::Ready && !watched && !state.options.is_empty() {
            y += 14.0;
            let head = look::tracked(
                env.text(
                    "OptionsHeading",
                    &msg::prompt::modifiers(),
                    11.0,
                    600,
                    "Faint",
                ),
                120,
            );
            c.push(left(head, 24.0, y + 9.0));
            let save_y = y + 9.0;
            if state.options_differ {
                let label = msg::prompt::save_as_default();
                let bw = look::mono_width(&label, 13.0) + 24.0;
                c.push(env.component(
                    "Button",
                    "Button",
                    &Spec::new([bw, 26.0], &*label),
                    "SaveOptions",
                    [w - 24.0 - bw / 2.0, save_y],
                ));
                controls.push("SaveOptions".into());
            } else if state.options_saved {
                c.push(right(
                    env.text(
                        "OptionsSaved",
                        &msg::prompt::saved_as_default(),
                        12.0,
                        400,
                        "Muted",
                    ),
                    w - 24.0,
                    save_y,
                ));
            }
            y += 22.0;
            // Two columns where the card is wide (read down the first,
            // then the second, as Up and Down go), else one.
            let cols = if inner >= 470.0 { 2 } else { 1 };
            let gap = 20.0;
            let colw = (inner - gap * (cols - 1) as f32) / cols as f32;
            let per = state.options.len().div_ceil(cols);
            let label_w = state
                .options
                .iter()
                .map(|o| look::mono_width(&o.label, 14.0))
                .fold(0.0, f32::max)
                .min(colw * 0.45);
            let vw = (colw - label_w - 52.0).clamp(60.0, 200.0);
            let top = y;
            for (k, o) in state.options.iter().enumerate() {
                let name = format!("Opt.{}", o.id);
                let (col, at) = (k / per, k % per);
                let x0 = 24.0 + col as f32 * (colw + gap);
                let vx = x0 + colw - vw - 44.0;
                let mid = OPTION_ROW / 2.0;
                let mut light = quad(
                    &format!("{name}.Light"),
                    [colw + 12.0, OPTION_ROW - 2.0],
                    [1.0, 1.0, 1.0, 0.004],
                );
                call(&mut light, "cornerradius", &[6.0]);
                call(&mut light, "xy", &[x0 + colw / 2.0, mid]);
                // A row that opens a chooser: its mark before ◀, four
                // small tiles, as Options' rows have it.
                let chooser = self.row_has_chooser(&o.id);
                let mark_w = if chooser { 22.0 } else { 0.0 };
                let mut label = env.text(&format!("{name}.Label"), &o.label, 14.0, 400, "Muted");
                call(&mut label, "maxwidth", &[(vx - x0 - 4.0 - mark_w).max(40.0)]);
                let mut value = env.text(&format!("{name}.Value"), o.value(), 14.0, 600, "Text");
                call(&mut value, "maxwidth", &[vw]);
                call(&mut value, "xy", &[vx + 22.0 + vw / 2.0, mid]);
                // An arrow and the box a press on it lands in (drawn all
                // but clear: a fully clear quad takes no press, and the
                // row under it would then cycle forward for ◀ too).
                let arrow = |part: &str, glyph: &str, x: f32| {
                    let mut hit = quad("", [26.0, OPTION_ROW], [1.0, 1.0, 1.0, 0.004]);
                    call(&mut hit, "xy", &[x, mid]);
                    let mut g = env.text("", glyph, 12.0, 400, "Accent");
                    call(&mut g, "xy", &[x, mid]);
                    frame(&format!("{name}.{part}"), vec![hit, g])
                };
                let mut parts = vec![
                    light,
                    left(label, x0, mid),
                    arrow("Down", "◀", vx + 9.0),
                    value,
                    arrow("Up", "▶", vx + 22.0 + vw + 13.0),
                ];
                if chooser {
                    parts.push(chooser_mark(env, &name, [vx - 10.0, mid]));
                }
                let mut row = frame(&name, parts);
                call(&mut row, "y", &[top + at as f32 * OPTION_ROW]);
                c.push(row);
                controls.push(name);
            }
            y = top + per as f32 * OPTION_ROW;
        }
        // Under Charts: Adaptive the player's own chart (round OC), one
        // row, changed until Ready.
        if state.step == PromptStep::Ready
            && let Some((row, name, height)) = self.room_chart_row(inner, y + 10.0)
        {
            c.push(row);
            controls.push(name);
            y += 10.0 + height;
        }
        // A room's stage with attacks: the player's attack policy, one
        // quiet row (Left and Right or a tap change it) and what it does.
        if state.step == PromptStep::Ready
            && let Some((row, name, height)) =
                self.room_targeting_row(inner, y + 10.0, state, cx)
        {
            c.push(row);
            controls.push(name);
            y += 10.0 + height;
        }
        // An open-ended match's Last song (round AC), for whoever may
        // mark it: one more row, above the buttons.
        if state.step == PromptStep::Ready
            && let Some((row, name, height)) = self.room_last_song_row(inner, y + 6.0)
        {
            c.push(row);
            controls.push(name);
            y += 6.0 + height;
        }
        y += 14.0;
        // The step.
        let mut buttons: Vec<(String, String, &str)> = Vec::new();
        let back = || ("Back".to_string(), back_label(state).into(), "Button");
        match &state.step {
            // Not a card: the loading screen (`tree`).
            PromptStep::Loading => {}
            PromptStep::Ready => {
                let start = self
                    .room_start_label()
                    .unwrap_or_else(msg::prompt::start)
                    .into();
                buttons.push(("Start".into(), start, "Prompt.Start"));
                if self.room.is_some() {
                    // A room's Back fills as it is held while ready.
                    buttons.push(("Back".into(), msg::common::back().into(), "Prompt.Back"));
                } else {
                    buttons.push(back());
                }
            }
            PromptStep::Access { folder, refused } => {
                let text = msg::prompt::access(UiText::data(folder));
                line(&mut c, "Status", &text, BODY, 400, "Secondary", &mut y);
                if let Some(r) = refused {
                    line(&mut c, "Refused", r, BODY, 600, "Danger", &mut y);
                }
                buttons.push((
                    "Allow".into(),
                    msg::prompt::allow_folder().into(),
                    "PlayButton",
                ));
                buttons.push(back());
            }
            PromptStep::Interrupted => {
                line(
                    &mut c,
                    "Status",
                    &msg::prompt::interrupted(),
                    BODY + 3.0,
                    700,
                    "Text",
                    &mut y,
                );
                line(
                    &mut c,
                    "Why",
                    &msg::prompt::interrupted_why(self.env.platform.l10n()),
                    BODY,
                    400,
                    "Muted",
                    &mut y,
                );
                buttons.push(("Retry".into(), msg::prompt::retry().into(), "PlayButton"));
                buttons.push(back());
            }
            PromptStep::Error(e) => {
                line(&mut c, "Status", e, BODY, 600, "Danger", &mut y);
                buttons.push(back());
            }
            PromptStep::Card {
                heading,
                lines,
                actions,
            } => {
                let size = BODY + 3.0;
                let wraps = wrap_lines(heading, room_at(y), size).len() > 1;
                line(&mut c, "Status", heading, size, 700, "Text", &mut y);
                // Its own lines stand further apart than the first under it
                // would from the last.
                if wraps && !lines.is_empty() {
                    y += 8.0;
                }
                for (k, (l, color)) in lines.iter().enumerate() {
                    line(&mut c, &format!("Line{k}."), l, BODY, 400, color, &mut y);
                }
                for (k, (id, label)) in actions.iter().enumerate() {
                    let kind = if k == 0 { "PlayButton" } else { "Button" };
                    buttons.push((format!("Action.{id}"), label.clone(), kind));
                }
            }
        }
        if state.step != PromptStep::Ready {
            for (k, n) in state.notes.iter().enumerate() {
                line(&mut c, &format!("Note{k}."), n, SMALL, 400, "Muted", &mut y);
            }
        }
        y += 18.0;
        // Taller on a phone upright (a thumb's).
        let bh = if self.zoom > 1.0 { 48.0 } else { 40.0 };
        // The buttons: in one row from the right when they fit, else one
        // a row (a new device's offers).
        let widths: Vec<f32> = buttons
            .iter()
            .map(|(_, l, kind)| {
                // The play button's label is larger (the theme's 18).
                let size = if matches!(*kind, "PlayButton" | "Prompt.Start") {
                    18.0
                } else {
                    15.0
                };
                // Its letter spacing too (the play button's is 0.08 em).
                let spacing = if *kind == "PlayButton" {
                    l.chars().count() as f32 * 0.08 * size
                } else {
                    0.0
                };
                (look::mono_width(l, size) + spacing + 36.0).max(104.0)
            })
            .collect();
        let one_row = widths.iter().sum::<f32>() + 10.0 * (buttons.len() as f32 - 1.0) <= inner;
        // The quiet suggestion to calibrate (`PromptInfo::timing`): its
        // line and link in the buttons' row where they fit beside the
        // buttons, else a row of their own above them, kept with or
        // without a line, so the card never moves for it.
        let timing = (state.step == PromptStep::Ready)
            .then_some(i.timing.as_deref())
            .flatten();
        let calibrate = msg::common::calibrate();
        let link_w = look::mono_width(&calibrate, 13.0) + 16.0;
        let timing_w = timing.map_or(0.0, |t| {
            if t.is_empty() {
                0.0
            } else {
                look::mono_width(t, SMALL) + 8.0 + link_w
            }
        });
        let free = inner - widths.iter().sum::<f32>() - 10.0 * (buttons.len() as f32 - 1.0);
        let inline = one_row && timing_w <= free - 16.0;
        // A short screen (a phone sideways) has no room for a row of its
        // own: the link alone beside the buttons says it.
        let link_only = !inline && sh < 480.0 && one_row && link_w <= free - 16.0;
        let place_timing = |c: &mut Vec<Actor>, controls: &mut Vec<String>, mid: f32| {
            let Some(hint) = timing.filter(|t| !t.is_empty()) else {
                return;
            };
            let tw = if link_only {
                0.0
            } else {
                look::mono_width(hint, SMALL).min(inner - link_w - 8.0)
            };
            if !link_only {
                let mut text = env.text("TimingHint", hint, SMALL, 400, "Muted");
                call(&mut text, "maxwidth", &[tw]);
                c.push(left(text, 24.0, mid));
            }
            let gap = if link_only { 0.0 } else { 8.0 };
            c.push(env.component(
                "Link",
                "Button",
                &Spec::new([link_w, 26.0], &*calibrate),
                "Calibrate",
                [24.0 + tw + gap + link_w / 2.0, mid],
            ));
            controls.push("Calibrate".into());
        };
        if timing.is_some() && !inline && !link_only {
            place_timing(&mut c, &mut controls, y + TIMING_ROW / 2.0);
            y += TIMING_ROW + 10.0;
        }
        if one_row {
            if inline || link_only {
                place_timing(&mut c, &mut controls, y + bh / 2.0);
            }
            // The first (focused) rightmost, as results put Retry.
            let mut x = w - 24.0;
            for ((name, label, kind), bw) in buttons.iter().zip(&widths) {
                c.push(pbutton(
                    env,
                    bh,
                    name,
                    label,
                    [x - bw / 2.0, y + bh / 2.0],
                    *bw,
                    kind,
                ));
                x -= bw + 10.0;
            }
            y += bh;
            if state.step == PromptStep::Ready
                && let Some((hint, hint_h)) =
                    self.room_hint_row(y + 4.0 + 9.0, room_mode::HintAt::Right(w - 24.0))
            {
                c.extend(hint);
                y += 4.0 + hint_h;
            }
        } else {
            // In rows: the short ones two a row (the first, focused, on
            // top), then the long ones one a row.
            let half = (inner - 10.0) / 2.0;
            let (short, long): (Vec<usize>, Vec<usize>) =
                (0..buttons.len()).partition(|&k| widths[k] <= half);
            let mut rows: Vec<Vec<usize>> = short.chunks(2).map(<[usize]>::to_vec).collect();
            rows.extend(long.into_iter().map(|k| vec![k]));
            for row in rows {
                if let [a, b] = row[..] {
                    for (j, x) in [(a, 24.0 + half / 2.0), (b, w - 24.0 - half / 2.0)] {
                        let (name, label, kind) = &buttons[j];
                        c.push(pbutton(env, bh, name, label, [x, y + bh / 2.0], half, kind));
                    }
                } else {
                    let (name, label, kind) = &buttons[row[0]];
                    let bw = if widths[row[0]] <= half { half } else { inner };
                    let x = if bw < inner {
                        24.0 + half / 2.0
                    } else {
                        w / 2.0
                    };
                    c.push(pbutton(env, bh, name, label, [x, y + bh / 2.0], bw, kind));
                }
                y += bh + 10.0;
            }
            y -= 10.0;
            if state.step == PromptStep::Ready
                && let Some((hint, hint_h)) =
                    self.room_hint_row(y + 4.0 + 9.0, room_mode::HintAt::Center(w / 2.0))
            {
                c.extend(hint);
                y += 4.0 + hint_h;
            }
        }
        let mut h = y + 24.0;
        // A room's card under its diagram: laid out again with its
        // players' part as tall as fills the card.
        if roomy && !split && self.list_room.get().is_none() && h < full_h - 1.0 {
            self.list_room.set(Some(self.list_used.get() + full_h - h));
            let again = self.card(state, cx);
            self.list_room.set(None);
            return again;
        }
        let mut card_w = w;
        if roomy {
            h = h.max(full_h);
            if split {
                card_w = full_w;
                // The players beside the rest, the card's height.
                let (list, _) = self.room_list([w, 24.0, full_w - w - 24.0, h - 48.0]);
                c.extend(list);
            }
        }
        // A room's card is translucent (the song shows through; its
        // look's `Dialog.Glass`, a plain card where the look has none).
        let plate = if roomy { "Dialog.Glass" } else { "Dialog" };
        let mut children = vec![env.component(
            plate,
            "Panel",
            &Spec::new([card_w, h], ""),
            "Card",
            [0.0, 0.0],
        )];
        children.extend(c);
        // The volume over the rest (its slider drops over the lines).
        if volume {
            let x = w - 24.0 - VOLUME_SIZE / 2.0;
            if muted {
                let mut t = env.text("MusicMuted", &muted_text, SMALL, 400, "Muted");
                look::ellipsized(&mut t, muted_w - 10.0);
                children.push(right(t, x - VOLUME_SIZE / 2.0 - 10.0, corner_mid));
            }
            children.push(
                self.volume
                    .build_at([x, corner_mid], &*env.look, cx),
            );
        }
        self.volume_built.set(volume);
        self.built_muted.set(muted);
        let mut card = frame("Prompt", children);
        self.update_countdown_fill(&mut card);
        // Too tall for the screen (a phone sideways, many devices):
        // smaller.
        let room = sh - 16.0 - if state.touch { 0.0 } else { 40.0 };
        let zoom = (room / h).min(1.0);
        call(&mut card, "zoom", &[zoom]);
        if let Some(size) = self.preview_size.get() {
            let ratio = zoom * self.zoom;
            self.preview_size
                .set(Some([size[0] * ratio, size[1] * ratio]));
        }
        let top = ((sh - if state.touch { 0.0 } else { 40.0 }) - h * zoom) / 2.0;
        call(&mut card, "xy", &[(sw - card_w * zoom) / 2.0, top.max(8.0)]);
        (
            card,
            buttons.into_iter().map(|(n, _, _)| n).collect(),
            controls,
        )
    }

    fn rebuild(&mut self, root: &mut Actor, cx: &mut Cx) {
        self.lit = None;
        self.keys_active = None;
        self.touch_built = cx.hints().source().is_touch();
        self.view_dirty = true;
        let focused = cx.focused().map(str::to_string);
        let before = std::mem::discriminant(&self.state.borrow().step);
        let step = self.built_step;
        // The card's entrance going on goes on (a rebuild never cuts it
        // short); the rest shows as it is.
        let left = crate::hit::find_mut(root, "Prompt").map_or(0.0, |c| c.tween_time_left());
        *root = self.tree(cx);
        root.finish_tweening();
        self.room_hint_shown(root, cx.time());
        if let Some(card) = crate::hit::find_mut(root, "Prompt") {
            super::relaid(card, left, cx);
        }
        // The loading screen's card fades out from where it is.
        if let Some(l) = self.loading
            && l.shown < LOADING_FADE
            && let Some(card) = crate::hit::find_mut(root, "Prompt")
        {
            let a = 1.0 - l.shown / LOADING_FADE;
            look::run(
                card,
                &format!(
                    "diffusealpha,{a};linear,{};diffusealpha,0",
                    LOADING_FADE - l.shown
                ),
            );
        }
        self.show_loading(root);
        // The same step (a resize, a line changed): the focus stays; a new
        // one focuses its own first button.
        let keep = focused.filter(|f| {
            step == Some(before)
                && (self.buttons.contains(f)
                    || self.controls.contains(f)
                    || (f == VOLUME && self.volume_built.get()))
        });
        if let Some(f) = keep.or_else(|| self.buttons.first().cloned()) {
            cx.focus(f);
        }
    }

    /// The loading screen's label, shown once [`LOADING_DELAY`] passed
    /// (fading in, but under reduced motion), its dots stepping.
    fn show_loading(&self, root: &mut Actor) {
        let Some(l) = self.loading else {
            return;
        };
        let reduced = self.env.reduced();
        let alpha = if l.shown < LOADING_DELAY {
            0.0
        } else if reduced {
            1.0
        } else {
            ((l.shown - LOADING_DELAY) / LOADING_FADE).min(1.0)
        };
        if let Some(f) = crate::hit::find_mut(root, "Loading") {
            call(f, "diffusealpha", &[alpha]);
        }
        let step = if reduced { DOT_STEP_REDUCED } else { DOT_STEP };
        let dots = (((l.shown - LOADING_DELAY).max(0.0) / step) as usize) % 4;
        for i in 0..3 {
            if let Some(d) = crate::hit::find_mut(root, &format!("LoadingDot{i}")) {
                call(d, "diffusealpha", &[if i < dots { 1.0 } else { 0.0 }]);
            }
        }
    }

    /// A card with nothing to decide goes on by itself
    /// ([`PromptState::card_ends`]).
    fn tick_card(&mut self, dt: f32, cx: &mut Cx) {
        let first = {
            let mut st = self.state.borrow_mut();
            let Some(left) = st.card_ends.as_mut() else {
                return;
            };
            *left -= dt;
            if *left > 0.0 {
                return;
            }
            st.card_ends = None;
            match &st.step {
                PromptStep::Card { actions, .. } => actions.first().map(|(id, _)| id.clone()),
                _ => None,
            }
        };
        if let Some(id) = first {
            self.choose(PromptChoice::Action(id), cx);
        }
    }

    /// The countdown: begun the first time Start is offered (when the
    /// shell asks for one), counted while it is, Start pressed at zero
    /// (outside any gesture: the shell knows what it may start then).
    fn tick_countdown(&mut self, dt: f32, root: &mut Actor, cx: &mut Cx) {
        let (ready, asked) = {
            let st = self.state.borrow();
            let at_once = st.no_card.then_some(0.0);
            (st.step == PromptStep::Ready, st.countdown.or(at_once))
        };
        if !ready {
            return;
        }
        match self.countdown {
            Countdown::Off => {
                if let Some(s) = asked {
                    self.countdown = Countdown::Running(s, s);
                    self.rebuild(root, cx);
                }
            }
            Countdown::Running(left, of) => {
                let left = left - dt;
                if left <= 0.0 {
                    self.countdown = Countdown::Done;
                    self.rebuild(root, cx);
                    // A room's countdown is to Ready, never away from it.
                    if !self.room_ready(Some(true), cx) {
                        self.choose(PromptChoice::Start, cx);
                    }
                    return;
                }
                self.countdown = Countdown::Running(left, of);
                self.update_countdown_fill(root);
            }
            Countdown::Cancelled | Countdown::Done => {}
        }
    }

    /// What tests read of the prompt (`__DDI_DEBUG.ui.theme.prompt`).
    fn active_lane(&self) -> Option<usize> {
        if self.env.reduced() || self.state.borrow().step != PromptStep::Ready {
            return None;
        }
        self.state
            .borrow()
            .bindings
            .as_ref()
            .and_then(|c| c.active(self.demo_time))
    }
    fn draw_controls(&mut self, root: &mut Actor, cx: &mut Cx) {
        let active = self.active_lane();
        let st = self.state.borrow();
        let picture = self
            .preview_size
            .get()
            .zip(st.bindings.clone())
            .filter(|_| st.step == PromptStep::Ready && !st.info.watched)
            // Covered by a chooser: not drawn (round CH5).
            .filter(|_| !self.covered())
            .map(|(size, controls)| super::prompt_controls::Picture {
                controls,
                size: size.map(|v| v * cx.viewport().scale),
                ready: self.preview_ready.clone(),
                time: self.demo_time,
                active,
            });
        if picture.is_some() && self.keys_active != Some(active) {
            self.keys_active = Some(active);
            for (i, cap) in self.caps.borrow().iter().enumerate() {
                if let Some(key) = crate::hit::find_mut(root, &format!("KeyMotion{i}")) {
                    let pressed = active == Some(i) && cap.is_some();
                    let controller = matches!(cap, Some(crate::keycaps::Keycap::Controller(_)));
                    call(
                        key,
                        "y",
                        &[if pressed && !controller {
                            2.271 * 26.0 / 32.0
                        } else {
                            0.0
                        }],
                    );
                    if controller && let Some(body) = crate::hit::find_mut(key, "Cap0") {
                        call(body, "setstate", &[if pressed { 1.0 } else { 0.0 }]);
                    }
                    if controller && let Some(ink) = crate::hit::find_mut(key, "Key0") {
                        call(ink, "y", &[if pressed { -1.2 } else { -2.0 }]);
                    }
                }
            }
        }
        if self.preview_told != picture {
            cx.request(crate::UiRequest::ReceptorPreview(picture.clone()));
            self.preview_told = picture;
        }
        // The picture fades in once it is there (its texture drawn by the
        // host): set each frame, since the card is built again as the
        // state changes.
        if self.preview_ready.get() && self.receptors_fade_at.is_none() {
            self.receptors_fade_at = Some(cx.time());
        }
        if let Some(at) = self.receptors_fade_at {
            let alpha = if self.env.reduced() {
                1.0
            } else {
                ((cx.time() - at) / RECEPTORS_FADE).clamp(0.0, 1.0) as f32
            };
            for row in 0..4 {
                if let Some(image) = crate::hit::find_mut(root, &format!("Receptors{row}")) {
                    call(image, "diffusealpha", &[alpha]);
                }
            }
        }
    }

    fn publish_view(&mut self, hints: &crate::controller_hints::Hints) {
        let loading = self.loading.is_some();
        let label = self.loading.is_some_and(|l| l.shown >= LOADING_DELAY);
        let countdown = self.counting().map(|(left, _)| left);
        let countdown_state = match self.countdown {
            Countdown::Off => "off",
            Countdown::Running(..) => "running",
            Countdown::Cancelled => "cancelled",
            Countdown::Done => "done",
        };
        let active_lane = self.active_lane();
        let volume = self
            .volume_built
            .get()
            .then(|| (self.volume.position() * 100.0).round() as u32);
        let music_muted = self.volume_built.get() && self.built_muted.get();
        // Only these change without a rebuild; the rest is kept as made.
        if !std::mem::take(&mut self.view_dirty)
            && let Some(view) = &mut self.env.state.borrow_mut().prompt
        {
            view.loading = loading;
            view.label = label;
            view.countdown = countdown;
            if view.countdown_state != countdown_state {
                view.countdown_state = countdown_state.into();
            }
            let state = self.state.borrow();
            if view.waiting != state.waiting {
                view.waiting.clone_from(&state.waiting);
            }
            view.active_lane = active_lane;
            view.volume = volume;
            view.music_muted = music_muted;
            return;
        }
        let view = PromptView {
            loading,
            label,
            countdown,
            countdown_state: countdown_state.into(),
            options: st_options(&self.state.borrow()),
            options_differ: self.state.borrow().options_differ,
            options_saved: self.state.borrow().options_saved,
            waiting: self.state.borrow().waiting.clone(),
            timing: self.state.borrow().info.timing.clone(),
            bindings: self
                .state
                .borrow()
                .bindings
                .as_ref()
                .map(|b| {
                    if hints.active() {
                        b.caps(hints)
                            .iter()
                            .map(|k| {
                                k.as_ref()
                                    .map(crate::keycaps::Keycap::label)
                                    .unwrap_or_default()
                            })
                            .collect()
                    } else {
                        b.keys
                            .iter()
                            .map(|k| k.clone().unwrap_or_default())
                            .collect()
                    }
                })
                .unwrap_or_default(),
            active_lane,
            volume,
            music_muted,
            watched: self.state.borrow().info.watched,
        };
        self.env.state.borrow_mut().prompt = Some(view);
    }

    fn publish(&self) {
        let mut st = self.env.state.borrow_mut();
        st.screen = "prompt".into();
        let info = self.state.borrow().info.clone();
        st.song = info.title.clone();
        st.chart = (!info.chart.is_empty()).then_some(info.chart);
        st.status = match &self.state.borrow().step {
            PromptStep::Loading => "loading…".into(),
            PromptStep::Ready => "ready".into(),
            PromptStep::Access { .. } => "access".into(),
            PromptStep::Interrupted => "interrupted".into(),
            PromptStep::Error(e) => format!("error: {e}"),
            PromptStep::Card { heading, .. } => format!("card: {heading}"),
        };
        st.backdrop = self
            .state
            .borrow()
            .picture
            .as_ref()
            .map(|p| p.source.clone());
        st.page_items = self.buttons.clone();
        drop(st);
        self.room_publish(self.buttons.clone());
    }
}

impl Drop for PromptScreen {
    /// Gone (closed by the shell, or the stack let go): song select says
    /// what it does again once nothing is over it.
    fn drop(&mut self) {
        let mut st = self.env.state.borrow_mut();
        st.prompt = None;
        if self.over && self.built != u64::MAX {
            st.over = st.over.saturating_sub(1);
        }
    }
}

/// The start prompt's card as a play's screen shows it before Start,
/// for a picture of it (round PX-G: Settings' Start countdown shows the
/// part round its buttons): built by the prompt's own code
/// ([`PromptScreen`]'s `card`) from `state` on a screen `screen` big,
/// placed as the prompt places it; with the rectangle Start covers there.
/// What is behind it: [`screen_backdrop`]; Start's fill: [`fill_start`].
pub fn screen_card(env: &Env, state: PromptState, screen: [f32; 2], cx: &mut Cx) -> (Actor, Option<[f32; 4]>) {
    // The prompt's view the session publishes is never this picture's.
    let kept = env.state.borrow_mut().prompt.take();
    let shared = Rc::new(RefCell::new(state));
    let mut prompt = PromptScreen::new(env.clone(), shared.clone(), Rc::new(|_, _| {}));
    prompt.screen = screen;
    let state = shared.borrow().clone();
    let (card, ..) = prompt.card(&state, cx);
    drop(prompt);
    env.state.borrow_mut().prompt = kept;
    let start = crate::hit::find(&card, "Start").and_then(|p| crate::hit::bounds_deep(&card, &crate::hit::IDENTITY, &p));
    (card, start)
}

/// The song's picture behind a [`screen_card`] of `state` on a screen
/// `screen` big, as the prompt shows it at rest (its entrance over).
pub fn screen_backdrop(env: &Env, state: &PromptState, screen: [f32; 2], cx: &mut Cx) -> Actor {
    let state = PromptState {
        reveal: 1.0,
        ..state.clone()
    };
    picture(env, screen, &state, true, cx)
}

/// Start's background in a [`screen_card`] filled to `fraction` from
/// the left as the countdown fills it, or not at all.
pub fn fill_start(picture: &mut Actor, fraction: Option<f32>) {
    fill_button(picture, "Start", fraction);
}

/// Button `button`'s background filled to `fraction` from the left
/// (`look::countdown_button`'s `CountdownFill`), or not at all.
fn fill_button(root: &mut Actor, button: &str, fraction: Option<f32>) {
    let Some(fill) = crate::hit::find_mut(root, button)
        .and_then(|b| crate::hit::find_mut(b, "CountdownFill"))
    else {
        return;
    };
    let Some(fraction) = fraction else {
        fill.visible = false;
        return;
    };
    let Some(ink) = fill.children().first() else {
        return;
    };
    let [w, h] = ink.size();
    fill.visible = true;
    fill.clip = Some([-w / 2.0, -h / 2.0, -w / 2.0 + w * fraction, h / 2.0]);
}

/// A button `h` high (the dialogs' are 40).
fn pbutton(
    env: &Env,
    h: f32,
    name: &str,
    label: &str,
    centre: [f32; 2],
    w: f32,
    kind: &str,
) -> Actor {
    env.component(kind, "Button", &Spec::new([w, h], label), name, centre)
}

/// A continuous blurred base, with a copy emerging into the content frame;
/// on the loading screen its last unblur too (a sharp copy under the
/// blurred ones, as the play's renderer draws it), so the play opens on
/// what is already there.
/// `band`: the field's filter band is drawn (not behind a room's Ready
/// card, through whose translucent plate it showed as a stripe: there
/// the song's picture alone until the play starts).
fn picture(env: &Env, [w, h]: [f32; 2], state: &PromptState, band: bool, cx: &mut Cx) -> Actor {
    use ddi_actor::background::{BASE_SIDE, CONTENT_SIDE, Reveal, frame_rect};
    let image = |name: &str, rect: [f32; 4], texture: u32, tint: f32, alpha: f32| {
        let [x, y, w, h] = rect;
        let mut s = named(Kind::Sprite(Sprite::quad([w, h])), name);
        if let Kind::Sprite(sp) = &mut s.kind {
            sp.texture = texture;
            sp.fit = ddi_actor::Fit::Cover;
        }
        call(&mut s, "xy", &[x + w / 2.0, y + h / 2.0]);
        call(&mut s, "diffuse", &[tint, tint, tint, alpha]);
        s
    };
    let clarity = state.clarity.clamp(0.0, 1.0);
    let mut children = Vec::new();
    if let Some(base) = &state.base {
        // A song without a picture plays on its ground alone: the loading
        // screen lets the song list's base go as the play would.
        let fade = if state.picture.is_none() {
            1.0 - clarity
        } else {
            1.0
        };
        if fade > 0.0 {
            let texture = cx.blurred_texture(base, BASE_SIDE);
            children.push(image(
                "Base",
                [0.0, 0.0, w, h],
                texture,
                1.0,
                env.metric("Backdrop.Alpha", ddi_actor::background::BASE_ALPHA) * fade,
            ));
        }
    }
    if let Some(p) = &state.picture {
        let progress = state.reveal.clamp(0.0, 1.0);
        let reveal = Reveal {
            position: progress,
            clarity,
        };
        let rect = reveal.rect(w, h, p.frame);
        let b = ddi_actor::background::BASE_ALPHA
            + (p.brightness.clamp(0.0, 1.0) - ddi_actor::background::BASE_ALPHA) * progress;
        // The three opacities compose to the copy's opacity over the base.
        let [sharp, strong_alpha, soft_alpha] = reveal.alphas();
        if sharp > 0.0 {
            // Decoded once for the frame's size, wherever the copy is.
            let [_, _, fw, fh] = frame_rect(w, h, p.frame);
            let texture = cx.texture(&p.source, fw.max(fh));
            children.push(image("Sharp", rect, texture, b, sharp));
        }
        let texture = cx.blurred_texture(&p.source, BASE_SIDE);
        children.push(image("ContentStrong", rect, texture, b, strong_alpha));
        let texture = cx.blurred_texture(&p.source, CONTENT_SIDE);
        children.push(image("Picture", rect, texture, b, soft_alpha));
        if let Some(([mid, width], dark)) = p.filter
            && dark > 0.0
            && band
        {
            children.push(quad_at(
                "Filter",
                [width * w, h],
                [0.0, 0.0, 0.0, dark.clamp(0.0, 1.0) * progress],
                [mid * w, h / 2.0],
            ));
        }
    }
    frame("Backdrop", children)
}

/// The loading screen's "Loading" and its dots, in the lower right corner
/// (`Prompt.Loading`), hidden until [`LOADING_DELAY`] has passed.
fn loading_label(env: &Env, [w, h]: [f32; 2]) -> Actor {
    let size = env.metric("Prompt.Loading.Size", 15.0);
    let margin = env.metric("Margin", 32.0);
    let label = msg::prompt::loading();
    let dot = look::mono_width(".", size);
    let x = w - margin - look::mono_width(&label, size) - 3.0 * dot;
    let y = h - margin;
    let mut children = vec![left(
        env.text("LoadingText", &label, size, 600, "Muted"),
        x,
        y,
    )];
    for i in 0..3 {
        children.push(left(
            env.text(&format!("LoadingDot{i}"), ".", size, 600, "Muted"),
            x + look::mono_width(&label, size) + dot * i as f32,
            y,
        ));
    }
    let mut f = frame("Loading", children);
    call(&mut f, "diffusealpha", &[0.0]);
    f
}

/// How long the diagram's picture fades in, s, once its texture is
/// there.
const RECEPTORS_FADE: f64 = 0.15;
/// The timing line's row, virtual pixels.
const TIMING_ROW: f32 = 26.0;

/// How long the loading screen waits before it says "Loading" (the
/// backdrop's unblur), seconds: a short wait looks like the entrance alone.
const LOADING_DELAY: f32 = ddi_actor::background::PLAY_SECONDS;
/// The label's fade in, and the card's fade out, seconds.
const LOADING_FADE: f32 = 0.15;
/// How often the dots step, seconds (reduced motion: slower).
const DOT_STEP: f32 = 0.4;
const DOT_STEP_REDUCED: f32 = 1.0;

impl Screen for PromptScreen {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "play-prompt"
    }

    /// A play's prompt, its loading and its countdown are gameplay (round
    /// PA2): the play's own load has the device.
    fn waiting(&self) -> Waiting {
        Waiting::Gameplay
    }

    fn unseen(&mut self, cx: &mut Cx) {
        self.room_unseen(cx);
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        if self.over {
            self.env.state.borrow_mut().over += 1;
        }
        let mut root = self.tree(cx);
        self.room_hint_shown(&mut root, cx.time());
        self.publish();
        root
    }

    /// The buttons (Start first, focused first), then the play options'
    /// rows top to bottom and their Save; Up from the buttons goes up
    /// through Save and the rows, Down back.
    fn focusables(&self) -> Vec<Focusable> {
        let rows: Vec<&String> = self
            .controls
            .iter()
            .filter(|n| n.starts_with("Opt."))
            .collect();
        let save = self.controls.iter().find(|n| *n == "SaveOptions");
        let link = self.controls.iter().find(|n| *n == "Calibrate");
        let above_buttons = link.or(save).or(rows.last().copied()).cloned();
        let mut out: Vec<Focusable> = self
            .buttons
            .iter()
            .map(|b| {
                let mut f = Focusable::new(b);
                f.up = above_buttons.clone();
                f
            })
            .collect();
        for (i, r) in rows.iter().enumerate() {
            let mut f = Focusable::new(*r);
            f.up = i.checked_sub(1).map(|j| rows[j].clone());
            f.down = rows
                .get(i + 1)
                .map(|r| (*r).clone())
                .or_else(|| save.cloned())
                .or_else(|| link.cloned())
                .or_else(|| self.buttons.first().cloned());
            out.push(f);
        }
        if let Some(s) = save {
            let mut f = Focusable::new(s);
            f.up = rows.last().map(|r| (*r).clone());
            f.down = link.cloned().or_else(|| self.buttons.first().cloned());
            out.push(f);
        }
        if let Some(l) = link {
            let mut f = Focusable::new(l);
            f.up = save.cloned().or_else(|| rows.last().map(|r| (*r).clone()));
            f.down = self.buttons.first().cloned();
            out.push(f);
        }
        // The volume above them all: Up from the topmost (never
        // the first focus), Down back to it.
        if self.volume_built.get() {
            let top = rows
                .first()
                .copied()
                .or(save)
                .or(link)
                .or(self.buttons.first())
                .cloned();
            for f in &mut out {
                let topmost = Some(&f.name) == top.as_ref();
                let a_button = top.as_ref().is_some_and(|t| self.buttons.contains(t))
                    && self.buttons.contains(&f.name);
                if topmost || a_button {
                    f.up = Some(VOLUME.into());
                }
            }
            let mut f = Focusable::new(VOLUME);
            f.down = top;
            out.push(f);
        }
        out
    }

    /// A rebuild pending (the shell changed the state): what is under the
    /// mouse changes with it.
    fn moving(&self) -> bool {
        self.state.borrow().version != self.built
    }

    /// Frames while something loads (the shell's lines change), so they
    /// are read.
    fn animating(&self) -> bool {
        // Changed by the shell since built (a picture, a line, a step):
        // a frame builds it, whatever the step.
        let st = self.state.borrow();
        matches!(st.step, PromptStep::Loading)
            || (st.bindings.is_some()
                && !self.env.reduced()
                && st.step == PromptStep::Ready
                && !self.covered())
            || st.done
            || st.card_ends.is_some()
            || self.counting().is_some()
            || self.room_gesture_animating()
            || (self.countdown == Countdown::Off && (st.countdown.is_some() || st.no_card))
            || st.version != self.built
            || (st.picture.is_some() && self.reveal_time < ddi_actor::background::PROMPT_SECONDS)
            || self.volume.animating()
    }

    fn wake_at(&self) -> Option<f64> {
        self.room_wake_at()
    }

    fn update(&mut self, dt: f32, root: &mut Actor, cx: &mut Cx) {
        // The shell started the play: gone.
        if self.state.borrow().done {
            cx.request(crate::UiRequest::ReceptorPreview(None));
            cx.close(false);
            return;
        }
        let reduced = self.env.reduced();
        let source = self
            .state
            .borrow()
            .picture
            .as_ref()
            .map(|p| p.source.clone());
        let new_source = source != self.picture_source;
        if new_source {
            self.picture_source = source;
            self.reveal_time = 0.0;
        }
        let loading = matches!(self.state.borrow().step, PromptStep::Loading);
        let moved = if loading {
            // The loading screen: the entrance the play would run at its
            // first frame, run here (`Reveal::continuing`), from where
            // the prompt's was; a picture that comes meanwhile enters
            // from the start.
            let before = self.state.borrow().entrance();
            let l = match self.loading {
                Some(mut l) => {
                    l.shown += dt;
                    l.entrance += dt;
                    if new_source {
                        l.entrance = 0.0;
                        l.from = 0.0;
                    }
                    l
                }
                None => Loading {
                    shown: 0.0,
                    entrance: 0.0,
                    from: if new_source { 0.0 } else { before.position },
                },
            };
            self.loading = Some(l);
            let now = ddi_actor::background::Reveal::continuing(
                ddi_actor::background::Reveal {
                    position: l.from,
                    clarity: 0.0,
                },
                l.entrance,
                reduced,
            );
            let mut st = self.state.borrow_mut();
            st.reveal = now.position;
            st.clarity = now.clarity;
            new_source || now != before
        } else {
            self.loading = None;
            self.state.borrow_mut().clarity = 0.0;
            if self.picture_source.is_some() {
                let duration = ddi_actor::background::PROMPT_SECONDS;
                let before = self.reveal_time;
                self.reveal_time = if reduced {
                    duration
                } else {
                    (self.reveal_time + dt).min(duration)
                };
                self.state.borrow_mut().reveal =
                    ddi_actor::background::ease(self.reveal_time / duration);
                new_source || self.reveal_time != before
            } else {
                false
            }
        };
        let config = self.state.borrow().bindings.clone();
        let same = match (&self.demo_config, &config) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if !same {
            self.demo_time = 0.0;
            self.preview_ready.set(false);
            self.receptors_fade_at = None;
            self.demo_config = config;
        }
        let covered = self.covered();
        if self.preview_ready.get()
            && !reduced
            && !loading
            && !covered
            && let Some(c) = &self.demo_config
        {
            self.demo_time = (self.demo_time + dt) % (c.duration() + 1.0);
        }
        // A chooser open as the play starts (or the prompt goes) closes.
        if loading {
            self.chooser_dismiss.set(true);
        }
        self.room_update(dt, root, cx);
        self.room_gesture_update(dt, root, cx);
        self.tick_countdown(dt, root, cx);
        self.tick_card(dt, cx);
        self.volume.update(cx.time(), root, reduced);
        // Built again only while it moves: any other change bumps the
        // version, which builds the whole tree below.
        if moved {
            let state = self.state.borrow();
            if let Some(backdrop) = crate::hit::find_mut(root, "Backdrop") {
                *backdrop = picture(&self.env, self.screen, &state, self.band(&state), cx);
            }
        }
        let vp = cx.viewport().screen;
        let resized = [vp.width, vp.height] != self.vp;
        // The loading screen's card goes once its fade's time is over
        // (built again then: a room's prompt changes nothing else there).
        let card_gone = loading
            && !self.env.reduced()
            && self
                .loading
                .is_some_and(|l| l.shown >= LOADING_FADE && l.shown - dt < LOADING_FADE);
        let touch = cx.hints().source().is_touch() != self.touch_built;
        if resized || card_gone || touch || self.state.borrow().version != self.built {
            self.rebuild(root, cx);
            self.publish();
        } else {
            self.show_loading(root);
        }
        if cx.is_current_screen() && self.env.state.borrow().screen != "prompt" {
            self.publish();
        }
        if self.lit.as_ref().map(Option::as_deref) != Some(cx.focused()) {
            let focused = cx.focused().map(str::to_string);
            self.light(root, focused.as_deref());
            self.lit = Some(focused);
        }
        if self.covered() {
            self.chooser_place.0.set(self.chooser_area());
        }
        self.draw_controls(root, cx);
        self.publish_view(cx.hints());
    }

    fn message(&mut self, m: &crate::Message, root: &mut Actor, cx: &mut Cx) {
        if m.name == crate::controller_hints::CHANGED {
            self.rebuild(root, cx);
            self.draw_controls(root, cx);
        }
        self.room_message(m, cx);
    }

    fn guards_leaving(&self) -> bool {
        self.room_guards()
    }

    /// A room's prompt hears Enter's, Esc's and a controller's releases:
    /// Ready taken back, or Back, by a hold (`room_mode::Undo`).
    fn menu_releases(&self) -> bool {
        self.room_holds()
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        let step = self.state.borrow().step.clone();
        // The loading screen: Back leaves; Start or a tap reach the shell
        // (a pad's start waiting for a gesture takes it); nothing else.
        if matches!(step, PromptStep::Loading) {
            // A room's stage begun: Back held or pressed twice.
            if let Some(handled) = self.room_loading_input(input, cx) {
                return handled;
            }
            match input {
                Input::Menu {
                    action: MenuAction::Back,
                    repeat: false,
                } => self.choose(PromptChoice::Back, cx),
                Input::Menu {
                    action: MenuAction::Start,
                    repeat: false,
                }
                | Input::Pointer {
                    gesture: Gesture::Tap,
                    ..
                } => self.choose(PromptChoice::Start, cx),
                _ => {}
            }
            return Handled::Yes;
        }
        // The volume: what it takes is never the countdown's nor
        // a tap that starts.
        if let Some(handled) = self.volume_input(input, root, cx) {
            return handled;
        }
        // A room's players' part: Page Up and Page Down scroll it a
        // column at a time (the wheel and its marks too).
        if let Input::Key(k) = input
            && k.down
            && self.room.is_some()
            && matches!(k.code.as_str(), "PageDown" | "PageUp")
        {
            let page = self.room_page();
            let by = if k.code == "PageDown" { page } else { -page };
            self.room_scroll(by, root, cx);
            return Handled::Yes;
        }
        // A room's ready player: Ready taken back, or Back, only held or
        // pressed twice (feedback round O, `room_mode::Undo`).
        if let Some(handled) = self.room_gesture_input(input, root, cx) {
            return handled;
        }
        // A play option's row that opens a chooser (round CH5): Enter or
        // a controller's confirm on it opens it (never Start), the
        // countdown stopped as by any other choice.
        if step == PromptStep::Ready
            && let Input::Menu {
                action: MenuAction::Start,
                repeat: false,
            } = input
            && let Some(id) = cx
                .focused()
                .and_then(|f| f.strip_prefix("Opt."))
                .map(str::to_string)
            && self.open_chooser(&id, root, cx)
        {
            return Handled::Yes;
        }
        // The countdown: skipped (the press goes on to start), or
        // cancelled (the press does what it does, a tap anywhere does not
        // start then).
        if self.counting().is_some() {
            match countdown_input(input) {
                CountdownInput::Skip => {
                    self.countdown = Countdown::Done;
                    self.publish_view(cx.hints());
                }
                CountdownInput::Cancel => {
                    self.countdown = Countdown::Cancelled;
                    self.rebuild(root, cx);
                    self.publish_view(cx.hints());
                    // On the background: its tap does not start.
                    if let Input::Pointer {
                        target,
                        gesture: Gesture::Press | Gesture::Tap | Gesture::LongPress,
                        ..
                    } = input
                        && !self.on_control(target.as_ref())
                    {
                        self.swallow_tap = true;
                    }
                }
                CountdownInput::Ignore => {}
            }
        }
        // The play options' rows: Left and Right change the focused one
        // (held, repeating), a tap on ◀ ▶ steps it, on the row cycles it.
        if step == PromptStep::Ready {
            let row = cx
                .focused()
                .and_then(|f| f.strip_prefix("Opt."))
                .map(str::to_string);
            if let (
                Input::Menu {
                    action: action @ (MenuAction::Left | MenuAction::Right),
                    repeat,
                },
                Some(id),
            ) = (input, &row)
            {
                let by = if *action == MenuAction::Left { -1 } else { 1 };
                if id == room_mode::CHART_ID {
                    self.room_chart_step(by, root, cx);
                    return Handled::Yes;
                }
                if id == room_mode::LAST_SONG_ID {
                    if !repeat {
                        self.room_last_song_toggle(root, cx);
                    }
                    return Handled::Yes;
                }
                if id == room_mode::TARGETING_ID {
                    // Three policies in a ring: a held key steps once.
                    if !repeat {
                        self.room_targeting_step(by, root, cx);
                    }
                    return Handled::Yes;
                }
                self.change_option(id, by, false, cx);
                return Handled::Yes;
            }
            if let Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } = input
                && let Some(name) = self
                    .controls
                    .iter()
                    .find(|n| n.starts_with("Opt.") && t.within(n))
                    .cloned()
            {
                let id = &name["Opt.".len()..];
                let (by, wrap) = if t.within(&format!("{name}.Down")) {
                    (-1, false)
                } else if t.within(&format!("{name}.Up")) {
                    (1, false)
                } else {
                    (1, true)
                };
                cx.focus(name.clone());
                // A tap on the label, the value or the mark of a row that
                // opens a chooser opens it; ◀ ▶ still step it.
                let id = id.to_string();
                if wrap && self.open_chooser(&id, root, cx) {
                    return Handled::Yes;
                }
                let id = id.as_str();
                if id == room_mode::CHART_ID {
                    self.room_chart_step(if wrap { 1 } else { by }, root, cx);
                    return Handled::Yes;
                }
                if id == room_mode::LAST_SONG_ID {
                    self.room_last_song_toggle(root, cx);
                    return Handled::Yes;
                }
                if id == room_mode::TARGETING_ID {
                    self.room_targeting_step(by, root, cx);
                    return Handled::Yes;
                }
                self.change_option(id, by, wrap, cx);
                return Handled::Yes;
            }
        }
        match input {
            Input::Menu { repeat: true, .. } => Handled::Yes,
            Input::Menu {
                action: MenuAction::Back,
                ..
            } => {
                self.choose(PromptChoice::Back, cx);
                Handled::Yes
            }
            // On the chart row (round OC): the next harder, never Ready.
            Input::Menu {
                action: MenuAction::Start,
                ..
            } if step == PromptStep::Ready && cx.focused() == Some(room_mode::CHART) => {
                self.room_chart_step(1, root, cx);
                Handled::Yes
            }
            // On the Last song row (round AC): it changes, never Ready.
            Input::Menu {
                action: MenuAction::Start,
                ..
            } if step == PromptStep::Ready && cx.focused() == Some(room_mode::LAST_SONG) => {
                self.room_last_song_toggle(root, cx);
                Handled::Yes
            }
            // Start starts, unless Back has the focus (then the menu's
            // default activates it).
            Input::Menu {
                action: MenuAction::Start,
                ..
            } if step == PromptStep::Ready
                && !matches!(cx.focused(), Some("Back" | "SaveOptions" | "Calibrate")) =>
            {
                self.choose(PromptChoice::Start, cx);
                Handled::Yes
            }
            Input::Activate { name } if name == room_mode::TARGETING => {
                self.room_targeting_step(1, root, cx);
                Handled::Yes
            }
            Input::Activate { name } if name == room_mode::CHART => {
                self.room_chart_step(1, root, cx);
                Handled::Yes
            }
            Input::Activate { name } if name == room_mode::LAST_SONG => {
                self.room_last_song_toggle(root, cx);
                Handled::Yes
            }
            Input::Activate { name } if name == "Room.Up" || name == "Room.Down" => {
                let page = self.room_page();
                let by = if name == "Room.Down" { page } else { -page };
                self.room_scroll(by, root, cx);
                Handled::Yes
            }
            Input::Wheel { delta, .. } if self.room.is_some() && delta[1] != 0.0 => {
                self.room_scroll(super::wheel_step(*delta), root, cx);
                Handled::Yes
            }
            Input::Activate { name } => {
                let choice = match name.as_str() {
                    "Start" => Some(PromptChoice::Start),
                    "Back" => Some(PromptChoice::Back),
                    "Allow" => Some(PromptChoice::Allow),
                    "Retry" => Some(PromptChoice::Retry),
                    "SaveOptions" => Some(PromptChoice::SaveOptions),
                    "Calibrate" => Some(PromptChoice::Calibrate),
                    n => n
                        .strip_prefix("Action.")
                        .map(|id| PromptChoice::Action(id.to_string())),
                };
                match choice {
                    Some(c) => {
                        self.choose(c, cx);
                        Handled::Yes
                    }
                    None => Handled::No,
                }
            }
            // A tap anywhere but a button starts (the web's prompt was one
            // big button), but the one that stopped the countdown.
            Input::Pointer {
                target,
                gesture: Gesture::Tap,
                ..
            } if step == PromptStep::Ready && !self.on_control(target.as_ref()) => {
                if !std::mem::take(&mut self.swallow_tap) {
                    self.choose(PromptChoice::Start, cx);
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{MenuEvent, UiEvent};
    use crate::testing::Harness;
    use crate::{PointerKind, TextMode};

    pub(super) type Seen = Rc<RefCell<Vec<(PromptChoice, bool)>>>;

    #[test]
    fn badges_say_a_replay_before_autoplay() {
        assert_eq!(Badge::new(false, false), Badge::None);
        assert_eq!(Badge::new(false, true), Badge::Auto);
        assert_eq!(Badge::new(true, false), Badge::Replay);
        assert_eq!(Badge::new(true, true), Badge::Replay);
        let texts: Vec<_> = [Badge::None, Badge::Auto, Badge::Replay]
            .iter()
            .map(|b| b.text())
            .collect();
        assert_eq!(texts, ["", "AUTOPLAY", "REPLAY"]);
    }

    /// The solo CPU's line says its strength, or the level of the
    /// opponents' scale it plays at (`--cpu-level`, `level=`), from 1.
    #[test]
    fn a_solo_cpu_says_its_strength_or_its_level() {
        let skills = ddi_engine::cpu::Skills::default();
        assert_eq!(
            cpu_description_at(2, None, 7, skills),
            "CPU · Tap-only · No fail · Strength 1× · Seed 7"
        );
        assert_eq!(
            cpu_description_at(2, Some(2), 7, skills),
            "CPU · No fail · Level 3 of 10 · Seed 7"
        );
        let mut info = PromptInfo::default();
        info.set_cpu_at(2, Some(9), 1, skills);
        assert_eq!(info.badge, Badge::Cpu);
        assert!(info.mods.contains("Level 10 of 10"), "{}", info.mods);
    }

    #[test]
    fn the_hand_leaves_the_mods_line_alone() {
        let settings = crate::state::settings::Settings {
            dancing_hand: true,
            ..Default::default()
        };
        for layout in ["dance-single", "pump-single"] {
            let info = PromptInfo::for_chart(
                "T".into(),
                "A".into(),
                Some(PromptChart {
                    layout: layout.into(),
                    difficulty: ddi_chart::Difficulty::Medium,
                    meter: 5,
                    rating: None,
                    style: layout.into(),
                }),
                &settings,
                Badge::None,
            );
            let options = settings.play_options(None);
            assert_eq!(info.mods, super::super::play::options_line(&options));
        }
        assert_eq!(settings.transform.at_once, ddi_engine::AtOnce::Any);
    }

    #[test]
    fn a_songs_card_names_its_chart_and_a_tests_its_hint() {
        let song = ddi_chart::formats::sm::parse_simfile(
            "#TITLE:T;#OFFSET:0;#BPMS:0=120;\n\
             #NOTES:\n dance-single:\n:\n Hard:\n 9:\n 0,0,0,0,0:\n1000\n0100\n0010\n0001\n;\n",
            "sm",
        )
        .unwrap();
        let style = song.layout_of(&song.charts[0]).unwrap().name.clone();
        assert!(!style.is_empty());
        let settings = crate::state::settings::Settings::default();
        let chart = PromptChart::of(&song, 0);
        assert_eq!(
            chart,
            Some(PromptChart {
                layout: "dance-single".into(),
                difficulty: ddi_chart::Difficulty::Hard,
                meter: 9,
                rating: None,
                style: style.clone(),
            })
        );
        let info = PromptInfo::for_chart("T".into(), "A".into(), chart, &settings, Badge::Auto);
        assert_eq!(info.chart, format!("Hard 9 · {style}"));
        assert_eq!(info.difficulty, "Hard");
        assert_eq!(info.mods, "×2.5");
        assert_eq!((info.badge, info.timing), (Badge::Auto, None));
        // A chart the song does not have: the card without its line.
        assert_eq!(PromptChart::of(&song, 3), None);
        let info = PromptInfo::for_chart("T".into(), "A".into(), None, &settings, Badge::None);
        assert_eq!((info.chart.as_str(), info.difficulty.as_str()), ("", ""));
        assert_eq!(info.mods, mods_line(&settings));
        let test = PromptInfo::for_test("Audio".into(), "Hint".into(), Badge::Replay);
        assert_eq!(
            (test.title.as_str(), test.artist.as_str()),
            ("Audio", "Hint")
        );
        assert_eq!((test.chart.as_str(), test.mods.as_str()), ("", ""));
        assert_eq!(test.badge, Badge::Replay);
    }

    #[test]
    fn cpu_card_keeps_full_seed_and_suppresses_calibration() {
        let mut info = PromptInfo {
            timing: Some("calibrate".into()),
            ..Default::default()
        };
        info.set_cpu(2, u64::MAX);
        assert_eq!(info.badge, Badge::Cpu);
        assert_eq!(info.timing, None);
        assert!(info.mods.contains("18446744073709551615"));
        assert!(info.mods.contains("CPU"));
        let neutral = info.mods.clone();
        info.set_cpu_with_skills(2, u64::MAX, ddi_engine::cpu::Skills::default());
        assert_eq!(info.mods, neutral);
        let skills = ddi_engine::cpu::Skills::parse("jacks").unwrap();
        info.set_cpu_with_skills(2, u64::MAX, skills);
        assert!(info.mods.contains(&skills.vector()));
    }

    thread_local! {
        pub(super) static LAST_ENV: RefCell<Option<Env>> = const { RefCell::new(None) };
    }

    fn prompt(state: &SharedPrompt) -> (Harness, Seen) {
        prompt_with(state, false)
    }

    fn prompt_with(state: &SharedPrompt, reduced: bool) -> (Harness, Seen) {
        prompt_on(state, reduced, Default::default())
    }

    fn prompt_on(
        state: &SharedPrompt,
        reduced: bool,
        platform: super::super::data::Platform,
    ) -> (Harness, Seen) {
        let mut env = Env::new(Rc::new(look::Plain), Rc::new(|s: &str| s.to_string()));
        env.platform = platform;
        env.reduced_motion.set(reduced);
        LAST_ENV.with(|e| *e.borrow_mut() = Some(env.clone()));
        let seen: Seen = Rc::default();
        let act: PromptFn = {
            let seen = seen.clone();
            Rc::new(move |c, cx: &mut Cx| seen.borrow_mut().push((c, cx.in_gesture())))
        };
        let info = PromptInfo {
            title: "Some Things Must".into(),
            artist: "Sevish".into(),
            chart: chart_line(ddi_chart::Difficulty::Hard, 13, "Single"),
            difficulty: "Hard".into(),
            mods: "×3 · reverse".into(),
            badge: Badge::None,
            timing: None,
            watched: false,
        };
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        state.borrow_mut().set_info(info);
        h.push(PromptScreen::new(env, state.clone(), act));
        h.run(0.3);
        (h, seen)
    }

    fn controls_state() -> SharedPrompt {
        let state = SharedPrompt::default();
        let settings = crate::state::settings::Settings::default();
        let layout = ddi_chart::Layout::builtin("danoni-7").unwrap();
        state
            .borrow_mut()
            .set_bindings(Some(&layout), &settings, None);
        super::super::prompt_options::PlayOptions::new(
            settings,
            &layout.id,
            super::super::data::Platform::Web,
        )
        .show(&mut state.borrow_mut());
        state
    }

    fn latest_picture(h: &Harness) -> &super::super::prompt_controls::Picture {
        h.requests
            .iter()
            .rev()
            .find_map(|r| match r {
                crate::UiRequest::ReceptorPreview(Some(p)) => Some(p),
                _ => None,
            })
            .unwrap()
    }

    /// A watched stage's prompt (a member's Watch, CPU practice's stage
    /// the player is not in, the audience's): no controls diagram, key
    /// bindings or this play's options, which mean nothing to someone
    /// watching; the song's card, the watching line with the rules and
    /// the buttons stay, and no field preview is asked for.
    #[test]
    fn a_watched_stages_prompt_has_no_key_diagram_nor_play_options() {
        let state = controls_state();
        let (mut h, _) = prompt(&state);
        assert!(h.ui.actor("BindingKey0").is_some() && h.ui.actor("Opt.speed").is_some());
        assert!(view().volume.is_some() && !view().watched, "{:?}", view());
        let mut info = state.borrow().info.clone();
        info.set_watched_stage(StageLine {
            number: 1,
            stages: 4,
            cpus: 3,
            others: 0,
            rules: &crate::state::room::StageRules::default(),
            attacks: Some(true),
            adaptive_offered: true,
        });
        state.borrow_mut().set_info(info);
        h.requests.clear();
        h.run(0.5);
        assert!(h.ui.actor("BindingKey0").is_none(), "no key diagram");
        assert!(h.ui.actor("KeyMotion0").is_none());
        assert!(h.ui.actor("Opt.speed").is_none() && h.ui.actor("OptionsHeading").is_none());
        // The volume stays, as on every card but a calibration's (a muted
        // watcher can unmute).
        assert!(h.ui.actor("Volume").is_some(), "the volume");
        assert!(view().volume.is_some() && view().watched, "{:?}", view());
        let texts = h.texts().join("\n");
        assert!(texts.contains("Some Things Must"), "{texts}");
        assert!(texts.contains("watching 3 players"), "{texts}");
        assert!(texts.contains("Rules: DDI"), "{texts}");
        assert!(h.ui.actor("Start").is_some() && h.ui.actor("Back").is_some());
        assert!(
            !h.requests
                .iter()
                .any(|r| matches!(r, crate::UiRequest::ReceptorPreview(Some(_)))),
            "no field preview asked for"
        );
    }

    #[test]
    fn controls_wait_for_the_skin_and_animate_keys_with_receptors() {
        let state = controls_state();
        let (mut h, seen) = prompt(&state);
        assert_eq!(view().bindings.len(), 7);
        assert!(h.ui.actor("BindingKey6").is_some());
        h.run(1.0);
        assert_eq!(latest_picture(&h).time, 0.0);
        latest_picture(&h).ready.set(true);
        h.run(0.25);
        assert_eq!(latest_picture(&h).active, Some(0));
        assert!(h.actor("KeyMotion0").current().pos[1] > 0.0);
        h.run(1.5);
        assert_eq!(latest_picture(&h).active, None);
        assert!(seen.borrow().is_empty());
        assert!(h.ui.actor("Opt.speed").is_some());
        assert!(h.ui.actor("BindingKey0").is_some());
        assert!(h.ui.actor("Tab.Controls").is_none());
        for name in ["BindingCaption", "Status0", "Note0.0", "Quit0"] {
            assert!(
                h.ui.actor(name).is_none(),
                "unexpected explanatory line {name}"
            );
        }
        let key = h.ui.bounds("BindingKey0").unwrap();
        let row = h.ui.bounds("Opt.speed").unwrap();
        assert!(row[1] > key[3], "modifiers belong below the bindings");
        // With no replay button, the sequence loops after its quiet pause.
        let until_next =
            latest_picture(&h).controls.duration() + 1.0 - latest_picture(&h).time + 0.25;
        h.run(until_next);
        assert_eq!(latest_picture(&h).active, Some(0));
        assert!(h.ui.actor("ReplayControls").is_none());
        h.tap(PointerKind::Mouse, "Start");
        assert_eq!(*seen.borrow(), [(PromptChoice::Start, true)]);
        assert!(matches!(
            h.requests.last(),
            Some(crate::UiRequest::ReceptorPreview(None))
        ));
    }

    #[test]
    fn auto_start_cuts_the_demo_even_if_the_skin_is_not_ready() {
        let state = controls_state();
        state.borrow_mut().set_countdown(Some(0.5));
        let (mut h, seen) = prompt(&state);
        h.run(0.3);
        assert_eq!(starts(&seen), [false]);
    }

    #[test]
    fn reduced_motion_shows_bindings_without_synthetic_presses() {
        let state = controls_state();
        let (mut h, seen) = prompt_with(&state, true);
        latest_picture(&h).ready.set(true);
        h.run(2.0);
        assert_eq!(latest_picture(&h).time, 0.0);
        assert_eq!(latest_picture(&h).active, None);
        assert!(seen.borrow().is_empty());
    }

    /// Round LO, item 3: the page's first touch rebuilds the prompt between
    /// the finger's down and its lift (the input source turns to touch, the
    /// page's `set_touch` changes the card: no footer), and that tap still
    /// starts, inside its gesture. (The "first tap does nothing" seen on a
    /// play page loaded by its address was the tap landing on the page's
    /// loader, which still covers the prompt for a moment after it says
    /// ready: `site/boot.js`'s shell, click-through once it fades.)
    #[test]
    fn the_first_touch_starts_though_it_rebuilds_the_prompt() {
        let state = SharedPrompt::default();
        let (mut h, seen) = prompt(&state);
        let before = h.texts();
        h.pointer(1, PointerKind::Touch, crate::PointerPhase::Down, [100.0, 100.0]);
        state.borrow_mut().set_touch(true);
        h.run(0.05);
        assert_ne!(h.texts(), before, "rebuilt as a touch screen's: no footer");
        h.now += 80.0;
        h.pointer(1, PointerKind::Touch, crate::PointerPhase::Up, [100.0, 100.0]);
        assert_eq!(seen.borrow().first(), Some(&(PromptChoice::Start, true)));
    }

    #[test]
    fn start_and_back_reach_the_shell_inside_the_gesture() {
        let state = SharedPrompt::default();
        let (mut h, seen) = prompt(&state);
        assert!(h.texts().iter().any(|t| t == "Hard 13 · Single"));
        h.key("Enter", "Enter");
        // A pad's Start the browser does not count as a gesture.
        h.send(UiEvent::Menu(MenuEvent {
            action: MenuAction::Start,
            down: true,
            source: 0,
            gesture: false,
            time: h.now,
        }));
        // A tap anywhere but a button starts; the Back button goes back.
        h.tap_at(PointerKind::Touch, [100.0, 100.0]);
        h.tap(PointerKind::Mouse, "Back");
        h.key("Escape", "Escape");
        let got = seen.borrow().clone();
        assert_eq!(
            got[..4],
            [
                (PromptChoice::Start, true),
                (PromptChoice::Start, false),
                (PromptChoice::Start, true),
                (PromptChoice::Back, true),
            ]
        );
        // Escape too (going back needs no gesture).
        assert_eq!(got[4].0, PromptChoice::Back);
    }

    #[test]
    fn the_shells_steps_show_as_they_change() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_step(PromptStep::Loading);
        let (mut h, seen) = prompt(&state);
        // The loading screen: no card, no buttons.
        assert!(h.ui.actor("Start").is_none());
        assert!(h.ui.actor("Card").is_none());
        // A press while it loads still reaches the shell (a pad's start
        // waiting for a gesture takes it).
        h.key("Enter", "Enter");
        assert_eq!(seen.borrow().last(), Some(&(PromptChoice::Start, true)));
        state.borrow_mut().set_step(PromptStep::Access {
            folder: "Pack".into(),
            refused: Some("Reading the folder was not allowed.".into()),
        });
        h.run(0.1);
        assert!(h.texts().iter().any(|t| t.contains("“Pack”")));
        h.key("Enter", "Enter");
        assert_eq!(seen.borrow().last(), Some(&(PromptChoice::Allow, true)));
        state.borrow_mut().set_step(PromptStep::Interrupted);
        h.run(0.1);
        h.key("Enter", "Enter");
        assert_eq!(seen.borrow().last(), Some(&(PromptChoice::Retry, true)));
        state
            .borrow_mut()
            .set_notes(vec!["loading the video decoder… 40 %".into()]);
        state.borrow_mut().set_step(PromptStep::Ready);
        h.run(0.1);
        assert!(!h.texts().iter().any(|t| t.contains("40 %")));
    }

    #[test]
    fn keys_work_from_the_first_frame() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_step(PromptStep::Ready);
        let env = Env::new(Rc::new(look::Plain), Rc::new(|s: &str| s.to_string()));
        let seen: Seen = Rc::default();
        let act: PromptFn = {
            let seen = seen.clone();
            Rc::new(move |c, cx: &mut Cx| seen.borrow_mut().push((c, cx.in_gesture())))
        };
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(PromptScreen::new(env, state, act));
        // Coming in, it takes keys: Escape at once goes back.
        assert_eq!(h.ui.layers()[0].phase, "in");
        h.key("Escape", "Escape");
        assert_eq!(
            seen.borrow().last().map(|s| &s.0),
            Some(&PromptChoice::Back)
        );
    }

    /// Under the web's loader the card's entrance waits unseen, taking
    /// keys; revealed, it fades in, and a rebuild meanwhile keeps the fade.
    #[test]
    fn the_cards_entrance_waits_for_the_loader_and_survives_a_rebuild() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_step(PromptStep::Ready);
        let env = Env::new(Rc::new(look::Plain), Rc::new(|s: &str| s.to_string()));
        let seen: Seen = Rc::default();
        let act: PromptFn = {
            let seen = seen.clone();
            Rc::new(move |c, cx: &mut Cx| seen.borrow_mut().push((c, cx.in_gesture())))
        };
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.ui.hold_entrances(true);
        h.push(PromptScreen::new(env, state.clone(), act));
        let alpha = |h: &Harness| h.ui.actor("Prompt").expect("card").current().diffuse[0][3];
        h.run(0.5);
        assert_eq!(alpha(&h), 0.0, "unseen under the loader");
        h.ui.reveal();
        h.run(0.1);
        let mid = alpha(&h);
        assert!(mid > 0.0 && mid < 1.0, "fading in: {mid}");
        // A rebuild (a new line) mid-fade: still fading, from where it was.
        state.borrow_mut().set_step(PromptStep::Ready);
        state.borrow_mut().version += 1;
        h.run(0.02);
        let after = alpha(&h);
        assert!(
            after >= mid && after < 1.0,
            "kept fading: {mid} then {after}"
        );
        h.run(0.3);
        assert_eq!(alpha(&h), 1.0);
        // It took keys all along.
        h.key("Escape", "Escape");
        assert_eq!(
            seen.borrow().last().map(|s| &s.0),
            Some(&PromptChoice::Back)
        );
    }

    #[test]
    fn enter_starts_unless_back_has_the_focus() {
        let state = SharedPrompt::default();
        let (mut h, seen) = prompt(&state);
        assert_eq!(h.ui.focused(), Some("Start"));
        h.key("Enter", "Enter");
        assert_eq!(
            seen.borrow().last().map(|s| &s.0),
            Some(&PromptChoice::Start)
        );
        h.key("ArrowLeft", "ArrowLeft");
        assert_eq!(h.ui.focused(), Some("Back"));
        h.key("Enter", "Enter");
        assert_eq!(
            seen.borrow().last().map(|s| &s.0),
            Some(&PromptChoice::Back)
        );
    }

    fn picture() -> PromptPicture {
        PromptPicture {
            source: "play:picture".into(),
            aspect: 4.0 / 3.0,
            frame: Some(4.0 / 3.0),
            brightness: 0.75,
            filter: Some(([0.5, 0.3], 0.4)),
        }
    }

    #[test]
    fn the_loading_screen_runs_the_plays_entrance_and_says_loading_late() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_picture(Some(picture()));
        let (mut h, seen) = prompt(&state);
        h.run(0.5);
        assert_eq!(state.borrow().reveal, 1.0);
        assert_eq!(state.borrow().clarity, 0.0);
        // Start pressed before all was ready: the shell's loading step.
        state.borrow_mut().set_step(PromptStep::Loading);
        h.run(0.1);
        assert!(view().loading && !view().label);
        let c = state.borrow().clarity;
        assert!(c > 0.0 && c < 1.0, "{c}");
        // The sharp copy under the blurred ones, as the play draws them.
        assert!(h.ui.actor("Sharp").is_some());
        // Its buttons go with the card fading out.
        LAST_ENV.with(|e| {
            assert!(
                e.borrow()
                    .as_ref()
                    .unwrap()
                    .state
                    .borrow()
                    .page_items
                    .is_empty()
            )
        });
        // Settled: the play's first frame continues from nothing left.
        h.run(0.35);
        assert_eq!(
            state.borrow().entrance(),
            ddi_actor::background::Reveal::default()
        );
        assert!(view().label);
        assert!(h.texts().iter().any(|t| t == "Loading"));
        // Only Back and Start (for the shell) do anything.
        h.key("KeyA", "a");
        h.key("ArrowDown", "ArrowDown");
        assert!(seen.borrow().is_empty() || seen.borrow().last().unwrap().0 == PromptChoice::Start);
        h.key("Escape", "Escape");
        assert_eq!(
            seen.borrow().last().map(|s| &s.0),
            Some(&PromptChoice::Back)
        );
        // The shell started the play: the screen goes.
        state.borrow_mut().finish();
        h.run(0.05);
        assert!(h.ui.layers().is_empty());
    }

    /// What the last prompt made published.
    pub(super) fn view() -> PromptView {
        LAST_ENV.with(|e| {
            e.borrow()
                .as_ref()
                .and_then(|e: &Env| e.state.borrow().prompt.clone())
                .unwrap_or_default()
        })
    }

    #[test]
    fn a_song_without_a_picture_loses_the_lists_base_on_the_loading_screen() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_base(Some("cached:menu".into()));
        let (mut h, _) = prompt(&state);
        assert!(h.ui.actor("Base").is_some());
        state.borrow_mut().set_step(PromptStep::Loading);
        h.run(0.5);
        // The play's own ground alone, as the play draws it.
        assert!(h.ui.actor("Base").is_none());
        assert!(h.ui.actor("Ground").is_some());
    }

    #[test]
    fn under_reduced_motion_the_loading_screen_settles_at_once() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_picture(Some(picture()));
        let (mut h, _) = prompt_with(&state, true);
        state.borrow_mut().set_step(PromptStep::Loading);
        h.run(0.02);
        assert_eq!(
            state.borrow().entrance(),
            ddi_actor::background::Reveal::default()
        );
        // The label after its delay, its dots a second each.
        h.run(0.4);
        assert!(view().label);
    }

    #[test]
    fn the_timing_line_keeps_its_row_and_links_to_calibration() {
        use crate::state::history::timing::Verdict;
        // The wording, by verdict and whether the devices are calibrated.
        let late = Verdict::Shift {
            ms: 21.4,
            plays: 3,
            hits: 360,
        };
        assert_eq!(timing_hint(&late, true), "Hits run 21 ms late");
        let early = Verdict::Shift {
            ms: -16.0,
            plays: 3,
            hits: 360,
        };
        assert!(timing_hint(&early, false).contains("16 ms early"));
        let none = Verdict::Inconclusive { plays: 0, hits: 0 };
        assert_eq!(timing_hint(&none, false), "Timing not calibrated");
        assert_eq!(timing_hint(&none, true), "");
        let fine = Verdict::Fine {
            plays: 5,
            hits: 500,
        };
        assert_eq!(timing_hint(&fine, false), "");
        // In the language spoken, the milliseconds as its numbers are.
        ddi_l10n::set_language("ja");
        assert_eq!(timing_hint(&late, true), "入力が21 ms遅め");
        assert_eq!(timing_hint(&none, false), "タイミング未調整");
        ddi_l10n::set_language("en");
        // On the card: a row with the line and its link, or without, the
        // card the same height either way; no row for a replay.
        let state = controls_state();
        let (mut h, seen) = prompt(&state);
        let height =
            |h: &Harness| h.ui.bounds("Card").unwrap()[3] - h.ui.bounds("Card").unwrap()[1];
        let without = height(&h);
        let mut info = state.borrow().info.clone();
        info.timing = Some(String::new());
        state.borrow_mut().set_info(info.clone());
        h.run(0.1);
        assert!(h.ui.actor("Calibrate").is_none());
        // Beside the buttons on a wide card: no height of its own.
        assert_eq!(height(&h), without);
        info.timing = Some("Timing not calibrated".into());
        state.borrow_mut().set_info(info);
        h.run(0.1);
        assert_eq!(height(&h), without);
        assert!(h.texts().iter().any(|t| t.contains("not calibrated")));
        let link = h.ui.bounds("Calibrate").unwrap();
        let start = h.ui.bounds("Start").unwrap();
        assert!(
            link[2] < start[0] && (link[1] - start[1]).abs() < 12.0,
            "{link:?} {start:?}"
        );
        // Reached from Start with Up, pressed, it asks for calibration.
        h.run(0.3);
        assert_eq!(h.ui.focused(), Some("Start"));
        h.key("ArrowUp", "ArrowUp");
        assert_eq!(h.ui.focused(), Some("Calibrate"));
        h.key("Enter", "Enter");
        assert_eq!(seen.borrow().last(), Some(&(PromptChoice::Calibrate, true)));
        h.key("ArrowDown", "ArrowDown");
        assert_eq!(h.ui.focused(), Some("Start"));
    }

    #[test]
    fn a_card_offers_its_actions_the_first_focused() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_step(PromptStep::Card {
            heading: "+12.4 ms".into(),
            lines: vec![("Converged.".into(), "Text".into())],
            actions: vec![
                ("save".into(), "Save".into()),
                ("again".into(), "Again".into()),
            ],
        });
        let (mut h, seen) = prompt(&state);
        assert!(h.texts().iter().any(|t| t == "Converged."));
        h.key("Enter", "Enter");
        h.tap(PointerKind::Mouse, "Action.again");
        assert_eq!(
            *seen.borrow(),
            [
                (PromptChoice::Action("save".into()), true),
                (PromptChoice::Action("again".into()), true)
            ]
        );
    }

    /// A card's lines stand clear of a heading that wraps, further than its
    /// own lines are apart; under one of a line, where they always were.
    #[test]
    fn a_cards_lines_stand_clear_of_a_wrapped_heading() {
        let gaps = |heading: &str| {
            let state = SharedPrompt::default();
            state.borrow_mut().set_step(PromptStep::Card {
                heading: heading.into(),
                lines: vec![("Measured.".into(), "Muted".into())],
                actions: vec![("on".into(), "Go on".into())],
            });
            let (h, _) = prompt(&state);
            let mid = |name: &str| h.ui.bounds(name).map(|b| (b[1] + b[3]) / 2.0);
            let heads: Vec<f32> = (0..).map_while(|i| mid(&format!("Status{i}"))).collect();
            let line = mid("Line0.0").expect("the line");
            let last = heads[heads.len() - 1];
            (heads.len(), last - heads[0], line - last)
        };
        let (lines, _, below) = gaps("Your sound is fine.");
        assert_eq!(lines, 1);
        let always = (BODY + 3.0 + BODY) * 0.65;
        assert!((below - always).abs() < 1.0, "{below} for {always}");
        let long =
            "Done. Your sound arrives sooner than expected here, and the game allows for it.";
        let (lines, apart, below) = gaps(long);
        assert_eq!(lines, 2);
        assert!(below > apart + 4.0, "{below} under lines {apart} apart");
    }

    /// A prompt counting down from `seconds`.
    fn counting(seconds: f32) -> (SharedPrompt, Harness, Seen) {
        let state = SharedPrompt::default();
        state.borrow_mut().set_countdown(Some(seconds));
        let (h, seen) = prompt(&state);
        (state, h, seen)
    }

    fn starts(seen: &Seen) -> Vec<bool> {
        seen.borrow()
            .iter()
            .filter(|(c, _)| *c == PromptChoice::Start)
            .map(|(_, g)| *g)
            .collect()
    }

    #[test]
    fn the_countdown_presses_start_at_zero_outside_a_gesture() {
        let (state, mut h, seen) = counting(3.0);
        // Begun when Start showed (0.3 s ago): 2.7 s left.
        let v = view();
        assert_eq!(v.countdown_state, "running");
        assert!((v.countdown.unwrap() - 2.7).abs() < 0.05, "{v:?}");
        assert!(!h.texts().iter().any(|t| t.starts_with("Starting in")));
        assert!(h.ui.actor("CountdownBar").is_none());
        let initial = h.ui.actor("CountdownFill").unwrap().clip.unwrap();
        h.run(1.0);
        let later = h.ui.actor("CountdownFill").unwrap().clip.unwrap();
        assert!(
            later[2] > initial[2],
            "button background fills left to right"
        );
        assert_eq!(later[0], initial[0]);
        assert!(!h.texts().iter().any(|t| t.starts_with("Starting in")));
        assert!(starts(&seen).is_empty());
        h.run(2.0);
        // Not a gesture: the shell decides what may start now.
        assert_eq!(starts(&seen), [false]);
        assert_eq!(view().countdown_state, "done");
        // Once.
        h.run(4.0);
        assert_eq!(starts(&seen).len(), 1);
        let _ = state;
    }

    /// Nothing to read before the play: no card, and Start pressed at
    /// once, outside a gesture.
    #[test]
    fn with_no_card_it_starts_at_once() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_no_card(true);
        let (mut h, seen) = prompt(&state);
        h.run(0.2);
        assert_eq!(starts(&seen), [false]);
        for name in ["Prompt", "Start", "Back"] {
            assert!(h.ui.actor(name).is_none(), "{name}");
        }
        h.run(1.0);
        assert_eq!(starts(&seen).len(), 1);
    }

    /// What needs reading shows its card all the same, and waits.
    #[test]
    fn with_no_card_an_error_still_shows() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_no_card(true);
        state
            .borrow_mut()
            .set_step(PromptStep::Error("No song".into()));
        let (mut h, seen) = prompt(&state);
        h.run(0.5);
        assert!(h.ui.actor("Prompt").is_some());
        assert!(starts(&seen).is_empty());
    }

    #[test]
    fn enter_a_pads_start_or_start_tapped_skip_the_countdown() {
        for how in 0..3 {
            let (_, mut h, seen) = counting(3.0);
            match how {
                0 => drop(h.key("Enter", "Enter")),
                1 => drop(h.pad(MenuAction::Start, true)),
                _ => drop(h.tap(PointerKind::Mouse, "Start")),
            }
            assert_eq!(starts(&seen), [true], "{how}");
            assert_eq!(view().countdown_state, "done");
            h.run(4.0);
            assert_eq!(starts(&seen).len(), 1, "{how}: once");
        }
    }

    #[test]
    fn any_other_press_cancels_the_countdown_and_start_waits() {
        type Press = fn(&mut Harness);
        let presses: [(&str, Press); 6] = [
            ("a letter", |h| drop(h.key("KeyQ", "q"))),
            ("a direction", |h| drop(h.key("ArrowDown", "ArrowDown"))),
            ("Tab", |h| drop(h.key("Tab", "Tab"))),
            ("a pad's direction", |h| {
                h.pad(MenuAction::Down, true);
                h.pad(MenuAction::Down, false);
            }),
            ("a click on the background", |h| {
                drop(h.tap_at(PointerKind::Mouse, [40.0, 40.0]))
            }),
            ("a tap on the background", |h| {
                drop(h.tap_at(PointerKind::Touch, [40.0, 40.0]))
            }),
        ];
        for (what, press) in presses {
            let (_, mut h, seen) = counting(3.0);
            press(&mut h);
            assert_eq!(view().countdown_state, "cancelled", "{what}");
            // The press that stopped it started nothing.
            h.run(4.0);
            assert!(starts(&seen).is_empty(), "{what}: {:?}", seen.borrow());
            assert!(
                !h.texts().iter().any(|t| t.starts_with("Press Enter")),
                "{what}"
            );
            assert!(h.ui.actor("CountdownBar").is_none(), "{what}");
            // Start then waits for Start, as without a countdown.
            h.key("Enter", "Enter");
            assert_eq!(starts(&seen), [true], "{what}");
        }
    }

    #[test]
    fn releases_repeats_hover_the_wheel_and_modifiers_leave_the_countdown_running() {
        use crate::event::KeyEvent;
        let (_, mut h, seen) = counting(3.0);
        // The press that chose the song: its release and the OS's repeats.
        h.key_up("Enter", "Enter");
        let mut repeat = KeyEvent::down("Enter", "Enter");
        repeat.repeat = true;
        h.send(UiEvent::Key(repeat));
        let mut repeat = KeyEvent::down("KeyQ", "q");
        repeat.repeat = true;
        h.send(UiEvent::Key(repeat));
        h.pad(MenuAction::Start, false);
        // A modifier alone, the mouse moving, the wheel.
        h.key("ShiftLeft", "Shift");
        h.key("MetaLeft", "Meta");
        h.hover([600.0, 300.0]);
        h.hover([640.0, 360.0]);
        h.wheel_lines([640.0, 360.0], [0.0, 3.0]);
        h.run(0.1);
        assert_eq!(view().countdown_state, "running");
        assert!(starts(&seen).is_empty());
        h.run(3.0);
        assert_eq!(starts(&seen), [false]);
    }

    #[test]
    fn back_leaves_while_it_counts_and_no_countdown_was_asked_for() {
        let (_, mut h, seen) = counting(3.0);
        h.key("Escape", "Escape");
        assert_eq!(
            seen.borrow().last().map(|s| &s.0),
            Some(&PromptChoice::Back)
        );
        // None asked for: Start waits.
        let state = SharedPrompt::default();
        let (mut h, seen) = prompt(&state);
        h.run(5.0);
        assert!(starts(&seen).is_empty());
        assert_eq!(view().countdown_state, "off");
        assert!(h.ui.actor("CountdownBar").is_none());
    }

    #[test]
    fn under_reduced_motion_the_countdown_fill_advances_in_steps() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_countdown(Some(3.0));
        let (mut h, seen) = prompt_with(&state, true);
        assert!(!h.texts().iter().any(|t| t.starts_with("Starting in")));
        let initial = h.ui.actor("CountdownFill").unwrap().clip;
        h.run(0.2);
        assert_eq!(h.ui.actor("CountdownFill").unwrap().clip, initial);
        h.run(0.8);
        assert_ne!(h.ui.actor("CountdownFill").unwrap().clip, initial);
        h.run(2.0);
        assert_eq!(starts(&seen), [false]);
    }

    #[test]
    fn the_play_options_are_navigable_and_say_what_changes() {
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        use super::super::prompt_options::PlayOptions;
        let state = SharedPrompt::default();
        // At Advanced: every row the prompt offers (Basic's are
        // `prompt_options`' own test).
        let options = Rc::new(RefCell::new(PlayOptions::new(
            crate::state::settings::Settings {
                level: crate::state::settings::Level::Advanced,
                ..Default::default()
            },
            "dance-single",
            super::super::data::Platform::Web,
        )));
        options
            .borrow_mut()
            .set_noteskins(vec![("infinito".into(), "Infinito".into())], true);
        options.borrow().show(&mut state.borrow_mut());
        state.borrow_mut().set_countdown(Some(3.0));
        // The shell: options applied (this play's), saved when asked.
        let env = Env::new(Rc::new(look::Plain), Rc::new(|s: &str| s.to_string()));
        LAST_ENV.with(|e| *e.borrow_mut() = Some(env.clone()));
        let seen: Seen = Rc::default();
        let act: PromptFn = {
            let (seen, state, options) = (seen.clone(), state.clone(), options.clone());
            Rc::new(move |c, cx: &mut Cx| {
                match &c {
                    PromptChoice::Option { id, index } => {
                        options.borrow_mut().change(id, *index);
                        options.borrow().show(&mut state.borrow_mut());
                    }
                    PromptChoice::SaveOptions => {
                        options.borrow_mut().save();
                        options.borrow().show(&mut state.borrow_mut());
                    }
                    _ => {}
                }
                seen.borrow_mut().push((c, cx.in_gesture()))
            })
        };
        let mut h = Harness::new(super::super::DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(PromptScreen::new(env, state.clone(), act));
        h.run(0.3);
        assert_eq!(
            view().options,
            [
                "speed=×2.5",
                "reverse=Off",
                "turn=Off",
                "appearance=Normal",
                "lane_cover=Off",
                "cut=All",
                "noteskin=Infinito"
            ]
        );
        assert_eq!(h.ui.focused(), Some("Start"));
        // Up from Start: the last row, then up the rows.
        h.key("ArrowUp", "ArrowUp");
        assert_eq!(h.ui.focused(), Some("Opt.noteskin"));
        // Navigating stopped the countdown.
        assert_eq!(view().countdown_state, "cancelled");
        for _ in 0..6 {
            h.key("ArrowUp", "ArrowUp");
        }
        assert_eq!(h.ui.focused(), Some("Opt.speed"));
        // Above the top row, the volume; Down back to the row.
        h.key("ArrowUp", "ArrowUp");
        assert_eq!(h.ui.focused(), Some(VOLUME));
        h.key("Escape", "Escape");
        assert_eq!(h.ui.focused(), Some("Start"), "Back from the volume: to Start");
        for _ in 0..8 {
            h.key("ArrowUp", "ArrowUp");
        }
        assert_eq!(h.ui.focused(), Some(VOLUME));
        assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
        // (Down steps it there; Back leaves it.)
        h.key("Escape", "Escape");
        for _ in 0..7 {
            h.key("ArrowUp", "ArrowUp");
        }
        assert_eq!(h.ui.focused(), Some("Opt.speed"));
        h.key("ArrowRight", "ArrowRight");
        h.run(0.05);
        assert_eq!(view().options[0], "speed=×2.75");
        assert!(view().options_differ);
        // ◀ ▶ step a row, a tap on it cycles it.
        h.tap(PointerKind::Mouse, "Opt.reverse.Up");
        h.run(0.05);
        assert_eq!(view().options[1], "reverse=On");
        // ◀ steps back, never forward: the speed up one step, then down two.
        h.tap(PointerKind::Mouse, "Opt.speed.Up");
        h.run(0.05);
        assert_eq!(view().options[0], "speed=×3");
        h.tap(PointerKind::Mouse, "Opt.speed.Down");
        h.tap(PointerKind::Mouse, "Opt.speed.Down");
        h.run(0.05);
        assert_eq!(view().options[0], "speed=×2.5");
        h.tap(PointerKind::Mouse, "Opt.speed.Up");
        h.run(0.05);
        assert_eq!(view().options[0], "speed=×2.75");
        h.tap(PointerKind::Mouse, "Opt.turn.Label");
        h.run(0.05);
        assert_eq!(view().options[2], "turn=Mirror");
        assert_eq!(h.ui.focused(), Some("Opt.turn"));
        // Not saved: the stored settings are as they were.
        assert_eq!(crate::state::settings::Settings::load().speed, 2.5);
        // Save as default: under the rows, Enter there saves, not starts.
        for _ in 0..5 {
            h.key("ArrowDown", "ArrowDown");
        }
        assert_eq!(h.ui.focused(), Some("SaveOptions"));
        h.key("Enter", "Enter");
        h.run(0.05);
        assert!(view().options_saved && !view().options_differ);
        let s = crate::state::settings::Settings::load();
        assert_eq!((s.speed, s.reverse), (2.75, true));
        assert!(!seen.borrow().iter().any(|(c, _)| *c == PromptChoice::Start));
        assert!(h.texts().iter().any(|t| t == "Saved as default"));
        // Then Start, from where the focus went.
        h.key("ArrowDown", "ArrowDown");
        h.key("Enter", "Enter");
        assert_eq!(
            seen.borrow().last().map(|s| &s.0),
            Some(&PromptChoice::Start)
        );
    }

    #[test]
    fn the_download_line_says_its_sizes() {
        ddi_l10n::set_language("en");
        assert_eq!(download_line(0.0, 0.0), "downloading the song…");
        assert_eq!(
            download_line(2_130_000.0, 0.0),
            "downloading the song… 2.1 MB"
        );
        assert_eq!(
            download_line(2_130_000.0, 4_000_000.0),
            "downloading the song… 2.1 MB of 4.0 MB"
        );
    }

    #[test]
    fn an_interrupted_play_says_why_in_its_shells_words() {
        let why = |platform| {
            let state = SharedPrompt::default();
            state.borrow_mut().set_step(PromptStep::Interrupted);
            let (h, _) = prompt_on(&state, false, platform);
            h.texts()
                .into_iter()
                .find(|t| t.ends_with("changed.") || t.ends_with("suspended."))
                .unwrap()
        };
        assert_eq!(
            why(super::super::data::Platform::Web),
            "The tab was hidden or audio was suspended."
        );
        // Desktop has no tab: its window, its sound output.
        assert_eq!(
            why(super::super::data::Platform::Desktop),
            "The window was hidden or the sound output changed."
        );
    }

    #[test]
    fn the_mods_line_says_the_speed_and_what_is_off_its_default() {
        use crate::state::settings::Settings;
        let mut s = Settings {
            speed: 2.5,
            reverse: true,
            ..Settings::default()
        };
        s.transform.turn = ddi_engine::Turn::Mirror;
        assert_eq!(mods_line(&s), "×2.5 · reverse · mirror");
    }
    #[test]
    fn base_survives_loading_and_rebuilds_do_not_restart_the_reveal() {
        let state = SharedPrompt::default();
        state.borrow_mut().set_base(Some("cached:menu".into()));
        let (mut h, _) = prompt(&state);
        assert!(h.ui.actor("Base").is_some());
        assert!(h.ui.actor("Picture").is_none());
        state.borrow_mut().set_picture(Some(PromptPicture {
            filter: None,
            ..picture()
        }));
        h.run(0.15);
        let progress = state.borrow().reveal;
        assert!(progress > 0.0 && progress < 1.0);
        assert_eq!(state.borrow().base.as_deref(), Some("cached:menu"));
        state.borrow_mut().set_notes(vec!["audio ready".into()]);
        h.run(0.1);
        assert!(state.borrow().reveal > progress);
        h.run(0.3);
        assert_eq!(state.borrow().reveal, 1.0);
    }

    /// The volume (round AB, 2026-11-19): muted on song select,
    /// the card says so beside its control in the top right corner, which
    /// never moves the buttons, never takes the first focus nor stops the
    /// countdown, and unmutes by the mouse, a tap and keys; the arrows-only
    /// calibration's card has none.
    #[test]
    fn the_music_volume_sits_in_the_cards_corner_and_says_when_it_is_muted() {
        use crate::state::settings::{DEFAULT_VOLUME, Settings};
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        let mut s = Settings::load();
        s.volume = 0.0;
        s.save();
        let same = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // Without it (a calibration's card), for the buttons' places.
        let plain = SharedPrompt::default();
        plain.borrow_mut().set_without_volume(true);
        plain.borrow_mut().set_countdown(Some(3.0));
        let (h0, _) = prompt(&plain);
        assert!(h0.ui.actor(VOLUME).is_none());
        assert_eq!(view().volume, None);
        let (start0, back0) = (h0.ui.bounds("Start").unwrap(), h0.ui.bounds("Back").unwrap());
        drop(h0);
        let (state, mut h, seen) = counting(3.0);
        let (start, back, card, volume) = (
            h.ui.bounds("Start").unwrap(),
            h.ui.bounds("Back").unwrap(),
            h.ui.bounds("Card").unwrap(),
            h.ui.bounds("Volume.Button").unwrap(),
        );
        assert_eq!((start, back), (start0, back0), "the buttons stay put");
        // The top right corner.
        assert!(volume[2] <= card[2] - 20.0 && volume[2] >= card[2] - 30.0, "{volume:?} {card:?}");
        assert!(volume[1] >= card[1] + 16.0 && volume[3] <= card[1] + 64.0, "{volume:?} {card:?}");
        let muted: String = msg::prompt::sound_muted().into();
        assert!(h.texts().contains(&muted));
        let line = h.ui.bounds("MusicMuted").unwrap();
        assert!(line[2] < volume[0] && line[1] < volume[3] && line[3] > volume[1]);
        let v = view();
        assert_eq!((v.volume, v.music_muted), (Some(0), true));
        assert_eq!(h.ui.focused(), Some("Start"), "never the first focus");
        // The mouse: over it, the slider; a click unmutes to the default
        // level, the countdown going on and nothing chosen.
        h.hover(h.centre("Volume.Button"));
        h.run(0.1);
        assert!(h.ui.actor("Volume.Popup").unwrap().visible);
        h.tap(PointerKind::Mouse, "Volume.Button");
        h.run(0.1);
        assert!(same(Settings::load().volume, DEFAULT_VOLUME));
        assert!(!h.texts().contains(&muted));
        assert!(!view().music_muted);
        assert_eq!(view().countdown_state, "running");
        assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
        assert_eq!(h.ui.bounds("Start").unwrap(), start);
        // And mutes again, the line back.
        h.tap(PointerKind::Mouse, "Volume.Button");
        h.run(0.1);
        assert_eq!(Settings::load().volume, 0.0);
        assert!(h.texts().contains(&muted));
        assert_eq!(h.ui.bounds("Start").unwrap(), start);
        h.hover([200.0, 650.0]);
        h.run(0.5);
        assert!(!h.ui.actor("Volume.Popup").unwrap().visible);
        // Keys: Up from Start reaches it (the countdown hears the Up, as
        // any direction), Start brings the level back, Up and Down step
        // it, Back returns to Start without leaving.
        h.key("ArrowUp", "ArrowUp");
        h.run(0.1);
        assert_eq!(h.ui.focused(), Some(VOLUME));
        assert!(h.ui.actor("Volume.Popup").unwrap().visible);
        h.key("Enter", "Enter");
        h.run(0.1);
        assert!(same(Settings::load().volume, DEFAULT_VOLUME));
        let at = view().volume.unwrap();
        h.key("ArrowUp", "ArrowUp");
        h.run(0.1);
        assert_eq!(view().volume, Some(at + 5));
        h.key("ArrowDown", "ArrowDown");
        h.key("ArrowDown", "ArrowDown");
        h.run(0.1);
        assert_eq!(view().volume, Some(at - 5));
        h.key("Escape", "Escape");
        h.run(0.1);
        assert_eq!(h.ui.focused(), Some("Start"));
        assert!(seen.borrow().is_empty(), "nothing chosen: {:?}", seen.borrow());
        // A tap: the slider up, nothing started; a tap elsewhere only
        // closes it; the next one starts.
        h.tap(PointerKind::Touch, "Volume.Button");
        h.run(0.1);
        assert!(h.ui.actor("Volume.Popup").unwrap().visible);
        assert!(starts(&seen).is_empty());
        h.tap_at(PointerKind::Touch, [200.0, 650.0]);
        h.run(0.1);
        assert!(!h.ui.actor("Volume.Popup").unwrap().visible);
        assert!(starts(&seen).is_empty());
        h.tap_at(PointerKind::Touch, [200.0, 650.0]);
        assert_eq!(starts(&seen).len(), 1);
        let _ = state;
    }
}
