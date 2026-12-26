//! Every picture Settings shows, one by one, for the maintainer's review
//! (round GAL, 2026-12-01): the real Settings screens drawn offscreen on
//! this machine's GPU as the desktop window draws them, in English, at
//! the Advanced level, at a device scale of 2 (2560×1440 pixels, the
//! layout's 1280×720), and cropped from what was drawn, by the rects the
//! screens laid out ([`ddi_ui::Ui::visible_bounds`]): every row's card
//! (an On/Off row's in both states), its chooser tile by tile, a dial's
//! picture at its least, its current and its greatest value and the
//! whole dial, a panel of actions' tiles, and the home's tiles. The seven
//! sections and the shell's own rows (`Settings`), Battle's When you host
//! (`When you host`), and This room as its host in CPU practice and in an
//! online room over the fake room (`This room`). Beside the crops,
//! `manifest.json`: one entry a row in the order the screens show them,
//! each picture's file, size and place in its section's atlas (lossless
//! WebP, `atlas/`).
//!
//! Ignored, and writes nothing without `DDI_GALLERY=<dir>`:
//! `DDI_GALLERY=<dir> cargo test -p ddi-desktop --test settings_gallery
//! -- --ignored` (`DDI_GALLERY_ONLY=Look,Room` those sections alone;
//! `DDI_GALLERY_STILLS=1` with motion reduced, every tile its still;
//! `DDI_GALLERY_LANG=ja` in another language than English;
//! `DDI_GALLERY_SIZE=3024x1964 DDI_GALLERY_SCALE=2` at another window's
//! size and scale;
//! `DDI_GALLERY_ARRIVAL=<dir>` with `DDI_GALLERY_CLIP_ROWS` their first
//! frames from the open, a frame each;
//! `DDI_GALLERY_CLIP=<dir>` with `DDI_GALLERY_CLIP_ROWS=<id>,…` those
//! choosers' frames for clips).
//! Skipped where there is no GPU adapter. Run again after the pictures
//! are redone: the manifest is the same run to run (live pictures may
//! differ by a few pixels). Nothing here changes what a player sees.

mod common;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use common::online::{ROOM, Scene, Songs, library, person};
use common::settings::{FORMAT, Window, settings_window_heard};
use ddi_desktop::gpu::{self, Gpu};
use ddi_room::fake::FakeServer;
use ddi_room::{Clock, Command, Identity, Intent, ManualClock, ParticipantId, RoomPolicy};
use ddi_ui::screens::chooser::{Liveness, Picture, Spec};
use ddi_ui::screens::data::{OptionDef, OptionKind};
use ddi_ui::screens::dial::{DialPicture, DialSpec};
use ddi_ui::screens::options::CardPicture;
use ddi_ui::screens::options_choosers::{self as ch, Entry, Kind};
use ddi_ui::screens::options_explained::{self, Diagram};
use ddi_ui::state::room::SharedRoom;
use ddi_ui::state::settings::{Level, Settings};
use image::{ImageEncoder, RgbImage};
use serde_json::{Value, json};

/// The pictures' pixels and the layout's (a device scale of 2), or as
/// `DDI_GALLERY_SIZE=<w>x<h>` (pixels) and `DDI_GALLERY_SCALE=<s>` say
/// (round ES: the pictures at another window's shape, a phone's).
fn size() -> [u32; 2] {
    std::env::var("DDI_GALLERY_SIZE")
        .ok()
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some([w.parse().ok()?, h.parse().ok()?])
        })
        .unwrap_or([2560, 1440])
}
fn ratio() -> f32 {
    std::env::var("DDI_GALLERY_SCALE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0)
}
/// The ground kept around each crop, virtual pixels (the focus outline,
/// 3 px and a 3 px gap, within it).
const MARGIN: f32 = 8.0;
/// The UI's clock, held: the live art's paint (the wordmark, the focus
/// outline) at the same moment each run.
const CLOCK: f64 = 1000.0;
/// Frames for a move's scroll and an entrance to be over.
const SETTLE: usize = 24;
/// The most frames a wait takes before it is said to have failed.
const WAIT: usize = common::SKIN_FRAMES;
/// An atlas's widest and tallest, and its most bytes.
const ATLAS_W: u32 = 4096;
const ATLAS_MAX: u32 = 8192;
const ATLAS_BYTES: usize = 8 << 20;
/// The gap between crops in an atlas.
const ATLAS_GAP: u32 = 8;

/// Where a row shows: its place's name in the manifest and its files'.
#[derive(Clone)]
struct Where {
    name: &'static str,
    slug: &'static str,
    /// The room it is in (`practice`, `online`), for This room.
    room: Option<&'static str>,
}

const SETTINGS: Where = Where {
    name: "Settings",
    slug: "settings",
    room: None,
};
const HOSTING: Where = Where {
    name: "When you host",
    slug: "when-you-host",
    room: None,
};
const PRACTICE: Where = Where {
    name: "This room",
    slug: "this-room-practice",
    room: Some("practice"),
};
const ONLINE: Where = Where {
    name: "This room",
    slug: "this-room-online",
    room: Some("online"),
};

/// This room as a co-host and as a plain player of the online room (round
/// PX-M): the rows they may not change read, never opened.
const ONLINE_COHOST: Where = Where {
    name: "This room",
    slug: "this-room-online-cohost",
    room: Some("online"),
};
const ONLINE_PLAYER: Where = Where {
    name: "This room",
    slug: "this-room-online-player",
    room: Some("online"),
};

/// Where row `id` of `place` shows: When you host's rules in Battle out
/// of a room.
fn place_of(place: &Where, id: &str) -> Where {
    if place.room.is_none() && id.starts_with("host.") {
        HOSTING
    } else {
        place.clone()
    }
}

/// A row exported, by its place and id.
fn seen_key(place: &Where, id: &str) -> String {
    format!("{}|{id}", place.slug)
}

/// The default state's slug: its files keep their names.
const DEFAULT: &str = "default";

/// A state Settings is walked in (round PX-M: the rows that show only in
/// another state than the default one, plan `ui-levels`,
/// section 41): its name in the manifest (`profile`), its slug, the
/// sections walked, the rows exported again whatever an earlier state
/// exported (ids starting so: a skin's parameters, a layout's lanes), the
/// settings it stores and what it gives the window's world.
struct Profile {
    name: String,
    slug: String,
    sections: Vec<&'static str>,
    again: Vec<&'static str>,
    settings: Box<dyn Fn(&mut Settings)>,
    world: Box<WorldFn>,
}

/// What a state gives the window's world once it is open.
type WorldFn = dyn Fn(&mut Window, &mut Gpu);

impl Profile {
    fn new(name: &str, slug: &str, sections: &[&'static str]) -> Profile {
        Profile {
            name: name.into(),
            slug: slug.into(),
            sections: sections.to_vec(),
            again: Vec::new(),
            settings: Box::new(|_| {}),
            world: Box::new(|_, _| {}),
        }
    }

    fn again(mut self, prefixes: &[&'static str]) -> Profile {
        self.again = prefixes.to_vec();
        self
    }

    fn settings(mut self, f: impl Fn(&mut Settings) + 'static) -> Profile {
        self.settings = Box::new(f);
        self
    }

    fn world(mut self, f: impl Fn(&mut Window, &mut Gpu) + 'static) -> Profile {
        self.world = Box::new(f);
        self
    }

    /// Whether row `id` is exported in this state (`seen`: an earlier
    /// state exported it).
    fn wants(&self, id: &str, seen: bool) -> bool {
        self.slug == DEFAULT || !seen || self.again.iter().any(|p| id == *p || id.starts_with(p))
    }
}

/// The world of Settings' model changed (`f`), told to the screens as
/// the shell tells them (after the folders' skins are listed, which
/// would put the world's back).
fn change_world(
    w: &mut Window,
    gpu: &mut Gpu,
    f: impl FnOnce(&mut ddi_ui::screens::options_model::World),
) {
    w.try_until(gpu, |w| {
        w.shared
            .as_ref()
            .is_some_and(|s| s.model.borrow().world.noteskins_listed)
    });
    let shared = w.shared.clone().expect("shared");
    f(&mut shared.model.borrow_mut().world);
    *shared.feed.borrow_mut() = Some(shared.model.borrow().data());
    w.ui.broadcast(ddi_ui::Message::new(
        ddi_ui::screens::options::OPTIONS_CHANGED,
    ));
    w.tick(gpu);
}

/// The system says `reduce` of reduced motion, as desktop's shell tells
/// it once read (the gallery reads no system: a test's run asks none).
fn system_motion(w: &mut Window, gpu: &mut Gpu, reduce: bool) {
    ddi_ui::state::settings::set_system_motion(Some(reduce));
    w.env.follow_system_motion(reduce);
    change_world(w, gpu, |world| {
        world.system_motion = ddi_ui::screens::options_model::SystemMotion::Known(reduce);
    });
}

/// A controller connected, as the gallery's other tests connect one.
fn pad(index: u32, id: &str) -> ddi_engine::ConnectedPad {
    ddi_engine::ConnectedPad {
        vendor_product: None,
        id: id.into(),
        index,
        standard: true,
    }
}

const XBOX: &str = "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)";
const DUALSENSE: &str =
    "DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)";

/// The states beyond the default one, in the order walked.
fn profiles() -> Vec<Profile> {
    let one_pad = |w: &mut Window, gpu: &mut Gpu| {
        let shared = w.shared.clone().expect("shared");
        shared.set_pads(vec![pad(0, XBOX)], &mut w.ui);
        w.tick(gpu);
    };
    let mut out = vec![
        Profile::new(
            "Twitch chat in rooms on (Emotes and messages)",
            "chat",
            &["Multiplayer"],
        )
        .settings(|s| s.twitch_chat = ddi_chat::Level::Messages),
        Profile::new(
            "a lane cover on (Hidden+ and Sudden+)",
            "lane-cover",
            &["Gameplay"],
        )
        .settings(|s| {
            s.lane_cover = ddi_engine::LaneCover {
                mode: ddi_engine::CoverMode::HiddenSudden,
                ..Default::default()
            }
        }),
        Profile::new("StepMania's rules chosen (ITG)", "stepmania", &["Gameplay"])
            .settings(|s| s.ruleset = "itg".into()),
        Profile::new("a controller connected", "controller", &["Controls"]).world(one_pad),
        Profile::new(
            "two controllers connected",
            "two-controllers",
            &["Controls"],
        )
        .world(|w, gpu| {
            let shared = w.shared.clone().expect("shared");
            shared.set_pads(vec![pad(0, XBOX), pad(1, DUALSENSE)], &mut w.ui);
            w.tick(gpu);
        }),
    ];
    // Every other layout's lanes, keyboard and controller (Bindings for).
    for id in [
        "dance-solo",
        "dance-double",
        "pump-single",
        "pump-halfdouble",
        "pump-double",
        "techno-single8",
        "danoni-5",
        "danoni-7",
        "danoni-9A",
        "danoni-9B",
    ] {
        let Some(layout) = ddi_chart::Layout::builtin(id) else {
            continue;
        };
        let style = id.to_string();
        out.push(
            Profile::new(
                &format!("Bindings for {id}, a controller connected"),
                &format!("bind-{}", slug(id)),
                &["Controls"],
            )
            .again(&["keys.lane.", "pad.0.lane."])
            .settings(move |s| s.style = style.clone())
            .world(move |w, gpu| {
                let l = layout.clone();
                change_world(w, gpu, |world| {
                    if !world.library_styles.iter().any(|x| x.id == l.id) {
                        world.library_styles.push(l);
                    }
                });
                let shared = w.shared.clone().expect("shared");
                shared.model.borrow_mut().follow_style();
                shared.set_pads(vec![pad(0, XBOX)], &mut w.ui);
                *shared.feed.borrow_mut() = Some(shared.model.borrow().data());
                w.ui.broadcast(ddi_ui::Message::new(
                    ddi_ui::screens::options::OPTIONS_CHANGED,
                ));
                w.tick(gpu);
            }),
        );
    }
    out.extend([
        Profile::new(
            "two sound outputs and two displays known",
            "two-devices",
            &["Sound"],
        )
        .settings(|s| {
            s.audio_profiles.push(known(
                ddi_platform::devices::desktop_audio_id("CoreAudio", "Headphones", 44_100, 6),
                ddi_platform::DeviceFacts::Audio {
                    name: Some("Headphones".into()),
                    rate: 44_100,
                    latency_ms: 6,
                    link: None,
                },
            ));
            s.display_profiles.push(known(
                ddi_platform::devices::desktop_display_id(
                    Some("External display"),
                    2560,
                    1440,
                    1.0,
                ),
                ddi_platform::DeviceFacts::Display {
                    name: Some("External display".into()),
                    width: 2560,
                    height: 1440,
                    scale_percent: 100,
                    refresh_hz: None,
                },
            ));
        }),
        Profile::new(
            "an announcer of the player's own with a tag and a parameter",
            "own-announcer",
            &["Sound"],
        )
        .settings(|s| s.announcer = Some(OWN_ANNOUNCER.into()))
        .world(|w, gpu| {
            let shared = w.shared.clone().expect("shared");
            shared
                .model
                .borrow_mut()
                .set_announcers_kept(&[own_announcer()], true);
            change_world(w, gpu, |world| {
                world.made_announcers = vec![OWN_ANNOUNCER.into()]
            });
        }),
        Profile::new(
            "the web's rows (imported skins, the sample, error reports)",
            "web",
            &["Look", "Sound", "General"],
        )
        .settings(|s| {
            s.noteskin = Some("dance/mine".into());
            s.pump_noteskin = Some("pump/cmd".into());
        })
        .world(|w, gpu| {
            // A pump skin of the player's own, as its row lists it: Delta's
            // art copied into a song folder of the run's (round PN), so
            // that its tile draws a skin of its own, not the arrows above.
            ddi_desktop::library::set_extra_folders(&[pump_skin_root()]);
            change_world(w, gpu, |world| {
                world.platform = ddi_ui::screens::data::Platform::Web;
                world.sample = ddi_ui::screens::options_model::Sample::Ready;
                world.noteskins.push(("dance/mine".into(), "Mine".into()));
                world.noteskins.push(("pump/cmd".into(), "cmd".into()));
            });
        }),
        Profile::new("Peters-DDR chosen", "peters-ddr", &["Look"])
            .again(&["skin."])
            .settings(|s| s.noteskin = Some(ddi_noteskin::bundled::PETERS_DDR.into())),
        Profile::new(
            "sharing by link on, the experimental settings opened once",
            "sharing",
            &["General"],
        )
        .settings(|s| {
            s.sharing = true;
            s.experimental_seen = true;
        }),
        Profile::new(
            "signed in with Twitch (bans, blocks and chat granted)",
            "signed-in",
            &["General", "Multiplayer"],
        )
        .again(&["twitch", "twitch_chat"])
        .settings(|s| s.twitch_chat = ddi_chat::Level::Messages)
        .world(|w, gpu| {
            change_world(w, gpu, |world| {
                world.twitch = ddi_ui::screens::options_model::TwitchRow {
                    signed_in: true,
                    features: vec!["bans".into(), "blocks".into(), "chat".into()],
                    login: "ddi_player".into(),
                    ..Default::default()
                };
            });
        }),
        Profile::new("reduced motion On", "reduced-motion", &["General"])
            .again(&["reduced_motion"])
            .settings(|s| s.reduced_motion = ddi_ui::state::settings::ReducedMotion::On),
        // The system's reduced motion as the shell read it (round PX-M):
        // As the system's words and pictures, and the player's motion
        // under As the system, for each.
        Profile::new("the system's reduced motion On", "system-motion-on", &["General"])
            .again(&["reduced_motion"])
            .world(|w, gpu| system_motion(w, gpu, true)),
        Profile::new("the system's reduced motion Off", "system-motion-off", &["General"])
            .again(&["reduced_motion"])
            .world(|w, gpu| system_motion(w, gpu, false)),
        // A browser without the Gamepad API: the one line saying so.
        Profile::new("no controllers supported (a browser without them)", "no-pads", &["Controls"])
            .world(|w, gpu| change_world(w, gpu, |world| world.pads_supported = false)),
    ]);
    out
}

/// A folder holding the `web` state's pump skin `pump/cmd`
/// (`NoteSkins/pump/cmd`, round PN): a pump skin of files alone, as most
/// are, its taps the bundled Delta's first frame turned for each panel
/// (its center Delta's own; the right side mirrored by pump's default
/// Lua), the rest pump's default. In the run's home,
/// never the repository.
fn pump_skin_root() -> PathBuf {
    let home = std::env::var_os("DDI_HOME").map_or_else(std::env::temp_dir, PathBuf::from);
    let root = home.join(format!("gallery-pump-skin-{}", std::process::id()));
    let dir = root.join("NoteSkins").join("pump").join("cmd");
    let delta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/noteskins/dance/Delta");
    std::fs::create_dir_all(&dir).expect("the skin's folder");
    std::fs::write(dir.join("metrics.ini"), "[Global]\nFallbackNoteSkin=default\n").expect("its metrics");
    // A sheet's first cell (12 by 8 of them), turned `degrees` clockwise.
    let cell = |sheet: &str, degrees: f32| {
        let img = image::open(delta.join(sheet)).expect("Delta's sheet").to_rgba8();
        let n = img.width() / 12;
        let (sin, cos) = degrees.to_radians().sin_cos();
        let c = (n as f32 - 1.0) / 2.0;
        // A source pixel, clear outside the cell.
        let at = |x: i64, y: i64| -> [f32; 4] {
            if x < 0 || y < 0 || x >= i64::from(n) || y >= i64::from(n) {
                [0.0; 4]
            } else {
                img.get_pixel(x as u32, y as u32).0.map(f32::from)
            }
        };
        // Sampled between the four nearest (premultiplied, so that the
        // clear edge does not darken it).
        image::RgbaImage::from_fn(n, n, |x, y| {
            let (dx, dy) = (x as f32 - c, y as f32 - c);
            let (sx, sy) = (dx * cos + dy * sin + c, -dx * sin + dy * cos + c);
            let (x0, y0) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - x0, sy - y0);
            let mut sum = [0.0f32; 4];
            for (ox, oy, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                let p = at(x0 as i64 + ox, y0 as i64 + oy);
                let a = p[3] / 255.0;
                for k in 0..3 {
                    sum[k] += p[k] * a * w;
                }
                sum[3] += p[3] * w;
            }
            let a = sum[3] / 255.0;
            let rgb = |k: usize| if a > 0.0 { (sum[k] / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
            image::Rgba([rgb(0), rgb(1), rgb(2), sum[3].round().clamp(0.0, 255.0) as u8])
        })
    };
    for (button, sheet, degrees) in [
        ("DownLeft", "_down tap note 12x8.png", 45.0),
        ("UpLeft", "_down tap note 12x8.png", 135.0),
        ("Center", "_center tap note 12x8.png", 0.0),
        // The right side as the left: pump's default mirrors it.
        ("UpRight", "_down tap note 12x8.png", 135.0),
        ("DownRight", "_down tap note 12x8.png", 45.0),
    ] {
        cell(sheet, degrees)
            .save(dir.join(format!("{button} Tap Note.png")))
            .expect("a tap's picture");
    }
    root
}

/// The player's own announcer of the `own-announcer` state: a tag and a
/// parameter of its own, as the record's fullest worlds have one.
const OWN_ANNOUNCER: &str = "mine";

/// The player's own announcer, as the record's fullest worlds have it:
/// its script tagging a take. Round PN: and a results line, said when a
/// play fails, of four plain takes and one its script marks Profanity
/// (made-up words, the files' names; nothing of a pack we ship).
fn own_announcer() -> ddi_library::announcer::Kept {
    let mut kept = ddi_library::announcer::Kept {
        script: Some(
            "local p = Announcer.pack() \
             p:take('gameplay ready/a.ogg', { tags = { 'profanity' } }) \
             for _, f in ipairs(Announcer.files()) do \
               if f == 'evaluation f/Damn, that sucks!.ogg' then \
                 p:take(f, { tags = { 'profanity' } }) \
               elseif f:sub(1, 13) == 'evaluation f/' then p:take(f) end \
             end \
             p:tag('profanity', { label = 'Profanity', default = false }) return p"
                .into(),
        ),
        ..common::settings::own_announcer()
    };
    kept.lines.insert(
        "evaluation f".into(),
        [
            "Not this time.ogg",
            "So close, try it again.ogg",
            "Damn, that sucks!.ogg",
            "The next one is yours.ogg",
            "Shake it off.ogg",
        ]
        .iter()
        .map(|f| format!("evaluation f/{f}").into())
        .collect(),
    );
    kept
}

/// What the run made: the entries, the files (by name, with their
/// atlas's key), what went wrong.
struct Out {
    dir: PathBuf,
    entries: Vec<Value>,
    files: Vec<(String, String)>,
    names: HashMap<String, usize>,
    problems: Vec<String>,
    /// Rows exported by the states before this one (place and id), and
    /// those exported by this one.
    seen: std::collections::HashSet<String>,
    walked: Vec<String>,
}

impl Out {
    /// The state ended: what it exported counts as seen.
    fn state_done(&mut self) {
        self.seen.extend(self.walked.drain(..));
    }

    /// A file's name made unique (lower case, ASCII).
    fn name(&mut self, stem: &str) -> String {
        let n = self.names.entry(stem.to_string()).or_insert(0);
        *n += 1;
        if *n == 1 {
            format!("{stem}.png")
        } else {
            format!("{stem}-{n}.png")
        }
    }

    /// `img` kept as `<stem>.png`, in atlas `atlas`: its entry's fields.
    fn keep(&mut self, stem: &str, atlas: &str, img: &RgbImage) -> Value {
        let file = self.name(stem);
        img.save(self.dir.join("png").join(&file)).expect("a crop");
        self.files.push((file.clone(), atlas.to_string()));
        json!({ "file": file, "w": img.width(), "h": img.height() })
    }

    fn problem(&mut self, what: String) {
        eprintln!("gallery: {what}");
        self.problems.push(what);
    }
}

/// Lower case ASCII, words joined by `-`.
fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// The UI's text actor `name`'s words.
fn text_of(w: &Window, name: &str) -> Option<String> {
    match &w.ui.actor(name)?.kind {
        ddi_actor::Kind::Text(t) => Some(t.text().to_string()),
        _ => None,
    }
}

/// Actor `name` cropped from `pixels` (a frame of `w`), with the margin
/// of ground: the crop, and whether the actor was whole on view.
fn crop(w: &Window, pixels: &[u8], name: &str) -> Option<(RgbImage, bool)> {
    w.ui.bounds(name)?;
    let c = common::settings::crop(w, pixels, name, MARGIN)?;
    let [cw, ch] = c.size;
    let img = RgbImage::from_fn(cw, ch, |x, y| {
        let i = ((y * cw + x) * 4) as usize;
        image::Rgb([c.rgba[i], c.rgba[i + 1], c.rgba[i + 2]])
    });
    Some((img, c.whole))
}

/// The focus moved along the cards to row `id`, onto the cards first
/// where the focus is elsewhere; whether it got there.
fn to_row(w: &mut Window, gpu: &mut Gpu, id: &str) -> bool {
    if w.ui.focused() != Some("RowsClip") && w.env.state.borrow().option_id != id {
        w.key(gpu, "ArrowDown", "ArrowDown");
    }
    common::settings::try_to_row(gpu, w, id)
}

/// The rows of section `id` as the model makes them now.
fn defs(w: &Window, section: &str) -> Vec<OptionDef> {
    let shared = w.shared.as_ref().expect("Settings' shared state");
    let data = shared.model.borrow().data();
    data.sections
        .into_iter()
        .find(|s| s.id == section)
        .map(|s| s.options)
        .unwrap_or_default()
}

/// Whether row `o` is a switch Off and On in English.
fn is_switch(o: &OptionDef) -> bool {
    matches!(&o.kind, OptionKind::Choices(v)
        if v.len() == 2
            && v[0] == ddi_l10n::msg::common::off().as_str()
            && v[1] == ddi_l10n::msg::common::on().as_str())
}

/// What a row opens, as the manifest names it.
fn kind_name(kind: Option<Kind>, entry: &Option<Entry>) -> &'static str {
    match (kind, entry) {
        (Some(Kind::Dial), _) => "dial",
        (Some(Kind::Switch(_)), _) => "on_off",
        (Some(Kind::Explained), _) => "explained",
        (Some(_), _) => "pictures",
        (None, Some(_)) => "words",
        (None, None) => "none",
    }
}

/// How a chooser's tile is made: a still (live where its chooser draws
/// it live then), a drawing of the 2D pass, words, or nothing.
fn tile_art(spec: &Spec, k: usize, focused: bool, explained_none: bool) -> &'static str {
    let Some(t) = spec.tiles.get(k) else {
        return "none";
    };
    match &t.picture {
        Picture::Still(_) => match spec.live {
            Liveness::All => "live",
            Liveness::Focused if focused => "live",
            _ => "still",
        },
        Picture::Moving(_) => "drawing",
        Picture::Drawn(_) if explained_none => "none",
        Picture::Drawn(_) if spec.picture[1] <= 0.0 => "words",
        Picture::Drawn(_) => "drawing",
    }
}

/// A dial's picture, as the manifest names how it is made.
fn dial_art(d: &DialSpec) -> &'static str {
    match &d.picture {
        DialPicture::None => "words",
        DialPicture::Still(_) if d.live => "live",
        DialPicture::Still(_) => "still",
        DialPicture::Drawn(_) => "drawing",
    }
}

/// A card's picture from the screen's state, as the manifest names it.
fn card_art(picture: &str, strip: bool) -> &'static str {
    match picture {
        _ if strip => "state",
        "still" => "still",
        "drawn" | "drawn-off" | "mark" => "drawing",
        _ => "words",
    }
}

/// What a picture shows, read from the row (the page gathers each kind
/// in one place): generous with the hand and with sound.
fn depicts(id: &str, name: &str, kind: &str, room: bool) -> Vec<&'static str> {
    // Read from the pictures themselves where the words would mislead.
    let seen: &[(&str, &[&str])] = &[
        // The home's tiles' pictures.
        ("home.Controls", &["controller"]),
        ("home.Gameplay", &["field", "notes"]),
        ("home.Look", &["field", "notes"]),
        ("home.Multiplayer", &["hand", "room"]),
        ("home.Sound", &["sound"]),
        ("home.Songs", &["other"]),
        ("home.General", &["other"]),
        ("home.level", &["other"]),
        // A field's lanes and the hand's reach.
        ("no_stretch", &["hand", "field", "notes"]),
        // A note and the lyrics' lines; the ghost's bars.
        ("lyrics", &["sound", "field"]),
        ("ghost", &["field"]),
        // The music's waves drawn.
        ("generated_background", &["background", "sound"]),
        ("generated_palette", &["background", "sound"]),
        ("generated_over_pictures", &["background", "sound"]),
        ("mine_sound", &["sound", "notes"]),
        ("visual_offset", &["field"]),
        ("calibrate", &["sound", "field"]),
        ("touch_hand", &["hand", "controller"]),
        ("touch_controls", &["controller"]),
        ("touch_size", &["controller"]),
        ("cursor_style", &["other"]),
        ("cursor_size", &["other"]),
    ];
    if let Some((_, tags)) = seen.iter().find(|(k, _)| *k == id) {
        return tags.to_vec();
    }
    let l = format!("{} {}", id.to_lowercase(), name.to_lowercase());
    let has = |words: &[&str]| words.iter().any(|w| l.contains(w));
    let mut out = Vec::new();
    if has(&["hand", "no_stretch", "no stretch"]) {
        out.push("hand");
    }
    if has(&[
        "volume", "sound", "audio", "music", "announcer", "clap", "voice", "sample", "mute",
        "hear", "latency", "speak", "profanity", "tidy", "stadium", "studio", "assist",
    ]) {
        out.push("sound");
    }
    if has(&[
        "noteskin", "speed", "scroll", "lane", "appearance", "field", "reverse", "judg", "receptor",
        "combo", "life", "gauge", "turn", "mirror", "at_once", "cut", "no_holds", "deltas", "snap",
        "explosion", "words", "score", "hud", "preview", "layout", "position", "difficulty",
        "boos", "practice", "ruleset", "range", "gauge", "excessive", "easiest",
    ]) {
        out.push("field");
    }
    if has(&[
        "noteskin", "skin.", "pump_skin", "note", "arrow", "at_once", "cut", "no_holds", "hold",
        "mine", "onigiri", "shock", "colors", "charge", "receptor", "fewer", "jumps", "center",
        "five", "pump",
    ]) {
        out.push("notes");
    }
    if has(&[
        "bg_", "background", "generated", "palette", "movie", "brightness", "filter", "frame",
        "video", "darken", "picture",
    ]) {
        out.push("background");
    }
    if has(&["chat", "twitch", "emote"]) {
        out.push("chat");
    }
    if room || has(&["room.", "host.", "attack", "opponent", "cpu", "battle", "match", "stage"]) {
        out.push("room");
    }
    if has(&[
        "pad", "controller", "button", "bind", "keys", "key.", "touch", "gamepad", "poll",
        "input", "hint",
    ]) {
        out.push("controller");
    }
    if out.is_empty() || kind == "home" && out.len() < 2 {
        out.push("other");
    }
    out.dedup();
    out
}

/// One row's card, its states and what it opens, cropped: its entry.
fn row(
    w: &mut Window,
    gpu: &mut Gpu,
    out: &mut Out,
    place: &Where,
    section: &(String, String),
    o: &OptionDef,
    profile: &Profile,
) -> Value {
    let id = o.id.clone();
    let place = place_of(place, &id);
    // The default state's names as they were (the review page's keys);
    // another state's under its own name, in atlases of their own.
    let suffix = if profile.slug == DEFAULT {
        String::new()
    } else {
        format!("--{}", profile.slug)
    };
    let atlas = format!("{}-{}{suffix}", place.slug, slug(&section.0));
    let stem = format!("{}-{}-{}{suffix}", place.slug, slug(&section.0), slug(&id));
    let model = w.shared.as_ref().expect("shared").model.clone();
    let data = model.borrow().data();
    let choosers = data.choosers.clone();
    let (kind, entry, card) = {
        let m = model.borrow();
        (
            ch::kind(&m, &id),
            ch::entry(&m, &id),
            ch::card(&m, &id, &data.sections),
        )
    };
    let strip = o.id.starts_with(ddi_ui::screens::options_levels::CHANGED)
        || o.id == ddi_ui::screens::options_room::APPLY;
    let actions = match &o.kind {
        OptionKind::Actions(b) => b.len(),
        _ => 0,
    };
    let things = ddi_ui::screens::options_things::spec(o);
    let flips = is_switch(o) && !choosers.contains(&id);
    let kind_word = if strip {
        "strip"
    } else if things.is_some() {
        "things"
    } else if actions > 0 {
        "action"
    } else if flips {
        "flips"
    } else {
        kind_name(kind, &entry)
    };
    let mut e = json!({
        "where": place.name,
        "section": section.1,
        "section_id": section.0,
        "group": o.group,
        "id": id,
        "name": o.name(),
        "level": format!("{:?}", o.level),
        "kind": kind_word,
        "description": o.description,
        "value": o.value(),
        "card": [],
        "tiles": [],
        "profile": profile.name,
    });
    if let Some(r) = place.room {
        e["room"] = json!(r);
    }
    if let Some(home) = &o.also {
        e["also"] = json!(home);
    }
    if o.locked {
        e["locked"] = json!(true);
    }
    if !o.note.is_empty() {
        e["note"] = json!(o.note);
    }
    // The card.
    if !to_row(w, gpu, &id) {
        out.problem(format!("{}: {id}: its card never focused", place.slug));
        return e;
    }
    w.try_stills_in(gpu);
    w.frames(gpu, SETTLE);
    let switch = matches!(card, Some(CardPicture::Switch { .. }));
    let on = matches!(card, Some(CardPicture::Switch { on: true, .. }));
    let state_now = if switch { if on { "on" } else { "off" } } else { "now" };
    let shot = |w: &mut Window, gpu: &mut Gpu, out: &mut Out, state: &str| -> Option<Value> {
        let pixels = w.read(gpu);
        let (i, picture) = {
            let st = w.env.state.borrow();
            let i = st.option_rows.iter().position(|r| *r == id)?;
            let picture = st
                .cards
                .as_ref()
                .and_then(|c| c.pictures.get(i).cloned())
                .unwrap_or_default();
            (i, picture)
        };
        let Some((img, whole)) = crop(w, &pixels, &format!("Option{i}")) else {
            out.problem(format!("{}: {id}: its card not on view", place.slug));
            return None;
        };
        if !whole {
            out.problem(format!("{}: {id}: its card cut", place.slug));
        }
        let mut v = out.keep(&format!("{stem}--card-{state}"), &atlas, &img);
        v["state"] = json!(state);
        v["art"] = json!(card_art(&picture, strip));
        v["focused"] = json!(true);
        if !whole {
            v["cut"] = json!(true);
        }
        Some(v)
    };
    let mut cards = Vec::new();
    cards.extend(shot(w, gpu, out, state_now));
    // An On/Off card the other way, then back (never the level's own:
    // flipping it would rebuild Settings at Basic).
    if switch && id != ddi_ui::screens::options_levels::SHOW_ADVANCED && !o.locked && o.also.is_none() {
        let rows_before = w.env.state.borrow().option_rows.clone();
        let index = |w: &Window| defs(w, &section.0).iter().find(|r| r.id == id).map(|r| r.index);
        let before = index(w);
        let (k, back) = if on {
            (("NumpadSubtract", "-"), ("NumpadAdd", "+"))
        } else {
            (("NumpadAdd", "+"), ("NumpadSubtract", "-"))
        };
        w.key(gpu, k.0, k.1);
        let flipped = w.try_until(gpu, |w| index(w) != before);
        if flipped {
            w.try_stills_in(gpu);
            to_row(w, gpu, &id);
            w.frames(gpu, SETTLE);
            cards.extend(shot(w, gpu, out, if on { "off" } else { "on" }));
            to_row(w, gpu, &id);
            w.key(gpu, back.0, back.1);
            let again = w.try_until(gpu, |w| {
                index(w) == before && w.env.state.borrow().option_rows == rows_before
            });
            if !again {
                out.problem(format!("{}: {id}: not put back after its other state", place.slug));
            }
            w.try_stills_in(gpu);
            to_row(w, gpu, &id);
            w.frames(gpu, SETTLE);
        } else {
            out.problem(format!("{}: {id}: would not flip for its other state", place.slug));
        }
    }
    // The current state first, then the other.
    e["card"] = json!(cards);
    // What it opens (never a second place's, a locked or an unavailable
    // card's, a card of one action or a strip's, nor a switch that
    // flips in place).
    let opens = o.also.is_none()
        && !o.locked
        && !o.values().is_empty()
        && !strip
        && !flips
        && (things.is_some() || (actions == 0 && entry.is_some()));
    if !opens {
        return e;
    }
    // `DDI_GALLERY_ARRIVAL=<dir>` with `DDI_GALLERY_CLIP_ROWS=<id>,…`: the
    // chooser's first frames from its open, a frame each (round EM: a chat
    // picture's emotes arriving, with `DDI_PICTURE_EMOTES_AT` and its
    // `DDI_PICTURE_EMOTES_DELAY_MS`; the pictures' emotes forgotten first,
    // as at a session's start).
    let arrival = std::env::var("DDI_GALLERY_ARRIVAL")
        .ok()
        .filter(|_| std::env::var("DDI_GALLERY_CLIP_ROWS").is_ok_and(|r| r.split(',').any(|x| x == id)));
    if arrival.is_some() {
        ddi_shell::picture_emotes::reset(Some(Box::new(ddi_desktop::chat::PictureIo::default())));
    }
    w.key(gpu, "Enter", "Enter");
    if let Some(dir) = arrival {
        let dir = PathBuf::from(dir).join(&stem);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the clip's folder");
        // Each frame's time (its tick: the screens, the stills, the
        // pictures' emotes taken in; not the read back) said at the end.
        let mut longest = std::time::Duration::ZERO;
        let mut total = std::time::Duration::ZERO;
        let mut over = Vec::new();
        for k in 0..150 {
            let pixels = w.read(gpu);
            image::save_buffer(dir.join(format!("{k:05}.png")), &pixels, w.size[0], w.size[1], image::ColorType::Rgba8)
                .expect("a clip's frame");
            let at = std::time::Instant::now();
            w.tick(gpu);
            let took = at.elapsed();
            longest = longest.max(took);
            total += took;
            // Round PX-M: the frames over 50 ms on opening, by number.
            if took.as_millis() > 50 {
                over.push(format!("{k}: {:.0} ms", took.as_secs_f64() * 1000.0));
            }
        }
        eprintln!(
            "arrival {id}: 150 frames, longest {:.1} ms, mean {:.1} ms, over 50 ms {over:?}; {}",
            longest.as_secs_f64() * 1000.0,
            total.as_secs_f64() * 1000.0 / 150.0,
            ddi_shell::picture_emotes::report()
        );
    }
    if !w.try_open_drawn(gpu) {
        out.problem(format!("{}: {id}: its chooser never drawn", place.slug));
        common::settings::try_close(gpu, w);
        return e;
    }
    w.frames(gpu, w.settle);
    let tiles = match (&entry, things) {
        (_, Some(spec)) => chooser_tiles(w, gpu, out, &place, &stem, &atlas, &id, &spec, false),
        (Some(Entry::Tiles(spec)), None) => {
            let none = kind == Some(Kind::Explained)
                && options_explained::diagram(&id) == Some(Diagram::None);
            chooser_tiles(w, gpu, out, &place, &stem, &atlas, &id, spec, none)
        }
        (Some(Entry::Dial(d)), None) => dial(w, gpu, out, &place, &stem, &atlas, &id, d),
        (None, None) => Vec::new(),
    };
    e["tiles"] = json!(tiles);
    if !common::settings::try_close(gpu, w) {
        out.problem(format!("{}: {id}: its chooser never closed", place.slug));
    }
    e
}

/// An open chooser's tiles, each cropped as drawn (one not whole on view
/// scrolled to by moving the focus to it).
#[allow(clippy::too_many_arguments)]
fn chooser_tiles(
    w: &mut Window,
    gpu: &mut Gpu,
    out: &mut Out,
    place: &Where,
    stem: &str,
    atlas: &str,
    id: &str,
    spec: &Spec,
    explained_none: bool,
) -> Vec<Value> {
    // Assist clap's and Mine sound's (round PX-D): the On tile heard, held
    // just after its first clap or mine sound, so that its strip shows it.
    let sounds = ddi_ui::screens::options_sounds::has_scenes(id);
    if sounds {
        use ddi_ui::screens::options_sounds::{scene_name, tile_scene};
        w.key(gpu, "ArrowRight", "ArrowRight");
        let first = tile_scene(id, 1).and_then(|s| s.cues.first().map(|c| c.at)).unwrap_or(0.0);
        if !held(w, gpu, scene_name(id, 1), first + 0.06) {
            out.problem(format!("{}: {id}: its On tile never heard", place.slug));
        }
        w.frames(gpu, SETTLE);
    }
    let n = w.env.state.borrow().chooser.as_ref().map_or(0, |c| c.tiles.len());
    if n != spec.tiles.len() {
        out.problem(format!(
            "{}: {id}: the chooser shows {n} tiles, its spec {}",
            place.slug,
            spec.tiles.len()
        ));
    }
    let mut pixels = w.read(gpu);
    let mut tiles = Vec::new();
    for k in 0..n {
        let name = format!("Tile{k}");
        let mut got = crop(w, &pixels, &name);
        if !got.as_ref().is_some_and(|(_, whole)| *whole) {
            // Scrolled to: the focus moved to it.
            for _ in 0..200 {
                let focus = w.env.state.borrow().chooser.as_ref().map_or(k, |c| c.focus);
                if focus == k {
                    break;
                }
                let (a, b) = if focus < k {
                    ("ArrowRight", "ArrowDown")
                } else {
                    ("ArrowLeft", "ArrowUp")
                };
                w.key(gpu, a, a);
                w.tick(gpu);
                if w.env.state.borrow().chooser.as_ref().map_or(k, |c| c.focus) == focus {
                    w.key(gpu, b, b);
                    w.tick(gpu);
                }
            }
            w.try_open_drawn(gpu);
            w.frames(gpu, SETTLE);
            pixels = w.read(gpu);
            got = crop(w, &pixels, &name);
        }
        let Some((img, whole)) = got else {
            out.problem(format!("{}: {id}: tile {k} not on view", place.slug));
            continue;
        };
        if !whole {
            out.problem(format!("{}: {id}: tile {k} cut", place.slug));
        }
        let focused = w.env.state.borrow().chooser.as_ref().is_some_and(|c| c.focus == k);
        let mut v = out.keep(&format!("{stem}--tile-{k}"), atlas, &img);
        if let Some(t) = spec.tiles.get(k) {
            v["value"] = json!(t.label);
            v["sentence"] = json!(t.note);
            if spec.groups.len() > 1 {
                v["strip"] = json!(spec.groups.get(t.group).and_then(|g| g.heading.clone()));
            }
        }
        v["art"] = json!(tile_art(spec, k, focused, explained_none));
        v["focused"] = json!(focused);
        if !whole {
            v["cut"] = json!(true);
        }
        tiles.push(v);
    }
    if sounds {
        ddi_ui::state::sound_preview::hold_at(None);
    }
    // `DDI_GALLERY_CLIP=<dir>` with `DDI_GALLERY_CLIP_ROWS=<id>,…`: those
    // choosers' frames, the focus on each tile in turn, 30 a second
    // (`<stem>/<n>.png`; round PX-I, for the rows only This room shows).
    if let Ok(dir) = std::env::var("DDI_GALLERY_CLIP")
        && std::env::var("DDI_GALLERY_CLIP_ROWS").is_ok_and(|r| r.split(',').any(|x| x == id))
    {
        let dir = PathBuf::from(dir).join(stem);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the clip's folder");
        for _ in 0..n {
            if w.env.state.borrow().chooser.as_ref().is_none_or(|c| c.focus == 0) {
                break;
            }
            w.key(gpu, "ArrowLeft", "ArrowLeft");
            w.tick(gpu);
        }
        // (The window draws unread: each kept frame read back.)
        let mut kept = 0;
        for k in 0..n {
            if k > 0 {
                w.key(gpu, "ArrowRight", "ArrowRight");
            }
            for _ in 0..36 {
                let pixels = w.read(gpu);
                image::save_buffer(dir.join(format!("{kept:05}.png")), &pixels, w.size[0], w.size[1], image::ColorType::Rgba8)
                    .expect("a clip's frame");
                kept += 1;
                w.tick(gpu);
            }
        }
    }
    tiles
}

/// An open dial: its picture at its least, its current and its greatest
/// value, then the whole dial at its current one; left by Back, nothing
/// changed.
#[allow(clippy::too_many_arguments)]
fn dial(
    w: &mut Window,
    gpu: &mut Gpu,
    out: &mut Out,
    place: &Where,
    stem: &str,
    atlas: &str,
    id: &str,
    d: &DialSpec,
) -> Vec<Value> {
    let n = d.values.len();
    let has_picture = !matches!(d.picture, DialPicture::None);
    let value = |w: &Window| w.env.state.borrow().dial.as_ref().map(|d| d.value);
    let mut shots: Vec<(usize, Value)> = Vec::new();
    let mut take = |w: &mut Window, gpu: &mut Gpu, out: &mut Out, which: usize, what: &str, whole_dial: bool| {
        w.try_open_drawn(gpu);
        w.frames(gpu, SETTLE);
        let pixels = w.read(gpu);
        let name = if whole_dial || !has_picture { "Panel" } else { "DialPicture" };
        let Some((img, whole)) = crop(w, &pixels, name) else {
            out.problem(format!("{}: {id}: the dial's {what} not on view", place.slug));
            return;
        };
        let v_now = value(w).unwrap_or(0);
        let mut v = out.keep(&format!("{stem}--dial-{which}"), atlas, &img);
        v["dial"] = json!(what);
        v["value"] = json!(d.values.get(v_now).cloned().unwrap_or_default());
        v["sentence"] = json!(w.env.state.borrow().dial.as_ref().map(|d| d.sentence.clone()).unwrap_or_default());
        v["art"] = json!(if whole_dial && has_picture { "drawing" } else { dial_art(d) });
        if !whole {
            v["cut"] = json!(true);
        }
        shots.push((which, v));
    };
    // The volumes' (round PX-D): what plays held at a second of the
    // announcer's line over the music, so that the spectrum shows both.
    let sound = matches!(id, "volume" | "announcer_volume");
    if sound && !held(w, gpu, "mix", 2.05) {
        out.problem(format!("{}: {id}: its preview never heard", place.slug));
    }
    take(w, gpu, out, 1, "now", false);
    take(w, gpu, out, 3, "whole", true);
    if sound {
        // The same without the sounds' outline, for the comparison.
        ddi_ui::screens::options_spectrum::set_outline(false);
        take(w, gpu, out, 4, "now, without the sounds' outline", false);
        ddi_ui::screens::options_spectrum::set_outline(true);
    }
    for _ in 0..n + 2 {
        if value(w) == Some(0) {
            break;
        }
        w.key(gpu, "ArrowLeft", "ArrowLeft");
        w.tick(gpu);
    }
    take(w, gpu, out, 0, "least", false);
    for _ in 0..n + 2 {
        if value(w) == Some(n.saturating_sub(1)) {
            break;
        }
        w.key(gpu, "ArrowRight", "ArrowRight");
        w.tick(gpu);
    }
    take(w, gpu, out, 2, "greatest", false);
    if sound {
        ddi_ui::state::sound_preview::hold_at(None);
    }
    shots.sort_by_key(|(k, _)| *k);
    shots.into_iter().map(|(_, v)| v).collect()
}

/// The open section's rows, each in the order the screen shows them:
/// under a state other than the default one, those no earlier state
/// exported (by place and id) and those the state shows otherwise
/// ([`Profile::again`]).
fn section(w: &mut Window, gpu: &mut Gpu, out: &mut Out, place: &Where, profile: &Profile) {
    w.try_stills_in(gpu);
    w.frames(gpu, w.settle);
    let (id, rows) = {
        let st = w.env.state.borrow();
        (st.section.clone(), st.option_rows.clone())
    };
    let shared = w.shared.as_ref().expect("shared").model.clone();
    let name = shared
        .borrow()
        .data()
        .sections
        .iter()
        .find(|s| s.id == id)
        .map_or(id.clone(), |s| s.name.clone());
    let defs = defs(w, &id);
    let ids: Vec<String> = defs.iter().map(|o| o.id.clone()).collect();
    if ids != rows {
        out.problem(format!("{}: {id}: the screen's rows {rows:?}, the model's {ids:?}", place.slug));
    }
    let (t, frames) = (std::time::Instant::now(), w.frames);
    let mut walked = 0;
    for o in &defs {
        let key = seen_key(&place_of(place, &o.id), &o.id);
        if !profile.wants(&o.id, out.seen.contains(&key)) {
            continue;
        }
        walked += 1;
        let e = row(w, gpu, out, place, &(id.clone(), name.clone()), o, profile);
        out.entries.push(e);
        out.walked.push(key);
    }
    println!(
        "gallery: {} {id} ({}): {walked} of {} rows, {} frames in {:.0} s",
        place.slug,
        profile.slug,
        defs.len(),
        w.frames - frames,
        t.elapsed().as_secs_f64()
    );
}

thread_local! {
    /// The library Settings is opened over (a song folder of its own,
    /// empty), as the window's is.
    static SONGS: RefCell<Option<Rc<ddi_desktop::songs::Songs>>> = const { RefCell::new(None) };
}

/// Settings' window at the gallery's size, on its held clock, `each`
/// run before each frame.
fn window(gpu: &mut Gpu, room: Option<SharedRoom>, mut each: Option<Box<dyn FnMut()>>) -> Window {
    let songs = SONGS.with(|s| s.borrow().clone());
    // Its sound previews through a player with no device, on a clock the
    // frames move a 60th of a second (round PX-D: the volumes' dials and
    // the clap's and mine's tiles drawn at a second held,
    // `sound_preview::hold_at`).
    let clock = Arc::new(AtomicU64::new(1_000_000_000));
    let c = clock.clone();
    let audio = ddi_desktop::audio::Audio::headless(1.0, Some(Arc::new(move || c.load(Ordering::Relaxed))));
    let player: ddi_desktop::preview::SharedPlayer = Rc::new(RefCell::new(ddi_desktop::preview::Player::with(
        audio,
        ddi_desktop::preview::PreviewSong::bundled,
    )));
    PLAYER.with(|k| *k.borrow_mut() = Some(player.clone()));
    let p = player.clone();
    let frame: Box<dyn FnMut()> = Box::new(move || {
        clock.fetch_add(1_000_000_000 / 60, Ordering::Relaxed);
        p.borrow_mut().tick();
        if let Some(f) = &mut each {
            f();
        }
    });
    let mut w = settings_window_heard(gpu, size(), ratio(), songs, room, Some(player), move |w| {
        w.ui.set_clock(CLOCK);
        // What the platform's threads found taken in each frame, as the
        // window does (the announcers, whose line the volumes play).
        let shared = w.shared.clone();
        let mut frame = frame;
        w.each_frame = Some(Box::new(move || {
            frame();
            if let Some(s) = &shared {
                s.take_pending();
            }
        }));
    });
    // Only the frames cropped are read back.
    w.unread(gpu);
    // The announcers found (on a thread) before anything is read: their
    // rows and the line the volumes play.
    for _ in 0..WAIT {
        if w.shared.as_ref().is_some_and(|s| !s.model.borrow().world.announcer_offers.is_empty()) {
            // The rows changed: told to the screens, as the window does.
            w.ui.broadcast(ddi_ui::Message::new(ddi_ui::screens::options::OPTIONS_CHANGED));
            w.tick(gpu);
            break;
        }
        w.tick(gpu);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    w
}

/// The home's tiles: each section's, then the level's.
fn home(gpu: &mut Gpu, out: &mut Out) {
    let mut w = window(gpu, None, None);
    let ids = w.env.state.borrow().option_sections.clone();
    let data = w.shared.as_ref().unwrap().model.borrow().data();
    // Look's tile's arrows (its still, asked once the home idled).
    if let Some(look) = ids.iter().position(|s| s == "Look") {
        let name = format!("Tile{look}.Picture");
        if !w.try_until(gpu, |w| w.ui.actor(&name).is_some()) {
            out.problem("home: Look's tile's picture never came".into());
        }
        // Every still of the home's in (Look's other skins come after).
        if !w.try_until(gpu, |w| {
            let [asked, drawn] = w.env.state.borrow().home_stills;
            asked > 0 && drawn == asked
        }) {
            out.problem("home: the home's stills never all came".into());
        }
    }
    w.frames(gpu, w.settle);
    let pixels = w.read(gpu);
    for i in 0..=ids.len() {
        let tile = format!("Tile{i}");
        let Some((img, whole)) = crop(&w, &pixels, &tile) else {
            if i < ids.len() {
                out.problem(format!("home: tile {i} not on view"));
            }
            continue;
        };
        let (sid, about) = match ids.get(i) {
            Some(s) => (
                s.clone(),
                data.sections.iter().find(|x| x.id == *s).map(|x| x.about.clone()).unwrap_or_default(),
            ),
            None => ("level".to_string(), String::new()),
        };
        let name = text_of(&w, &format!("{tile}.Name")).unwrap_or_default();
        let art = if w.ui.actor(&format!("{tile}.Picture")).is_some() {
            if sid == "Look" || sid == "Gameplay" { "still" } else { "drawing" }
        } else {
            "words"
        };
        let mut v = out.keep(&format!("settings-home-{}--card-now", slug(&sid)), "settings-home", &img);
        v["state"] = json!("now");
        v["art"] = json!(art);
        let dotted = format!("{tile}.");
        v["focused"] = json!(w.ui.focused().is_some_and(|f| f == tile || f.starts_with(&dotted)));
        if !whole {
            v["cut"] = json!(true);
        }
        let mut e = json!({
            "where": "Settings",
            "section": "Home",
            "section_id": "home",
            "group": "",
            "id": format!("home.{sid}"),
            "name": name,
            "level": "Basic",
            "kind": "home",
            "profile": "default",
            "description": about,
            "card": [v],
            "tiles": [],
        });
        e["depicts"] = json!(depicts(&format!("home.{sid}"), "", "home", false));
        out.entries.push(e);
    }
}

/// The online room over the fake room: alice hosts with bob (a co-host)
/// and carol, live (attacks, adaptive charts, CPUs offered); everyone's
/// client connected.
fn online_scene() -> Scene {
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        ROOM,
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default().with_live(),
        clock.clone(),
    )
    .shared();
    for who in ["bob", "carol"] {
        server
            .borrow_mut()
            .join(Identity::new(format!("dev:{who}")), who, Intent::Play)
            .unwrap();
    }
    server
        .borrow_mut()
        .authority(Command::SetCoHost {
            participant: ParticipantId(2),
            on: true,
        })
        .unwrap();
    let data = library(0, 0x1000);
    let all: Songs = Rc::new(data.songs.clone());
    let people = ["alice", "bob", "carol"]
        .into_iter()
        .map(|who| person(&server, who, data.clone(), &all, [1280.0, 720.0]))
        .collect();
    let mut scene = Scene {
        clock,
        server,
        people,
    };
    scene.run(5.0);
    scene
}

/// This room in the online room over the fake room, as person `who`
/// of it (0 alice, its host; 1 bob, a co-host; 2 carol).
fn online_room(
    gpu: &mut Gpu,
    out: &mut Out,
    fresh: &dyn Fn(),
    who: usize,
    place: &Where,
    profile: &Profile,
) {
    fresh();
    let scene = Rc::new(RefCell::new(online_scene()));
    let room = scene.borrow().people[who].room.clone();
    room.borrow_mut().set_rules_seen(true);
    let ticked = scene.clone();
    let each: Box<dyn FnMut()> = Box::new(move || {
        let s = ticked.borrow();
        s.clock.advance(16);
        let now = s.clock.now().0;
        for p in &s.people {
            p.room.borrow_mut().tick(now);
        }
    });
    let mut w = window(gpu, Some(room), Some(each));
    section(&mut w, gpu, out, place, profile);
}

/// Each crop's atlas and place in it, by its file's name.
type Places = BTreeMap<String, (String, u32, u32)>;

/// An atlas made: its crops (their indexes), its bytes, its size and
/// each crop's place.
type Sheet = (Vec<usize>, Vec<u8>, [u32; 2], Vec<[u32; 2]>);

/// The crops of each atlas key packed in shelves, written as lossless
/// WebP (split where one would pass 8 MB or 8,192 px a side); each
/// file's atlas and place.
fn atlases(out: &mut Out) -> (Places, Vec<Value>) {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for (file, key) in &out.files {
        match groups.iter_mut().find(|(k, _)| k == key) {
            Some((_, v)) => v.push(file.clone()),
            None => groups.push((key.clone(), vec![file.clone()])),
        }
    }
    let png = out.dir.join("png");
    let dir = out.dir.join("atlas");
    std::fs::create_dir_all(&dir).expect("the atlases' folder");
    let mut places = BTreeMap::new();
    let mut list = Vec::new();
    for (key, files) in groups {
        let imgs: Vec<(String, RgbImage)> = files
            .iter()
            .map(|f| (f.clone(), image::open(png.join(f)).expect("a crop").to_rgb8()))
            .collect();
        // Pages by height, then halved while one is too many bytes.
        let mut pages: Vec<Vec<usize>> = vec![Vec::new()];
        let mut height = 0;
        let (mut x, mut shelf) = (0, 0);
        for (i, (_, img)) in imgs.iter().enumerate() {
            if x > 0 && x + img.width() > ATLAS_W {
                height += shelf + ATLAS_GAP;
                x = 0;
                shelf = 0;
            }
            if height + shelf.max(img.height()) > ATLAS_MAX && !pages.last().unwrap().is_empty() {
                pages.push(Vec::new());
                height = 0;
                x = 0;
                shelf = 0;
            }
            pages.last_mut().unwrap().push(i);
            x += img.width() + ATLAS_GAP;
            shelf = shelf.max(img.height());
        }
        let mut done: Vec<Sheet> = Vec::new();
        while let Some(page) = pages.pop() {
            let (bytes, size, at) = pack(&imgs, &page);
            if bytes.len() > ATLAS_BYTES && page.len() > 1 {
                let (a, b) = page.split_at(page.len() / 2);
                pages.push(b.to_vec());
                pages.push(a.to_vec());
                continue;
            }
            done.push((page, bytes, size, at));
        }
        done.sort_by_key(|(p, ..)| p[0]);
        for (n, (page, bytes, size, at)) in done.into_iter().enumerate() {
            let name = format!("{key}-{n}.webp");
            std::fs::write(dir.join(&name), &bytes).expect("an atlas");
            for (i, xy) in page.iter().zip(at) {
                places.insert(imgs[*i].0.clone(), (name.clone(), xy[0], xy[1]));
            }
            // Its bytes printed, not kept: live pictures differ a little
            // run to run, the manifest never.
            println!("gallery: {name}: {}x{}, {} crops, {} bytes", size[0], size[1], page.len(), bytes.len());
            list.push(json!({ "file": name, "w": size[0], "h": size[1], "crops": page.len() }));
        }
    }
    (places, list)
}

/// Crops `page` of `imgs` placed in shelves 8 px apart, as a lossless
/// WebP: its bytes, size and each crop's place.
fn pack(imgs: &[(String, RgbImage)], page: &[usize]) -> (Vec<u8>, [u32; 2], Vec<[u32; 2]>) {
    let mut at = Vec::new();
    let (mut x, mut y, mut shelf, mut wide) = (0, 0, 0, 0);
    for &i in page {
        let img = &imgs[i].1;
        if x > 0 && x + img.width() > ATLAS_W {
            y += shelf + ATLAS_GAP;
            x = 0;
            shelf = 0;
        }
        at.push([x, y]);
        x += img.width() + ATLAS_GAP;
        wide = wide.max(x - ATLAS_GAP);
        shelf = shelf.max(img.height());
    }
    let size = [wide.max(1), (y + shelf).max(1)];
    let mut sheet = RgbImage::from_pixel(size[0], size[1], image::Rgb([0, 0, 0]));
    for (&i, xy) in page.iter().zip(&at) {
        image::imageops::replace(&mut sheet, &imgs[i].1, i64::from(xy[0]), i64::from(xy[1]));
    }
    let mut bytes = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
        .write_image(sheet.as_raw(), size[0], size[1], image::ExtendedColorType::Rgb8)
        .expect("a WebP");
    (bytes, size, at)
}

/// The game's commit, as Git names it.
fn commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// A device the game has met, calibrated: its offset +18 ms.
fn known(id: String, facts: ddi_platform::DeviceFacts) -> ddi_ui::state::settings::OffsetProfile {
    ddi_ui::state::settings::OffsetProfile {
        id,
        label: String::new(),
        facts: Some(facts),
        offset: 0.018,
        calibrated: true,
        asked: None,
        last_seen: 1_764_000_000_000.0,
    }
}

thread_local! {
    /// The gallery's preview player (what it was given, said where a
    /// picture's sound never came).
    static PLAYER: RefCell<Option<ddi_desktop::preview::SharedPlayer>> = const { RefCell::new(None) };
}

/// Frames until a sound preview named `name` is heard (its music decoded
/// on a thread), then what is heard held at its second `at`; whether it
/// was.
fn held(w: &mut Window, gpu: &mut Gpu, name: &str, at: f64) -> bool {
    use ddi_ui::state::sound_preview;
    for _ in 0..WAIT {
        // Heard, and the voice's line in where the scene says one (it is
        // decoded on a thread).
        let voiced = |h: &sound_preview::Heard| name != "mix" || h.waves.has(sound_preview::Track::Voice);
        if sound_preview::heard().is_some_and(|h| h.scene == name && voiced(&h)) {
            // Held, then moved by a hair for half a second: every live
            // tile is drawn again at the second held (one a frame is
            // readied, and a focus moved readies them again).
            for k in 0..30 {
                sound_preview::hold_at(Some(at + k as f64 * 1e-6));
                w.tick(gpu);
            }
            return true;
        }
        w.tick(gpu);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let given = PLAYER.with(|k| k.borrow().as_ref().map(|p| p.borrow().given()));
    eprintln!("gallery: {name} never heard as wanted: {given:?}");
    false
}

#[test]
#[ignore = "an export for review: DDI_GALLERY=<dir>"]
fn settings_gallery() {
    let Some(dir) = std::env::var_os("DDI_GALLERY").map(PathBuf::from) else {
        eprintln!("DDI_GALLERY names no folder: nothing written");
        return;
    };
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    let only: Option<Vec<String>> = std::env::var("DDI_GALLERY_ONLY")
        .ok()
        .map(|v| v.split(',').map(str::to_string).collect());
    let wanted = |id: &str| only.as_ref().is_none_or(|o| o.iter().any(|x| x == id));
    for sub in ["png", "atlas"] {
        let _ = std::fs::remove_dir_all(dir.join(sub));
        std::fs::create_dir_all(dir.join(sub)).expect("the gallery's folder");
    }
    let mut out = Out {
        dir: dir.clone(),
        entries: Vec::new(),
        files: Vec::new(),
        names: HashMap::new(),
        problems: Vec::new(),
        seen: Default::default(),
        walked: Vec::new(),
    };
    // English, Advanced, motion as it is (not reduced; with
    // `DDI_GALLERY_STILLS=1` reduced, so that every tile is its still at
    // its moment, as a card shows it), a fresh store.
    let stills = std::env::var_os("DDI_GALLERY_STILLS").is_some();
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    // `DDI_GALLERY_LANG=ja` for a language's pictures.
    let lang = std::env::var("DDI_GALLERY_LANG").unwrap_or_else(|_| "en".into());
    assert!(ddi_l10n::set_language(&lang), "no language {lang}");
    ddi_l10n::set_advanced(true);
    let base = || Settings {
        level: Level::Advanced,
        language: Some(lang.clone()),
        reduced_motion: if stills {
            ddi_ui::state::settings::ReducedMotion::On
        } else {
            Default::default()
        },
        // One known sound output and one display (round PX-D: their
        // offsets' cards, each dial with its Forget).
        audio_profiles: vec![known(
            ddi_platform::devices::desktop_audio_id("CoreAudio", "Speakers", 48_000, 12),
            ddi_platform::DeviceFacts::Audio {
                name: Some("Speakers".into()),
                rate: 48_000,
                latency_ms: 12,
                link: None,
            },
        )],
        display_profiles: vec![known(
            ddi_platform::devices::desktop_display_id(Some("Built-in display"), 1512, 982, 2.0),
            ddi_platform::DeviceFacts::Display {
                name: Some("Built-in display".into()),
                width: 1512,
                height: 982,
                scale_percent: 200,
                refresh_hz: None,
            },
        )],
        ..Settings::default()
    };
    let fresh = || base().save();
    fresh();
    // A library with one song folder (`/Songs`, as the entries' record
    // has it: none on this machine, so nothing is read and no path of
    // the machine's shows), as a player's Settings lists one.
    ddi_desktop::library::set_folders(&[PathBuf::from("/Songs")]);
    let songs = ddi_desktop::songs::Songs::new(Vec::new());
    songs.skip_offer();
    SONGS.with(|s| *s.borrow_mut() = Some(songs));
    let default = Profile::new("default", DEFAULT, &[]);
    // The home, then every section, each in a window of its own.
    if wanted("Home") {
        home(&mut gpu, &mut out);
    }
    let ids = {
        let w = window(&mut gpu, None, None);
        assert_eq!(w.env.reduced(), stills, "motion reduced");
        w.env.state.borrow().option_sections.clone()
    };
    for id in &ids {
        if !wanted(id) {
            continue;
        }
        fresh();
        let mut w = window(&mut gpu, None, None);
        common::settings::open_section(&mut gpu, &mut w, id);
        section(&mut w, &mut gpu, &mut out, &SETTINGS, &default);
    }
    // This room as its host: CPU practice (the run's practice room, on a
    // clock the frames move), then an online room over the fake room.
    let room = ddi_ui::screens::options_room::SECTION;
    if wanted(room) {
        fresh();
        let now = Rc::new(Cell::new(1_700_000_000_000u64));
        let clock = now.clone();
        ddi_desktop::room::clock_for_tests(Rc::new(move || clock.get()));
        ddi_desktop::room::seed_for_tests(common::practice::SEED);
        let room = ddi_desktop::room::current();
        room.borrow_mut().set_rules_seen(true);
        let ticked = room.clone();
        let each: Box<dyn FnMut()> = Box::new(move || {
            now.set(now.get() + 16);
            ticked.borrow_mut().tick(now.get());
        });
        let mut w = window(&mut gpu, Some(room), Some(each));
        section(&mut w, &mut gpu, &mut out, &PRACTICE, &default);
        drop(w);
        ddi_desktop::room::discard();
        online_room(&mut gpu, &mut out, &fresh, 0, &ONLINE, &default);
    }
    out.state_done();
    // Round PX-M: every other state, the rows it shows that no earlier
    // state did (and those it shows otherwise), in the sections it
    // changes; This room as a co-host and as a plain player.
    // (`DDI_GALLERY_STATES=chat,web` those alone; `none` none.)
    let states: Option<Vec<String>> = std::env::var("DDI_GALLERY_STATES")
        .ok()
        .map(|v| v.split(',').map(str::to_string).collect());
    let state_wanted = |slug: &str| states.as_ref().is_none_or(|o| o.iter().any(|x| x == slug));
    for profile in profiles() {
        if !state_wanted(&profile.slug) {
            continue;
        }
        for id in &profile.sections {
            if !wanted(id) || !ids.iter().any(|s| s == id) {
                continue;
            }
            let mut s = base();
            (profile.settings)(&mut s);
            s.save();
            let mut w = window(&mut gpu, None, None);
            (profile.world)(&mut w, &mut gpu);
            common::settings::open_section(&mut gpu, &mut w, id);
            section(&mut w, &mut gpu, &mut out, &SETTINGS, &profile);
            // Nothing told of the system for the next state.
            ddi_ui::state::settings::set_system_motion(None);
        }
        out.state_done();
    }
    if wanted(room) {
        for (who, place, name, slug) in [
            (1, &ONLINE_COHOST, "a co-host of an online room", "co-host"),
            (2, &ONLINE_PLAYER, "a player of an online room", "player"),
        ] {
            if !state_wanted(slug) {
                continue;
            }
            let profile = Profile::new(name, slug, &[]);
            online_room(&mut gpu, &mut out, &fresh, who, place, &profile);
            out.state_done();
        }
    }
    // Each entry's reading, then the atlases.
    for e in &mut out.entries {
        if e.get("depicts").is_some() {
            continue;
        }
        let d = depicts(
            e["id"].as_str().unwrap_or_default(),
            e["name"].as_str().unwrap_or_default(),
            e["kind"].as_str().unwrap_or_default(),
            e["where"] != "Settings" || e["section_id"] == "Multiplayer",
        );
        e["depicts"] = json!(d);
    }
    let (places, list) = atlases(&mut out);
    for e in &mut out.entries {
        for part in ["card", "tiles"] {
            if let Some(items) = e[part].as_array_mut() {
                for v in items {
                    let file = v["file"].as_str().unwrap_or_default().to_string();
                    if let Some((atlas, x, y)) = places.get(&file) {
                        v["atlas"] = json!(atlas);
                        v["x"] = json!(x);
                        v["y"] = json!(y);
                    }
                }
            }
        }
    }
    let manifest = json!({
        "scale": ratio(),
        "size": size(),
        "layout": [size()[0] as f32 / ratio(), size()[1] as f32 / ratio()],
        "margin": MARGIN * ratio(),
        "commit": commit(),
        "language": lang,
        "level": "Advanced",
        "atlases": list,
        "entries": out.entries,
        "problems": out.problems,
    });
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).expect("JSON") + "\n",
    )
    .expect("the manifest");
    let path: &Path = &dir;
    println!(
        "gallery: {} entries, {} files, {} atlases, {} problems in {}",
        manifest["entries"].as_array().map_or(0, Vec::len),
        out.files.len(),
        manifest["atlases"].as_array().map_or(0, Vec::len),
        out.problems.len(),
        path.display()
    );
}
