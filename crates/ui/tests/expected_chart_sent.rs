//! The chart a web play's expectation is made of (`state::expected`) goes
//! to the worker as text: written alone by the `.ssc` writer
//! (`ratings::rating_simfile`), read there again, and refused where the
//! digest is not the one asked for. So a chart the writer cannot carry
//! whole would have no expectation on the web alone. What it carries:
//! every bundled chart, and small made-up ones (of nobody's song) for
//! each thing a simfile, a DWI file or an FFR level can say. What it does
//! not: [`NOT_CARRIED`].

use std::path::Path;

use ddi_chart::Song;
use ddi_chart::formats::{dwi, ffr, sm};
use ddi_rating::expected_parts;
use ddi_ui::state::expected;
use ddi_ui::state::ratings::rating_simfile;

/// What the worker makes of `song`'s chart `chart` against what the page
/// would: none where both agree, else what differs.
fn sent(song: &Song, chart: usize) -> Option<String> {
    let asked = song.chart_digest(chart);
    let (text, written) = rating_simfile(song, &[chart]);
    assert_eq!(written, [(chart, asked)]);
    let back = match sm::parse_simfile(&text, "ssc") {
        Ok(back) => back,
        Err(e) => return Some(format!("does not read: {e}")),
    };
    if back.charts.len() != 1 {
        return Some(format!("{} charts read", back.charts.len()));
    }
    if back.chart_digest(0) == asked {
        return None;
    }
    let (a, b) = (&song.charts[chart], &back.charts[0]);
    if a.notes != b.notes {
        return Some(format!("notes {:?} read {:?}", a.notes, b.notes));
    }
    let (a, b) = (a.timing(song), b.timing(&back));
    Some(format!("timing {a:?} read {b:?}"))
}

#[test]
fn every_bundled_chart_reads_as_the_one_asked_for() {
    let songs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs");
    let mut charts = 0;
    for dir in std::fs::read_dir(songs).unwrap() {
        for file in std::fs::read_dir(dir.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "ssc") {
                continue;
            }
            let mut song = sm::parse_ssc(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let originals = song.charts.len();
            // As the library has them, the generated versions too.
            song.add_chart_versions();
            for chart in 0..song.charts.len() {
                let what = sent(&song, chart);
                // A generated version is sent as a chart of its own, which
                // its digest tells from it: none is asked for
                // (`expected::may_read`).
                if chart < originals {
                    assert_eq!(what, None, "{} chart {chart}", path.display());
                    charts += 1;
                } else {
                    assert!(!expected::may_read(&song, chart));
                }
            }
        }
    }
    assert!(charts >= 20, "{charts} bundled charts");
}

/// Four measures of plain notes, for a case about its timing.
const NOTES: &str = "1000\n0100\n0010\n0001\n,\n1001\n0000\n0110\n0000\n,\n2000\n0100\n3000\n0001\n,\n1000\n0100\n0010\n0001\n";

/// An `.ssc` of one Single chart: `song` and `chart` its further tags.
fn ssc(song: &str, chart: &str, notes: &str) -> Song {
    of_type("dance-single", song, chart, notes)
}

fn of_type(steps_type: &str, song: &str, chart: &str, notes: &str) -> Song {
    let bpms = if song.contains("#BPMS") {
        ""
    } else {
        "#BPMS:0=120;\n"
    };
    sm::parse_ssc(&format!(
        "#VERSION:0.83;\n#TITLE:Made up;\n#MUSIC:m.ogg;\n#OFFSET:-0.123;\n{bpms}{song}\n\
         #NOTEDATA:;\n#STEPSTYPE:{steps_type};\n#DIFFICULTY:Hard;\n#METER:9;\n{chart}\n\
         #NOTES:\n{notes};\n"
    ))
    .unwrap()
}

/// A `.sm` of one Single chart, `song` its timing.
fn sm_of(song: &str, notes: &str) -> Song {
    sm::parse_sm(&format!(
        "#TITLE:Made up;\n#MUSIC:m.ogg;\n#OFFSET:0.05;\n{song}\n\
         #NOTES:\n dance-single:\n made up:\n Hard:\n 9:\n 0,0,0,0,0:\n{notes};\n"
    ))
    .unwrap()
}

/// A measure of `rows` rows of a Single chart, empty but for `at`.
fn measure(rows: usize, at: &[(usize, &str)]) -> String {
    (0..rows)
        .map(|r| {
            at.iter()
                .find(|(k, _)| *k == r)
                .map_or("0000", |(_, row)| *row)
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// The made-up charts, each by what it is about.
fn made_up() -> Vec<(&'static str, Song)> {
    let mut all = vec![
        ("plain", ssc("", "", NOTES)),
        (
            "every note kind",
            ssc(
                "",
                "",
                "1000\n0200\n0040\n000M\n,\nL000\n0300\n0030\n000F\n,\nK000\n0000\n0000\n0000\n",
            ),
        ),
        (
            "notes inside a hold",
            ssc(
                "",
                "",
                "2000\n1000\nM000\n3000\n,\n2000\n4000\n3000\n3000\n",
            ),
        ),
        (
            "a hold never ended",
            ssc("", "", "2100\n0000\n0010\n0000\n"),
        ),
        ("no notes", ssc("", "", "0000\n0000\n0000\n0000\n")),
        (
            "nothing between the commas",
            ssc(
                "",
                "",
                "1000\n0000\n0000\n0000\n,,\n0100\n0000\n0000\n0000\n,\n,\n0001\n0000\n0000\n0000\n",
            ),
        ),
        (
            "192nds",
            ssc(
                "",
                "",
                &measure(
                    192,
                    &[(0, "1000"), (1, "0100"), (17, "0010"), (191, "0001")],
                ),
            ),
        ),
        (
            "twelfths and 48ths",
            ssc(
                "",
                "",
                &format!(
                    "{},\n{}",
                    measure(12, &[(1, "1000"), (5, "0100")]),
                    measure(48, &[(1, "1000"), (47, "0100")])
                ),
            ),
        ),
        (
            "rows of no note's length",
            ssc(
                "",
                "",
                &measure(7, &[(0, "1000"), (1, "0100"), (2, "2000"), (6, "3000")]),
            ),
        ),
        (
            "keysounds",
            ssc(
                "#KEYSOUNDS:a.ogg,b.ogg;",
                "",
                "1[0]000\n01[1]00\n002[0]0\n0030\n",
            ),
        ),
        (
            "attacks on notes",
            ssc("", "", "1{drunk:2.5}000\n0A00\n0010\n0001\n"),
        ),
        (
            "attacks on notes, one parameter",
            ssc("", "", "1{drunk}000\n0A00\n0010\n0001\n"),
        ),
        (
            "the song's and the chart's attacks",
            ssc(
                "#ATTACKS:TIME=1.5:LEN=2:MODS=drunk;",
                "#ATTACKS:TIME=3:LEN=1:MODS=*2 tipsy;",
                NOTES,
            ),
        ),
        (
            "background and foreground changes",
            ssc(
                "#BGCHANGES:0=a.avi=1=0=0=1,8=b:c.avi=1=0=0=1;\n#FGCHANGES:4=x.lua;",
                "",
                NOTES,
            ),
        ),
        (
            "text to escape",
            ssc(
                "#ARTIST:a\\:b\\;c\\#d \\\\ // no;",
                "#CHARTNAME:x\\:y;\n#DESCRIPTION:\\#1;\n#CREDIT:\\\\;",
                NOTES,
            ),
        ),
        (
            "tags of its own",
            ssc(
                "#ORIGIN:here:there;",
                "#MUSIC:other.ogg;\n#RADARVALUES:0,0;",
                NOTES,
            ),
        ),
        ("stops", ssc("#STOPS:2=0.5,4=0.333333;", "", NOTES)),
        ("delays", ssc("#DELAYS:2=0.5,4.333333=0.1;", "", NOTES)),
        (
            "a stop, a delay and a warp on one beat",
            ssc("#STOPS:4=0.5;\n#DELAYS:4=0.25;\n#WARPS:4=2;", "", NOTES),
        ),
        ("warps", ssc("#WARPS:2=1,4.5=0.020833,8=3;", "", NOTES)),
        ("two warps on one beat", ssc("#WARPS:2=1,2=3;", "", NOTES)),
        ("fakes", ssc("#FAKES:2=1,4.5=0.5;", "", NOTES)),
        (
            "speeds and scrolls",
            ssc(
                "#SPEEDS:0=1=0=0,4=0.5=2=0,8=2=1.5=1;\n#SCROLLS:0=1,4=-1.25,8=0;",
                "",
                NOTES,
            ),
        ),
        (
            "tick counts, combos, signatures, labels",
            ssc(
                "#TICKCOUNTS:0=4,8=0;\n#COMBOS:0=1,4=2=3;\n#TIMESIGNATURES:0=4=4,4=3=4;\n#LABELS:0=a,4=b;",
                "",
                NOTES,
            ),
        ),
        (
            "a BPM of all its digits",
            ssc("#BPMS:0=133.3333333333333,4=0.1,5=1234567.891;", "", NOTES),
        ),
        ("no BPM at beat 0", ssc("#BPMS:4=150;", "", NOTES)),
        (
            "a stop before beat 0",
            ssc("#STOPS:-1=0.5,2=0.25;", "", NOTES),
        ),
        (
            "a negative BPM",
            ssc("#BPMS:0=120,4=-120,6=120;", "", NOTES),
        ),
        ("a negative stop", ssc("#STOPS:4=-0.5;", "", NOTES)),
        (
            "split timing",
            ssc(
                "#STOPS:2=0.5;",
                "#OFFSET:0.4;\n#BPMS:0=90,4=180;\n#STOPS:6=1;\n#WARPS:8=2;\n#SPEEDS:0=1=0=0;",
                NOTES,
            ),
        ),
        (
            "split timing, no BPMs of its own",
            ssc("#STOPS:2=0.5;", "#WARPS:8=2;", NOTES),
        ),
        (
            "an offset of its own alone",
            ssc("#STOPS:2=0.5;", "#OFFSET:0.4;", NOTES),
        ),
        (
            ".sm stops and BPMs",
            sm_of("#BPMS:0=120,4=240;\n#STOPS:2=0.5,4=0,6=0.1;", NOTES),
        ),
        (
            ".sm stops before beat 0",
            sm_of("#BPMS:-4=100,0=120;\n#STOPS:-2=0.5,2=0.5;", NOTES),
        ),
        (
            ".sm a negative BPM",
            sm_of("#BPMS:0=120,4=-240,6=120;", NOTES),
        ),
        (
            ".sm a negative BPM to the end",
            sm_of("#BPMS:0=120,8=-120;", NOTES),
        ),
        (
            ".sm a negative BPM from the start",
            sm_of("#BPMS:0=-120,4=120;", NOTES),
        ),
        (
            ".sm a negative stop",
            sm_of("#BPMS:0=120;\n#STOPS:4=-1,8=0.25;", NOTES),
        ),
        (
            ".sm an endless BPM",
            sm_of("#BPMS:0=120,4=99999999,6=120;", NOTES),
        ),
        (
            ".sm an endless BPM to the end",
            sm_of("#BPMS:0=120,8=99999999;", NOTES),
        ),
        (
            ".sm an endless BPM to the end, a stop in it",
            sm_of("#BPMS:0=120,8=99999999;\n#STOPS:12=1;", NOTES),
        ),
        (".sm no BPM", sm_of("", NOTES)),
        (
            ".sm combos, which it does not read",
            sm_of("#BPMS:0=120;\n#COMBOS:0=2;", NOTES),
        ),
        (
            "a hold shorter than a 192nd",
            ssc(
                "",
                "",
                &measure(768, &[(4, "2000"), (5, "3000"), (100, "0100")]),
            ),
        ),
        (
            "a note on a hold's end's 192nd",
            ssc(
                "",
                "",
                &measure(768, &[(0, "2000"), (100, "3000"), (101, "1000")]),
            ),
        ),
    ];
    for steps_type in [
        "dance-single",
        "dance-solo",
        "dance-double",
        "dance-couple",
        "dance-routine",
        "dance-threepanel",
        "pump-single",
        "pump-halfdouble",
        "pump-double",
        "pump-couple",
        "pump-routine",
        "techno-single4",
        "techno-single5",
        "techno-single8",
        "techno-double4",
        "techno-double5",
        "techno-double8",
        "kb7-single",
        "ez2-single",
        "ez2-double",
        "ez2-real",
        "para-single",
        "para",
        "ds3ddx-single",
        "bm-single5",
        "bm-versus5",
        "bm-double5",
        "bm-single7",
        "bm-versus7",
        "bm-double7",
        "maniax-single",
        "maniax-double",
        "pnm-five",
        "pnm-nine",
        "lights-cabinet",
        "kickbox-human",
        "kickbox-quadarm",
        "kickbox-insect",
        "kickbox-arachnid",
        "of-nobody",
    ] {
        // Sixteen columns, of which the reader takes the type's.
        let notes = "1010101010101010\n0101010101010101\n2000000000000000\n3000000000000000\n";
        all.push((steps_type, of_type(steps_type, "", "", notes)));
    }
    all.push((
        "a DWI file",
        dwi::parse_dwi(
            "#TITLE:Made up;\n#BPM:120;\n#GAP:250;\n#CHANGEBPM:16=140,32=90;\n#FREEZE:24=500;\n\
             #SINGLE:MANIAC:9:8!82040602<46>0`2468`[13579]0(8!84)6;\n",
        )
        .unwrap(),
    ));
    let level = |text: &str, info: ffr::LevelInfo| {
        ffr::song_from_beatbox(&ffr::parse_beatbox_text(text).unwrap(), &info).unwrap()
    };
    all.push((
        "an FFR level",
        level(
            r#"[[30,"L","red"],[31,"D","blue",1041],[45,"U"],[45,"R","green"],[3000,"L"]]"#,
            ffr::LevelInfo {
                music_frame: 7,
                ..Default::default()
            },
        ),
    ));
    all.push((
        "an FFR level, a note before its music",
        level(
            r#"[[-15,"L"],[30,"R"]]"#,
            ffr::LevelInfo {
                sync: -3,
                ..Default::default()
            },
        ),
    ));
    all
}

/// The made-up charts that are read back as others: a web play of one has
/// no expectation, and says so in the log.
///
/// - An "endless" BPM (past StepMania's 9,999,999) never left again:
///   `#BPMS:0=120,8=99999999;`. It reads as a warp to the end with the BPM
///   kept, so that what is written says both and reads as two warps.
/// - Rows denser than 192nds, two of them on one of our ticks: a hold
///   whose head and end meet there is written with no end, and is gone; a
///   note where a hold of its lane ends is written as the end alone.
const NOT_CARRIED: [&str; 4] = [
    ".sm an endless BPM to the end",
    ".sm an endless BPM to the end, a stop in it",
    "a hold shorter than a 192nd",
    "a note on a hold's end's 192nd",
];

#[test]
fn a_chart_reads_as_the_one_asked_for_but_for_those_known() {
    let mut not = Vec::new();
    for (what, song) in made_up() {
        assert_eq!(song.charts.len(), 1, "{what}");
        match sent(&song, 0) {
            Some(why) => {
                eprintln!("{what}: {why}\n");
                not.push(what);
            }
            // The same chart, so the same expectation.
            None if expected::may_read(&song, 0) => {
                let (text, _) = rating_simfile(&song, &[0]);
                let back = sm::parse_simfile(&text, "ssc").unwrap();
                let made = expected_parts(&back, 0, &expected::bounds(&song, 0));
                let made = made.map(|e| e.levels).map_err(expected::Missing::Outside);
                assert_eq!(made, expected::make(&song, 0), "{what}");
            }
            None => {}
        }
    }
    assert_eq!(not, NOT_CARRIED);
}
