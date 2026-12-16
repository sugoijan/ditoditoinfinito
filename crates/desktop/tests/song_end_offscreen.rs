//! Song ending (round SE) as the desktop window draws it, offscreen on
//! this machine's GPU with no sound device: its rows on Gameplay's cards
//! at both levels, its chooser and its fade's dial opened, and a play
//! held open to the music's end once its last note is played, the skip
//! to the results shown over it (none where the play fades out instead),
//! in English and Japanese, at 1280×720 and a phone's 780×1688. Each
//! picture waits for its state, never for a number of frames. Skipped
//! where there is no GPU adapter (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps
//! the pictures (`se-*.png`).

mod common;

use std::path::Path;

use common::offscreen_play::{OffscreenPlay, load};
use common::settings::{FORMAT, close, open_section, phone_ratio, to_row};
use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::state::settings::{Level, Settings, SongEnding};

/// The sizes drawn: a window's and a phone's.
const SIZES: [[u32; 2]; 2] = [[1280, 720], [780, 1688]];

/// 120 BPM, a step each beat for 2 measures: the last at 3.5 s.
const NOTES: &str = "#NOTES:dance-single:x:Easy:1:0,0,0,0,0:\
     1000\n0100\n0010\n0001\n,1000\n0100\n0010\n0001\n;";

/// A song folder under `dir`: the chart above over 12 s of silence.
fn song(dir: &Path) -> std::io::Result<()> {
    let song = dir.join("Pack/Song");
    std::fs::create_dir_all(&song)?;
    std::fs::write(
        song.join("song.sm"),
        format!("#TITLE:Outro;#ARTIST:Test;#MUSIC:music.wav;#OFFSET:0;#BPMS:0=120;{NOTES}"),
    )?;
    let rate = 44_100u32;
    let data = vec![0u8; (rate * 4 * 12) as usize];
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 4).to_le_bytes());
    wav.extend(4u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    std::fs::write(song.join("music.wav"), wav)
}

/// What a play's frame at 6 s showed: the skip's words, where they take
/// a press (logical pixels) and the frame's pixels.
struct Outro {
    words: Option<String>,
    skip_at: Option<[f32; 4]>,
    pixels: Vec<u8>,
}

/// The song autoplayed with `edit`'s settings at `size`, drawn to song
/// time 6 s (past its last note, before its music's end), the frame
/// kept as `se-outro-<name>`.
fn outro(
    adapter: &wgpu::Adapter,
    root: &Path,
    size: [u32; 2],
    lang: &str,
    name: &str,
    edit: impl FnOnce(&mut Settings),
) -> Outro {
    let mut settings = Settings::default();
    edit(&mut settings);
    let loaded = load(root);
    let mut p = OffscreenPlay::sized(adapter, loaded, &settings, size, phone_ratio(size));
    // As the host has it for every play but a calibration's: the play's
    // text's fonts read, here waited for.
    p.view.read_text();
    p.view.wait_for_fonts();
    let mut kept = Vec::new();
    let [w, h] = size;
    p.run(
        &[6.0],
        |_, _| {},
        |_, pixels| {
            kept = pixels.to_vec();
            common::shot(&format!("se-outro-{name}-{lang}-{w}x{h}.png"), pixels, size);
        },
    );
    assert!(!kept.is_empty(), "{name}: the play reached 6 s");
    assert!(p.play.session.song_going(), "{name}: still playing at 6 s");
    Outro {
        words: p.view.outro_drawn().map(str::to_string),
        skip_at: p.view.skip_at,
        pixels: kept,
    }
}

/// How many of `pixels` (`size`, RGBA rows) within `area` (logical
/// pixels at `ratio`) are lighter than the play's dark ground.
fn light_in(pixels: &[u8], [w, _]: [u32; 2], area: [f32; 4], ratio: f32) -> usize {
    let [l, t, r, b] = area.map(|v| (v * ratio) as u32);
    (t..b)
        .flat_map(|y| (l..r).map(move |x| ((y * w + x) * 4) as usize))
        .filter(|&i| pixels[i..i + 3].iter().any(|&c| c > 40))
        .count()
}

#[test]
fn the_outro_shows_its_skip_and_a_fade_shows_none() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("ddi-song-end-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    song(&dir).expect("the song folder");
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        let skip: String = ddi_l10n::msg::prompt::play_skip_outro("Enter").into();
        for size in SIZES {
            let music = outro(&adapter, &dir, size, lang, "music", |s| {
                s.song_ending = SongEnding::MusicEnds;
            });
            assert_eq!(music.words.as_deref(), Some(skip.as_str()), "{lang} {size:?}");
            let fade = outro(&adapter, &dir, size, lang, "fade", |s| {
                s.song_end_fade = 5.0;
            });
            assert_eq!(fade.words, None, "{lang} {size:?}: a fade offers no skip");
            assert_eq!(fade.skip_at, None, "{lang} {size:?}");
            // The skip's words drawn on its plate where it takes a press,
            // where the fade's frame has the ground (and, on a phone, the
            // wordmark's top edge).
            let area = music.skip_at.expect("where the skip takes a press");
            let ratio = phone_ratio(size);
            let (with, without) = (
                light_in(&music.pixels, size, area, ratio),
                light_in(&fade.pixels, size, area, ratio),
            );
            assert!(with > without + 200, "{lang} {size:?}: {with} {without}");
            // Clear of the watermark under it on a phone (round S2b, item
            // 7): nothing but the ground in the rows just under the plate.
            let [l, _, r, b] = area;
            let under = light_in(&music.pixels, size, [l, b, r, b + 6.0], ratio);
            assert_eq!(under, 0, "{lang} {size:?}: the plate touches what is under it");
        }
    }
    let _ = ddi_l10n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Settings over the start menu at `size`, its stored settings at
/// `level` in `lang` as `edit` changes them.
fn settings_window(
    gpu: &mut Gpu,
    size: [u32; 2],
    level: Level,
    lang: &str,
    edit: impl FnOnce(&mut Settings),
) -> common::settings::Window {
    common::settings::store(level, lang, edit);
    common::settings::settings_window(gpu, size, phone_ratio(size), |w| w.settle = 24)
}

#[test]
fn song_endings_rows_cards_chooser_and_dial() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for size in SIZES {
            for level in [Level::Basic, Level::Advanced] {
                let mut w = settings_window(&mut gpu, size, level, lang, |_| {});
                open_section(&mut gpu, &mut w, "Gameplay");
                let rows = w.env.state.borrow().option_rows.clone();
                assert!(rows.iter().any(|r| r == "song_ending"), "{rows:?}");
                let fade = rows.iter().any(|r| r == "song_end_fade");
                assert_eq!(fade, level == Level::Advanced, "{level:?}: {rows:?}");
                to_row(&mut gpu, &mut w, "song_ending");
                w.stills_in(&mut gpu);
                let at = if level == Level::Basic {
                    "basic"
                } else {
                    "advanced"
                };
                w.shot(&mut gpu, &format!("se-cards-{at}"), lang);
                if level == Level::Basic {
                    continue;
                }
                w.key(&mut gpu, "Enter", "Enter");
                w.open_drawn(&mut gpu);
                w.shot(&mut gpu, "se-chooser-song_ending", lang);
                close(&mut gpu, &mut w);
                to_row(&mut gpu, &mut w, "song_end_fade");
                w.key(&mut gpu, "Enter", "Enter");
                w.open_drawn(&mut gpu);
                w.shot(&mut gpu, "se-dial-song_end_fade", lang);
                // Four steps on: 5 s.
                for _ in 0..4 {
                    w.key(&mut gpu, "ArrowRight", "ArrowRight");
                }
                w.open_drawn(&mut gpu);
                w.shot(&mut gpu, "se-dial-song_end_fade-5s", lang);
                close(&mut gpu, &mut w);
            }
            // When the music ends: no fade to choose.
            let mut w = settings_window(&mut gpu, size, Level::Advanced, lang, |s| {
                s.song_ending = SongEnding::MusicEnds;
            });
            open_section(&mut gpu, &mut w, "Gameplay");
            let rows = w.env.state.borrow().option_rows.clone();
            assert!(!rows.iter().any(|r| r == "song_end_fade"), "{rows:?}");
            to_row(&mut gpu, &mut w, "song_ending");
            w.stills_in(&mut gpu);
            w.shot(&mut gpu, "se-cards-music", lang);
        }
    }
    let _ = ddi_l10n::set_language("en");
}
