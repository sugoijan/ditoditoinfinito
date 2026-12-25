//! What the check of a sound output the game asks for says
//! (`crate::state::sound_check`, an experiment; the words PROPOSED): on
//! the start prompt's card before a run ([`info`], [`what`]) and
//! after one ([`show_end`]). At Advanced also the facts it goes by.

use ddi_engine::calibration::rough::Measured;
use ddi_l10n::{UiText, msg};
use ddi_platform::{AudioLink, DeviceFacts};

use super::options_model::facts_name;
use super::prompt::{Badge, PromptInfo, PromptState, PromptStep};
use crate::controller_hints::Source;
use crate::state::settings::MAX_DEVICE_OFFSET;
use crate::state::sound_check::{Check, End, Why};

/// How long a card with nothing to decide or read stays (seconds), at
/// Basic. PROPOSED.
pub const FINE_SECONDS: f32 = 2.0;

/// The result's buttons, as the shells hear them
/// (`PromptChoice::Action`).
pub const AGAIN: &str = "again";
/// On to where the player was going (Skip and Back too).
pub const ON: &str = "on";
/// The full calibration's page.
pub const CALIBRATE: &str = "calibrate";

/// What to do, for the input in use.
pub fn what(source: &Source) -> UiText {
    msg::pages::sound_check_what(match source {
        Source::Keyboard => "keys",
        Source::Pad { .. } => "pad",
        Source::Touch => "touch",
    })
}

/// What the prompt of `check` names ([`PromptState::sound_check`] says the
/// rest); at Advanced the output, what it reports and why it is asked about.
pub fn info(check: &Check, badge: Badge) -> PromptInfo {
    let mods = if ddi_l10n::advanced() {
        let mut facts = check.output.facts.clone();
        // The web's own few milliseconds are not the output's.
        if check.why == Why::Unknown
            && let DeviceFacts::Audio { link: Some(l), .. } = &mut facts
        {
            *l = AudioLink::Unknown;
        }
        let device = facts_name(facts).unwrap_or_else(|| UiText::data(check.output.label()));
        msg::pages::sound_check_why(
            device,
            match check.why {
                Why::Late(_) => "late",
                Why::Unknown => "unknown",
            },
        )
        .into()
    } else {
        String::new()
    };
    PromptInfo {
        mods,
        ..PromptInfo::for_test(msg::pages::sound_check_title().into(), String::new(), badge)
    }
}

fn ms(seconds: f64) -> String {
    format!("{:+.0}", seconds * 1000.0)
}

/// The card after a run that came to `end`, put on `state`.
pub fn show_end(state: &mut PromptState, end: End, measured: &Measured) {
    use msg::pages as m;
    let advanced = ddi_l10n::advanced();
    let heading = match end {
        End::Set(_) if measured.mean < 0.0 => m::sound_check_set_early(),
        End::Set(_) => m::sound_check_set(),
        End::Fine => m::sound_check_fine(),
        End::Silent => m::sound_check_silent(),
        End::TooLate => m::sound_check_too_late(),
        End::Uneven { again: true } => m::sound_check_uneven(),
        End::Uneven { again: false } => m::sound_check_uneven_again(),
        End::DeviceChanged => m::sound_check_device_changed(),
        End::NotNeeded { now: Some(_), .. } => m::sound_check_known(),
        End::NotNeeded { now: None, .. } => m::sound_check_not_needed(),
    };
    let mut lines: Vec<(String, String)> = Vec::new();
    if advanced {
        let mut push = |t: UiText| lines.push((t.into(), "Muted".to_string()));
        if measured.hits > 0 && !end.is_void() {
            push(m::sound_check_measured(
                measured.hits,
                measured.hits + measured.misses,
                ms(measured.mean),
                format!("{:.0}", measured.sd * 1000.0),
            ));
        }
        match end {
            End::Set(now) | End::NotNeeded { now: Some(now), .. } => {
                push(m::sound_check_offset(ms(now)));
            }
            End::TooLate => push(m::sound_check_by_hand(
                (MAX_DEVICE_OFFSET * 1000.0).round() as u32
            )),
            _ => {}
        }
    }
    let button = |id: &str, label: UiText| (id.to_string(), label.into());
    let mut actions = match end {
        End::Set(_) | End::Fine | End::Uneven { again: false } | End::NotNeeded { .. } => {
            vec![button(ON, m::sound_check_go_on())]
        }
        End::TooLate => vec![
            button(AGAIN, m::sound_check_again()),
            button(ON, m::sound_check_go_on()),
        ],
        End::Silent | End::Uneven { again: true } | End::DeviceChanged => vec![
            button(AGAIN, m::sound_check_again()),
            button(ON, m::sound_check_skip()),
        ],
    };
    if advanced {
        actions.push(button(CALIBRATE, m::sound_check_full()));
    }
    state.set_step(PromptStep::Card {
        heading: heading.into(),
        lines,
        actions,
    });
    // Nothing to do about it, and nothing more to read.
    state.card_ends = (end == End::Fine && !advanced).then_some(FINE_SECONDS);
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use ddi_engine::calibration::rough::Verdict;
    use ddi_platform::DeviceFingerprint;

    use super::super::Env;
    use super::super::prompt::{PromptChoice, PromptScreen, SharedPrompt};
    use super::super::test_kit;
    use super::*;
    use crate::state::sound_check::Next;
    use crate::testing::Harness;

    fn check(why: Why) -> Check {
        let latency_ms = match why {
            Why::Late(ms) => ms,
            Why::Unknown => 0,
        };
        Check {
            output: DeviceFingerprint::new(
                format!("audio:Test:Headset:44100:{latency_ms}"),
                DeviceFacts::Audio {
                    name: Some("Headset".into()),
                    rate: 44_100,
                    latency_ms,
                    link: None,
                },
            ),
            why,
            next: Next::Songs,
            uneven: false,
            not_needed: false,
            failed: Vec::new(),
        }
    }

    fn measured(mean: f64) -> Measured {
        Measured {
            verdict: Verdict::Off,
            mean,
            sd: 0.012,
            hits: 14,
            misses: 1,
        }
    }

    fn show_start(state: &mut PromptState, check: &Check) {
        state.sound_check = true;
        state.set_info(info(check, Badge::None));
    }

    /// A run on an output known under the id it reported: its measure is
    /// shown at Advanced over the offset it now has as it says nothing, but
    /// where the report came among the presses, of which some then held the
    /// delay and some did not.
    #[test]
    fn a_measure_of_nothing_has_no_line() {
        use crate::state::settings::Settings;
        use crate::state::sound_check::Ran;
        let headset = |ms| check(Why::Late(ms)).output;
        let (silent, says) = (headset(0), headset(205));
        for (counted, lines) in [(&says, 2), (&silent, 1)] {
            let mut settings = Settings {
                sound_check: true,
                ..Settings::default()
            };
            Settings::set_profile_offset(&mut settings.audio_profiles, &says, 0.02);
            let run = Ran {
                began: Some(&silent),
                counted: Some(counted),
                ended: Some(&says),
            };
            let mut state = PromptState::default();
            let mut check = check(Why::Unknown);
            let end = check.settle(&mut settings, &measured(0.1), run, false);
            assert!(check.not_needed);
            ddi_l10n::at_level(true, || show_end(&mut state, end, &measured(0.1)));
            let PromptStep::Card { lines: shown, .. } = &state.step else {
                panic!("a card");
            };
            assert_eq!(shown.len(), lines, "{shown:?}");
        }
    }

    /// A run on an output known at another delay it says, whose offset is
    /// its play's now too: the card says so, and what it is at Advanced.
    /// Where the play had it already, nothing was changed.
    #[test]
    fn an_offset_put_to_use_is_told() {
        use crate::state::settings::Settings;
        use crate::state::sound_check::Ran;
        let headset = |ms| check(Why::Late(ms)).output;
        for (began, ended, changed) in [(200, 185, true), (185, 200, false)] {
            let mut settings = Settings {
                sound_check: true,
                ..Settings::default()
            };
            Settings::set_profile_offset(&mut settings.audio_profiles, &headset(185), 0.045);
            let mut check = check(Why::Late(200));
            let run = Ran {
                began: Some(&headset(began)),
                counted: None,
                ended: Some(&headset(ended)),
            };
            let end = check.settle(&mut settings, &measured(0.1), run, false);
            assert!(check.not_needed);
            for advanced in [false, true] {
                let mut state = PromptState::default();
                ddi_l10n::at_level(advanced, || show_end(&mut state, end, &measured(0.1)));
                let PromptStep::Card { heading, lines, .. } = &state.step else {
                    panic!("a card");
                };
                assert_eq!(
                    heading.contains("Nothing was changed"),
                    !changed,
                    "{heading}"
                );
                let told = lines.iter().any(|(line, _)| line.contains("now +45 ms"));
                assert_eq!(told, changed && advanced, "{lines:?}");
            }
        }
    }

    const ENDS: [(End, f64); 11] = [
        (End::Set(0.152), 0.152),
        (End::Set(-0.1), -0.1),
        (End::Fine, 0.011),
        (End::Silent, 0.0),
        (End::TooLate, 0.42),
        (End::Uneven { again: true }, 0.03),
        (End::Uneven { again: false }, 0.03),
        (End::DeviceChanged, 0.1),
        (
            End::NotNeeded {
                void: false,
                now: None,
            },
            0.045,
        ),
        (
            End::NotNeeded {
                void: false,
                now: Some(0.045),
            },
            0.03,
        ),
        (End::Set(0.5), 0.29),
    ];

    /// Every card, before and after a run, as its texts, at both levels.
    pub(in crate::screens) fn walk(env: &Env, harness: &dyn Fn() -> Harness) -> Vec<Vec<String>> {
        let mut out = Vec::new();
        for advanced in [false, true] {
            ddi_l10n::at_level(advanced, || {
                for why in [Why::Late(205), Why::Unknown] {
                    let (h, _) = card(env, harness(), |st| show_start(st, &check(why)));
                    out.push(h.texts());
                }
                for (end, mean) in ENDS {
                    let (h, _) = card(env, harness(), |st| {
                        show_start(st, &check(Why::Unknown));
                        show_end(st, end, &measured(mean));
                    });
                    out.push(h.texts());
                }
            });
        }
        out
    }

    type Chosen = Rc<RefCell<Vec<PromptChoice>>>;

    fn card(env: &Env, mut h: Harness, show: impl Fn(&mut PromptState)) -> (Harness, Chosen) {
        let state = SharedPrompt::default();
        show(&mut state.borrow_mut());
        let chosen = Chosen::default();
        let act = {
            let chosen = chosen.clone();
            Rc::new(move |c, _: &mut crate::screen::Cx| chosen.borrow_mut().push(c))
        };
        h.push(PromptScreen::new(env.clone(), state, act));
        h.run(0.3);
        (h, chosen)
    }

    /// At Basic no word of the trade and no number; at Advanced the facts.
    #[test]
    fn the_plain_cards_use_no_jargon() {
        let env = test_kit::env();
        let all = walk(&env, &test_kit::harness);
        let (basic, advanced) = all.split_at(all.len() / 2);
        for texts in basic {
            for t in texts {
                let lower = t.to_lowercase();
                for word in ["offset", "latency", "calibrat", " ms", "sync", "spread"] {
                    assert!(!lower.contains(word), "{t}");
                }
            }
        }
        let said =
            |texts: &[Vec<String>], what: &str| texts.iter().any(|t| t.join(" ").contains(what));
        for what in [
            "Headset",
            "205 ms",
            "Measured +152 ms, spread 12 ms, from 14 of 15",
            "±500 ms",
        ] {
            assert!(said(advanced, what), "{what}: {advanced:#?}");
        }
        assert!(said(basic, "three clicks, then a pause"), "{basic:#?}");
        assert!(
            advanced[2..]
                .iter()
                .all(|t| t.iter().any(|t| t == "Full calibration"))
        );
    }

    /// The web's output that reports nothing is not named by the page's
    /// own few milliseconds.
    #[test]
    fn an_unknown_latency_is_called_unknown() {
        let mut c = check(Why::Unknown);
        c.output.facts = DeviceFacts::Audio {
            name: None,
            rate: 48_000,
            latency_ms: 5,
            link: Some(AudioLink::guess(0, 5)),
        };
        let mods = ddi_l10n::at_level(true, || info(&c, Badge::None).mods);
        assert!(
            mods.contains("latency unknown") && !mods.contains("5 ms"),
            "{mods}"
        );
    }

    /// Before a run: Start with the focus, and Skip, which Escape is.
    #[test]
    fn the_first_card_starts_or_skips() {
        ddi_l10n::set_advanced(false);
        let env = test_kit::env();
        let show = |st: &mut PromptState| show_start(st, &check(Why::Unknown));
        let (mut h, chosen) = card(&env, test_kit::harness(), show);
        let texts = h.texts();
        // The button, and the footer's Esc.
        let says = |what: &str| texts.iter().filter(|t| t.contains(what)).count();
        assert_eq!((says("Skip"), says("Back")), (2, 0), "{texts:?}");
        assert_eq!(h.ui.focused(), Some("Start"));
        h.key("Enter", "Enter");
        h.key("Escape", "Escape");
        assert_eq!(*chosen.borrow(), [PromptChoice::Start, PromptChoice::Back]);
    }

    /// Nothing to correct: the card goes on by itself, soon, and only
    /// where nothing more is on it; any other waits.
    #[test]
    fn a_fine_result_goes_on_by_itself() {
        let env = test_kit::env();
        for (advanced, end, goes) in [
            (false, End::Fine, true),
            (true, End::Fine, false),
            (false, End::Set(0.15), false),
            (false, End::Uneven { again: true }, false),
        ] {
            ddi_l10n::set_advanced(advanced);
            let show = |st: &mut PromptState| {
                show_start(st, &check(Why::Unknown));
                show_end(st, end, &measured(0.0));
            };
            let (mut h, chosen) = card(&env, test_kit::harness(), show);
            assert!(chosen.borrow().is_empty());
            h.run(FINE_SECONDS + 0.5);
            let went = vec![PromptChoice::Action(ON.into())];
            assert_eq!(
                *chosen.borrow(),
                if goes { went } else { Vec::new() },
                "{end:?}"
            );
        }
        ddi_l10n::set_advanced(false);
    }

    /// The buttons after each end, the first focused.
    #[test]
    fn a_result_offers_what_makes_sense() {
        ddi_l10n::set_advanced(false);
        for (end, want) in [
            (End::Set(0.1), &[ON][..]),
            (End::Fine, &[ON]),
            (End::Silent, &[AGAIN, ON]),
            (End::TooLate, &[AGAIN, ON]),
            (End::Uneven { again: true }, &[AGAIN, ON]),
            (End::Uneven { again: false }, &[ON]),
            (End::DeviceChanged, &[AGAIN, ON]),
            (
                End::NotNeeded {
                    void: false,
                    now: None,
                },
                &[ON],
            ),
            (
                End::NotNeeded {
                    void: false,
                    now: Some(0.1),
                },
                &[ON],
            ),
        ] {
            let mut st = PromptState::default();
            show_end(&mut st, end, &measured(0.1));
            let PromptStep::Card { actions, .. } = &st.step else {
                panic!("a card");
            };
            let ids: Vec<&str> = actions.iter().map(|(id, _)| id.as_str()).collect();
            assert_eq!(ids, want, "{end:?}");
        }
    }
}
