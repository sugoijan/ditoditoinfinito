//! The planner's plans pinned by digest (round SP): the bundled songs'
//! charts under a hosted room's rules and their variations, each plan's
//! digest as `digests.tsv` holds it. The file was written by the planner
//! where it lived before (`ddi_ui::state::battle_plan`, commit "Pin the
//! bundled songs' battle plan digests before the planner moves") and is
//! read here unchanged: the move changed no plan. A change that moves any
//! of them must raise the room model's revision.
//! `DDI_WRITE_PLAN_DIGESTS=1` writes the file again.

use ddi_battle_plan::{PlanRules, changed_tag, plan};
use ddi_chart::Song;
use ddi_room::{AtEasiest, AttacksAtOnce, Charts, MatchDifficulty, MatchRules, ShocksPerAttack};

/// The rule sets the fixture plans under: a hosted room's rules and their
/// variations a plan reads (Adaptive's ladder, Shocks per attack, Attacks
/// at once, Timing difficulty and Boos, When life runs out, a stage's
/// rules changed during the match).
fn fixture_rules() -> Vec<(&'static str, PlanRules)> {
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

/// The bundled songs, read as the library reads them (their generated
/// chart versions among their charts), by folder.
fn bundled() -> Vec<(String, Song)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs");
    let mut songs = Vec::new();
    for folder in std::fs::read_dir(&dir).unwrap() {
        let folder = folder.unwrap().path();
        for file in std::fs::read_dir(&folder).unwrap() {
            let file = file.unwrap().path();
            let ext = file
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "ssc" || ext == "sm" {
                let text = String::from_utf8_lossy(&std::fs::read(&file).unwrap()).into_owned();
                let name = folder.file_name().unwrap().to_string_lossy().into_owned();
                songs.push((name, ddi_library::scan::parse_simfile(&text, &ext).unwrap()));
            }
        }
    }
    songs.sort_by(|a, b| a.0.cmp(&b.0));
    songs
}

/// Every plan the fixture names, as one line each: the song's folder, the
/// chart's index and digest, the rule set and the plan's digest. Every
/// chart under a hosted room's rules; each four-lane single chart under
/// every rule set.
fn fixture_lines() -> Vec<String> {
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

#[test]
fn the_bundled_songs_plans_have_the_fixtures_digests() {
    let lines = fixture_lines();
    assert!(lines.len() > 200, "{} plans", lines.len());
    let text = lines.join("\n") + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/digests.tsv");
    if std::env::var_os("DDI_WRITE_PLAN_DIGESTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let fixture = std::fs::read_to_string(&path).unwrap();
    for (want, got) in fixture.lines().zip(text.lines()) {
        assert_eq!(got, want, "a plan's digest moved");
    }
    assert_eq!(fixture.lines().count(), text.lines().count());
}
