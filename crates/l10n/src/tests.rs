use super::*;

/// Every message formats in every language, with no Fluent error and
/// with what each variable was given in it.
#[test]
fn every_message_formats_in_every_language() {
    for language in all() {
        assert!(set_language(language.tag));
        for (id, variables) in MESSAGES {
            let args: Vec<(&str, Arg)> = variables
                .iter()
                .map(|(name, kind)| {
                    (
                        *name,
                        match kind {
                            ArgKind::Number => Arg::Number(7.0),
                            ArgKind::String => Arg::Str("⟨value⟩"),
                        },
                    )
                })
                .collect();
            let l = chain(language)
                .into_iter()
                .find(|l| bundle(l).has_message(id))
                .unwrap_or_else(|| panic!("{id} is in no bundle for {}", language.tag));
            let b = bundle(l);
            let message = b.get_message(id).unwrap();
            let mut fluent = FluentArgs::new();
            for (name, value) in &args {
                match value {
                    Arg::Number(n) => fluent.set(*name, *n),
                    Arg::Str(s) => fluent.set(*name, *s),
                }
            }
            // Both wordings where it has two (each writes what it is given
            // where it writes it: a wording may leave a variable out).
            let wordings = std::iter::once(message.value().unwrap())
                .chain(message.attributes().map(|a| a.value()));
            for pattern in wordings {
                let mut errors = Vec::new();
                let text = b.format_pattern(pattern, Some(&fluent), &mut errors);
                assert!(errors.is_empty(), "{id} in {}: {errors:?}", language.tag);
                assert!(!text.trim().is_empty(), "{id} in {} is empty", language.tag);
                for (name, kind) in *variables {
                    // One only selected on (`$platform`, the shells' wording,
                    // `locales/README.md`; an editor's view) is never written.
                    if *kind == ArgKind::String && writes(pattern, name) {
                        assert!(
                            text.contains("⟨value⟩"),
                            "{id} in {} leaves out ${name}: {text}",
                            language.tag
                        );
                    }
                }
            }
        }
    }
    set_language("en");
}

/// A message with two wordings gives the plain one at Basic and its
/// `.advanced` one at Advanced; one with a single wording gives it at
/// both; the level is Advanced until set, and `at_level` puts it back.
#[test]
fn the_level_chooses_a_message_s_wording() {
    set_language("en");
    assert!(advanced(), "Advanced until the settings say");
    assert!(!ADVANCED_WORDED.is_empty());
    let en = bundle(&LANGUAGES[0]);
    for id in ADVANCED_WORDED {
        let message = en.get_message(id).unwrap();
        assert_eq!(message.attributes().count(), 1, "{id}");
        assert!(message.get_attribute("advanced").is_some(), "{id}");
        if MESSAGES.iter().any(|(m, vars)| m == id && vars.is_empty()) {
            let mut errors = Vec::new();
            let attribute = en.format_pattern(
                message.get_attribute("advanced").unwrap().value(),
                None,
                &mut errors,
            );
            let value = en.format_pattern(message.value().unwrap(), None, &mut errors);
            assert_eq!(&*at_level(true, || format(id, &[])), &*attribute, "{id}");
            assert_eq!(&*at_level(false, || format(id, &[])), &*value, "{id}");
            assert_ne!(attribute, value, "{id}: the two wordings differ in English");
        }
    }
    // One with variables, both ways.
    let id = "options-reverse-description";
    assert!(ADVANCED_WORDED.contains(&id));
    let advanced_words = format(id, &[]);
    set_advanced(false);
    let plain = format(id, &[]);
    assert_ne!(plain, advanced_words);
    assert_eq!(&*plain, "Arrows move down to the targets at the bottom.");
    assert_eq!(&*advanced_words, "Arrows scroll down to receptors at the bottom.");
    assert_eq!(&*at_level(true, || format(id, &[])), &*advanced_words);
    assert!(!advanced(), "at_level puts the level back");
    // A message with one wording reads the same at both.
    let one = "start-quit";
    assert!(!ADVANCED_WORDED.contains(&one));
    assert_eq!(format(one, &[]), at_level(true, || format(one, &[])));
    // In every language, and through the pseudo-languages.
    for language in all() {
        set_language(language.tag);
        for id in ADVANCED_WORDED {
            let args: Vec<(&str, Arg)> = MESSAGES
                .iter()
                .find(|(m, _)| m == id)
                .unwrap()
                .1
                .iter()
                .map(|(name, kind)| {
                    (
                        *name,
                        match kind {
                            ArgKind::Number => Arg::Number(3.0),
                            ArgKind::String => Arg::Str("x"),
                        },
                    )
                })
                .collect();
            let basic = at_level(false, || format(id, &args));
            let adv = at_level(true, || format(id, &args));
            assert!(!basic.trim().is_empty() && !adv.trim().is_empty(), "{id}");
        }
    }
    set_language("en");
    set_advanced(true);
}

/// Whether `pattern` writes variable `name` out (as a placeable, in any
/// variant), rather than only selecting on it.
fn writes(pattern: &fluent_syntax::ast::Pattern<&str>, name: &str) -> bool {
    use fluent_syntax::ast::{Expression, InlineExpression, PatternElement};
    fn inline(e: &InlineExpression<&str>, name: &str) -> bool {
        match e {
            InlineExpression::VariableReference { id } => id.name == name,
            InlineExpression::FunctionReference { arguments, .. } => {
                arguments.positional.iter().any(|a| inline(a, name))
            }
            InlineExpression::Placeable { expression } => expression_writes(expression, name),
            _ => false,
        }
    }
    fn expression_writes(e: &Expression<&str>, name: &str) -> bool {
        match e {
            Expression::Select { variants, .. } => variants.iter().any(|v| writes(&v.value, name)),
            Expression::Inline(i) => inline(i, name),
        }
    }
    pattern.elements.iter().any(|e| match e {
        PatternElement::Placeable { expression } => expression_writes(expression, name),
        PatternElement::TextElement { .. } => false,
    })
}

#[test]
fn messages_are_spoken_in_the_current_language() {
    set_language("en");
    assert_eq!(msg::start::singleplayer().as_str(), "Freeplay");
    assert_eq!(
        msg::options::language_system("English").as_str(),
        "As the system (English)"
    );
    set_language("ja");
    assert_eq!(msg::start::singleplayer().as_str(), "フリープレイ");
    assert_eq!(
        msg::common::hint_move("↑↓").as_str(),
        "↑↓ 移動",
        "data is never transformed"
    );
    // The game's name, a term, is the same in every language.
    assert_eq!(msg::common::game_name().as_str(), "Dito Dito Infinito");
    set_language("en");
}

#[test]
fn pseudo_languages_mark_messages_and_data() {
    set_language("qps-ploc");
    let text = msg::start::singleplayer();
    // 8 letters, 4 more as padding.
    assert_eq!(text.as_str(), "«Fŕéépļáý~~~~»");
    // A variable's value is data: as given, inside the message.
    assert_eq!(msg::common::hint_move("↑↓").as_str(), "«↑↓ Móvé~~~»");
    assert_eq!(UiText::data("Song").as_str(), "‹Song›");
    set_language("qps-wide");
    assert_eq!(msg::start::quit().as_str(), "「Ｑｕｉｔ」");
    set_language("en");
    assert_eq!(UiText::data("Song").as_str(), "Song");
}

#[test]
fn the_system_chooses_a_shipped_language() {
    set_system_languages(["fr-FR", "en_GB.UTF-8"]);
    assert_eq!(system_language().tag, "en");
    // Japanese is shipped (2026-11-17): the system's choice where it is
    // the first of the system's languages a shipped one speaks.
    set_system_languages(["ja", "ja-JP", "en-US"]);
    assert_eq!(choose(None).tag, "ja");
    set_system_languages(["en-US", "ja-JP"]);
    assert_eq!(choose(None).tag, "en");
    assert_eq!(choose(Some("ja")).tag, "ja");
    assert_eq!(current().tag, "ja");
    // A tag no language has: the system's.
    assert_eq!(choose(Some("xx")).tag, "en");
    // A run's language beats the settings until the player chooses.
    assert!(force("qps-ploc"));
    assert_eq!(choose(Some("ja")).tag, "qps-ploc");
    unforce();
    assert_eq!(choose(Some("ja")).tag, "ja");
    assert!(!force("xx"));
    set_system_languages(Vec::<String>::new());
    set_language("en");
}

#[test]
fn negotiation_matches_regions_and_old_names() {
    static LANGS: &[Language] = &[
        Language {
            tag: "en",
            name: "English",
            status: Status::Shipped,
            fallback: None,
            decimal: ".",
            group: ",",
            min_grouping: 1,
            faces: &[],
        },
        Language {
            tag: "en-GB",
            name: "English (UK)",
            status: Status::Shipped,
            fallback: Some("en"),
            decimal: ".",
            group: ",",
            min_grouping: 1,
            faces: &[],
        },
        Language {
            tag: "fil",
            name: "Filipino",
            status: Status::Shipped,
            fallback: None,
            decimal: ".",
            group: ",",
            min_grouping: 1,
            faces: &[],
        },
    ];
    let all: Vec<&Language> = LANGS.iter().collect();
    let pick = |wanted: &[&str]| {
        let wanted: Vec<String> = wanted.iter().map(|s| s.to_string()).collect();
        negotiate(&wanted, &all).map(|l| l.tag)
    };
    assert_eq!(pick(&["en_GB.UTF-8"]), Some("en-GB"));
    assert_eq!(pick(&["en-US"]), Some("en"));
    assert_eq!(pick(&["tl-PH"]), Some("fil"));
    assert_eq!(pick(&["de", "fil"]), Some("fil"));
    assert_eq!(pick(&["de"]), None);
}

#[test]
fn numbers_take_the_language_s_marks() {
    assert_eq!(number::write("1234", true, ".", ",", 1), "1,234");
    assert_eq!(
        number::write("1234567.25", true, ",", "\u{a0}", 1),
        "1\u{a0}234\u{a0}567,25"
    );
    // Spanish and Polish leave four digits alone.
    assert_eq!(number::write("1234", true, ",", ".", 2), "1234");
    assert_eq!(number::write("12345", true, ",", ".", 2), "12.345");
    assert_eq!(number::write("-1234", false, ".", ",", 1), "-1234");
    assert_eq!(number::write("7", true, ".", ",", 1), "7");
}

#[test]
fn a_regional_variant_falls_back_to_its_parent_then_english() {
    let ja = find("ja").unwrap();
    assert_eq!(
        chain(ja).iter().map(|l| l.tag).collect::<Vec<_>>(),
        ["ja", "en"]
    );
}

#[test]
fn the_language_s_faces_follow_the_theme_s_face() {
    set_language("en");
    assert_eq!(
        font_stack("Iosevka Term, system-ui, sans-serif"),
        "Iosevka Term, system-ui, sans-serif"
    );
    set_language("ja");
    assert_eq!(
        font_stack("Iosevka Term, system-ui, sans-serif"),
        "Iosevka Term, Noto Sans CJK JP, system-ui, sans-serif"
    );
    assert_eq!(font_stack("Iosevka Term"), "Iosevka Term, Noto Sans CJK JP");
    let weights: Vec<u16> = current().face_files().map(|f| f.weight).collect();
    assert_eq!(weights, [400, 600, 700]);
    set_language("en");
}

#[test]
fn a_run_takes_the_language_s_face_only_where_it_has_every_wide_character() {
    let stack = "Iosevka Term, Noto Sans CJK JP, system-ui, sans-serif";
    assert_eq!(face_has("Noto Sans CJK JP", 'あ'), Some(true));
    assert_eq!(face_has("Noto Sans CJK JP", '言'), Some(true));
    assert_eq!(face_has("Noto Sans CJK JP", '鬱'), Some(false));
    assert_eq!(face_has("Noto Sans CJK JP", 'A'), None);
    assert_eq!(face_has("Iosevka Term", 'あ'), None);
    // A message, Latin, kana: as named.
    assert_eq!(stack_for(stack, "言語 (Language)"), stack);
    assert_eq!(stack_for(stack, "Options"), stack);
    assert!(matches!(stack_for(stack, "Options"), Cow::Borrowed(_)));
    // A title with a kanji the cut lacks: the system's faces, whole.
    assert_eq!(
        stack_for(stack, "鬱くしいあなた"),
        "Iosevka Term, system-ui, sans-serif"
    );
}

/// A message named at run time: the one English has, in the current
/// language at the thread's level; none for an id English lacks or a
/// message that takes variables.
#[test]
fn a_message_named_at_run_time_is_found_only_where_english_has_it() {
    set_language("en");
    let id = "options-reverse-description";
    assert_eq!(message(id), Some(format(id, &[])));
    assert_eq!(
        at_level(false, || message(id)),
        Some(at_level(false, || format(id, &[])))
    );
    assert_eq!(message("options-no-such-message"), None);
    assert_eq!(message(""), None);
    let with_variables = MESSAGES
        .iter()
        .find(|(_, vars)| !vars.is_empty())
        .map(|(m, _)| *m)
        .unwrap();
    assert_eq!(message(with_variables), None);
    set_language("ja");
    assert_eq!(message(id), Some(format(id, &[])));
    let english = in_language(&LANGUAGES[0], || format(id, &[]));
    assert_ne!(message(id), Some(english), "in Japanese");
    set_language("en");
}

/// Round PX-L: every language the UI offers (shipped or a preview) is
/// named in every such language, its own included, by
/// `options-language-name-<tag>` (Settings' Language row shows a
/// language's name in the UI's language under its own), so a language
/// added to `locales/languages.toml` cannot ship without its names.
#[test]
fn every_offered_language_is_named_in_every_offered_language() {
    let offered: Vec<&'static Language> = LANGUAGES.iter().filter(|l| l.status != Status::Pseudo).collect();
    assert!(offered.len() >= 2);
    for named in &offered {
        let id = format!("options-language-name-{}", named.tag.to_ascii_lowercase());
        for language in &offered {
            assert!(
                bundle(language).has_message(&id),
                "{id} is missing in {} (locales/{}/options.ftl)",
                language.tag,
                language.tag
            );
        }
    }
}
