//! Settings' home and the lanes' cards drawn by the game (round PX-E,
//! `docs/plans/ui-levels.md`, section 30) as the desktop window draws
//! them, offscreen on this machine's GPU, with no sound device: the
//! home's stills (Look's four skins, a lane each, Gameplay's and Battle's
//! fields) asked once it has idled and all in, the player's skin first;
//! a lane's card a still of its layout's receptors cut to its lane, with
//! its keys. Waits for states, never a number of frames. Skipped where
//! there is no GPU adapter (CI). `DDI_HOME_COSTS=1` prints the costs.

mod common;

use std::rc::Rc;
use std::time::Instant;

use common::settings::{FORMAT, open_section};
use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::state::settings::{Level, Settings};

fn fresh() {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    Settings {
        level: Level::Advanced,
        language: Some("en".into()),
        ..Settings::default()
    }
    .save();
}

#[test]
fn the_homes_stills_come_and_a_lanes_card_shows_its_receptor() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    fresh();
    let t = Instant::now();
    let mut w = common::settings::settings_window(&mut gpu, [1280, 720], 1.0, |_| {});
    w.longest = 0.0;
    let ids = w.env.state.borrow().option_sections.clone();
    let tile = |id: &str| format!("Tile{}.Picture", ids.iter().position(|s| s == id).unwrap());
    // The player's skin's first: Look's tile shows once its own is in.
    w.until(&mut gpu, "Look's tile", |env| {
        let [asked, drawn] = env.state.borrow().home_stills;
        asked > 0 && drawn > 0
    });
    let first = t.elapsed().as_secs_f64();
    let longest_first = w.longest;
    w.longest = 0.0;
    w.until(&mut gpu, "every still of the home's", |env| {
        let [asked, drawn] = env.state.borrow().home_stills;
        asked == 7 && drawn == asked
    });
    let all = t.elapsed().as_secs_f64();
    let longest = w.longest;
    w.frames(&mut gpu, 2);
    for id in ["Look", "Gameplay", "Multiplayer"] {
        assert!(w.ui.actor(&tile(id)).is_some(), "{id}'s picture");
    }
    let look = w.ui.actor(&tile("Look")).unwrap();
    let skins = (0..4)
        .filter(|k| ddi_ui::hit::find(look, &format!("Skin{k}")).is_some())
        .count();
    assert_eq!(skins, 4, "a lane a skin");
    let held = gpu.chooser.skins_held();
    let (mean, p95) = w.second_of_frames(&mut gpu);
    if std::env::var_os("DDI_HOME_COSTS").is_some() {
        eprintln!(
            "home: Look's first skin in {first:.2} s (longest frame {:.0} ms), all seven stills in {all:.2} s (longest frame after the first {:.0} ms); then a frame {mean:.1} ms (p95 {p95:.1}); stills' previews holding {held} skin(s)",
            longest_first * 1000.0,
            longest * 1000.0
        );
    }
    // Controls: the lanes' cards, each its receptor, cut from one still
    // of the layout's receptors.
    open_section(&mut gpu, &mut w, "Controls");
    w.frames(&mut gpu, 2);
    let cards = w.env.state.borrow().cards.clone().expect("the cards");
    let rows = w.env.state.borrow().option_rows.clone();
    for lane in 0..4 {
        let i = rows.iter().position(|r| *r == format!("keys.lane.{lane}")).expect("the lane's row");
        assert_eq!(cards.pictures[i], "still", "lane {lane}");
        let card = w.ui.actor(&format!("Option{i}.Picture")).expect("its picture");
        assert!(ddi_ui::hit::find(card, "Picture").is_some(), "lane {lane}: its receptor drawn");
        assert!(w.ui.actor(&format!("Option{i}.Keys")).is_some(), "lane {lane}: its keys");
    }
}

/// Round PX-E's pages for review (`DDI_OFFSCREEN_PPM=<dir>`; nothing
/// otherwise): the home, then Gameplay, Look and Controls from their top
/// a page at a time, with the cards' stills in, in English and Japanese,
/// at 1280×720 and upright (780×1688).
#[test]
fn round_px_e_pages() {
    if std::env::var_os("DDI_OFFSCREEN_PPM").is_none() {
        return;
    }
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for size in [[1280, 720], [780, 1688]] {
            ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
            Settings {
                level: Level::Advanced,
                language: Some(lang.into()),
                ..Settings::default()
            }
            .save();
            let ratio = common::settings::phone_ratio(size);
            let mut w = common::settings::settings_window(&mut gpu, size, ratio, |_| {});
            if size[0] > size[1] {
                w.until(&mut gpu, "every still of the home's", |env| {
                    let [asked, drawn] = env.state.borrow().home_stills;
                    asked == 7 && drawn == asked
                });
            }
            w.shot(&mut gpu, "px-e-home", lang);
            for section in ["Gameplay", "Look", "Controls"] {
                let mut w = common::settings::settings_window(&mut gpu, size, ratio, |_| {});
                open_section(&mut gpu, &mut w, section);
                let rows = w.env.state.borrow().option_rows.clone();
                let mut page = 0;
                loop {
                    w.stills_in(&mut gpu);
                    w.shot(&mut gpu, &format!("px-e-{}-{page}", section.to_lowercase()), lang);
                    let at = rows
                        .iter()
                        .position(|r| *r == w.env.state.borrow().option_id)
                        .unwrap_or(0);
                    if at + 1 >= rows.len() || page >= 8 {
                        break;
                    }
                    let before = w.env.state.borrow().scroll;
                    for _ in 0..6 {
                        w.key(&mut gpu, "ArrowDown", "ArrowDown");
                    }
                    w.frames(&mut gpu, 2);
                    page += 1;
                    if w.env.state.borrow().scroll == before && page > 1 {
                        break;
                    }
                }
            }
        }
    }
    let _ = ddi_l10n::set_language("en");
}
