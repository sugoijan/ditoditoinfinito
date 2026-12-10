//! Replays on desktop (`docs/plans/play-history.md`, Replays): a kept
//! play read back, its chart found (where the record says, else in a song
//! with a chart of its content: the library's, or one fetched in this
//! run; a found song's play whose song is not loaded is refused as a
//! removed song's), the skin it was drawn with looked for;
//! the [`Request`] that watches it (or shows its results), or one the
//! prompt refuses with the reason.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_chart::ChartDigest;
use ddi_ui::state::history::{Plays, Refusal, Replay};
use ddi_ui::state::settings::Settings;

use super::Request;
use super::load::read_chart;

/// The request for kept play `id`: its replay, or its results with
/// `view_results`. Refused (`Request::refused`) when it cannot be
/// replayed.
pub fn request(plays: &Plays, id: &str, view_results: bool) -> Request {
    request_with(
        plays,
        id,
        view_results,
        &crate::sources::fetched::song_by_digest,
    )
}

/// [`request`], `find` naming a song with a chart of a content.
pub fn request_with(
    plays: &Plays,
    id: &str,
    view_results: bool,
    find: &dyn Fn(ChartDigest) -> Option<String>,
) -> Request {
    let refused = |why: Refusal| Request {
        refused: Some(why),
        view_results,
        ..Request::song("", 0, false)
    };
    let got: Rc<RefCell<Option<Result<_, Refusal>>>> = Rc::default();
    let g = got.clone();
    plays.entry(id, move |r| *g.borrow_mut() = Some(r));
    let entry = got
        .borrow_mut()
        .take()
        .unwrap_or(Err(Refusal::HistorySilent));
    let replay = match entry.and_then(|e| Replay::from_entry(&e)) {
        Ok(r) => r,
        Err(e) => return refused(e),
    };
    let key = replay.record.chart.clone();
    // Where the record says; else a song with a chart of its content.
    let mut found = None;
    let mut why = Refusal::MissingSong;
    if let Ok(song) = read_chart(&key.song) {
        match replay.chart(&song) {
            Ok(i) => found = Some((key.song.clone(), i, song)),
            Err(e) => why = e,
        }
    }
    if found.is_none()
        && let Some(other) = find(key.digest)
        && let Ok(song) = read_chart(&other)
        && let Ok(i) = replay.chart(&song)
    {
        found = Some((other, i, song));
    }
    let Some((song_id, chart, song)) = found else {
        return refused(why);
    };
    // The skin it was drawn with (bundled ones ship with the game).
    let settings = replay.settings(&Settings::load());
    if let Some(skin) = replay.skin(&settings, &song.charts[chart].layout)
        && !crate::library::noteskins::all(&crate::library::all_folders())
            .iter()
            .any(|s| s.key() == skin)
    {
        return refused(Refusal::MissingSkin(skin));
    }
    Request {
        replay: Some(Rc::new(replay)),
        view_results,
        // A found song's item held for the replay, as for a play (its
        // prompt, the replay, its results): nothing drops it from the
        // store under it.
        held: crate::sources::fetched::hold(&song_id),
        ..Request::song(&song_id, chart, false)
    }
}

/// Minutes east of UTC at a time (ms since the epoch), as the system
/// keeps the player's time zone (UTC where it cannot be read).
pub fn tz_minutes(ms: f64) -> i32 {
    #[cfg(unix)]
    {
        let t = (ms / 1000.0).floor() as libc::time_t;
        // SAFETY: `localtime_r` writes only into `tm`, which outlives it.
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
        if ok {
            return (tm.tm_gmtoff / 60) as i32;
        }
    }
    #[cfg(windows)]
    if let Some(m) = windows_tz::minutes(ms) {
        return m;
    }
    let _ = ms;
    0
}

/// The system's time zone on Windows (round R4: it was UTC there): the
/// instant as a `FILETIME`, made local by the time zone's rules for its
/// year (`SystemTimeToTzSpecificLocalTimeEx` over the dynamic time zone,
/// daylight saving time as of that instant), the offset the difference.
/// The arithmetic is plain and tested on every system; the system's call
/// itself is proven only where someone runs it on Windows.
#[cfg(any(windows, test))]
mod windows_tz {
    /// 100-nanosecond intervals from 1601-01-01 (a `FILETIME`'s epoch) to
    /// 1970-01-01.
    const UNIX_EPOCH: i64 = 116_444_736_000_000_000;
    /// 100-nanosecond intervals in a minute.
    const MINUTE: i64 = 600_000_000;

    /// `ms` since the Unix epoch as a `FILETIME`'s count (none before
    /// 1601 or past what it holds).
    pub(super) fn filetime(ms: f64) -> Option<u64> {
        if !ms.is_finite() {
            return None;
        }
        let ticks = (ms.floor() as i64).checked_mul(10_000)?;
        u64::try_from(ticks.checked_add(UNIX_EPOCH)?).ok()
    }

    /// Minutes east of UTC between a `FILETIME` in UTC and the same
    /// instant made local, to the nearest minute.
    pub(super) fn offset(utc: u64, local: u64) -> Option<i32> {
        let d = i64::try_from(local).ok()? - i64::try_from(utc).ok()?;
        let m = (d + d.signum() * MINUTE / 2) / MINUTE;
        // No time zone is a day away from UTC.
        i32::try_from(m).ok().filter(|m| m.abs() < 24 * 60)
    }

    #[cfg(windows)]
    pub(super) fn minutes(ms: f64) -> Option<i32> {
        use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
        use windows_sys::Win32::System::Time::{
            DYNAMIC_TIME_ZONE_INFORMATION, FileTimeToSystemTime, GetDynamicTimeZoneInformation,
            SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx,
        };
        const TIME_ZONE_ID_INVALID: u32 = u32::MAX;
        let ft = filetime(ms)?;
        let utc_ft = FILETIME {
            dwLowDateTime: ft as u32,
            dwHighDateTime: (ft >> 32) as u32,
        };
        // SAFETY: each call writes only into the plain structs given,
        // which outlive it; all of them are zeroable C structs.
        unsafe {
            let mut zone: DYNAMIC_TIME_ZONE_INFORMATION = std::mem::zeroed();
            if GetDynamicTimeZoneInformation(&mut zone) == TIME_ZONE_ID_INVALID {
                return None;
            }
            let mut utc: SYSTEMTIME = std::mem::zeroed();
            if FileTimeToSystemTime(&utc_ft, &mut utc) == 0 {
                return None;
            }
            let mut local: SYSTEMTIME = std::mem::zeroed();
            if SystemTimeToTzSpecificLocalTimeEx(&zone, &utc, &mut local) == 0 {
                return None;
            }
            let mut local_ft: FILETIME = std::mem::zeroed();
            if SystemTimeToFileTime(&local, &mut local_ft) == 0 {
                return None;
            }
            let local = (u64::from(local_ft.dwHighDateTime) << 32) | u64::from(local_ft.dwLowDateTime);
            offset(ft, local)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn an_instant_and_its_local_time_give_the_offset() {
            // 1970-01-01 is the epoch's count; 2026-12-09 14:50 UTC.
            assert_eq!(filetime(0.0), Some(UNIX_EPOCH as u64));
            let at = 1_796_827_800_000.0;
            let utc = filetime(at).unwrap();
            assert_eq!(utc, (UNIX_EPOCH + 17_968_278_000_000_000) as u64);
            // Tokyo, Newfoundland's half hour, New York in daylight time.
            let local = |minutes: i64| (utc as i64 + minutes * MINUTE) as u64;
            assert_eq!(offset(utc, local(9 * 60)), Some(540));
            assert_eq!(offset(utc, local(-(3 * 60 + 30))), Some(-210));
            assert_eq!(offset(utc, local(-4 * 60)), Some(-240));
            assert_eq!(offset(utc, utc), Some(0));
            // A local time kept to the millisecond rounds to its minute.
            assert_eq!(offset(utc, local(60) + 9_999), Some(60));
            assert_eq!(offset(utc, local(-60) - 9_999), Some(-60));
            // Nothing a day away; nothing before 1601 or not a number.
            assert_eq!(offset(utc, local(24 * 60)), None);
            assert_eq!(filetime(-12_000_000_000_000.0), None);
            assert_eq!(filetime(f64::NAN), None);
        }
    }
}
