//! What a play, a preview or the announcer said, read from the records
//! (round QL, plan `logging`, "A quiet terminal for a player's
//! run"): the logging's own capture on the test's thread, where the play
//! host, the preview player and the session run, at `debug`. The play
//! host keeps no list of lines any more; a test reads the records'
//! fields instead.

use ddi_log::Record;
pub use ddi_log::testing::text;

/// This thread's records from now on, at `debug`, until dropped.
pub struct Said(ddi_log::testing::Capture);

impl Said {
    pub fn new() -> Said {
        Said(ddi_log::testing::capture("debug"))
    }

    pub fn records(&self) -> Vec<Record> {
        self.0.records()
    }

    /// Every record saying `message`, in their order.
    pub fn all(&self, message: &str) -> Vec<Record> {
        self.records()
            .into_iter()
            .filter(|r| r.message == message)
            .collect()
    }

    /// The last record saying `message`.
    pub fn last(&self, message: &str) -> Option<Record> {
        self.all(message).pop()
    }

    /// How many records say `message`.
    pub fn count(&self, message: &str) -> usize {
        self.all(message).len()
    }

    /// Field `field` of every record saying `message`, in their order.
    pub fn field(&self, message: &str, field: &str) -> Vec<String> {
        self.all(message)
            .iter()
            .filter_map(|r| text(r, field))
            .collect()
    }

    /// How each play ended, in order, as `outcome song` (`restarted
    /// beatucada`, `finished beatucada`, `quit beatucada`): the session's
    /// "play ended".
    pub fn endings(&self) -> Vec<String> {
        self.all("play ended")
            .iter()
            .map(|r| {
                format!(
                    "{} {}",
                    text(r, "outcome").unwrap_or_default(),
                    text(r, "song").unwrap_or_default()
                )
            })
            .collect()
    }

    /// The six tap tiers' counts of each play finished, in order, as the
    /// record writes them (`[77, 0, 0, 0, 0, 0]`).
    pub fn tiers(&self) -> Vec<String> {
        self.field("the play's judgments", "tiers")
    }

    /// The lines a play's announcer said, in order (`a play's line
    /// said`), then the results' (`the results' line said`; `none`, a
    /// results' line with nothing said, left out).
    pub fn spoken(&self) -> Vec<String> {
        let mut spoken = self.field("a play's line said", "line");
        for message in ["the results' line said", "the stage's standing said"] {
            for lines in self.field(message, "lines") {
                spoken.extend(
                    lines
                        .split(',')
                        .filter(|l| *l != "none")
                        .map(str::to_string),
                );
            }
        }
        spoken
    }

    /// Every record as its line, for a failing assertion's message.
    pub fn lines(&self) -> Vec<String> {
        self.records().iter().map(Record::line).collect()
    }
}

impl Default for Said {
    fn default() -> Said {
        Said::new()
    }
}
