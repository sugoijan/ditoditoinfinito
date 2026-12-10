//! An import as records (round LG3, `docs/plans/logging.md`, "An import's
//! records"), at `ddi::import`, the same from both shells: one record a
//! finished import with its counts and how long it took, one a kind of
//! what it found with how many, or why it failed by its kind. Never a
//! file's, a folder's, a pack's or a song's name, a title or an artist
//! (an import's findings carry them as their data): a finding by its
//! kind alone, the name of its variant.

use std::fmt::Debug;

use ddi_library::report::{ImportFailure, ImportReport};

/// What an import came to, counted.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Finished {
    /// Where its files came from: `files` (picked), `folder` (a kept
    /// folder read), `library` (desktop's song folders scanned), `url`
    /// (desktop's Dancing☆Onigiri import).
    pub from: &'static str,
    /// Songs taken in.
    pub songs: usize,
    /// Songs and folders passed over.
    pub passed_over: usize,
    /// Problems with songs taken in (missing pictures, movies not kept).
    pub problems: usize,
    pub skins: usize,
    pub announcers: usize,
    /// Songs removed because their folder is gone.
    pub removed: usize,
    pub ms: f64,
}

/// A value's variant as its `Debug` names it, in lower-case words
/// (`FileMissing { file: "…" }`: `file missing`), its data left out.
pub fn variant<T: Debug>(v: &T) -> String {
    let debug = format!("{v:?}");
    let mut out = String::new();
    for c in debug.chars().take_while(char::is_ascii_alphanumeric) {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// An import finished: its counts.
pub fn finished(f: &Finished) {
    ddi_log::info!(
        target: "ddi::import",
        from = f.from,
        songs = f.songs,
        passed_over = f.passed_over,
        problems = f.problems,
        skins = f.skins,
        announcers = f.announcers,
        removed = f.removed,
        ms = f.ms.max(0.0).round() as u64,
        "an import finished"
    );
}

/// What an import found in `section` (`passed over`, `with a problem`,
/// `a detail`): a record a kind with its count, in the order the kinds
/// were first met; a warning but for details, which pack authors alone
/// want (debug).
pub fn kinds<'a, T: Debug + 'a>(
    from: &'static str,
    section: &'static str,
    found: impl IntoIterator<Item = &'a T>,
) {
    counted(from, section, found.into_iter().map(variant));
}

/// [`kinds`] of kinds already in words.
pub fn counted(from: &'static str, section: &'static str, kinds: impl IntoIterator<Item = String>) {
    let mut counted: Vec<(String, usize)> = Vec::new();
    for kind in kinds {
        match counted.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => counted.push((kind, 1)),
        }
    }
    for (kind, count) in counted {
        if section == DETAIL {
            ddi_log::debug!(target: "ddi::import", from, section, kind, count, "an import found");
        } else {
            ddi_log::warn!(target: "ddi::import", from, section, kind, count, "an import found");
        }
    }
}

/// [`kinds`]' section of the details.
pub const DETAIL: &str = "a detail";

/// An import that took nothing in: why, by its kind.
pub fn failed(from: &'static str, kind: &crate::said::Said<'_>) {
    ddi_log::warn!(target: "ddi::import", from, kind = %kind, "an import failed");
}

/// The web's import's report (`from`: `files` or `folder`), `ms` long.
pub fn report(from: &'static str, r: &ImportReport, ms: f64) {
    if let Some(e) = &r.error {
        let kind = match e {
            ImportFailure::NothingFound => crate::said::Said::ours("nothing found"),
            ImportFailure::System(e) => crate::said::other(e),
        };
        failed(from, &kind);
        return;
    }
    finished(&Finished {
        from,
        songs: r.imported.len(),
        passed_over: r.skipped.len(),
        problems: r.warnings.len(),
        skins: r.noteskins.len(),
        announcers: r.announcers.len(),
        removed: r.removed,
        ms,
    });
    kinds(from, "passed over", r.skipped.iter().map(|(_, f)| f));
    kinds(from, "with a problem", r.warnings.iter().map(|(_, f)| f));
    kinds(from, DETAIL, r.notes.iter().map(|(_, f)| f));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_library::report::Finding;

    /// A report whose every name is the marked word: its records hold
    /// none of it, its counts and kinds all.
    #[test]
    fn an_imports_records_name_nothing_of_it() {
        let cap = ddi_log::testing::capture("debug");
        let word = "Someone";
        let r = ImportReport {
            imported: vec![format!("{word}'s Song"), word.into()],
            skipped: vec![
                (format!("{word}/{word}"), Finding::NoMusic),
                (
                    format!("{word}/b"),
                    Finding::FileFailed {
                        file: format!("{word}.ssc"),
                        error: format!("{word}: denied"),
                    },
                ),
                (format!("{word}/c"), Finding::NoMusic),
            ],
            warnings: vec![(
                word.into(),
                Finding::MissingBackgrounds {
                    names: vec![word.into()],
                },
            )],
            notes: vec![(
                word.into(),
                Finding::LayoutsLeftOut {
                    layouts: vec![word.into()],
                },
            )],
            ..Default::default()
        };
        report("files", &r, 12.4);
        report_failed();
        let records = cap.take();
        let said: Vec<_> = records
            .iter()
            .map(|r| {
                let mut s = r.message.clone();
                for (k, v) in &r.fields {
                    s.push_str(&format!(" {k}={v}"));
                }
                s
            })
            .collect();
        assert_eq!(
            said,
            [
                "an import finished from=files songs=2 passed_over=3 problems=1 skins=0 announcers=0 removed=0 ms=12",
                "an import found from=files section=\"passed over\" kind=\"no music\" count=2",
                "an import found from=files section=\"passed over\" kind=\"file failed\" count=1",
                "an import found from=files section=\"with a problem\" kind=\"missing backgrounds\" count=1",
                "an import found from=files section=\"a detail\" kind=\"layouts left out\" count=1",
                "an import failed from=folder kind=\"nothing found\"",
                "an import failed from=files kind=\"failed: NotAllowedError\"",
            ]
        );
        for s in &said {
            assert!(!s.to_lowercase().contains("someone"), "{s}");
        }
    }

    fn report_failed() {
        report(
            "folder",
            &ImportReport::failed(ImportFailure::NothingFound),
            1.0,
        );
        report(
            "files",
            &ImportReport::failed(ImportFailure::System(
                "reading “Someone”: NotAllowedError: Someone".into(),
            )),
            1.0,
        );
    }
}
