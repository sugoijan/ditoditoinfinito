//! Each goal's qualifying and near-miss results, the exclusions, and the
//! cases that decide a goal by one step (99 and 100 combo, a Boo, Easy
//! and Normal timing, a turn and a cut, a tie for first).

use ddi_achievements::play::check;
use ddi_achievements::{
    Boos, FreeplayPlay, GoalId, Group, Halves, Miss, Origin, Progress, Rules, Seat, Stage,
};
use ddi_chart::{ChartDigest, Difficulty as Label};
use ddi_engine::rules::ddi::{self, DdiOptions, Difficulty, Lamp};
use ddi_engine::{
    Appearance, HoldOutcomes, Judgement, LaneCover, PlayOptions, Results, RulesetKey, ScoreView,
    Tally, TimingCut, TransformOptions, Turn,
};
use ddi_library::bundled_charts::{self, BundledChart};

/// An authored bundled chart of `label`.
fn bundled(label: Label) -> &'static BundledChart {
    bundled_charts::charts()
        .iter()
        .find(|c| c.difficulty == label && c.derivation.is_none() && c.layout == "dance-single")
        .expect("a bundled chart of that label")
}

/// A generated version of a bundled chart.
fn generated() -> &'static BundledChart {
    bundled_charts::charts()
        .iter()
        .find(|c| c.derivation.is_some())
        .expect("a generated version")
}

/// A cleared, unassisted DDI play at Normal timing, Boos off, of an
/// authored bundled Medium chart: combo 50, two holds kept, visible.
fn play() -> FreeplayPlay {
    let c = bundled(Label::Medium);
    FreeplayPlay {
        origin: Origin::Played,
        song: c.song.to_owned(),
        chart: c.digest,
        ruleset: ddi::ID.to_owned(),
        ddi: Some(DdiOptions::default()),
        ddi_lamp: Some(Lamp::Clear),
        cleared: true,
        assisted: false,
        max_combo: 50,
        holds_kept: 2,
        holds_dropped: 0,
        holds_missed: 0,
        turn: Turn::Off,
        reverse: false,
        look: Appearance::Visible,
        rate: 1.0,
    }
}

fn on(c: &BundledChart, mut p: FreeplayPlay) -> FreeplayPlay {
    p.song = c.song.to_owned();
    p.chart = c.digest;
    p
}

fn imported(n: u128) -> FreeplayPlay {
    FreeplayPlay {
        song: format!("imported-{n}"),
        chart: ChartDigest(n),
        ..play()
    }
}

fn earns(id: GoalId, p: &FreeplayPlay) -> Result<(), Miss> {
    let rules = Rules::launch();
    check(&rules, rules.goal(id), p)
}

fn earned_by(plays: &[FreeplayPlay]) -> Progress {
    let rules = Rules::launch();
    let mut progress = Progress::default();
    for p in plays {
        progress.record_play(&rules, p);
    }
    progress
}

fn has(progress: &Progress, id: GoalId) -> bool {
    progress.earned.contains(&id)
}

/// Results of a finished play, for [`FreeplayPlay::of`].
fn results(tally: Tally, max_combo: u32, failed: bool) -> Results {
    Results {
        tally,
        max_combo,
        score: ScoreView::default(),
        grade: String::new(),
        full_combo: Default::default(),
        failed,
        quit: false,
        fast: 0,
        slow: 0,
        hits: 0,
        late_edges: 0,
        mean_delta: 0.0,
        stddev_delta: 0.0,
        transform: TransformOptions::default(),
        lane_map: vec![0, 1, 2, 3],
        seed: 0,
        appearance: Appearance::Visible,
        cover: LaneCover::default(),
        scroll_action: Default::default(),
        assist: false,
        timeline: Vec::new(),
        life: Vec::new(),
        gauge_failed_at: None,
        ended_at: None,
        ddr: None,
        ffr: None,
        battle_mines: None,
        ddi: Some(ddi::DdiResult {
            lamp: Lamp::of(&tally, failed, 0),
            sides: [[0; 2]; 6],
        }),
        steps: Vec::new(),
        course: None,
        holds: None,
    }
}

fn holds(kept: u32, dropped: u32, missed: u32) -> HoldOutcomes {
    HoldOutcomes {
        kept,
        dropped,
        missed,
    }
}

fn ddi_key(options: DdiOptions) -> RulesetKey {
    RulesetKey {
        id: ddi::ID.to_owned(),
        holds: Default::default(),
        danoni: None,
        stepmania: Default::default(),
        ddi: Some(options),
    }
}

fn tally(w1: u32, w2: u32, boo: u32) -> Tally {
    let mut t = Tally::default();
    t.taps[Judgement::W1.index()] = w1;
    t.taps[Judgement::W2.index()] = w2;
    t.boo = boo;
    t
}

#[test]
fn ids_are_stable_and_eighteen() {
    let ids: Vec<&str> = GoalId::ALL.iter().map(|g| g.id()).collect();
    assert_eq!(
        ids,
        [
            "FREEPLAY_CLEAR",
            "SONG_VARIETY",
            "SAME_SONG_VARIETY",
            "RULESET_VARIETY",
            "CHART_VARIETY",
            "MIRROR_CLEAR",
            "REVERSE_CLEAR",
            "HIDDEN_SUDDEN",
            "STEALTH_CLEAR",
            "COMBO_MILESTONE",
            "HOLD_STREAK",
            "HARD_CLEAR",
            "DDI_FULL_COMBO",
            "DDI_AMAZING_FC",
            "BATTLE_FINISH",
            "BATTLE_SURVIVE",
            "BATTLE_DODGE",
            "BATTLE_FIRST",
        ]
    );
    for g in GoalId::ALL {
        assert_eq!(GoalId::from_id(g.id()), Some(g));
        assert_eq!(Rules::launch().goal(g).id, g);
    }
    assert_eq!(GoalId::from_id("SOMETHING_ELSE"), None);
}

#[test]
fn only_a_human_s_own_finished_play_counts() {
    for origin in [
        Origin::Replay,
        Origin::Autoplay,
        Origin::Rejudged,
        Origin::EditorTest,
        Origin::Preview,
        Origin::Bot,
        Origin::Watched,
        Origin::Simulated,
    ] {
        let p = FreeplayPlay { origin, ..play() };
        assert_eq!(
            earns(GoalId::FreeplayClear, &p),
            Err(Miss::NotEligible),
            "{origin:?}"
        );
        assert!(earned_by(&[p]).earned.is_empty(), "{origin:?}");
        let s = Stage { origin, ..stage() };
        let mut progress = Progress::default();
        assert!(
            progress.record_stage(&Rules::launch(), &s).is_empty(),
            "{origin:?}"
        );
    }
    assert_eq!(earns(GoalId::FreeplayClear, &play()), Ok(()));
}

/// An imported play earns the counting goals and no other: no modifier,
/// no skill, no stage.
#[test]
fn an_imported_play_counts_toward_the_exploration_goals_alone() {
    let rules = Rules::launch();
    // A play that would earn every goal of a single play.
    let c = bundled(Label::Hard);
    let all = FreeplayPlay {
        ddi_lamp: Some(Lamp::AmazingFullCombo),
        max_combo: 500,
        holds_kept: 20,
        turn: Turn::Mirror,
        reverse: true,
        look: Appearance::HiddenSudden,
        ..on(c, play())
    };
    let stealth = FreeplayPlay {
        look: Appearance::Stealth,
        ..all.clone()
    };
    let earn = |origin: Origin| {
        let mut p = Progress::default();
        for q in [&all, &stealth] {
            p.record_play(
                &rules,
                &FreeplayPlay {
                    origin,
                    ..q.clone()
                },
            );
        }
        p
    };
    let played = earn(Origin::Played);
    let brought = earn(Origin::Imported);
    for g in rules.goals() {
        let one_play = matches!(g.group, Group::Modifiers | Group::Skill);
        if one_play {
            assert!(has(&played, g.id), "{:?}", g.id);
        }
        assert_eq!(
            has(&brought, g.id),
            g.id == GoalId::FreeplayClear,
            "{:?}",
            g.id
        );
        let p = FreeplayPlay {
            origin: Origin::Imported,
            ..all.clone()
        };
        let expected = if g.group == Group::Exploration {
            Ok(())
        } else {
            Err(Miss::NotEligible)
        };
        assert_eq!(check(&rules, g, &p), expected, "{:?}", g.id);
    }
    // Every exploration goal, from imported plays alone; and again from
    // their clears by a recheck, the modifiers' never.
    let mut plays: Vec<_> = (0..10).map(imported).collect();
    plays.push(FreeplayPlay {
        ruleset: "itg".into(),
        ..imported(0)
    });
    plays.push(FreeplayPlay {
        chart: ChartDigest(77),
        look: Appearance::HiddenSudden,
        ..imported(1)
    });
    for p in &mut plays {
        p.origin = Origin::Imported;
    }
    let exploration: Vec<GoalId> = rules
        .goals()
        .iter()
        .filter(|g| g.group == Group::Exploration)
        .map(|g| g.id)
        .collect();
    let mut progress = earned_by(&plays);
    assert_eq!(
        progress.earned.iter().copied().collect::<Vec<_>>(),
        exploration
    );
    progress.earned.clear();
    assert_eq!(progress.recheck(&rules), exploration);
    // An imported half of Hidden and Sudden is none.
    let half = |look, origin| FreeplayPlay {
        look,
        origin,
        ..play()
    };
    assert!(!has(
        &earned_by(&[
            half(Appearance::Hidden, Origin::Imported),
            half(Appearance::Sudden, Origin::Played),
        ]),
        GoalId::HiddenSudden
    ));
    // A stage is never imported.
    let s = Stage {
        origin: Origin::Imported,
        ..stage()
    };
    assert!(Progress::default().record_stage(&rules, &s).is_empty());
}

#[test]
fn first_steps_needs_a_clear() {
    let failed = FreeplayPlay {
        cleared: false,
        ..play()
    };
    assert_eq!(earns(GoalId::FreeplayClear, &failed), Err(Miss::NotCleared));
    assert!(earned_by(&[failed]).clears.is_empty());
    // An assisted clear counts for exploration.
    let assisted = FreeplayPlay {
        assisted: true,
        ..play()
    };
    assert!(has(&earned_by(&[assisted]), GoalId::FreeplayClear));
}

#[test]
fn a_quit_or_a_failure_is_no_clear() {
    let key = ddi_key(DdiOptions::default());
    let options = PlayOptions::default();
    let digest = bundled(Label::Medium).digest;
    let mut quit = results(tally(120, 0, 0), 120, false);
    quit.quit = true;
    let p = FreeplayPlay::of(Origin::Played, "s", digest, &key, &quit, &options);
    assert!(!p.cleared);
    let failed = results(tally(120, 0, 0), 120, true);
    let p = FreeplayPlay::of(Origin::Played, "s", digest, &key, &failed, &options);
    assert!(!p.cleared);
    assert_eq!(p.ddi_lamp, Some(Lamp::Failed));
}

#[test]
fn set_list_counts_three_distinct_songs() {
    let two = earned_by(&[imported(1), imported(2), imported(2)]);
    assert!(!has(&two, GoalId::SongVariety));
    assert_eq!(
        two.count(&Rules::launch(), GoalId::SongVariety),
        Some((2, 3))
    );
    let three = earned_by(&[imported(1), imported(2), imported(3)]);
    assert!(has(&three, GoalId::SongVariety));
    // The same song played again is one song.
    let repeated = earned_by(&[imported(1), imported(1), imported(1)]);
    assert_eq!(
        repeated.count(&Rules::launch(), GoalId::SongVariety),
        Some((1, 3))
    );
}

#[test]
fn second_arrangement_needs_two_charts_of_one_song() {
    let one = FreeplayPlay {
        chart: ChartDigest(10),
        ..imported(1)
    };
    let other = FreeplayPlay {
        chart: ChartDigest(11),
        ..imported(1)
    };
    assert!(has(
        &earned_by(&[one.clone(), other]),
        GoalId::SameSongVariety
    ));
    // Two songs' charts, or one chart twice, are not.
    assert!(!has(
        &earned_by(&[one.clone(), imported(2)]),
        GoalId::SameSongVariety
    ));
    assert!(!has(
        &earned_by(&[one.clone(), one]),
        GoalId::SameSongVariety
    ));
}

#[test]
fn house_rules_needs_one_chart_under_two_rulesets() {
    let ddi_play = imported(1);
    let itg = FreeplayPlay {
        ruleset: "itg".into(),
        ddi: None,
        ddi_lamp: None,
        ..imported(1)
    };
    assert!(has(
        &earned_by(&[ddi_play.clone(), itg.clone()]),
        GoalId::RulesetVariety
    ));
    // Two timing difficulties are one ruleset.
    let hard = FreeplayPlay {
        ddi: Some(DdiOptions {
            difficulty: Difficulty::Hard,
            ..Default::default()
        }),
        ..imported(1)
    };
    assert!(!has(
        &earned_by(&[ddi_play.clone(), hard]),
        GoalId::RulesetVariety
    ));
    // Two rulesets on two charts are not one chart.
    let itg_elsewhere = FreeplayPlay {
        chart: ChartDigest(99),
        ..itg
    };
    assert!(!has(
        &earned_by(&[ddi_play, itg_elsewhere]),
        GoalId::RulesetVariety
    ));
}

#[test]
fn deep_cuts_counts_ten_distinct_charts_and_a_lowered_threshold_is_rechecked() {
    let nine: Vec<_> = (0..9).map(imported).collect();
    let mut progress = earned_by(&nine);
    // Repeating charts adds nothing.
    let rules = Rules::launch();
    for p in &nine {
        assert!(progress.record_play(&rules, p).is_empty());
    }
    assert_eq!(progress.count(&rules, GoalId::ChartVariety), Some((9, 10)));
    assert!(!has(&progress, GoalId::ChartVariety));
    assert_eq!(
        progress.record_play(&rules, &imported(9)),
        [GoalId::ChartVariety]
    );

    // Lowered to eight: eight kept clears prove it without another play.
    let mut eight = earned_by(&nine[..8]);
    let mut lowered = Rules::launch();
    lowered.goal_mut(GoalId::ChartVariety).target = 8;
    assert!(eight.recheck(&rules).is_empty());
    assert_eq!(eight.recheck(&lowered), [GoalId::ChartVariety]);
    assert!(eight.recheck(&lowered).is_empty());
}

#[test]
fn looking_glass_is_mirror_and_counts_assisted() {
    let mirror = FreeplayPlay {
        turn: Turn::Mirror,
        ..play()
    };
    assert_eq!(earns(GoalId::MirrorClear, &mirror), Ok(()));
    let assisted = FreeplayPlay {
        assisted: true,
        ..mirror.clone()
    };
    assert_eq!(earns(GoalId::MirrorClear, &assisted), Ok(()));
    for turn in [Turn::Off, Turn::Left, Turn::Right, Turn::Shuffle] {
        let p = FreeplayPlay { turn, ..play() };
        assert_eq!(earns(GoalId::MirrorClear, &p), Err(Miss::Short), "{turn:?}");
    }
    let failed = FreeplayPlay {
        cleared: false,
        ..mirror
    };
    assert_eq!(earns(GoalId::MirrorClear, &failed), Err(Miss::NotCleared));
}

#[test]
fn other_way_up_is_reverse_as_played() {
    let key = ddi_key(DdiOptions::default());
    let mut options = PlayOptions::default();
    options.scroll.reverse = true;
    let r = results(tally(50, 0, 0), 50, false);
    let p = FreeplayPlay::of(Origin::Played, "s", ChartDigest(1), &key, &r, &options);
    assert_eq!(earns(GoalId::ReverseClear, &p), Ok(()));
    assert_eq!(earns(GoalId::ReverseClear, &play()), Err(Miss::Short));
    let assisted = FreeplayPlay {
        assisted: true,
        ..p
    };
    assert_eq!(earns(GoalId::ReverseClear, &assisted), Ok(()));
}

#[test]
fn now_you_see_it_needs_hidden_and_sudden_on_one_chart_unassisted() {
    let hidden = FreeplayPlay {
        look: Appearance::Hidden,
        ..play()
    };
    let sudden = FreeplayPlay {
        look: Appearance::Sudden,
        ..play()
    };
    for halves in [[&hidden, &sudden], [&sudden, &hidden]] {
        let mut p = Progress::default();
        let rules = Rules::launch();
        for _ in 0..2 {
            let new = p.record_play(&rules, halves[0]);
            assert!(!new.contains(&GoalId::HiddenSudden));
        }
        // The half alone is what the second play needs.
        let mut later = Progress {
            halves: p.halves,
            ..Progress::default()
        };
        assert!(later.recheck(&rules).is_empty());
        let new = later.record_play(&rules, halves[1]);
        assert!(new.contains(&GoalId::HiddenSudden));
        assert_eq!(later.count(&rules, GoalId::HiddenSudden), Some((1, 1)));
    }
    // On two charts.
    let sudden_elsewhere = on(bundled(Label::Hard), sudden.clone());
    assert!(!has(
        &earned_by(&[hidden.clone(), sudden_elsewhere]),
        GoalId::HiddenSudden
    ));
    // One of them assisted.
    let assisted = FreeplayPlay {
        assisted: true,
        ..sudden
    };
    assert_eq!(earns(GoalId::HiddenSudden, &assisted), Err(Miss::Assisted));
    assert!(!has(
        &earned_by(&[hidden.clone(), assisted.clone()]),
        GoalId::HiddenSudden
    ));
    // No half: assisted, not cleared, brought in.
    let failed = FreeplayPlay {
        cleared: false,
        ..hidden.clone()
    };
    let brought = FreeplayPlay {
        origin: Origin::Imported,
        ..hidden.clone()
    };
    let none = earned_by(&[assisted, failed, brought]);
    assert_eq!(none.halves, Halves::default());
    // Both at once is each (a rule of its own).
    let both = FreeplayPlay {
        look: Appearance::HiddenSudden,
        ..play()
    };
    assert!(has(
        &earned_by(std::slice::from_ref(&both)),
        GoalId::HiddenSudden
    ));
    let mut strict = Rules::launch();
    strict.hidden_sudden_counts_both = false;
    let mut progress = Progress::default();
    assert!(
        !progress
            .record_play(&strict, &both)
            .contains(&GoalId::HiddenSudden)
    );
    assert_eq!(
        check(&strict, strict.goal(GoalId::HiddenSudden), &both),
        Err(Miss::Short)
    );
    // Stealth is neither.
    let stealth = FreeplayPlay {
        look: Appearance::Stealth,
        ..play()
    };
    assert_eq!(earns(GoalId::HiddenSudden, &stealth), Err(Miss::Short));
}

#[test]
fn the_look_is_the_play_s_own_appearance() {
    let key = ddi_key(DdiOptions::default());
    let mut r = results(tally(50, 0, 0), 50, false);
    r.appearance = Appearance::Stealth;
    // The settings say something else now: the play's results decide.
    let options = PlayOptions {
        appearance: Appearance::Visible,
        ..PlayOptions::default()
    };
    let c = bundled(Label::Beginner);
    let p = FreeplayPlay::of(Origin::Played, c.song, c.digest, &key, &r, &options);
    assert_eq!(p.look, Appearance::Stealth);
    assert_eq!(earns(GoalId::StealthClear, &p), Ok(()));
}

#[test]
fn by_heart_is_stealth_on_an_original_bundled_chart_combo_break_allowed() {
    // A Beginner chart with a combo break: still By Heart.
    let p = FreeplayPlay {
        look: Appearance::Stealth,
        ddi_lamp: Some(Lamp::Clear),
        max_combo: 12,
        ..on(bundled(Label::Beginner), play())
    };
    assert_eq!(earns(GoalId::StealthClear, &p), Ok(()));
    let imported = FreeplayPlay {
        look: Appearance::Stealth,
        ..imported(1)
    };
    assert_eq!(
        earns(GoalId::StealthClear, &imported),
        Err(Miss::NotOriginalBundled)
    );
    let assisted = FreeplayPlay {
        assisted: true,
        ..p.clone()
    };
    assert_eq!(earns(GoalId::StealthClear, &assisted), Err(Miss::Assisted));
    let hidden = FreeplayPlay {
        look: Appearance::Hidden,
        ..p
    };
    assert_eq!(earns(GoalId::StealthClear, &hidden), Err(Miss::Short));
}

#[test]
fn on_a_roll_is_a_combo_of_100_not_99_and_a_boo_leaves_the_combo() {
    let key = ddi_key(DdiOptions::default());
    let options = PlayOptions::default();
    let c = bundled(Label::Medium);
    let at = |combo: u32, boo: u32| {
        let r = results(tally(combo, 0, boo), combo, false);
        FreeplayPlay::of(Origin::Played, c.song, c.digest, &key, &r, &options)
    };
    assert_eq!(earns(GoalId::ComboMilestone, &at(99, 0)), Err(Miss::Short));
    assert_eq!(earns(GoalId::ComboMilestone, &at(100, 0)), Ok(()));
    // A Boo breaks DDI's full combo but not the running combo.
    let boo = at(100, 1);
    assert_eq!(earns(GoalId::ComboMilestone, &boo), Ok(()));
    assert_eq!(boo.ddi_lamp, Some(Lamp::BreakFlag));
    assert_eq!(earns(GoalId::DdiFullCombo, &boo), Err(Miss::Short));
    assert_eq!(earns(GoalId::DdiFullCombo, &at(100, 0)), Ok(()));
    // Not in a failed play, nor assisted.
    let failed = FreeplayPlay {
        cleared: false,
        ..at(150, 0)
    };
    assert_eq!(
        earns(GoalId::ComboMilestone, &failed),
        Err(Miss::NotCleared)
    );
    let assisted = FreeplayPlay {
        assisted: true,
        ..at(150, 0)
    };
    assert_eq!(
        earns(GoalId::ComboMilestone, &assisted),
        Err(Miss::Assisted)
    );
}

#[test]
fn a_turn_is_no_assistance_and_a_cut_is() {
    let key = ddi_key(DdiOptions::default());
    let options = PlayOptions::default();
    let c = bundled(Label::Medium);
    let with = |transform: TransformOptions| {
        let mut r = results(tally(120, 0, 0), 120, false);
        r.transform = transform;
        r.assist = transform.is_assist();
        FreeplayPlay::of(Origin::Played, c.song, c.digest, &key, &r, &options)
    };
    let turned = with(TransformOptions {
        turn: Turn::Left,
        ..Default::default()
    });
    assert_eq!(earns(GoalId::ComboMilestone, &turned), Ok(()));
    assert_eq!(earns(GoalId::DdiFullCombo, &turned), Ok(()));
    let cut = with(TransformOptions {
        cut: TimingCut::Quarters,
        ..Default::default()
    });
    assert!(cut.assisted);
    assert_eq!(earns(GoalId::ComboMilestone, &cut), Err(Miss::Assisted));
    assert_eq!(earns(GoalId::FreeplayClear, &cut), Ok(()));
    let no_holds = with(TransformOptions {
        no_holds: true,
        ..Default::default()
    });
    assert_eq!(earns(GoalId::HoldStreak, &no_holds), Err(Miss::Assisted));
}

#[test]
fn hold_on_is_ten_holds_kept_none_dropped() {
    let p = |kept, dropped, missed| FreeplayPlay {
        holds_kept: kept,
        holds_dropped: dropped,
        holds_missed: missed,
        ..play()
    };
    assert_eq!(earns(GoalId::HoldStreak, &p(10, 0, 0)), Ok(()));
    assert_eq!(earns(GoalId::HoldStreak, &p(9, 0, 0)), Err(Miss::Short));
    assert_eq!(earns(GoalId::HoldStreak, &p(30, 1, 0)), Err(Miss::Short));
    // A hold whose head was missed was not held.
    assert_eq!(earns(GoalId::HoldStreak, &p(30, 0, 1)), Err(Miss::Short));
    // The play's own count, whatever its tally says (a shock scores as a
    // hold there): as many kept, dropped and missed.
    let from = |tallied: (u32, u32), holds: Option<HoldOutcomes>| {
        let mut t = tally(100, 0, 0);
        (t.held, t.let_go) = tallied;
        let r = Results {
            holds,
            ..results(t, 60, false)
        };
        let p = FreeplayPlay::of(
            Origin::Played,
            "s",
            ChartDigest(1),
            &ddi_key(DdiOptions::default()),
            &r,
            &PlayOptions::default(),
        );
        assert!(p.cleared);
        earns(GoalId::HoldStreak, &p)
    };
    assert_eq!(from((10, 0), Some(holds(10, 0, 0))), Ok(()));
    assert_eq!(from((10, 1), Some(holds(10, 0, 0))), Ok(()));
    assert_eq!(from((10, 0), Some(holds(9, 0, 0))), Err(Miss::Short));
    assert_eq!(from((11, 0), Some(holds(10, 0, 1))), Err(Miss::Short));
    assert_eq!(from((10, 1), Some(holds(10, 1, 0))), Err(Miss::Short));
    // Results that do not say.
    assert_eq!(from((10, 0), None), Err(Miss::Short));
}

#[test]
fn up_a_level_is_an_original_hard_or_challenge_chart() {
    assert_eq!(
        earns(GoalId::HardClear, &on(bundled(Label::Hard), play())),
        Ok(())
    );
    assert_eq!(
        earns(GoalId::HardClear, &on(bundled(Label::Challenge), play())),
        Ok(())
    );
    assert_eq!(
        earns(GoalId::HardClear, &on(bundled(Label::Medium), play())),
        Err(Miss::Label)
    );
    // An edit of it (another digest), the same chart under another song's
    // id (an import of the same title), and an imported song are not.
    let hard = bundled(Label::Hard);
    let edited = FreeplayPlay {
        chart: ChartDigest(hard.digest.0 ^ 1),
        ..on(hard, play())
    };
    assert_eq!(
        earns(GoalId::HardClear, &edited),
        Err(Miss::NotOriginalBundled)
    );
    let copied = FreeplayPlay {
        song: format!("{}-copy", hard.song),
        ..on(hard, play())
    };
    assert_eq!(
        earns(GoalId::HardClear, &copied),
        Err(Miss::NotOriginalBundled)
    );
    let mut hard_import = imported(5);
    hard_import.song = "Some Hard Song".into();
    assert_eq!(
        earns(GoalId::HardClear, &hard_import),
        Err(Miss::NotOriginalBundled)
    );
    let assisted = FreeplayPlay {
        assisted: true,
        ..on(hard, play())
    };
    assert_eq!(earns(GoalId::HardClear, &assisted), Err(Miss::Assisted));
    // Any ruleset's clear.
    let itg = FreeplayPlay {
        ruleset: "itg".into(),
        ddi: None,
        ddi_lamp: None,
        ..on(hard, play())
    };
    assert_eq!(earns(GoalId::HardClear, &itg), Ok(()));
}

#[test]
fn a_generated_version_is_not_an_original() {
    let g = generated();
    let p = FreeplayPlay {
        ddi_lamp: Some(Lamp::AmazingFullCombo),
        ..on(g, play())
    };
    assert_eq!(
        earns(GoalId::DdiFullCombo, &p),
        Err(Miss::NotOriginalBundled)
    );
    let mut rules = Rules::launch();
    rules.generated_versions_are_original = true;
    assert!(p.original(&rules).is_some());
    assert_eq!(check(&rules, rules.goal(GoalId::DdiFullCombo), &p), Ok(()));
}

#[test]
fn in_one_piece_is_ddi_s_full_combo_or_better_on_an_original() {
    let at = |lamp| FreeplayPlay {
        ddi_lamp: Some(lamp),
        ..play()
    };
    for lamp in [
        Lamp::FullCombo,
        Lamp::GreatFlag,
        Lamp::GloriousFullCombo,
        Lamp::AmazingFullCombo,
        Lamp::AbsoluteDito,
    ] {
        assert_eq!(earns(GoalId::DdiFullCombo, &at(lamp)), Ok(()), "{lamp:?}");
    }
    for lamp in [Lamp::Clear, Lamp::BreakFlag] {
        assert_eq!(
            earns(GoalId::DdiFullCombo, &at(lamp)),
            Err(Miss::Short),
            "{lamp:?}"
        );
    }
    // Another ruleset's full combo is not DDI's.
    let itg = FreeplayPlay {
        ruleset: "itg".into(),
        ddi: None,
        ddi_lamp: None,
        max_combo: 300,
        ..play()
    };
    assert_eq!(earns(GoalId::DdiFullCombo, &itg), Err(Miss::NotDdi));
    let imported = FreeplayPlay {
        ddi_lamp: Some(Lamp::AbsoluteDito),
        ..imported(3)
    };
    assert_eq!(
        earns(GoalId::DdiFullCombo, &imported),
        Err(Miss::NotOriginalBundled)
    );
    // Any timing difficulty.
    let easy = FreeplayPlay {
        ddi: Some(DdiOptions {
            difficulty: Difficulty::Easy,
            ..Default::default()
        }),
        ..at(Lamp::FullCombo)
    };
    assert_eq!(earns(GoalId::DdiFullCombo, &easy), Ok(()));
}

#[test]
fn right_on_cue_is_amazing_at_normal_timing_or_harder_beginner_charts_too() {
    let at = |lamp, difficulty| FreeplayPlay {
        ddi_lamp: Some(lamp),
        ddi: Some(DdiOptions {
            difficulty,
            ..Default::default()
        }),
        ..on(bundled(Label::Beginner), play())
    };
    assert_eq!(
        earns(
            GoalId::DdiAmazingFc,
            &at(Lamp::AmazingFullCombo, Difficulty::Normal)
        ),
        Ok(())
    );
    assert_eq!(
        earns(
            GoalId::DdiAmazingFc,
            &at(Lamp::AmazingFullCombo, Difficulty::Hard)
        ),
        Ok(())
    );
    assert_eq!(
        earns(
            GoalId::DdiAmazingFc,
            &at(Lamp::AbsoluteDito, Difficulty::Normal)
        ),
        Ok(())
    );
    assert_eq!(
        earns(
            GoalId::DdiAmazingFc,
            &at(Lamp::AmazingFullCombo, Difficulty::Easy)
        ),
        Err(Miss::Timing)
    );
    assert_eq!(
        earns(
            GoalId::DdiAmazingFc,
            &at(Lamp::GloriousFlag, Difficulty::Normal)
        ),
        Err(Miss::Short)
    );
    // An Amazing Full Combo earns In One Piece too; a Full Combo alone
    // never earns Right on Cue.
    let mut progress = Progress::default();
    let earned = progress.record_play(
        &Rules::launch(),
        &at(Lamp::AmazingFullCombo, Difficulty::Normal),
    );
    assert!(earned.contains(&GoalId::DdiFullCombo) && earned.contains(&GoalId::DdiAmazingFc));
    let mut fc_only = Progress::default();
    let earned = fc_only.record_play(&Rules::launch(), &at(Lamp::FullCombo, Difficulty::Hard));
    assert!(earned.contains(&GoalId::DdiFullCombo) && !earned.contains(&GoalId::DdiAmazingFc));
}

#[test]
fn boos_either_way_until_a_goal_asks_for_them_on() {
    let boos = |on| FreeplayPlay {
        ddi_lamp: Some(Lamp::AmazingFullCombo),
        ddi: Some(DdiOptions {
            boos: on,
            ..Default::default()
        }),
        ..play()
    };
    for on in [false, true] {
        assert_eq!(earns(GoalId::DdiFullCombo, &boos(on)), Ok(()));
        assert_eq!(earns(GoalId::DdiAmazingFc, &boos(on)), Ok(()));
    }
    // Asked for on: the setting decides, never a count of zero Boos.
    let mut rules = Rules::launch();
    rules.goal_mut(GoalId::DdiFullCombo).boos = Boos::On;
    rules.goal_mut(GoalId::DdiAmazingFc).boos = Boos::On;
    for id in [GoalId::DdiFullCombo, GoalId::DdiAmazingFc] {
        assert_eq!(check(&rules, rules.goal(id), &boos(false)), Err(Miss::Boos));
        assert_eq!(check(&rules, rules.goal(id), &boos(true)), Ok(()));
    }
    // General goals still take either.
    assert_eq!(
        check(&rules, rules.goal(GoalId::FreeplayClear), &boos(false)),
        Ok(())
    );
}

#[test]
fn an_earned_goal_is_kept_and_never_granted_twice() {
    let rules = Rules::launch();
    let mut progress = Progress::default();
    let first = FreeplayPlay {
        ddi_lamp: Some(Lamp::FullCombo),
        ..play()
    };
    assert!(
        progress
            .record_play(&rules, &first)
            .contains(&GoalId::DdiFullCombo)
    );
    let before = progress.clone();
    assert!(progress.record_play(&rules, &first).is_empty());
    assert_eq!(progress, before);
    // A stricter rule later keeps what was earned.
    let mut stricter = Rules::launch();
    stricter.goal_mut(GoalId::DdiFullCombo).boos = Boos::On;
    assert!(progress.recheck(&stricter).is_empty());
    assert!(has(&progress, GoalId::DdiFullCombo));
}

#[test]
fn an_archived_goal_is_not_granted() {
    let mut rules = Rules::launch();
    rules.goal_mut(GoalId::FreeplayClear).archived = true;
    rules.goal_mut(GoalId::SongVariety).archived = true;
    rules.goal_mut(GoalId::BattleFinish).archived = true;
    let mut progress = Progress::default();
    for n in 0..3 {
        let new = progress.record_play(&rules, &imported(n));
        assert!(!new.contains(&GoalId::FreeplayClear) && !new.contains(&GoalId::SongVariety));
    }
    assert!(progress.recheck(&rules).is_empty());
    assert!(
        progress
            .record_stage(&rules, &stage())
            .iter()
            .all(|&g| g != GoalId::BattleFinish)
    );
}

fn opponent(place: u32) -> Seat {
    Seat {
        place: Some(place),
        ..Seat::default()
    }
}

/// A confirmed stage with attacks on, the player first of two, alive,
/// one shock avoided and none hit, unassisted.
fn stage() -> Stage {
    Stage {
        origin: Origin::Played,
        confirmed: true,
        attacks: true,
        own: Seat {
            place: Some(1),
            shocks_avoided: 1,
            ..Seat::default()
        },
        others: vec![opponent(2)],
    }
}

fn stage_earns(id: GoalId, s: &Stage) -> Result<(), Miss> {
    ddi_achievements::stage::check(Rules::launch().goal(id), s)
}

#[test]
fn a_stage_earns_the_four_battle_goals_and_no_freeplay_one() {
    let mut progress = Progress::default();
    let new = progress.record_stage(&Rules::launch(), &stage());
    assert_eq!(
        new,
        [
            GoalId::BattleFinish,
            GoalId::BattleSurvive,
            GoalId::BattleDodge,
            GoalId::BattleFirst
        ]
    );
    // Confirmed again: nothing new.
    assert!(progress.record_stage(&Rules::launch(), &stage()).is_empty());
    assert_eq!(
        stage_earns(GoalId::FreeplayClear, &stage()),
        Err(Miss::OtherMode)
    );
    assert_eq!(earns(GoalId::BattleFinish, &play()), Err(Miss::OtherMode));
}

#[test]
fn in_the_ring_needs_a_confirmed_placement_against_an_opponent() {
    assert_eq!(stage_earns(GoalId::BattleFinish, &stage()), Ok(()));
    // A CPU is an opponent; an assisted player still finishes.
    let cpu_last = Stage {
        own: Seat {
            place: Some(2),
            out: true,
            assisted: true,
            ..Seat::default()
        },
        others: vec![opponent(1)],
        ..stage()
    };
    assert_eq!(stage_earns(GoalId::BattleFinish, &cpu_last), Ok(()));
    let unconfirmed = Stage {
        confirmed: false,
        ..stage()
    };
    let forfeit = Stage {
        own: Seat {
            forfeit: true,
            ..stage().own
        },
        ..stage()
    };
    let alone = Stage {
        others: vec![],
        ..stage()
    };
    let all_left = Stage {
        others: vec![Seat {
            forfeit: true,
            ..opponent(2)
        }],
        ..stage()
    };
    let no_place = Stage {
        own: Seat {
            place: None,
            ..stage().own
        },
        ..stage()
    };
    for s in [unconfirmed, forfeit, alone, all_left, no_place] {
        assert_eq!(
            stage_earns(GoalId::BattleFinish, &s),
            Err(Miss::NoPlacement),
            "{s:?}"
        );
    }
}

#[test]
fn still_standing_is_alive_at_the_end_with_attacks_on() {
    assert_eq!(stage_earns(GoalId::BattleSurvive, &stage()), Ok(()));
    let out = Stage {
        own: Seat {
            out: true,
            ..stage().own
        },
        ..stage()
    };
    assert_eq!(stage_earns(GoalId::BattleSurvive, &out), Err(Miss::Out));
    let calm = Stage {
        attacks: false,
        ..stage()
    };
    assert_eq!(
        stage_earns(GoalId::BattleSurvive, &calm),
        Err(Miss::NoAttacks)
    );
    let assisted = Stage {
        own: Seat {
            assisted: true,
            ..stage().own
        },
        ..stage()
    };
    assert_eq!(
        stage_earns(GoalId::BattleSurvive, &assisted),
        Err(Miss::Assisted)
    );
}

#[test]
fn light_on_your_feet_is_one_shock_avoided_and_none_hit() {
    assert_eq!(stage_earns(GoalId::BattleDodge, &stage()), Ok(()));
    let none = Stage {
        own: Seat {
            shocks_avoided: 0,
            ..stage().own
        },
        ..stage()
    };
    assert_eq!(stage_earns(GoalId::BattleDodge, &none), Err(Miss::Short));
    let one_hit = Stage {
        own: Seat {
            shocks_hit: 1,
            shocks_avoided: 9,
            ..stage().own
        },
        ..stage()
    };
    assert_eq!(
        stage_earns(GoalId::BattleDodge, &one_hit),
        Err(Miss::ShockHit)
    );
    let out = Stage {
        own: Seat {
            out: true,
            ..stage().own
        },
        ..stage()
    };
    assert_eq!(stage_earns(GoalId::BattleDodge, &out), Err(Miss::Out));
    // An opponent's dodging is not the player's.
    let theirs = Stage {
        own: Seat {
            place: Some(2),
            shocks_hit: 2,
            ..Seat::default()
        },
        others: vec![Seat {
            place: Some(1),
            shocks_avoided: 5,
            ..Seat::default()
        }],
        ..stage()
    };
    let mut progress = Progress::default();
    assert_eq!(
        progress.record_stage(&Rules::launch(), &theirs),
        [GoalId::BattleFinish, GoalId::BattleSurvive]
    );
}

#[test]
fn last_one_dancing_is_outright_first_and_a_tie_is_not() {
    assert_eq!(stage_earns(GoalId::BattleFirst, &stage()), Ok(()));
    let tied = Stage {
        others: vec![opponent(1), opponent(3)],
        ..stage()
    };
    assert_eq!(
        stage_earns(GoalId::BattleFirst, &tied),
        Err(Miss::NotOutrightFirst)
    );
    let second = Stage {
        own: Seat {
            place: Some(2),
            ..stage().own
        },
        others: vec![opponent(1)],
        ..stage()
    };
    assert_eq!(
        stage_earns(GoalId::BattleFirst, &second),
        Err(Miss::NotOutrightFirst)
    );
    // First beside someone who forfeited is outright first.
    let left = Stage {
        others: vec![
            Seat {
                forfeit: true,
                ..opponent(1)
            },
            opponent(2),
        ],
        ..stage()
    };
    assert_eq!(stage_earns(GoalId::BattleFirst, &left), Ok(()));
    let assisted = Stage {
        own: Seat {
            assisted: true,
            ..stage().own
        },
        ..stage()
    };
    assert_eq!(
        stage_earns(GoalId::BattleFirst, &assisted),
        Err(Miss::Assisted)
    );
}

/// A play at a music rate below 1.0 earns no skill goal (the catalog's
/// Freeplay skill goals: On a Roll, Hold On, Up a Level, In One Piece,
/// Right on Cue), nor does one whose rate is not a finite number; at 1.0
/// or faster it does. Every other goal counts a slowed clear.
#[test]
fn a_slowed_play_earns_no_skill_goal() {
    let rules = Rules::launch();
    let skill: Vec<GoalId> = rules
        .goals()
        .iter()
        .filter(|g| g.full_rate)
        .map(|g| g.id)
        .collect();
    assert_eq!(
        skill,
        [
            GoalId::ComboMilestone,
            GoalId::HoldStreak,
            GoalId::HardClear,
            GoalId::DdiFullCombo,
            GoalId::DdiAmazingFc,
        ]
    );
    let key = ddi_key(DdiOptions::default());
    let c = bundled(Label::Hard);
    let at = |rate: f64| {
        let mut options = PlayOptions::default();
        options.clock.rate = rate;
        let mut t = tally(150, 0, 0);
        t.held = 12;
        let r = Results {
            holds: Some(holds(12, 0, 0)),
            ..results(t, 150, false)
        };
        FreeplayPlay::of(Origin::Played, c.song, c.digest, &key, &r, &options)
    };
    for rate in [0.5, 0.95, 0.99, f64::NAN, f64::INFINITY, -f64::INFINITY] {
        let p = at(rate);
        for id in &skill {
            assert_eq!(earns(*id, &p), Err(Miss::Slowed), "{id:?} at {rate}");
        }
        for id in [GoalId::FreeplayClear, GoalId::ChartVariety] {
            assert_eq!(earns(id, &p), Ok(()), "{id:?} at {rate}");
        }
        let stealth = FreeplayPlay {
            look: Appearance::Stealth,
            ..at(rate)
        };
        assert_eq!(earns(GoalId::StealthClear, &stealth), Ok(()), "{rate}");
    }
    for rate in [1.0, 1.5] {
        let p = at(rate);
        assert_eq!(p.rate, rate);
        for id in &skill {
            assert_eq!(earns(*id, &p), Ok(()), "{id:?} at {rate}");
        }
    }
}

/// The play of a StepMania ruleset (ITG) with the fail type `fail` whose
/// results are `r` as [`FreeplayPlay::of`] makes it.
fn itg_play(fail: ddi_engine::rules::FailType, r: &Results) -> FreeplayPlay {
    use ddi_engine::rules::presets;
    let c = bundled(Label::Hard);
    let mut key = presets::itg().key();
    key.stepmania.fail = fail;
    let p = FreeplayPlay::of(
        Origin::Played,
        c.song,
        c.digest,
        &key,
        r,
        &PlayOptions::default(),
    );
    assert_eq!(p.ruleset, "itg");
    p
}

/// Results of a StepMania ruleset's play not failed: `misses` arrows
/// missed of 300, and `emptied`, when its life bar emptied, if it did.
fn not_failed(misses: u32, emptied: Option<f32>) -> Results {
    let mut t = Tally::default();
    t.taps[Judgement::Miss.index()] = misses;
    t.taps[Judgement::W1.index()] = 300 - misses;
    let mut r = results(t, 300 - misses, false);
    r.ddi = None;
    r.gauge_failed_at = emptied;
    r
}

/// A play whose life ran out is no clear, whatever its fail type made of
/// it: under Fail: Off (every arrow missed, played on to the end) and
/// under Fail at end (the bar emptied and came back by the end, which the
/// ruleset passes), the engine's word is "not failed", yet neither earns
/// a goal that asks for a clear.
#[test]
fn a_play_whose_life_ran_out_is_no_clear() {
    use ddi_engine::rules::FailType;
    for (fail, r) in [
        (FailType::Off, not_failed(300, Some(12.0))),
        (FailType::EndOfSong, not_failed(8, Some(2.2))),
    ] {
        let p = itg_play(fail, &r);
        assert!(!p.cleared, "{fail:?}");
        for id in [
            GoalId::FreeplayClear,
            GoalId::HardClear,
            GoalId::ComboMilestone,
        ] {
            assert_eq!(earns(id, &p), Err(Miss::NotCleared), "{fail:?} {id:?}");
        }
        assert!(earned_by(&[p]).clears.is_empty(), "{fail:?}");
    }
}

/// Its neighbors: under Fail: Off or Fail at end a play whose life never
/// ran out is a clear as any other.
#[test]
fn a_play_under_fail_off_whose_life_never_ran_out_is_a_clear() {
    use ddi_engine::rules::FailType;
    for fail in [FailType::Off, FailType::EndOfSong, FailType::Immediate] {
        let p = itg_play(fail, &not_failed(8, None));
        assert!(p.cleared, "{fail:?}");
        assert_eq!(earns(GoalId::HardClear, &p), Ok(()), "{fail:?}");
        assert_eq!(earns(GoalId::FreeplayClear, &p), Ok(()), "{fail:?}");
    }
}

/// Dancing☆Onigiri's gauges with a border say "failed" while life is under
/// the border (most start under it), not when it runs out: the play is
/// checked at its end. Such a play ended over its border is cleared, as
/// before. Open question: whether a life that reached nothing on the way
/// should count there too.
#[test]
fn a_danoni_play_ended_over_its_border_is_a_clear_as_before() {
    use ddi_engine::rules::presets;
    let c = bundled(Label::Hard);
    let key = presets::danoni().key();
    assert_eq!(key.id, "danoni");
    let r = not_failed(8, Some(0.0));
    let p = FreeplayPlay::of(
        Origin::Played,
        c.song,
        c.digest,
        &key,
        &r,
        &PlayOptions::default(),
    );
    assert!(p.cleared);
    assert_eq!(earns(GoalId::FreeplayClear, &p), Ok(()));
}
