//! The library on generated folder trees and zips in a scratch folder.

use super::*;

const SM: &str = "#TITLE:Song;#ARTIST:Me;#MUSIC:song.ogg;#BANNER:bn.png;#OFFSET:0;\
    #BPMS:0=120;#NOTES:dance-single:x:Easy:3:0,0,0,0,0:1000\n0100\n0010\n0001\n;";

pub(crate) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("ddi-library-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(root: &Path, files: &[(&str, &[u8])]) {
    for (p, data) in files {
        let path = root.join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
    }
}

/// A zip of stored entries.
pub(crate) fn zip(path: &Path, files: &[(&str, &[u8])]) {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let crc = ddi_library::zip::crc32(data);
        let offset = out.len() as u32;
        let header = |sig: u32, central: bool| {
            let mut h = sig.to_le_bytes().to_vec();
            if central {
                h.extend(20u16.to_le_bytes());
            }
            h.extend(20u16.to_le_bytes());
            h.extend(0x0800u16.to_le_bytes()); // UTF-8 names
            h.extend(0u16.to_le_bytes()); // stored
            h.extend([0; 4]); // time, date
            h.extend(crc.to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes());
            if central {
                h.extend([0; 6]); // comment, disk, internal attributes
                h.extend([0; 4]); // external attributes
                h.extend(offset.to_le_bytes());
            }
            h.extend(name.as_bytes());
            h
        };
        out.extend(header(0x0403_4b50, false));
        out.extend_from_slice(data);
        central.extend(header(0x0201_4b50, true));
    }
    let at = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0; 4]);
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    std::fs::write(path, out).unwrap();
}

/// [`scan_all`] to its end.
fn scan(
    folders: &[PathBuf],
    cache: Option<&Cache>,
    force: &[PathBuf],
) -> (Vec<LibSong>, Report, Cache) {
    let force = Force {
        folders: force.to_vec(),
        packs: Vec::new(),
    };
    scan_all(folders, cache, &force, &|| false).unwrap_or_else(|_| panic!("superseded"))
}

fn ids(songs: &[LibSong]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = songs
        .iter()
        .map(|s| (s.pack.clone(), s.entry.title.clone()))
        .collect();
    v.sort();
    v
}

#[test]
fn a_stepmania_folder_with_a_zip_lists_as_the_web_imports() {
    let root = scratch("stepmania");
    write(
        &root,
        &[
            ("Songs/Pack/cover.PNG", b"pack cover"),
            ("Songs/Pack/Song A/a.sm", SM.as_bytes()),
            // Named in other cases than the simfile writes them.
            ("Songs/Pack/Song A/Song.OGG", b"music"),
            ("Songs/Pack/Song A/BN.png", b"img"),
            (
                "Songs/Pack/Song B/b.ssc",
                SM.replace("Song;", "B;").as_bytes(),
            ),
            ("Songs/Pack/Song B/song.ogg", b"music"),
            ("Songs/Pack/Song B/.DS_Store", b"x"),
            ("RandomMovies/m.avi", b"avi"),
        ],
    );
    zip(
        &root.join("Songs/Zipped.zip"),
        &[
            ("Zipped/cover.jpg", b"zip cover"),
            ("Zipped/Z/z.sm", SM.replace("Song;", "Z;").as_bytes()),
            ("Zipped/Z/song.ogg", b"music"),
            ("Zipped/Z/bn.png", b"img"),
        ],
    );
    let (songs, report, _) = scan(std::slice::from_ref(&root), None, &[]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert!(report.missing.is_empty(), "{:?}", report.missing);
    assert_eq!(
        ids(&songs),
        vec![
            ("Pack".into(), "B".into()),
            ("Pack".into(), "Song".into()),
            ("Zipped".into(), "Z".into()),
        ]
    );
    // The web's ids for the same pack.
    let a = songs.iter().find(|s| s.entry.title == "Song").unwrap();
    assert_eq!(a.entry.id, pack::song_id("Pack", "Pack/Song A"));
    assert_eq!(a.entry.music, "Song.OGG");
    assert_eq!(
        a.pack_banner.as_deref().map(RelPath::as_str),
        Some("Pack/cover.PNG")
    );
    assert_eq!(
        a.root_source(a.pack_banner.as_deref().unwrap()),
        root.join("Songs")
            .join("Pack")
            .join("cover.PNG")
            .display()
            .to_string()
    );
    assert_eq!(
        a.source(a.entry.banner.as_deref().unwrap()),
        root.join("Songs")
            .join("Pack")
            .join("Song A")
            .join("BN.png")
            .display()
            .to_string()
    );
    let z = songs.iter().find(|s| s.zip).unwrap();
    assert_eq!(z.entry.id, pack::song_id("Zipped", "Zipped/Z"));
    assert_eq!(
        z.source("bn.png"),
        format!(
            "zip:{}!Zipped/Z/bn.png",
            root.join("Songs").join("Zipped.zip").display()
        )
    );
    assert_eq!(
        z.pack_banner.as_deref().map(RelPath::as_str),
        Some("Zipped/cover.jpg")
    );
    assert_eq!(
        z.root_source(z.pack_banner.as_deref().unwrap()),
        format!("zip:{}!Zipped/cover.jpg", z.root.display())
    );
    // The zip's files read in place.
    let r = ZipReader::open(&z.root, &legacy_text).unwrap();
    assert_eq!(r.read(&z.rooted("song.ogg")).unwrap(), b"music");
}

/// A song's lyrics, jacket, CD title, preview and chart music are found
/// in place; a Korean simfile reads; a background named with a comma
/// resolves.
#[test]
fn format_extras_are_found_in_place() {
    let root = scratch("extras");
    let ssc = "#VERSION:0.83;#TITLE:사랑의 노래;#MUSIC:song.ogg;#JACKET:art.png;\
               #CDTITLE:logo.png;#PREVIEW:cut.ogg;#BPMS:0=120;\
               #BGCHANGES:0=a,b.png=1=0=0=1;\n\
               #NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Easy;#METER:1;\
               #MUSIC:easy.ogg;#NOTES:\n1000\n0000\n0000\n0000\n;\n";
    let (euc_kr, _, _) = encoding_rs::EUC_KR.encode(ssc);
    write(
        &root,
        &[
            ("Pack/S/s.ssc", &euc_kr),
            ("Pack/S/song.ogg", b"music"),
            ("Pack/S/easy.ogg", b"easy"),
            ("Pack/S/cut.ogg", b"cut"),
            ("Pack/S/art.png", b"img"),
            ("Pack/S/logo.png", b"img"),
            ("Pack/S/a,b.png", b"img"),
            ("Pack/S/lyrics.lrc", b"[00:01]la"),
        ],
    );
    let (songs, report, _) = scan(std::slice::from_ref(&root), None, &[]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let s = &songs[0];
    let e = &s.entry;
    assert_eq!(e.title, "사랑의 노래");
    assert_eq!(e.jacket.as_deref().map(RelPath::as_str), Some("art.png"));
    assert_eq!(e.cd_title.as_deref().map(RelPath::as_str), Some("logo.png"));
    assert_eq!(e.lyrics.as_deref().map(RelPath::as_str), Some("lyrics.lrc"));
    assert_eq!(e.preview.as_deref().map(RelPath::as_str), Some("cut.ogg"));
    assert_eq!(e.music_for(0), "easy.ogg");
    assert_eq!(e.bg_images, vec!["a,b.png"]);
    assert_eq!(
        s.source(e.jacket.as_deref().unwrap()),
        root.join("Pack")
            .join("S")
            .join("art.png")
            .display()
            .to_string()
    );
}

/// A silent 16-bit mono WAV of `seconds` at 48 kHz.
pub(crate) fn wav(seconds: f64) -> Vec<u8> {
    let frames = (seconds * 48_000.0) as u32;
    let mut w = b"RIFF".to_vec();
    w.extend((36 + frames * 2).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(48_000u32.to_le_bytes());
    w.extend(96_000u32.to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend((frames * 2).to_le_bytes());
    w.resize(w.len() + frames as usize * 2, 0);
    w
}

/// A play of a chart with its own music plays that music; its lyrics
/// are on the song it plays.
#[test]
fn a_play_reads_its_charts_music_and_the_lyrics() {
    let root = scratch("chart-music");
    let ssc = "#VERSION:0.83;#TITLE:M;#MUSIC:song.wav;#BPMS:0=120;\n\
               #NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Easy;#METER:1;\
               #MUSIC:easy.wav;#NOTES:\n1000\n0000\n0000\n0000\n;\n\
               #NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Hard;#METER:9;\
               #NOTES:\n1000\n0000\n0000\n0000\n;\n";
    write(
        &root,
        &[
            // A pack of its own: the song's id is made from its pack and
            // folder, and tests that register songs run side by side.
            ("Lyrics/S/s.ssc", ssc.as_bytes()),
            ("Lyrics/S/song.wav", &wav(3.0)),
            ("Lyrics/S/easy.wav", &wav(1.0)),
            ("Lyrics/S/words.lrc", b"[00:00.50]hello"),
        ],
    );
    let (songs, report, _) = scan(std::slice::from_ref(&root), None, &[]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    register_for_tests(&songs);
    let id = songs[0].entry.id.clone();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let load = |chart| {
        crate::play::load::load_with(&id, chart, 48_000, false, false, None, &cancel).unwrap()
    };
    let easy = load(Some(0));
    assert!(
        (easy.music.duration() - 1.0).abs() < 0.01,
        "{}",
        easy.music.duration()
    );
    let hard = load(Some(1));
    assert!((hard.music.duration() - 3.0).abs() < 0.01);
    assert!((load(None).music.duration() - 3.0).abs() < 0.01);
    let lyrics: Vec<&str> = hard
        .song
        .effects
        .iter()
        .filter(|e| e.kind == ddi_chart::formats::lrc::LYRIC_EVENT)
        .map(|e| e.fields[0].as_str())
        .collect();
    assert_eq!(lyrics, ["hello"]);
}

/// A StepMania root's `RandomMovies` play behind a song without changes
/// (its pack's folder before the top one, StepMania's four extensions),
/// and a change naming a file the song lacks finds it in the shared
/// folders, as the web's import finds it in the library
/// (`docs/plans/phase-8-gaps.md`, step 1).
#[test]
fn random_movies_and_shared_files_come_from_the_stepmania_root() {
    let root = scratch("random-movies");
    let plain = "#TITLE:Plain;#MUSIC:song.wav;#OFFSET:0;#BPMS:0=120;\n\
                 #NOTES:dance-single:x:Easy:1:0,0,0,0,0:\n0000\n,\n1000\n,\n0000\n,\n1000\n;";
    let named = "#TITLE:Named;#MUSIC:song.wav;#OFFSET:0;#BPMS:0=120;\
                 #BGCHANGES:4=fire.avi=1=0=0=1,8=gone.png=1=0=0=1;\n\
                 #NOTES:dance-single:x:Easy:1:0,0,0,0,0:\n0000\n,\n1000\n,\n0000\n,\n1000\n;";
    write(
        &root,
        &[
            ("Songs/Rand/Plain/s.sm", plain.as_bytes()),
            ("Songs/Rand/Plain/song.wav", &wav(1.0)),
            ("Songs/Rand/Named/s.sm", named.as_bytes()),
            ("Songs/Rand/Named/song.wav", &wav(1.0)),
            ("RandomMovies/Rand/one.avi", b"x"),
            ("RandomMovies/Rand/two.MPG", b"x"),
            ("RandomMovies/Rand/skip.mp4", b"x"),
            ("RandomMovies/Rand/deep/three.avi", b"x"),
            ("RandomMovies/top.avi", b"x"),
            ("RandomMovies/fire.avi", b"x"),
        ],
    );
    let (songs, report, _) = scan(std::slice::from_ref(&root), None, &[]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    register_for_tests(&songs);
    let id = |title: &str| {
        songs
            .iter()
            .find(|s| s.entry.title == title)
            .unwrap()
            .entry
            .id
            .clone()
    };
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let load = |id: &str, random| {
        crate::play::load::load_with(id, None, 48_000, true, random, None, &cancel).unwrap()
    };
    let plain = load(&id("Plain"), true);
    let mut random = plain.random.clone();
    random.sort();
    assert_eq!(
        random,
        ["RandomMovies/Rand/one.avi", "RandomMovies/Rand/two.MPG"]
    );
    for name in &plain.random {
        let (_, at) = plain.movies.iter().find(|(n, _)| n == name).unwrap();
        assert!(at.as_ref().unwrap().path.is_file(), "{name}");
    }
    let [first, _] = crate::play::view::schedule(&plain.song, &plain);
    let shown: Vec<&ddi_library::backgrounds::BgImage> = first.iter().map(|s| &s.image).collect();
    // Beats 4 to 12, under four measures: one, then the song background.
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(
        matches!(shown[1], ddi_library::backgrounds::BgImage::Movie(m) if *m == plain.random[0])
    );
    // Random movies off: none.
    assert!(load(&id("Plain"), false).random.is_empty());

    // The change's movie from `RandomMovies/`; the file found nowhere
    // takes a random one.
    let named = load(&id("Named"), true);
    assert_eq!(named.shared.len(), 1, "{:?}", named.shared);
    assert_eq!(named.shared[0].0, "fire.avi");
    assert!(named.shared[0].1.ends_with("RandomMovies/fire.avi"));
    let [first, _] = crate::play::view::schedule(&named.song, &named);
    let shown: Vec<String> = first
        .iter()
        .map(|s| match &s.image {
            ddi_library::backgrounds::BgImage::Movie(m) => m.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(shown[1], "fire.avi");
    assert_eq!(shown[2], named.random[0]);
}

/// A pump chart is listed with its version without centers after the
/// originals, and a play of that version reads it turned onto Single.
#[test]
fn pump_charts_are_listed_and_played_without_their_centers() {
    let root = scratch("pump-center");
    let ssc = "#VERSION:0.83;#TITLE:P;#MUSIC:song.wav;#BPMS:0=120;\n\
               #NOTEDATA:;#STEPSTYPE:pump-single;#DIFFICULTY:Hard;#METER:9;\
               #NOTES:\n10100\n00010\n01001\n00100\n;\n\
               #NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Easy;#METER:1;\
               #NOTES:\n1000\n0000\n0000\n0000\n;\n";
    write(
        &root,
        &[
            ("Pump/S/s.ssc", ssc.as_bytes()),
            ("Pump/S/song.wav", &wav(3.0)),
        ],
    );
    let (songs, report, _) = scan(std::slice::from_ref(&root), None, &[]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let charts: Vec<_> = songs[0]
        .entry
        .charts
        .iter()
        .map(|c| (c.index, c.layout.as_str(), c.derivation.is_some()))
        .collect();
    assert_eq!(
        charts,
        [
            (1, "dance-single", false),
            (0, "pump-single", false),
            (2, "dance-single", true),
            (3, "danoni-5", true),
        ]
    );
    register_for_tests(&songs);
    let id = songs[0].entry.id.clone();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let loaded =
        crate::play::load::load_with(&id, Some(2), 48_000, false, false, None, &cancel).unwrap();
    let chart = &loaded.song.charts[2];
    assert_eq!(
        chart.derivation,
        Some(ddi_chart::simplify::Derivation::WithoutCenter { source: 0 })
    );
    let lanes: Vec<u8> = chart.notes.iter().map(|n| n.lane).collect();
    assert_eq!(lanes, [0, 3, 1, 2]);
}

#[test]
fn the_cache_reuses_what_did_not_change() {
    let root = scratch("cache");
    write(
        &root,
        &[
            ("Pack/A/a.sm", SM.as_bytes()),
            ("Pack/A/song.ogg", b"m"),
            ("Pack/B/b.sm", SM.replace("Song;", "B;").as_bytes()),
            ("Pack/B/song.ogg", b"m"),
        ],
    );
    let folders = vec![root.clone()];
    let (songs, r1, cache) = scan(&folders, None, &[]);
    assert_eq!((songs.len(), r1.parsed, r1.reused), (2, 2, 0));
    // Again: everything from the cache, through its file.
    let file = root.join("cache.json");
    save_cache(&file, &cache);
    let cache = load_cache(&file).unwrap();
    let (again, r2, cache) = scan(&folders, Some(&cache), &[]);
    assert_eq!((r2.parsed, r2.reused), (0, 2));
    assert_eq!(ids(&again), ids(&songs));
    // A changed simfile is read again; a removed song is gone.
    write(
        &root,
        &[("Pack/A/a.sm", SM.replace("Song;", "Changed;").as_bytes())],
    );
    std::fs::remove_dir_all(root.join("Pack/B")).unwrap();
    let (now, r3, _) = scan(&folders, Some(&cache), &[]);
    assert_eq!((r3.parsed, r3.reused), (1, 0));
    assert_eq!(ids(&now), vec![("Pack".into(), "Changed".into())]);
    // "Read again" reads all.
    let (_, r4, _) = scan(&folders, Some(&cache), std::slice::from_ref(&root));
    assert_eq!(r4.reused, 0);
}

#[test]
fn the_first_folder_holding_a_pack_wins() {
    let a = scratch("first");
    let b = scratch("second");
    for root in [&a, &b] {
        write(
            root,
            &[("Pack/S/s.sm", SM.as_bytes()), ("Pack/S/song.ogg", b"m")],
        );
    }
    let (songs, report, _) = scan(&[a.clone(), b.clone()], None, &[]);
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0].root, a);
    assert_eq!(report.duplicates.len(), 1, "{:?}", report.duplicates);
    assert!(report.duplicates[0].contains("Pack"));
    // A folder that is gone is reported, not fatal.
    let (_, report, _) = scan(&[a.join("nothing")], None, &[]);
    assert_eq!(report.missing.len(), 1);
}

#[test]
fn a_single_pack_folder_names_its_pack_after_itself() {
    let root = scratch("My Pack");
    write(
        &root,
        &[("Song/s.sm", SM.as_bytes()), ("Song/song.ogg", b"m")],
    );
    let (songs, _, _) = scan(std::slice::from_ref(&root), None, &[]);
    let pack_name = root.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(songs[0].pack, pack_name);
    assert_eq!(songs[0].entry.id, pack::song_id(&pack_name, "Song"));
}

/// The ids the web's import gives the files of `paths` (named as the web
/// names a pick's files: the picked folder's name first, a zip's entries
/// under its name), through the same shared code.
fn web_ids(paths: &[&str], fallback: &str) -> Vec<(String, String)> {
    let mut paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
    paths.sort();
    let mut v: Vec<(String, String)> = pack::find_songs(&paths, fallback)
        .iter()
        .map(|c| (c.pack.clone(), c.identity().0))
        .collect();
    v.sort();
    v
}

fn desktop_ids(songs: &[LibSong]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = songs
        .iter()
        .map(|s| (s.pack.clone(), s.entry.id.clone()))
        .collect();
    v.sort();
    v
}

#[test]
fn every_layout_has_the_webs_ids() {
    let base = scratch("layouts");
    let song = |dir: &str| -> Vec<(String, Vec<u8>)> {
        vec![
            (format!("{dir}/s.sm"), SM.as_bytes().to_vec()),
            (format!("{dir}/song.ogg"), b"m".to_vec()),
        ]
    };
    let put = |root: &Path, files: Vec<(String, Vec<u8>)>| {
        for (p, d) in files {
            write(root, &[(p.as_str(), d.as_slice())]);
        }
    };
    // A pack folder whose name has a dot.
    let dotted = base.join("Pack v1.5");
    put(&dotted, song("Song"));
    let (songs, ..) = scan(std::slice::from_ref(&dotted), None, &[]);
    assert_eq!(
        desktop_ids(&songs),
        web_ids(
            &["Pack v1.5/Song/s.sm", "Pack v1.5/Song/song.ogg"],
            pack::LOOSE_PACK
        )
    );
    assert_eq!(songs[0].pack, "Pack v1.5");
    // A StepMania root with a song loose in Songs/ and a pack.
    let sm = base.join("StepMania 5.1");
    put(&sm, song("Songs/Loose"));
    put(&sm, song("Songs/Pack/In Pack"));
    let (songs, ..) = scan(std::slice::from_ref(&sm), None, &[]);
    assert_eq!(
        desktop_ids(&songs),
        web_ids(
            &[
                "StepMania 5.1/Songs/Loose/s.sm",
                "StepMania 5.1/Songs/Loose/song.ogg",
                "StepMania 5.1/Songs/Pack/In Pack/s.sm",
                "StepMania 5.1/Songs/Pack/In Pack/song.ogg",
            ],
            pack::LOOSE_PACK
        )
    );
    // A folder that is itself a song.
    let itself = base.join("My Song");
    put(&itself, song("."));
    let (songs, ..) = scan(std::slice::from_ref(&itself), None, &[]);
    assert_eq!(
        desktop_ids(&songs),
        web_ids(&["My Song/s.sm", "My Song/song.ogg"], pack::LOOSE_PACK)
    );
    assert_eq!(songs[0].dir, "");
    // A zip with one song at its root, added alone and lying in a songs
    // folder.
    let z = base.join("zips");
    std::fs::create_dir_all(z.join("Songs")).unwrap();
    let files: &[(&str, &[u8])] = &[("a.sm", SM.as_bytes()), ("song.ogg", b"m")];
    zip(&z.join("Foo v2.zip"), files);
    zip(&z.join("Songs/Foo v2.zip"), files);
    let (songs, ..) = scan(&[z.join("Foo v2.zip")], None, &[]);
    assert_eq!(
        desktop_ids(&songs),
        web_ids(&["Foo v2/a.sm", "Foo v2/song.ogg"], "Foo v2")
    );
    let (songs, ..) = scan(&[z.join("Songs")], None, &[]);
    assert_eq!(
        desktop_ids(&songs),
        web_ids(
            &["Songs/Foo v2/a.sm", "Songs/Foo v2/song.ogg"],
            pack::LOOSE_PACK
        )
    );
    // Its files read where they are.
    let r = ZipReader::open(&songs[0].root, &legacy_text).unwrap();
    assert_eq!(
        r.read(&songs[0].rooted(&songs[0].entry.music)).unwrap(),
        b"m"
    );
}

#[test]
fn a_pack_read_again_is_read_whole_and_the_rest_reused() {
    let root = scratch("reread");
    write(
        &root,
        &[
            ("A/S/s.sm", SM.as_bytes()),
            ("A/S/song.ogg", b"m"),
            ("B/S/s.sm", SM.as_bytes()),
            ("B/S/song.ogg", b"m"),
        ],
    );
    let folders = vec![root.clone()];
    let (_, _, cache) = scan(&folders, None, &[]);
    let force = Force {
        folders: Vec::new(),
        packs: vec!["a".into()],
    };
    let (_, r, _) = scan_all(&folders, Some(&cache), &force, &|| false)
        .unwrap_or_else(|_| panic!("superseded"));
    assert_eq!((r.parsed, r.reused), (1, 1));
}

/// A page work as the scan finds it: its song, from the cache while its
/// folder's listing is the same, read again when it changes; a page too
/// large to hold a work is not read.
#[test]
fn works_are_cached_by_their_folders_listing() {
    let root = scratch("works");
    let page = |title: &str| {
        format!(
            "<html><head><meta charset=\"UTF-8N\"></head><body>\
             <input type=\"hidden\" id=\"dos\" value='|musicTitle={title},Me|difData=5,Easy,3.5\
             |musicUrl=song.ogg|left_data=300,400|'></body></html>"
        )
    };
    write(
        &root,
        &[
            ("Pack/danoni/work.html", page("曲名").as_bytes()),
            ("Pack/music/song.ogg", b"m"),
        ],
    );
    let folders = vec![root.clone()];
    let (songs, r1, cache) = scan(&folders, None, &[]);
    assert_eq!(songs.len(), 1, "{:?}", r1.failed);
    // An unknown charset label: read by what the bytes are (UTF-8 here).
    assert_eq!(songs[0].entry.title, "曲名");
    assert_eq!(r1.parsed, 1);
    let (again, r2, cache) = scan(&folders, Some(&cache), &[]);
    assert_eq!((r2.parsed, r2.reused), (0, 1));
    assert_eq!(again, songs);
    write(
        &root,
        &[("Pack/danoni/work.html", page("Changed").as_bytes())],
    );
    let (now, r3, _) = scan(&folders, Some(&cache), &[]);
    assert_eq!((r3.parsed, r3.reused), (1, 0));
    assert_eq!(now[0].entry.title, "Changed");
    // Larger than a work's page: not read.
    let mut big = page("Big").into_bytes();
    big.resize(MAX_PAGE + 10, b' ');
    write(&root, &[("Pack/danoni/work.html", &big)]);
    let (none, _, _) = scan(&folders, None, &[]);
    assert!(none.is_empty());
}

/// FFR levels in a song folder (`ddi_library::ffr`): a song a level, its
/// folder its pack, ids as the web's import gives them; a SWF that is no
/// level is no song and nothing to report, a broken level is reported;
/// from the cache while their files are the same.
#[test]
fn ffr_levels_are_songs_one_a_file_and_cached_by_their_files() {
    let root = scratch("ffr");
    let notes: Vec<(f64, &str, &str)> = (0..8)
        .map(|i| (30.0 + 15.0 * i as f64, ["L", "D", "U", "R"][i % 4], "red"))
        .collect();
    let mp3 = [0xff, 0xfb, 0x90, 0x64, 0, 0, 0, 0];
    let level = ddi_library::swf::write_level(&notes, &mp3, true);
    let silent = ddi_library::swf::write_level(&notes, &[], false);
    // A SWF of no level: a header and an end.
    let flash = b"FWS\x08\x0f\x00\x00\x00\x00\x00\x1e\x01\x00\x00\x00";
    write(
        &root,
        &[
            ("FFR/level_1.swf", &level),
            ("FFR/level_2.SWF", &level),
            ("FFR/cover.png", b"img"),
            ("FFR/silent.swf", &silent),
            ("FFR/intro.swf", flash),
            ("Decomp/DoAction.as", b"_root.beatBox = [[30, 'L', 'red']];"),
            ("Decomp/music.ogg", b"m"),
        ],
    );
    let folders = vec![root.clone()];
    let (songs, report, cache) = scan(&folders, None, &[]);
    let mut got: Vec<(String, String, String, String)> = songs
        .iter()
        .map(|s| {
            (
                s.pack.clone(),
                s.entry.title.clone(),
                s.entry.chart.to_string(),
                s.entry.music.to_string(),
            )
        })
        .collect();
    got.sort();
    assert_eq!(
        got,
        vec![
            (
                "Decomp".into(),
                "DoAction".into(),
                "DoAction.as".into(),
                "music.ogg".into()
            ),
            (
                "FFR".into(),
                "level_1".into(),
                "level_1.swf".into(),
                "level_1.swf".into()
            ),
            (
                "FFR".into(),
                "level_2".into(),
                "level_2.SWF".into(),
                "level_2.SWF".into()
            ),
        ]
    );
    // The web's ids for the same folder picked.
    let name = root.file_name().unwrap().to_str().unwrap().to_string();
    let web: Vec<String> = ddi_library::ffr::find_levels(
        &[
            format!("{name}/FFR/level_1.swf"),
            format!("{name}/FFR/level_2.SWF"),
            format!("{name}/Decomp/DoAction.as"),
            format!("{name}/Decomp/music.ogg"),
        ],
        &[],
        pack::LOOSE_PACK,
    )
    .into_iter()
    .map(|c| c.id)
    .collect();
    let mut mine: Vec<String> = songs.iter().map(|s| s.entry.id.clone()).collect();
    let mut web = web;
    mine.sort();
    web.sort();
    assert_eq!(mine, web);
    // The pack's cover is its folder's.
    let l1 = songs.iter().find(|s| s.entry.title == "level_1").unwrap();
    assert_eq!(
        l1.pack_banner.as_deref().map(RelPath::as_str),
        Some("FFR/cover.png")
    );
    // Only the silent level is reported.
    assert_eq!(report.failed.len(), 1, "{:?}", report.failed);
    assert!(
        report.failed[0].0.ends_with("FFR/silent.swf"),
        "{:?}",
        report.failed
    );
    assert_eq!(
        report.failed[0].1,
        ddi_library::report::Finding::LevelWithoutMp3
    );
    assert_eq!(report.parsed, 3);
    // From the cache; a level changed is read again, alone.
    let (again, r, cache) = scan(&folders, Some(&cache), &[]);
    assert_eq!((r.parsed, r.reused), (0, 3));
    assert_eq!(again.len(), 3);
    let fewer = ddi_library::swf::write_level(&notes[..4], &mp3, true);
    write(&root, &[("FFR/level_2.SWF", &fewer)]);
    let (now, r, _) = scan(&folders, Some(&cache), &[]);
    assert_eq!((r.parsed, r.reused), (1, 2));
    let l2 = now.iter().find(|s| s.entry.title == "level_2").unwrap();
    assert_eq!(l2.entry.charts[0].notes, 4);
}

thread_local! {
    /// The previews' folder of this test thread's own ([`previews_dir`]).
    pub(crate) static PREVIEWS: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// A zip song `id` whose music is `music.ogg` in the zip at `root`.
fn zip_song(root: &Path, id: &str) -> LibSong {
    LibSong {
        root: root.to_path_buf(),
        zip: true,
        dir: Default::default(),
        pack: "Test".into(),
        pack_banner: None,
        entry: serde_json::from_value(serde_json::json!({
            "id": id, "title": id, "artist": "Test", "chart": "chart.sm", "music": "music.ogg"
        }))
        .unwrap(),
        warnings: Vec::new(),
        notes: Vec::new(),
        work: None,
        fetched: None,
    }
}

/// A zip's preview is taken out once into the previews folder, named by
/// the song and the zip's stamp, held while in use, and found there the
/// next time rather than written again.
#[test]
fn a_zips_preview_is_taken_out_once_and_held() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scratch/cache-tests/previews-once");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let zipped = dir.join("pack.zip");
    zip(
        &zipped,
        &[("chart.sm", SM.as_bytes()), ("music.ogg", b"OggS music")],
    );
    let previews = dir.join("previews");
    PREVIEWS.with(|d| *d.borrow_mut() = Some(previews.clone()));
    let song = zip_song(&zipped, "once");
    let first = prepare_preview(&song).unwrap();
    let stamp = zip_stamp(&zipped).unwrap().replace(':', "-");
    assert_eq!(first.music, previews.join(format!("once-{stamp}.ogg")));
    assert_eq!(std::fs::read(&first.music).unwrap(), b"OggS music");
    assert!(first.held.is_some(), "held while in use");
    // Found, not written again.
    std::fs::write(&first.music, b"kept").unwrap();
    let again = prepare_preview(&song).unwrap();
    assert_eq!(again.music, first.music);
    assert_eq!(std::fs::read(&again.music).unwrap(), b"kept");
    assert!(again.held.is_some());
    PREVIEWS.with(|d| *d.borrow_mut() = None);
}

/// Previews taken out of zips are kept only while something uses them:
/// resting on more songs than the folder keeps leaves it at its bound,
/// the one still in use kept whatever its age.
#[test]
fn the_previews_folder_keeps_its_bound_over_a_session() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scratch/cache-tests/previews-bound");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let zipped = dir.join("pack.zip");
    zip(
        &zipped,
        &[("chart.sm", SM.as_bytes()), ("music.ogg", b"OggS music")],
    );
    let previews = dir.join("previews");
    PREVIEWS.with(|d| *d.borrow_mut() = Some(previews.clone()));
    // The first song's preview still in use (playing) throughout.
    let first = prepare_preview(&zip_song(&zipped, "bound-0")).unwrap();
    for i in 1..PREVIEWS_KEPT + 10 {
        let p = prepare_preview(&zip_song(&zipped, &format!("bound-{i}"))).unwrap();
        assert!(p.music.is_file());
    }
    let files = std::fs::read_dir(&previews).unwrap().count();
    assert!(files <= PREVIEWS_KEPT, "{files} previews kept");
    assert!(first.music.is_file(), "the one in use stays");
    PREVIEWS.with(|d| *d.borrow_mut() = None);
}

/// Round LG3: a scan's records over a made-up pack whose every name is the
/// marked word (the pack, its songs, their files, title and artist, a
/// zip, a folder that is gone): its counts and kinds, never a name.
#[test]
fn a_scans_records_name_no_pack_song_or_file() {
    let a = scratch("someone");
    let b = scratch("someone-too");
    let sm = SM
        .replace("Song", "Someone's Song")
        .replace("#ARTIST:Me", "#ARTIST:Someone")
        .replace("song.ogg", "someone.ogg")
        .replace("bn.png", "someone.png");
    for root in [&a, &b] {
        write(
            root,
            &[
                ("Someone/Someone/someone.sm", sm.as_bytes()),
                ("Someone/Someone/someone.ogg", b"m"),
                // Music but no simfile, a simfile with no music.
                ("Someone/Someone Else/someone.ogg", b"m"),
                ("Someone/No Music/someone.sm", sm.as_bytes()),
            ],
        );
    }
    let gone = a.join("Someone's gone folder");
    let cap = ddi_log::testing::capture("debug");
    let (songs, report, _) = scan(&[a.clone(), b.clone(), gone], None, &[]);
    said(&songs, &report);
    let records = cap.take();
    assert_eq!(records[0].message, "an import finished");
    assert_eq!(records[0].field("songs").map(|v| v.to_string()).as_deref(), Some("1"));
    let kinds: Vec<_> = records
        .iter()
        .filter_map(|r| r.field("kind").map(|k| (k.to_string(), r.field("count").unwrap().to_string())))
        .collect();
    assert!(kinds.contains(&("\"pack held by an earlier folder\"".into(), "1".into())), "{kinds:?}");
    assert!(kinds.contains(&("\"folder not read\"".into(), "1".into())), "{kinds:?}");
    assert!(kinds.iter().any(|(k, _)| k.contains("music")), "{kinds:?}");
    for r in &records {
        assert_eq!(r.target, "ddi::import");
        let mut line = r.message.clone();
        for (k, v) in &r.fields {
            line.push_str(&format!(" {k}={v}"));
        }
        assert!(!line.to_lowercase().contains("someone"), "{line}");
    }
}
