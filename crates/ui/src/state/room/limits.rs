//! A song someone else shared held to the room server's bounds on this
//! device (decision 4 of 2026-12-08; `ddi_battle_plan::share::Limits`):
//! a room's share, its songs downloaded ahead and an audience seat's, and
//! a song shared by link, each refused before its chart file is read
//! where it is over one (the shells' readers, through
//! `ddi_battle_plan::share::check_shared`), said by its reason
//! ([`LoadProblem::OverLimit`], `LoadFailure::OverLimit`). And at the
//! add: a song of this player's library over one is refused when it is
//! added to the room's list, before anything is uploaded, its chart file
//! read by the shell first ([`RoomClient::take_song_checks`],
//! [`RoomClient::song_checked`]).
//!
//! An honest client of a release before this one may still list a song
//! over a bound (its own device never checked it): the others' devices
//! refuse it at its load with the reason, and the room goes on without
//! them for that stage, as for a song that does not read.

use std::collections::BTreeSet;

pub use ddi_battle_plan::share::{Limit, Limits};

use ddi_battle_plan::share::check_shared_with;
use ddi_chart::Song;
use ddi_library::path::RelPath;

use super::{LoadProblem, Refusal, RoomClient, song_key};
use crate::screens::data::SongEntry;
use crate::screens::failures::LoadFailure;

/// The songs of this player's library checked before they are added.
#[derive(Debug, Default)]
pub(super) struct SongChecks {
    /// The shell reads a song's chart file and checks it before it is
    /// added ([`RoomClient::check_songs`]); without, a song is added at
    /// once (the room's own tests, the bots).
    on: bool,
    /// Songs to check, the shell's to take.
    jobs: Vec<SongEntry>,
    /// By content ([`song_key`]): checked and within the bounds.
    passed: BTreeSet<String>,
    /// Being checked.
    asked: BTreeSet<String>,
    /// Of the checks asked together (since none was being checked), those
    /// over a bound: the first one's bound and how many (round R4: a
    /// pack's refusals each replaced the one before).
    refused: Option<(Limit, usize)>,
}

impl SongChecks {
    /// What the songs asked together and over a bound say: the one's
    /// bound, or how many and the first's.
    fn refusal(&self) -> Option<Refusal> {
        self.refused.map(|(first, songs)| match songs {
            1 => Refusal::OverLimit(first),
            _ => Refusal::OverLimits { first, songs },
        })
    }
}

impl RoomClient {
    /// This shell checks a song's chart file before it is added to the
    /// room's list ([`Self::take_song_checks`], [`Self::song_checked`]).
    pub fn check_songs(&mut self, on: bool) {
        self.song_checks.on = on;
    }

    /// Whether adding library song `song` (its content `key`) waits for
    /// the shell's check of its chart file: asked once.
    pub(super) fn add_waits_for_check(&mut self, key: &str, song: &SongEntry) -> bool {
        let checks = &mut self.song_checks;
        if !checks.on || checks.passed.contains(key) {
            return false;
        }
        if checks.asked.is_empty() {
            checks.refused = None;
        }
        if checks.asked.insert(key.to_string()) {
            checks.jobs.push(song.clone());
            self.version += 1;
        }
        true
    }

    /// The songs whose chart files to read and check before they are
    /// added, once each (the shell's to answer [`Self::song_checked`]).
    pub fn take_song_checks(&mut self) -> Vec<SongEntry> {
        std::mem::take(&mut self.song_checks.jobs)
    }

    /// Library song `song`'s chart file checked: within the bounds, it is
    /// added as asked; over one, refused saying which, and where songs
    /// asked together were over one too, how many and the first's bound.
    pub fn song_checked(&mut self, song: &SongEntry, result: Result<(), Limit>) {
        let Some(key) = song_key(song) else {
            return;
        };
        if !self.song_checks.asked.remove(&key) {
            return;
        }
        match result {
            Ok(()) => {
                self.song_checks.passed.insert(key);
                // Sent: the songs over a bound asked with it still said
                // (a command sent clears the refusal shown).
                if self.add_song(song).is_ok()
                    && let Some(why) = self.song_checks.refusal()
                {
                    let _ = self.refuse(why);
                }
            }
            Err(limit) => {
                let checks = &mut self.song_checks;
                checks.refused = Some(match checks.refused {
                    Some((first, n)) => (first, n + 1),
                    None => (limit, 1),
                });
                if let Some(why) = checks.refusal() {
                    let _ = self.refuse(why);
                }
            }
        }
    }
}

/// Chart file `chart` (its path as the song's entry names it) of a song
/// someone else shared, `bytes` as downloaded, held to the bounds before
/// it is read: what both shells call where they read such a song.
pub fn check_chart(chart: &RelPath, bytes: &[u8]) -> Result<(), LoadFailure> {
    check_chart_with(&Limits::SHARED, chart, bytes)
}

/// [`check_chart`] under `limits` (tests).
pub fn check_chart_with(limits: &Limits, chart: &RelPath, bytes: &[u8]) -> Result<(), LoadFailure> {
    check_shared_with(limits, chart, bytes).map_err(LoadFailure::OverLimit)
}

/// A song someone else shared, once read, within the charts it may make
/// (its generated versions included).
pub fn check_song(song: &Song) -> Result<(), LoadFailure> {
    Limits::SHARED
        .check_song(song)
        .map_err(LoadFailure::OverLimit)
}

/// Why a stage's song could not be read on this device, as the room is
/// told it: over a shared song's bound, said so; anything else unreadable.
pub fn load_problem_of(failure: &LoadFailure) -> LoadProblem {
    match failure {
        LoadFailure::OverLimit(limit) => LoadProblem::OverLimit(*limit),
        _ => LoadProblem::Unreadable,
    }
}

/// The bound a library song's chart file is over, read as the shells read
/// it before the song is added: `bytes` its chart file `chart`, `song` its
/// charts once read (none where they could not be: the add goes on, and
/// the upload says what is wrong).
pub fn library_song_limit(chart: &RelPath, bytes: &[u8], song: Option<&Song>) -> Result<(), Limit> {
    check_shared_with(&Limits::SHARED, chart, bytes)?;
    song.map_or(Ok(()), |s| Limits::SHARED.check_song(s))
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
