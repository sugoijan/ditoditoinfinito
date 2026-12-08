//! From a room's shared song to its stage's battle plan (round SP,
//! `ddi_battle_plan::share`): every kind of song a room's list holds read
//! as a device reads it, the plan the one a device makes of the same chart;
//! each refusal by its reason; hostile and oversized files refused or
//! planned within the bounds, never a panic.

use ddi_battle_plan::share::{self, Kind, MAX_CHART_BYTES, MAX_PLAN_NOTES, MAX_SONG_CHARTS, Refusal};
use ddi_battle_plan::{PlanRules, plan};
use ddi_chart::Song;
use ddi_library::manifest::{EntryMeta, summarize};
use ddi_room::{ChartKey, Charts, ContentId, MatchRules, SongKey};
use ddi_share_protocol::{ShareFileDoc, ShareSongDoc};

/// A share's song as an upload lists it: `song`'s entry (its chart file
/// named `chart`) as its record, and its files `(path, bytes)`.
fn shared(song: &Song, chart: &str, files: &[(&str, u64)]) -> ShareSongDoc {
    let entry = summarize(
        EntryMeta {
            id: "x".into(),
            title: song.title.clone(),
            chart: chart.into(),
            music: "music.ogg".into(),
            ..Default::default()
        },
        song,
    );
    ShareSongDoc {
        record: ddi_library::share::record_of(&entry, "Pack", 1.0, 2.0),
        files: files
            .iter()
            .map(|(p, b)| ShareFileDoc {
                path: (*p).into(),
                bytes: *b as f64,
                url: String::new(),
            })
            .collect(),
    }
}

fn content(song: &Song, chart: usize) -> ContentId {
    ContentId {
        song: SongKey::new("s1:0000000000000000"),
        chart: ChartKey::new(song.chart_digest(chart).to_string()),
    }
}

fn hosted() -> PlanRules {
    PlanRules::of(&MatchRules::hosted())
}

fn adaptive() -> PlanRules {
    let mut r = MatchRules::hosted();
    r.charts = Charts::Adaptive;
    PlanRules::of(&r)
}

/// The plan from a share whose one file is `bytes` at `path`.
fn from_files(
    doc: &ShareSongDoc,
    path: &str,
    bytes: &[u8],
    content: &ContentId,
    rules: &PlanRules,
) -> Result<ddi_room::live::plan::BattlePlan, Refusal> {
    share::plan_from_share(
        doc,
        &mut |p, max| (p == path).then(|| bytes[..bytes.len().min(max as usize + 1)].to_vec()),
        content,
        rules,
        7,
    )
}

fn beatucada() -> (Vec<u8>, Song) {
    let bytes = include_bytes!("../../../assets/songs/beatucada/Beatucada.ssc").to_vec();
    let song =
        ddi_library::scan::parse_simfile(&String::from_utf8_lossy(&bytes), "ssc").unwrap();
    (bytes, song)
}

/// A simfile: every chart found by its digest, its generated versions
/// too, the plan the one a device makes of it, under As picked and
/// Adaptive's ladder.
#[test]
fn a_simfile_s_plan_is_a_device_s_for_every_chart() {
    let (bytes, song) = beatucada();
    let doc = shared(&song, "Beatucada.ssc", &[("Beatucada.ssc", bytes.len() as u64), ("music.ogg", 9)]);
    let entry = share::entry_of(&doc).unwrap();
    let file = share::chart_file(&doc, &entry).unwrap();
    assert_eq!(file.kind, Kind::Simfile);
    assert!(song.charts.iter().any(|c| c.derivation.is_some()), "a generated version among them");
    for c in 0..song.charts.len() {
        for rules in [hosted(), adaptive()] {
            let got = from_files(&doc, "Beatucada.ssc", &bytes, &content(&song, c), &rules);
            assert_eq!(got, Ok(plan(&song, c, &rules, 7)), "chart {c}");
        }
    }
}

/// A chart found by the digest the room's content names: only as a
/// digest is written (32 lowercase hex digits), the same chart a device
/// finds by its digest; another spelling of the same number names none.
#[test]
fn a_chart_is_found_by_its_digest_as_written() {
    let (_, song) = beatucada();
    for c in 0..song.charts.len() {
        let d = song.chart_digest(c);
        let first = (0..song.charts.len()).find(|&i| song.chart_digest(i) == d);
        assert_eq!(share::chart_of(&song, &d.to_string()), first, "chart {c}");
        assert_eq!(share::chart_with_digest(&song, d), first, "chart {c}");
        let upper = d.to_string().to_uppercase();
        if upper != d.to_string() {
            assert_eq!(share::chart_of(&song, &upper), None, "chart {c}");
        }
        let signed = format!("+{}", &d.to_string()[1..]);
        assert_eq!(share::chart_of(&song, &signed), None);
    }
    assert_eq!(share::chart_of(&song, "7"), None);
    assert_eq!(share::chart_of(&song, ""), None);
}

/// A song whose files sit above its folder is shared under `__up__/`
/// (`ddi_library::share::share_path`): its chart is read there.
#[test]
fn a_chart_named_above_its_folder_is_read_where_the_share_keeps_it() {
    let (bytes, song) = beatucada();
    let doc = shared(&song, "../Beatucada.ssc", &[("__up__/Beatucada.ssc", bytes.len() as u64)]);
    let got = from_files(&doc, "__up__/Beatucada.ssc", &bytes, &content(&song, 2), &hosted());
    assert_eq!(got, Ok(plan(&song, 2, &hosted(), 7)));
}

fn level_notes() -> Vec<(f64, &'static str, &'static str)> {
    (0..64)
        .map(|i| (30.0 + 6.0 * f64::from(i), ["L", "D", "U", "R"][i as usize % 4], "red"))
        .collect()
}

/// FFR levels: in place as text (`.txt`, `.as`) and as the web stores
/// them (`chart.beatbox`); a SWF is a kind the server does not read (its
/// reader inflates up to 256 MiB: `examples/measure.rs`).
#[test]
fn ffr_levels_as_text_and_as_stored_are_read_and_a_swf_is_not() {
    let swf = ddi_library::swf::write_level(&level_notes(), &[0xff, 0xfb, 0x90, 0x64, 1, 2, 3], true);
    let beatbox = ddi_library::swf::read(&swf).unwrap().beatbox.unwrap().to_json();
    let name = "my beatbox.txt";
    let song = ddi_library::ffr::chart_song(ddi_library::path::RelPath::new(name), beatbox.as_bytes(), "t").unwrap();
    let doc = shared(&song, name, &[(name, beatbox.len() as u64)]);
    let entry = share::entry_of(&doc).unwrap();
    assert_eq!(share::chart_file(&doc, &entry).unwrap().kind, Kind::Level);
    assert_eq!(
        from_files(&doc, name, beatbox.as_bytes(), &content(&song, 0), &hosted()),
        Ok(plan(&song, 0, &hosted(), 7))
    );
    let stored = ddi_library::ffr::stored_chart_song(beatbox.as_bytes(), "level_9").unwrap();
    let doc = shared(&stored, "chart.beatbox", &[("chart.beatbox", beatbox.len() as u64)]);
    let entry = share::entry_of(&doc).unwrap();
    assert_eq!(share::chart_file(&doc, &entry).unwrap().kind, Kind::StoredLevel);
    assert_eq!(
        from_files(&doc, "chart.beatbox", beatbox.as_bytes(), &content(&stored, 0), &hosted()),
        Ok(plan(&stored, 0, &hosted(), 7))
    );
    // A level's bound is smaller than a simfile's: its readers keep forty
    // to eighty bytes a byte of the smallest values (`examples/measure.rs`).
    for (name, kind) in [("chart.beatbox", Kind::StoredLevel), ("my beatbox.txt", Kind::Level)] {
        let at = shared(&stored, name, &[(name, share::MAX_LEVEL_BYTES)]);
        let file = share::chart_file(&at, &share::entry_of(&at).unwrap()).unwrap();
        assert_eq!((file.kind, file.max), (kind, share::MAX_LEVEL_BYTES));
        let big = shared(&stored, name, &[(name, share::MAX_LEVEL_BYTES + 1)]);
        assert_eq!(
            share::chart_file(&big, &share::entry_of(&big).unwrap()),
            Err(Refusal::TooLarge { path: name.into(), bytes: share::MAX_LEVEL_BYTES + 1 })
        );
        let zeros = format!(r#"{{"musicFrame":0,"beatBox":[{}0]}}"#, "0,".repeat(share::MAX_LEVEL_BYTES as usize / 2));
        assert_eq!(
            from_files(&at, name, zeros.as_bytes(), &content(&stored, 0), &hosted()).map_err(|e| e.code()),
            Err("too_large"),
            "fetched larger than its bound"
        );
    }
    let in_swf = ddi_library::ffr::chart_song(ddi_library::path::RelPath::new("level_9.swf"), &swf, "t").unwrap();
    let doc = shared(&in_swf, "level_9.swf", &[("level_9.swf", swf.len() as u64)]);
    assert_eq!(
        from_files(&doc, "level_9.swf", &swf, &content(&in_swf, 0), &hosted()),
        Err(Refusal::KindNotRead("an FFR level's SWF".into()))
    );
}

/// The fields of a small Dancing☆Onigiri work of two songs, as the web
/// stores them inline (`StoredWork`'s `fields`).
fn work_fields() -> String {
    use ddi_chart::formats::danoni::{Dos, DosFlags};
    let notes: Vec<String> = (0..32).map(|i| (300 + 60 * i).to_string()).collect();
    let dos = Dos::parse(
        &format!(
            "|musicTitle=A,x$B,y|musicUrl=a.ogg$b.ogg|musicNo=0$1|difData=5,E$5,H|\
             |left_data={}|left2_data={}|",
            notes.join(","),
            notes.join(",")
        ),
        DosFlags::default(),
    );
    let (_, json) = ddi_library::danoni::SharedWork::new(&dos).stored().unwrap();
    format!(r#"{{"music":0,"fields":{}}}"#, &json[10..json.len() - 1])
}

/// A Dancing☆Onigiri work's song stored with its fields is read; one
/// whose work is stored apart (only on the device that imported it) is a
/// kind not read here.
#[test]
fn a_stored_work_is_read_and_one_stored_apart_is_not() {
    let text = work_fields();
    let stored = ddi_library::danoni::StoredWork::parse(&text).unwrap();
    let song = stored.song(None).unwrap();
    let doc = shared(&song, "chart.danoni", &[("chart.danoni", text.len() as u64)]);
    let entry = share::entry_of(&doc).unwrap();
    assert_eq!(share::chart_file(&doc, &entry).unwrap().kind, Kind::StoredWork);
    assert_eq!(
        from_files(&doc, "chart.danoni", text.as_bytes(), &content(&song, 0), &hosted()),
        Ok(plan(&song, 0, &hosted(), 7))
    );
    // Its bound is a work's, smaller than a simfile's.
    let big = shared(&song, "chart.danoni", &[("chart.danoni", share::MAX_WORK_BYTES + 1)]);
    assert_eq!(
        from_files(&big, "chart.danoni", text.as_bytes(), &content(&song, 0), &hosted()).map_err(|e| e.code()),
        Err("too_large")
    );
    let apart = r#"{"music":0,"work":"works/0123456789abcdef"}"#;
    assert!(matches!(
        from_files(&doc, "chart.danoni", apart.as_bytes(), &content(&song, 0), &hosted()),
        Err(Refusal::KindNotRead(_))
    ));
}

/// Each refusal by its reason: no song, the file not listed or not
/// fetched, too large as listed or as fetched, not a chart, a kind not
/// read, no chart of the digest.
#[test]
fn each_refusal_says_its_reason() {
    let (bytes, song) = beatucada();
    let len = bytes.len() as u64;
    let c = content(&song, 0);
    let no_entry = ShareSongDoc {
        record: serde_json::json!({"pack": "x"}),
        files: Vec::new(),
    };
    assert_eq!(from_files(&no_entry, "a", &bytes, &c, &hosted()), Err(Refusal::NoSong));
    let unlisted = shared(&song, "Beatucada.ssc", &[("music.ogg", 9)]);
    assert_eq!(
        from_files(&unlisted, "Beatucada.ssc", &bytes, &c, &hosted()).map_err(|e| e.code()),
        Err("file_missing")
    );
    let listed = shared(&song, "Beatucada.ssc", &[("Beatucada.ssc", len)]);
    assert_eq!(
        from_files(&listed, "elsewhere.ssc", &bytes, &c, &hosted()).map_err(|e| e.code()),
        Err("file_missing"),
        "listed and not fetched"
    );
    let big = shared(&song, "Beatucada.ssc", &[("Beatucada.ssc", MAX_CHART_BYTES + 1)]);
    assert_eq!(
        from_files(&big, "Beatucada.ssc", &bytes, &c, &hosted()),
        Err(Refusal::TooLarge {
            path: "Beatucada.ssc".into(),
            bytes: MAX_CHART_BYTES + 1
        })
    );
    // Listed small, fetched larger than the bound: refused before it is
    // parsed (the reader hands at most one byte more than the bound).
    let lying = shared(&song, "Beatucada.ssc", &[("Beatucada.ssc", 10)]);
    let huge = vec![b' '; MAX_CHART_BYTES as usize + 10];
    assert_eq!(
        from_files(&lying, "Beatucada.ssc", &huge, &c, &hosted()).map_err(|e| e.code()),
        Err("too_large")
    );
    let negative = shared(&song, "Beatucada.ssc", &[("Beatucada.ssc", 0)]);
    let mut doc = negative.clone();
    doc.files[0].bytes = f64::NAN;
    assert_eq!(from_files(&doc, "Beatucada.ssc", &bytes, &c, &hosted()).map_err(|e| e.code()), Err("too_large"));
    let level = shared(&song, "chart.beatbox", &[("chart.beatbox", 3)]);
    assert!(matches!(
        from_files(&level, "chart.beatbox", b"{x", &c, &hosted()),
        Err(Refusal::NotAChart(_))
    ));
    let page = shared(&song, "work.html", &[("work.html", 3)]);
    assert_eq!(
        from_files(&page, "work.html", b"<p>", &c, &hosted()),
        Err(Refusal::KindNotRead(".html".into()))
    );
    let other = ContentId {
        song: c.song.clone(),
        chart: ChartKey::new("0123456789abcdef0123456789abcdef"),
    };
    assert_eq!(from_files(&listed, "Beatucada.ssc", &bytes, &other, &hosted()), Err(Refusal::NoChart));
}

/// A simfile of `charts` dance-single charts of `notes` notes each, a
/// sixteenth apart at `bpm` (four rows of a measure's sixteen a step).
fn simfile(charts: usize, notes: usize, bpm: &str, extra: &str) -> String {
    let mut s = format!("#TITLE:Made;#BPMS:{bpm};{extra}\n");
    let rows = ["1000", "0100", "0010", "0001"];
    for k in 0..charts {
        let mut data = String::new();
        let measures = notes.div_ceil(16).max(1);
        let mut left = notes;
        for m in 0..measures {
            if m > 0 {
                data.push_str(",\n");
            }
            for r in 0..16 {
                data.push_str(if left > 0 { rows[r % 4] } else { "0000" });
                data.push('\n');
                left = left.saturating_sub(1);
            }
        }
        s.push_str(&format!(
            "#NOTES:\n     dance-single:\n     k{k}:\n     Edit:\n     {}:\n     0,0,0,0,0:\n{data};\n",
            1 + k % 19
        ));
    }
    s
}

fn plan_text(text: &str, chart: usize, rules: &PlanRules) -> Result<ddi_room::live::plan::BattlePlan, Refusal> {
    let song = ddi_library::scan::parse_simfile(text, "sm").unwrap();
    let doc = shared(&song, "made.sm", &[("made.sm", text.len() as u64)]);
    from_files(&doc, "made.sm", text.as_bytes(), &content(&song, chart.min(song.charts.len() - 1)), rules)
}

/// The work bounds: more charts than [`MAX_SONG_CHARTS`], more notes than
/// [`MAX_PLAN_NOTES`], a chart past the plan's own bounds (more
/// checkpoints than a room takes) each refused before or after planning
/// as their reasons say.
#[test]
fn the_work_bounds_refuse_too_much() {
    let many = simfile(MAX_SONG_CHARTS + 1, 4, "0=120", "");
    let song = ddi_library::scan::parse_simfile(&many, "sm").unwrap();
    let doc = shared(&song, "made.sm", &[("made.sm", many.len() as u64)]);
    assert_eq!(
        from_files(&doc, "made.sm", many.as_bytes(), &content(&song, 0), &hosted()),
        Err(Refusal::TooMuch("charts"))
    );
    assert_eq!(plan_text(&simfile(1, MAX_PLAN_NOTES + 1, "0=120", ""), 0, &hosted()), Err(Refusal::TooMuch("notes")));
    // 2,049 checkpoints of four beats: a room takes 2,048 at most (found
    // before the chart's seconds are worked out). Each case far within
    // the notes' bound.
    // (Two notes: the first beat's and the last measure's.)
    let sparse = |measures: usize| {
        let mut data = String::from("1000\n0000\n0000\n0000\n");
        for m in 1..measures {
            data.push_str(if m + 1 == measures { ",\n0001\n0000\n0000\n0000\n" } else { ",\n0000\n" });
        }
        format!("#TITLE:Made;#BPMS:0=6000;\n#NOTES:\n dance-single:\n a:\n Edit:\n 9:\n 0,0,0,0,0:\n{data};\n")
    };
    // The last note at beat 8,188: 2,048 checkpoints (to four beats past
    // it); one measure more, 2,049.
    let long = sparse(2_048);
    assert_eq!(plan_text(&long, 0, &hosted()).map(|p| p.checkpoints_us.len()), Ok(2_048));
    let longer = sparse(2_049);
    assert_eq!(
        plan_text(&longer, 0, &hosted()),
        Err(Refusal::Plan(ddi_room::live::PlanProblem::TooLarge))
    );
    // More timing events than the bound.
    let bpms: Vec<String> = (0..=share::MAX_TIMING_EVENTS).map(|k| format!("{}=120", k)).collect();
    assert_eq!(plan_text(&simfile(1, 64, &bpms.join(","), ""), 0, &hosted()), Err(Refusal::TooMuch("timing")));
    let bpms: Vec<String> = (0..share::MAX_TIMING_EVENTS).map(|k| format!("{}=120", k)).collect();
    assert!(plan_text(&simfile(1, 64, &bpms.join(","), ""), 0, &hosted()).is_ok());
    // Notes times checkpoints and events past the plan's work: 10,000
    // notes over 626 checkpoints and 2,000 events; 30,000 over 1,876
    // checkpoints.
    let bpms: Vec<String> = (0..2_000).map(|k| format!("{}=120", k * 4)).collect();
    const { assert!(10_000 * (626 + 2_000) > share::MAX_PLAN_WORK) };
    assert_eq!(plan_text(&simfile(1, 10_000, &bpms.join(","), ""), 0, &hosted()), Err(Refusal::TooMuch("work")));
    assert_eq!(plan_text(&simfile(1, 30_000, "0=120", ""), 0, &hosted()), Err(Refusal::TooMuch("work")));
    // More rungs than Adaptive's ladder may be offered.
    let slots = ["Beginner", "Easy", "Medium", "Hard", "Challenge"];
    let slotted = simfile(25, 16, "0=120", "")
        .split("Edit:")
        .enumerate()
        .map(|(k, part)| if k == 0 { part.to_string() } else { format!("{}:{part}", slots[(k - 1) % 5]) })
        .collect::<String>();
    let song = ddi_library::scan::parse_simfile(&slotted, "sm").unwrap();
    let top = (0..song.charts.len()).max_by_key(|&c| song.charts[c].meter).unwrap();
    let doc = shared(&song, "made.sm", &[("made.sm", slotted.len() as u64)]);
    let go = |rules: &PlanRules| from_files(&doc, "made.sm", slotted.as_bytes(), &content(&song, top), rules);
    assert!(go(&hosted()).is_ok(), "As picked has no ladder");
    // (The hardest Challenge has every chart of a lower slot below it:
    // twenty.)
    assert_eq!(go(&adaptive()), Err(Refusal::TooMuch("rungs")));
}

/// Hostile files within the bounds: junk, every byte value, timing that
/// stops, reverses and races, empty charts, a chart's worth of the largest
/// numbers; each refused or planned, never a panic. (Their costs are
/// measured by `examples/measure.rs`.)
#[test]
fn hostile_files_are_refused_or_planned_never_a_panic() {
    let mut junk = Vec::with_capacity(1 << 20);
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..(1 << 20) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        junk.push(x as u8);
    }
    let texts = vec![
        String::from_utf8_lossy(&junk).into_owned(),
        simfile(3, 400, "0=0.0001,4=99999999,8=-500,12=1e300,16=NaN", "#STOPS:1=1e9,2=-1e9,3=0;#DELAYS:4=1e12;"),
        simfile(3, 400, "0=120", "#WARPS:0=1e9;#SPEEDS:0=1e30=1e30=0;#SCROLLS:0=-1e30;#OFFSET:-1e300;"),
        simfile(2, 0, "0=120", ""),
        simfile(4, 5_000, "0=120,100=240,200=60", "#STOPS:10=0.5,50=1.5;"),
        "#NOTES:dance-single:a:Edit:1:0,0,0,0,0:\n".to_string() + &"1111\n".repeat(200_000) + ";",
    ];
    let (_, dummy) = beatucada();
    for text in &texts {
        // What the share's record says is the uploader's; the bytes are
        // read whatever they are.
        let doc = shared(&dummy, "made.sm", &[("made.sm", text.len() as u64)]);
        let song = ddi_library::scan::parse_simfile(text, "sm").unwrap_or_else(|_| dummy.clone());
        for c in 0..song.charts.len().clamp(1, 4) {
            for rules in [hosted(), adaptive()] {
                let content = if song.charts.is_empty() { content(&dummy, 0) } else { content(&song, c) };
                let _ = from_files(&doc, "made.sm", text.as_bytes(), &content, &rules);
            }
        }
    }
    let doc = shared(&dummy, "made.sm", &[("made.sm", junk.len() as u64)]);
    assert!(from_files(&doc, "made.sm", &junk, &content(&dummy, 0), &hosted()).is_err());
    // The bytes of the bound's size are read and refused or planned too.
    let big = simfile(1, 16, "0=120", "") + &" ".repeat(MAX_CHART_BYTES as usize - 2_000);
    assert!(big.len() as u64 <= MAX_CHART_BYTES);
    assert!(plan_text(&big, 0, &hosted()).is_ok());
}

/// The counts of a simfile's text the bounds read before it is read
/// (`share::census`) are the readers' lexer's own: its tags, the charts
/// they open, their parameters and the commas in them, over the bundled
/// songs and over texts made of every character the lexer treats apart.
#[test]
fn a_simfile_s_census_counts_as_its_reader_lexes() {
    use ddi_chart::formats::msd::{MsdTag, parse_msd, parse_msd_raw};
    let lexed = |tags: &[MsdTag], charts: &[&str]| share::Census {
        tags: tags.len(),
        charts: tags
            .iter()
            .filter(|t| charts.contains(&t.name.trim().to_ascii_uppercase().as_str()))
            .count(),
        params: tags.iter().map(|t| 1 + t.params.len()).sum(),
        commas: tags
            .iter()
            .map(|t| t.name.matches(',').count() + t.params.iter().map(|p| p.matches(',').count()).sum::<usize>())
            .sum(),
    };
    let check = |text: &str| {
        for ext in ["sm", "ssc"] {
            assert_eq!(share::census(text, ext), lexed(&parse_msd(text), &["NOTES", "NOTES2"]), "{text:?}");
        }
        assert_eq!(
            share::census(text, "dwi"),
            lexed(&parse_msd_raw(text), &["SINGLE", "DOUBLE", "COUPLE", "SOLO"]),
            "{text:?}"
        );
    };
    for bytes in [
        &include_bytes!("../../../assets/songs/beatucada/Beatucada.ssc")[..],
        &include_bytes!("../../../assets/songs/into-my-dream/Into My Dream.ssc")[..],
        &include_bytes!("../../../assets/songs/some-things-must/Some Things Must (OutFox Edit).ssc")[..],
        &include_bytes!("../../../assets/songs/sweeteners/Sweeteners.ssc")[..],
    ] {
        let text = String::from_utf8_lossy(bytes);
        check(&text);
        // Far within the bounds.
        let census = share::census(&text, "ssc");
        assert!(census.pieces() < share::MAX_SIMFILE_PIECES / 20, "{census:?}");
        assert!(census.charts < MAX_SONG_CHARTS / 10, "{census:?}");
    }
    // Pieces of what the lexer treats apart, put together at random.
    let pieces = [
        "#", "#", ":", ";", "/", "//", "\\", "\\\\", ",", "\n", "\r", " ", "\t", "NOTES", "notes", " NoTeS2 ", "SINGLE",
        "solo", "\u{3000}", "\u{feff}", "é", "x", "\\#", "\\:", "\\,", "\n#", "\n  #", "#NOTES:", "#SINGLE:", "NOTEDATA",
        "\u{a0}", "NOTE\\S", "\\\u{3000}",
    ];
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..4_000 {
        let mut text = String::new();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        for _ in 0..(x % 40) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            text.push_str(pieces[(x % pieces.len() as u64) as usize]);
        }
        check(&text);
    }
}

/// A shared simfile near the bytes' bound made of the smallest charts
/// (about 123,000) is refused for its charts before it is read; one of
/// junk tags for its pieces.
#[test]
fn a_shared_simfile_of_many_tiny_charts_is_refused() {
    let (_, dummy) = beatucada();
    for (text, why) in [
        ("#NOTES:pump-single::Hard:1::10000;".repeat(MAX_CHART_BYTES as usize / 34), "charts"),
        ("#X;".repeat(MAX_CHART_BYTES as usize / 3), "pieces"),
    ] {
        assert!(text.len() as u64 <= MAX_CHART_BYTES);
        let doc = shared(&dummy, "made.sm", &[("made.sm", text.len() as u64)]);
        assert_eq!(
            from_files(&doc, "made.sm", text.as_bytes(), &content(&dummy, 0), &hosted()),
            Err(Refusal::TooMuch(why))
        );
    }
}

/// Decision 4 of 2026-12-08: a device holds a song someone else shared to
/// the server's bounds before it reads it (`share::check_shared`), by the
/// same constants and the same counting; here under small bounds, so that
/// no file of the real sizes is made.
#[test]
fn a_device_holds_a_shared_song_to_the_servers_bounds() {
    use ddi_battle_plan::share::{Limit, Limits, check_shared, check_shared_with};
    use ddi_library::path::RelPathBuf;
    let small = Limits {
        chart_bytes: 400,
        work_bytes: 200,
        level_bytes: 100,
        song_charts: 3,
        simfile_pieces: 40,
    };
    let path = |p: &str| RelPathBuf::from(p);
    // Each kind's bytes by its own bound.
    for (chart, max) in [
        ("song.ssc", 400usize),
        ("song.sm", 400),
        ("chart.beatbox", 100),
        ("work.danoni", 200),
    ] {
        let p = path(chart);
        let kind = share::kind_of(&p);
        assert!(kind.is_ok(), "{chart}: {kind:?}");
        assert_eq!(check_shared_with(&small, &p, &vec![b' '; max]), Ok(()), "{chart}");
        assert_eq!(check_shared_with(&small, &p, &vec![b' '; max + 1]), Err(Limit::Bytes), "{chart}");
    }
    // A simfile's charts and pieces, counted from its text.
    let charts = "#NOTES:dance-single::Hard:1::1000;".repeat(4);
    let pieces = "#X;".repeat(21);
    let fine = "#TITLE:a;#NOTES:dance-single::Hard:1::1000;";
    let sm = path("song.sm");
    assert_eq!(check_shared_with(&small, &sm, charts.as_bytes()), Err(Limit::Charts));
    assert_eq!(check_shared_with(&small, &sm, pieces.as_bytes()), Err(Limit::Pieces));
    assert_eq!(check_shared_with(&small, &sm, fine.as_bytes()), Ok(()));
    // A kind the server does not read is left to the device's reader.
    assert_eq!(check_shared_with(&small, &path("song.xyz"), &[b' '; 1000]), Ok(()));
    // The real bounds are the server's, and say what its refusals say.
    assert_eq!(check_shared(&sm, fine.as_bytes()), Ok(()));
    let many = "#NOTES:pump-single::Hard:1::10000;".repeat(MAX_SONG_CHARTS + 1);
    assert_eq!(check_shared(&sm, many.as_bytes()), Err(Limit::Charts));
    let (_, dummy) = beatucada();
    let doc = shared(&dummy, "made.sm", &[("made.sm", many.len() as u64)]);
    let refused = from_files(&doc, "made.sm", many.as_bytes(), &content(&dummy, 0), &hosted());
    assert_eq!(refused.err().and_then(|r| r.limit()), Some(Limit::Charts));
    let refused = Refusal::TooLarge { path: "x".into(), bytes: 1 };
    assert_eq!(refused.limit(), Some(Limit::Bytes));
    assert_eq!(Refusal::TooMuch("pieces").limit(), Some(Limit::Pieces));
    assert_eq!(Refusal::NoChart.limit(), None);
    assert_eq!(Limits::SHARED.chart_bytes, MAX_CHART_BYTES);
}

/// Every bundled song is within the bounds a shared song is held to: a
/// bundled song added to a room is read by the others as any shared one.
#[cfg(not(target_os = "wasi"))]
#[test]
fn every_bundled_song_is_within_the_shared_bounds() {
    use ddi_battle_plan::share::{Limits, check_shared};
    use ddi_library::path::RelPathBuf;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs");
    let mut read = 0;
    for folder in std::fs::read_dir(&dir).unwrap() {
        let folder = folder.unwrap().path();
        for file in std::fs::read_dir(&folder).unwrap() {
            let file = file.unwrap().path();
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext != "ssc" && ext != "sm" {
                continue;
            }
            let bytes = std::fs::read(&file).unwrap();
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let chart = RelPathBuf::from(name.as_str());
            assert_eq!(check_shared(&chart, &bytes), Ok(()), "{name}");
            let text = ddi_library::pack::decode_text(&bytes);
            let song = ddi_library::scan::parse_simfile(&text, &ext).unwrap();
            assert_eq!(Limits::SHARED.check_song(&song), Ok(()), "{name}");
            read += 1;
        }
    }
    assert!(read >= 4, "{read} bundled songs");
}
