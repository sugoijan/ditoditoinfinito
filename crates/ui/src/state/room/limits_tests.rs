//! A song someone else shared held to the server's bounds on this device
//! (decision 4 of 2026-12-08): the check both shells call, under small
//! bounds so that no file of the real sizes is made; each reason said.

use super::*;
use ddi_library::path::RelPathBuf;

fn small() -> Limits {
    Limits {
        chart_bytes: 300,
        work_bytes: 200,
        level_bytes: 100,
        song_charts: 3,
        simfile_pieces: 40,
    }
}

#[test]
fn each_bound_refuses_with_its_reason_before_the_song_is_read() {
    let sm = RelPathBuf::from("song.sm");
    let over = |text: &str| check_chart_with(&small(), &sm, text.as_bytes());
    assert_eq!(
        over(&" ".repeat(301)),
        Err(LoadFailure::OverLimit(Limit::Bytes))
    );
    assert_eq!(
        over(&"#NOTES:dance-single::Hard:1::1000;".repeat(4)),
        Err(LoadFailure::OverLimit(Limit::Charts))
    );
    assert_eq!(
        over(&"#X;".repeat(21)),
        Err(LoadFailure::OverLimit(Limit::Pieces))
    );
    assert_eq!(over("#TITLE:a;#NOTES:dance-single::Hard:1::1000;"), Ok(()));
    // A stored work's and a level's bytes by their own bounds.
    let work = RelPathBuf::from("w.danoni");
    assert_eq!(check_chart_with(&small(), &work, &[b' '; 200]), Ok(()));
    assert_eq!(
        check_chart_with(&small(), &work, &[b' '; 201]),
        Err(LoadFailure::OverLimit(Limit::Bytes))
    );
    // The real bounds take an ordinary simfile; a song read is held to
    // the charts it may make.
    let fine = "#TITLE:a;#NOTES:dance-single::Hard:1::1000;";
    assert_eq!(check_chart(&sm, fine.as_bytes()), Ok(()));
    let song = ddi_library::scan::parse_simfile(fine, "sm").unwrap();
    assert_eq!(check_song(&song), Ok(()));
    assert_eq!(
        library_song_limit(&sm, fine.as_bytes(), Some(&song)),
        Ok(())
    );
    let many =
        "#NOTES:dance-single::Hard:1::1000;".repeat(ddi_battle_plan::share::MAX_SONG_CHARTS + 1);
    assert_eq!(
        library_song_limit(&sm, many.as_bytes(), None),
        Err(Limit::Charts)
    );
}

/// Round R4 (B2): a library song's chart file is held to its kind's
/// bound by its path, a stored FFR level's and a Dancing☆Onigiri work's
/// too (the web checked a simfile's alone), at the real bounds.
#[test]
fn a_library_level_or_work_over_its_bound_is_refused_by_its_path() {
    use ddi_battle_plan::share::{MAX_LEVEL_BYTES, MAX_WORK_BYTES};
    let level = RelPathBuf::from(format!("Levels/1/{}", ddi_library::ffr::STORED_CHART));
    let work = RelPathBuf::from(format!("work.{}", ddi_library::danoni::STORED_EXT));
    for (chart, most) in [(&level, MAX_LEVEL_BYTES), (&work, MAX_WORK_BYTES)] {
        let at = vec![b' '; most as usize];
        assert_eq!(library_song_limit(chart, &at, None), Ok(()), "{chart:?}");
        let over = vec![b' '; most as usize + 1];
        assert_eq!(library_song_limit(chart, &over, None), Err(Limit::Bytes), "{chart:?}");
    }
}

#[test]
fn the_room_is_told_the_reason_and_each_is_worded() {
    for limit in [Limit::Bytes, Limit::Charts, Limit::Pieces] {
        let problem = load_problem_of(&LoadFailure::OverLimit(limit));
        assert_eq!(problem, LoadProblem::OverLimit(limit));
        assert_eq!(LoadProblem::from_code(problem.code()), Some(problem));
        assert!(problem.code().len() <= ddi_room::Loading::MAX_CODE);
    }
    assert_eq!(
        load_problem_of(&LoadFailure::NoSong),
        LoadProblem::Unreadable
    );
    let texts = |f: &dyn Fn(Limit) -> String| {
        let t: BTreeSet<String> = [Limit::Bytes, Limit::Charts, Limit::Pieces]
            .into_iter()
            .map(f)
            .collect();
        assert_eq!(t.len(), 3, "{t:?}");
    };
    texts(&|l| LoadFailure::OverLimit(l).text().into());
    texts(&|l| crate::screens::room::load_problem_text(LoadProblem::OverLimit(l)).into());
    texts(&|l| crate::screens::room::refusal_text(&Refusal::OverLimit(l)).into());
}
