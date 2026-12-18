//! What a play's announcer knows of the chart ahead (plan
//! `announcer-revamp`, section 2.16, round S2d): when its remarks may
//! begin ([`ddi_voice_director::Spacing::start`]), when the combo comes to
//! each count if it holds, and when the play's end line is due. Read once
//! as the play starts, from a perfect play of its chart judged by its own
//! rules (the notes that add to the combo as this ruleset counts them:
//! jumps, holds, chart combos, shocks avoided), into a table: a frame
//! looks nothing up; a milestone reached or a combo broken looks up the
//! next by halving the table. The last one worked out is kept with
//! everything it read, so that a quick restart's play takes it as it is
//! (cleanup 7, efficiency 5).

use ddi_chart::Song;
use ddi_engine::autoplay;
use ddi_engine::judge::JudgeEventKind;
use ddi_engine::player::{JUDGE_LAG, PlayOptions, Player};
use ddi_engine::rules::{Ruleset, RulesetKey};
use ddi_voice_director::Rules;

#[cfg(test)]
thread_local! {
    /// TESTS ONLY: the charts ahead worked out on this thread (two
    /// perfect plays each).
    pub(crate) static WORKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Everything [`Ahead::of`] reads, as it was for the chart ahead worked
/// out last.
struct Read {
    song: Song,
    chart: usize,
    /// The rules: their key (what the score and the gauge are built from)
    /// and, written out, the judge, the combo, the fail policy, the
    /// grades and the names, tunings beyond the key included.
    rules: (RulesetKey, String),
    options: PlayOptions,
    director: Rules,
}

impl Read {
    fn of(
        &self,
        song: &Song,
        chart: usize,
        rules: &(RulesetKey, String),
        options: &PlayOptions,
        director: &Rules,
    ) -> bool {
        self.chart == chart
            && self.options == *options
            && self.rules == *rules
            && (std::ptr::eq(&self.director, director) || self.director == *director)
            && self.song == *song
    }
}

thread_local! {
    /// The chart ahead worked out last, with what it read.
    static LAST: std::cell::RefCell<Option<(Read, Ahead)>> = const { std::cell::RefCell::new(None) };
}

/// The chart ahead of a play, in song seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ahead {
    /// Each song second a perfect play's combo grows at (as the play
    /// raises it: a press's judgment at its press, a judgment the clock
    /// makes [`JUDGE_LAG`] after its time), in order...
    times: Vec<f64>,
    /// ... and how much it has grown by then, in all.
    gains: Vec<u32>,
    /// When the remarks may begin, and those about failing.
    opens: [Option<f64>; 2],
    /// When the play's end line is due: the last note's end, or the
    /// play's end moment where it is held open past it
    /// ([`Ahead::ending`]).
    end: Option<f64>,
}

impl Ahead {
    /// The chart `chart_index` of `song` under `rules` and `options` (a
    /// play of one's own), played perfectly: its table, and when the
    /// remarks may begin by the director's `spacing`.
    pub fn of(
        song: &Song,
        chart_index: usize,
        rules: &Ruleset,
        options: &PlayOptions,
        director: &Rules,
    ) -> Ahead {
        let read = (rules.key(), format!("{rules:?}"));
        LAST.with_borrow_mut(|last| {
            if let Some((was, ahead)) = last.as_ref()
                && was.of(song, chart_index, &read, options, director)
            {
                return ahead.clone();
            }
            let ahead = Ahead::worked_out(song, chart_index, rules, options, director);
            let was = Read {
                song: song.clone(),
                chart: chart_index,
                rules: read,
                options: *options,
                director: director.clone(),
            };
            *last = Some((was, ahead.clone()));
            ahead
        })
    }

    /// [`Ahead::of`], worked out now: two perfect plays of the chart.
    pub(crate) fn worked_out(
        song: &Song,
        chart_index: usize,
        rules: &Ruleset,
        options: &PlayOptions,
        director: &Rules,
    ) -> Ahead {
        #[cfg(test)]
        WORKED.with(|n| n.set(n.get() + 1));
        let mut p = Player::new(song, chart_index, rules.fresh(), *options);
        let mut edges = autoplay::edges(autoplay::script(p.judge().notes(), 0.0));
        autoplay::sort_edges(&mut edges);
        // The first pass: when each judgment comes, so that the second
        // judges each where the play would raise it.
        p.start(0.0, 0.0);
        let mut at: Vec<f64> = edges.iter().map(|e| e.0).collect();
        for &(t, lane, pressed) in &edges {
            at.extend(p.update_at(t).iter().map(|e| e.song_time + JUDGE_LAG));
            at.extend(p.input_at(lane, pressed, t).iter().map(|e| e.song_time));
        }
        let last = p.judge().last_end_seconds().unwrap_or(0.0);
        at.extend(
            p.update_at(last + 60.0)
                .iter()
                .map(|e| e.song_time + JUDGE_LAG),
        );
        at.retain(|t| t.is_finite());
        at.sort_by(f64::total_cmp);
        at.dedup();
        let mut p = Player::new(song, chart_index, rules.fresh(), *options);
        p.start(0.0, 0.0);
        let mut steps = Vec::new();
        let mut notes = Vec::new();
        let mut next = 0;
        for &t in &at {
            let before = p.combo();
            let mut judged = p.update_at(t);
            while let Some(&(e, lane, pressed)) = edges.get(next).filter(|e| e.0 <= t) {
                judged.extend(p.input_at(lane, pressed, e));
                next += 1;
            }
            notes.extend(
                judged
                    .iter()
                    .filter(|e| matches!(e.kind, JudgeEventKind::Tap(..)))
                    .map(|e| e.song_time),
            );
            let after = p.combo();
            if after > before {
                steps.push((t, after - before));
            }
        }
        // The play's end line comes as the judged time passes the last
        // note's end, every note judged.
        let end = p.judge().last_end_seconds();
        Ahead::from_steps(&steps, &notes, end, director)
    }

    /// From a perfect play's `steps` (each song second its combo grows
    /// at, and by how much), its judged `notes`' times and its `end`.
    pub fn from_steps(
        steps: &[(f64, u32)],
        notes: &[f64],
        end: Option<f64>,
        director: &Rules,
    ) -> Ahead {
        let mut gain = 0u32;
        let (times, gains) = steps
            .iter()
            .map(|&(t, g)| {
                gain = gain.saturating_add(g);
                (t, gain)
            })
            .unzip();
        let s = &director.spacing;
        let break_after = director.comeback.break_after;
        Ahead {
            times,
            gains,
            opens: [
                ddi_voice_director::opens(&s.start, break_after, notes),
                ddi_voice_director::opens(&s.danger.start, break_after, notes),
            ],
            end,
        }
    }

    /// A staged play's (the announcer studio's scenes): its remarks may
    /// begin at song second `remarks` (none: not in the scene), nothing
    /// expected ahead.
    pub fn opening(remarks: Option<f64>) -> Ahead {
        Ahead {
            opens: [remarks; 2],
            ..Ahead::default()
        }
    }

    /// The play held open to song second `end` (Song ending's fade or
    /// the music's end, `SongEnd::end_song`): its end line is due then,
    /// never before the last note's end. A remark is kept clear of the
    /// end line where it will be said, not of the last note.
    pub fn ending(mut self, end: f64) -> Ahead {
        self.end = self.end.map(|last| last.max(end));
        self
    }

    /// When the remarks may begin (`failing`: those about failing).
    pub fn opens(&self, failing: bool) -> Option<f64> {
        self.opens[usize::from(failing)]
    }

    /// When the play's end line is due.
    pub fn end(&self) -> Option<f64> {
        self.end
    }

    /// The most the combo `combo` at song second `now` can come to.
    pub fn most(&self, now: f64, combo: u32) -> u32 {
        let total = self.gains.last().copied().unwrap_or(0);
        combo.saturating_add(total - self.gained(now))
    }

    /// The song second the combo `combo` at song second `now` comes to
    /// `count` if it holds; `None` where it never does.
    pub fn reaches(&self, now: f64, combo: u32, count: u32) -> Option<f64> {
        let need = self.gained(now).saturating_add(count.saturating_sub(combo));
        let i = self.gains.partition_point(|&g| g < need);
        self.times.get(i).copied()
    }

    /// How much a perfect play's combo has grown by song second `now`.
    fn gained(&self, now: f64) -> u32 {
        let i = self.times.partition_point(|&t| t <= now);
        i.checked_sub(1).map_or(0, |i| self.gains[i])
    }
}
