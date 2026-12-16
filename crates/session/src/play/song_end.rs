//! When a play ends (Settings → Gameplay, "Song ending"; round SE): the
//! play's **end moment**, when the announcer says its end line, its
//! results opening [`END_MARGIN`] later.
//!
//! - **After the last note, no fade** (the default): the end moment is
//!   the last note's own time or its judgment, whichever is later (the
//!   song time judged to past the last note's end, every note judged); a
//!   play failing at its end, at its finish. The results open as ever,
//!   as the player finishes (`Player::end_time`). No [`SongEnd`]: the
//!   session reads it from the player (`PlaySession::moment`). Under DDI
//!   a stray press after the last note's end is never a Boo
//!   (`EmptyPress::Guarded`), so the full combo the line says is the
//!   results' lamp. That claim is DDI's alone: FFR counts Boos from the
//!   first note to the play's finish (`EmptyPress::BooFromFirstNote`), a
//!   second after the last note's end and, for a press stamped past
//!   `Player::song_end_time` in the frame whose update finishes the play,
//!   a little later still, so a stray press there may still move FFR's
//!   flag after the line, as before this round; the StepMania presets
//!   ignore a stray press, and Dancing☆Onigiri's Excessive needs a note
//!   still to come.
//! - **After the last note, with a fade**: the music fades from its
//!   volume to silence over the fade, counted from the last note's end,
//!   on the audio clock (`AudioBackend::master_ramp`, which leaves the
//!   voice's bus alone on both shells); the end moment is the fade's
//!   end, or the music's end where that comes first.
//! - **When the music ends**: the end moment is the music's end (its
//!   buffer's, or a Dancing☆Onigiri work's own end or fade's end where
//!   that comes first); Enter, a pad's Start or a tap on the skip's plate
//!   goes there at once, after the last note only ([`SongEnd::offered`]).
//!
//! In both, the end moment is never before the player finishes
//! (`Player::finished`: every note, hold, roll and mine judged and the
//! last hold's outcome shown, `Player::end_time`) nor before the last
//! note's end. Nothing judged changes: the player finishes at its own
//! time as ever (`Player::finished`, `end_time`, `song_end_time`
//! untouched), and the session holds the play open past it, where presses
//! reach no judgment and no log. A room's stage, a watched one,
//! calibration, the chart editor's playtest and the announcer studio's
//! scenes end after the last note without a fade, whatever the setting.

use ddi_platform::AudioBackend;
use ddi_ui::state::settings::{Settings, SongEnding};

use crate::announcer::Timing;

/// Seconds from the end moment to the results (the engine's own
/// `END_MARGIN`, the second it keeps after the last note).
pub const END_MARGIN: f64 = 1.0;

/// Whether song second `song` is past the last note's end `chart_end`:
/// by more than a microsecond, the engine's step for an edge's time, so
/// that an edge after it, which the judge never takes earlier than the
/// time it last judged to, is past it too.
pub fn past(song: f64, chart_end: f64) -> bool {
    song > chart_end + 1e-6
}

/// What the player chose for a play's end ([`Settings::song_ending`],
/// [`Settings::song_end_fade`]).
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct SongEndChoice {
    pub ending: SongEnding,
    /// Seconds of fade after the last note (with
    /// [`SongEnding::AfterLastNote`]); 0: none.
    pub fade: f64,
}

impl SongEndChoice {
    pub fn from_settings(settings: &Settings) -> SongEndChoice {
        let fade = f64::from(settings.song_end_fade);
        SongEndChoice {
            ending: settings.song_ending,
            fade: if fade.is_finite() { fade.max(0.0) } else { 0.0 },
        }
    }

    /// The play ends as it always did, the end line's moment aside (after
    /// the last note, no fade): no [`SongEnd`].
    pub fn as_ever(self) -> bool {
        self.ending == SongEnding::AfterLastNote && self.fade <= 0.0
    }
}

/// A play held open past the player's finish to its end moment, as the
/// session follows it.
#[derive(Clone, Debug)]
pub struct SongEnd {
    pub choice: SongEndChoice,
    /// Song second the last note ends (`Judge::last_end_seconds`, else
    /// where the play started).
    pub chart_end: f64,
    /// Song second the music ends: its buffer's end, or a work's own end
    /// or fade's end where that comes first.
    pub music_end: f64,
    /// Context time the end moment came, once it has.
    reached: Option<f64>,
    /// The fade has been started.
    fading: bool,
    /// The skip is offered now (When the music ends: every note judged
    /// and the last note's end passed, the end moment not yet).
    offered: bool,
    /// Skipped to the end moment.
    skipped: bool,
}

/// What the session knows this frame, for [`SongEnd::advance`].
#[derive(Copy, Clone, Debug)]
pub struct Now {
    /// The audio clock.
    pub ctx: f64,
    /// The song second judged to.
    pub song: f64,
    /// Every note judged.
    pub over: bool,
    /// The player finished (`Player::finished`).
    pub finished: bool,
    /// The play failed or was quit: the fail's or the quit's ways take
    /// over, as ever.
    pub stopped: bool,
}

impl SongEnd {
    /// `None` where the choice ends the play as ever.
    pub fn new(choice: SongEndChoice, chart_end: f64, music_end: f64) -> Option<SongEnd> {
        (!choice.as_ever()).then_some(SongEnd {
            choice,
            chart_end,
            music_end,
            reached: None,
            fading: false,
            offered: false,
            skipped: false,
        })
    }

    /// The song second of the end moment as chosen (the player's finish
    /// may come later, a skip earlier): the fade's end, the music's end
    /// where that comes first, never before the last note's end.
    pub fn end_song(&self) -> f64 {
        let end = match self.choice.ending {
            SongEnding::AfterLastNote => (self.chart_end + self.choice.fade).min(self.music_end),
            SongEnding::MusicEnds => self.music_end,
        };
        end.max(self.chart_end)
    }

    /// The fade's end, a song second, where there is a fade.
    pub fn fade_end(&self) -> Option<f64> {
        (self.choice.ending == SongEnding::AfterLastNote && self.choice.fade > 0.0)
            .then(|| self.end_song())
    }

    /// Context time the end moment came, once it has.
    pub fn reached(&self) -> Option<f64> {
        self.reached
    }

    /// The skip to the end moment is offered now.
    pub fn offered(&self) -> bool {
        self.offered
    }

    /// Skipped to the end moment (where offered): it comes at the next
    /// [`SongEnd::advance`] the player has finished by.
    pub fn skip(&mut self) {
        if self.offered {
            self.skipped = true;
        }
    }

    /// The frame `now`: the fade started as the last note's end passes
    /// (on `audio`, ending at the end moment on the audio clock, which
    /// `timing` maps the song onto), the skip offered, and the end moment
    /// marked as it comes.
    pub fn advance<A: AudioBackend + ?Sized>(&mut self, now: Now, timing: &Timing, audio: &mut A) {
        if now.stopped || self.reached.is_some() {
            self.offered = false;
            return;
        }
        let past_last = now.over && past(now.song, self.chart_end);
        if let Some(end) = self.fade_end()
            && !self.fading
            && past_last
        {
            self.fading = true;
            // From now and the gain now (what a work scheduled after now
            // cancelled: its own fade ends no later than this one does),
            // to silence at the fade's end on the audio clock.
            let end_ctx = timing.at(end);
            if end_ctx > now.ctx {
                audio.master_ramp(None, 0.0, None, end_ctx - now.ctx);
            }
        }
        let due = self.skipped || now.ctx >= timing.at(self.end_song());
        if past_last && now.finished && due {
            self.reached = Some(now.ctx);
        }
        self.offered =
            self.choice.ending == SongEnding::MusicEnds && past_last && self.reached.is_none();
    }

    /// The results may open (the player having finished): [`END_MARGIN`]
    /// after the end moment.
    pub fn results_due(&self, ctx: f64) -> bool {
        self.reached.is_some_and(|at| ctx >= at + END_MARGIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(ending: SongEnding, fade: f64) -> Option<SongEnd> {
        SongEnd::new(SongEndChoice { ending, fade }, 100.0, 120.0)
    }

    #[test]
    fn the_end_moment_is_the_fade_or_the_music_never_before_the_last_note() {
        assert!(end(SongEnding::AfterLastNote, 0.0).is_none());
        let e = end(SongEnding::AfterLastNote, 5.0).unwrap();
        assert_eq!((e.end_song(), e.fade_end()), (105.0, Some(105.0)));
        let e = end(SongEnding::MusicEnds, 5.0).unwrap();
        assert_eq!((e.end_song(), e.fade_end()), (120.0, None));
        // The fade past the music's end: the music's end.
        let mut short = end(SongEnding::AfterLastNote, 10.0).unwrap();
        short.music_end = 103.0;
        assert_eq!(short.end_song(), 103.0);
        // The music ending before the last note: the last note.
        short.music_end = 90.0;
        assert_eq!(short.end_song(), 100.0);
        let mut music = end(SongEnding::MusicEnds, 0.0).unwrap();
        music.music_end = 90.0;
        assert_eq!(music.end_song(), 100.0);
    }

    #[test]
    fn only_the_default_ends_as_ever() {
        assert!(SongEndChoice::default().as_ever());
        let s = Settings::default();
        assert!(SongEndChoice::from_settings(&s).as_ever());
        let s = Settings {
            song_end_fade: f32::NAN,
            ..Settings::default()
        };
        assert!(SongEndChoice::from_settings(&s).as_ever());
        assert!(
            !SongEndChoice {
                ending: SongEnding::MusicEnds,
                fade: 0.0
            }
            .as_ever()
        );
    }
}
