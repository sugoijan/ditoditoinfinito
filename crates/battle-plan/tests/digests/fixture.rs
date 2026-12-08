//! The plans `digests.tsv` pins and how they are made: shared by the
//! test (`../digests.rs`, natively and under WASI) and the example
//! `wasm_digests` (on `wasm32-unknown-unknown`, the target the room's
//! server and the web run).

#![allow(dead_code)]

use ddi_battle_plan::{PlanRules, changed_tag, plan};
use ddi_chart::Song;
use ddi_room::{AtEasiest, AttacksAtOnce, Charts, MatchDifficulty, MatchRules, ShocksPerAttack};

/// The rule sets the fixture plans under: a hosted room's rules and their
/// variations a plan reads (Adaptive's ladder, Shocks per attack, Attacks
/// at once, Timing difficulty and Boos, When life runs out, a stage's
/// rules changed during the match).
pub fn fixture_rules() -> Vec<(&'static str, PlanRules)> {
    let hosted = MatchRules::hosted();
    let with = |f: &dyn Fn(&mut MatchRules), changed: bool| {
        let mut r = hosted.clone();
        f(&mut r);
        PlanRules {
            changed: changed.then(|| {
                changed_tag(r.difficulty, r.boos, r.charts, r.life_out() == AtEasiest::PlayOn)
            }),
            ..PlanRules::of(&r)
        }
    };
    vec![
        ("hosted", with(&|_| {}, false)),
        ("adaptive", with(&|r| r.charts = Charts::Adaptive, false)),
        (
            "shocks2-once1",
            with(
                &|r| {
                    r.shocks = ShocksPerAttack::Two;
                    r.at_once = AttacksAtOnce::One;
                },
                false,
            ),
        ),
        (
            "shocks8-nolimit",
            with(
                &|r| {
                    r.shocks = ShocksPerAttack::Eight;
                    r.at_once = AttacksAtOnce::NoLimit;
                },
                false,
            ),
        ),
        (
            "hard-boos-out",
            with(
                &|r| {
                    r.difficulty = MatchDifficulty::Hard;
                    r.boos = true;
                    r.easiest = AtEasiest::Out;
                    r.life_out_any_chart = false;
                },
                false,
            ),
        ),
        ("easy-changed", with(&|r| r.difficulty = MatchDifficulty::Easy, true)),
        (
            "adaptive-shocks6-changed",
            with(
                &|r| {
                    r.charts = Charts::Adaptive;
                    r.shocks = ShocksPerAttack::Six;
                },
                true,
            ),
        ),
    ]
}

/// The bundled songs' simfiles, compiled in (the test runs under WASI
/// too, with no files: the plans the room's server makes in wasm are the
/// devices').
pub const BUNDLED: [(&str, &str, &[u8]); 4] = [
    ("beatucada", "ssc", include_bytes!("../../../../assets/songs/beatucada/Beatucada.ssc")),
    ("into-my-dream", "ssc", include_bytes!("../../../../assets/songs/into-my-dream/Into My Dream.ssc")),
    (
        "some-things-must",
        "ssc",
        include_bytes!("../../../../assets/songs/some-things-must/Some Things Must (OutFox Edit).ssc"),
    ),
    ("sweeteners", "ssc", include_bytes!("../../../../assets/songs/sweeteners/Sweeteners.ssc")),
];

/// The bundled songs, read as the library reads them (their generated
/// chart versions among their charts), by folder.
pub fn bundled() -> Vec<(String, Song)> {
    BUNDLED
        .iter()
        .map(|(name, ext, bytes)| {
            let text = String::from_utf8_lossy(bytes).into_owned();
            (name.to_string(), ddi_library::scan::parse_simfile(&text, ext).unwrap())
        })
        .collect()
}

/// Every plan the fixture names, as one line each: the song's folder, the
/// chart's index and digest, the rule set and the plan's digest. Every
/// chart under a hosted room's rules; each four-lane single chart under
/// every rule set.
pub fn fixture_lines() -> Vec<String> {
    let rules = fixture_rules();
    let mut lines = Vec::new();
    for (name, song) in bundled() {
        for c in 0..song.charts.len() {
            let digest = song.chart_digest(c).to_string();
            let seed = ddi_room::live::plan::seed_for(
                &ddi_room::RoomId::new("Room000001"),
                ddi_room::StageId(1 + c as u64),
                &ddi_room::ChartKey::new(&digest),
            );
            let every = song.charts[c].layout == "dance-single";
            for (rule, r) in rules.iter().filter(|(n, _)| every || *n == "hosted") {
                let p = plan(&song, c, r, seed);
                lines.push(format!("{name}\t{c}\t{digest}\t{rule}\t{}", p.digest.as_str()));
            }
        }
    }
    lines
}

/// The lines of `digests.tsv` the plans made here differ from (none:
/// every digest as pinned), and whether as many lines were made.
pub fn moved() -> (usize, bool) {
    let text = fixture_lines();
    let fixture = include_str!("../digests.tsv");
    let differ = fixture.lines().zip(text.iter()).filter(|(want, got)| *want != got.as_str()).count();
    (differ, fixture.lines().count() == text.len())
}
