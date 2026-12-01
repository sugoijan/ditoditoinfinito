//! "When you host" (round ST3, `docs/plans/ui-levels.md`, section 23):
//! the match rules and the room settings a new room of this player's
//! starts with, kept in the settings (`Settings::hosting`) and changed
//! under Settings → Battle at any time, in a room or out of one. CPU
//! practice starts from the same rules; its CPU players are kept apart,
//! as before (the roster the last practice room was left with).
//!
//! A rule changed in a room never becomes a default by itself: This
//! room's "Keep as my defaults" copies the room's rules and settings here
//! ([`HostDefaults::from_room`]). A new room takes what it can of them
//! ([`HostDefaults::rules_for`]): a rule the room does not offer (Attacks
//! where it has none, Charts where it plays as picked, Song choice
//! without a song list) is left out for that room and kept here.
//!
//! Before round ST3 only two parts were kept, each under its own key:
//! the room's Twitch setting (`Settings::room_twitch`, round RD) and the
//! practice roster (`Settings::practice_roster`). Both are read from
//! there still where this set has none of its own
//! (`Settings::host_defaults`), and written here from then on.

use ddi_room::{
    AtEasiest, AttacksAtOnce, Charts, HostLeaves, ListRules, MatchDifficulty, MatchRules,
    OpponentSpec, PointsBias, Repeats, ShocksPerAttack, SongChoice, WhoAdds,
};
use serde::{Deserialize, Serialize};

use super::twitch::HostTwitch;

/// What a new room of this player's starts with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostDefaults {
    /// Stages: a count, or Open.
    pub stages: u16,
    pub open_ended: bool,
    pub difficulty: MatchDifficulty,
    /// Stray presses (DDI's Boos).
    pub boos: bool,
    /// Joining during a match.
    pub mid_match: bool,
    pub charts: Charts,
    /// When life runs out.
    pub life_out: AtEasiest,
    pub attacks: bool,
    pub at_once: AttacksAtOnce,
    pub shocks: ShocksPerAttack,
    pub points: PointsBias,
    pub choice: SongChoice,
    pub repeats: Repeats,
    /// If the host leaves.
    pub host_leaves: HostLeaves,
    /// Who can add songs, and the list's size and what a full list does.
    pub who_adds: WhoAdds,
    pub list: ListRules,
    /// The room's Twitch setting (round RD's `Settings::room_twitch`
    /// before): none, the game's ([`super::twitch::HOST_DEFAULT`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub twitch: Option<HostTwitch>,
    /// CPU practice's roster as the last practice room left it
    /// (`super::cpu_roster::kept`'s form; `Settings::practice_roster`
    /// before): none, the default roster.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roster: Option<serde_json::Value>,
}

/// The rules a new room had before round ST3, where it plays them all
/// (practice, and an online room that plays live: `MatchRules::practice`
/// and `MatchRules::hosted_for` agree on every rule kept here).
fn base_rules() -> MatchRules {
    MatchRules::practice(OpponentSpec {
        level: 0,
        seed: 0,
        personality: None,
        name: None,
        targeting: None,
    })
}

impl Default for HostDefaults {
    fn default() -> HostDefaults {
        let mut d = HostDefaults {
            stages: 0,
            open_ended: false,
            difficulty: MatchDifficulty::Normal,
            boos: false,
            mid_match: true,
            charts: Charts::AsPicked,
            life_out: AtEasiest::PlayOn,
            attacks: false,
            at_once: AttacksAtOnce::Three,
            shocks: ShocksPerAttack::Four,
            points: PointsBias::Strong,
            choice: SongChoice::Host,
            repeats: Repeats::Allowed,
            host_leaves: HostLeaves::default(),
            who_adds: WhoAdds::default(),
            list: ListRules::default(),
            twitch: None,
            roster: None,
        };
        d.take_rules(&base_rules());
        d
    }
}

/// Where a new room's rules come from: the room's own offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    /// The Attacks rule is played there (`RoomClient::attacks_offered`).
    pub attacks: bool,
    /// Charts: Adaptive is played there (`RoomClient::adaptive_offered`).
    pub adaptive: bool,
    /// Song choice and Repeats: a room with a song list.
    pub choice: bool,
    /// The most stages a match has there.
    pub max_stages: u16,
}

impl HostDefaults {
    /// The match rules of `rules` (a room's next match's).
    pub fn take_rules(&mut self, rules: &MatchRules) {
        self.stages = rules.stages;
        self.open_ended = rules.open_ended;
        self.difficulty = rules.difficulty;
        self.boos = rules.boos;
        self.mid_match = rules.mid_match_entry;
        self.charts = rules.charts;
        self.life_out = rules.life_out();
        self.attacks = rules.attacks();
        self.at_once = rules.at_once;
        self.shocks = rules.shocks;
        self.points = rules.points;
        self.choice = rules.choice;
        self.repeats = rules.repeats;
    }

    /// `rules` (a new room's) with these defaults, where `offers` says
    /// the room plays them: the rest left as the room made them.
    pub fn rules_for(&self, mut rules: MatchRules, offers: Offers) -> MatchRules {
        rules.stages = self.stages.clamp(1, offers.max_stages.max(1));
        rules.open_ended = self.open_ended;
        rules.difficulty = self.difficulty;
        rules.boos = self.boos;
        rules.mid_match_entry = self.mid_match;
        rules.set_life_out(self.life_out);
        rules.at_once = self.at_once;
        rules.shocks = self.shocks;
        rules.points = self.points;
        if offers.attacks {
            rules.set_attacks(self.attacks);
        }
        if offers.adaptive {
            rules.charts = self.charts;
        }
        if offers.choice {
            rules.choice = self.choice;
            rules.repeats = self.repeats;
        }
        rules.normalized()
    }

    /// The defaults as room `room` has its rules and settings now (This
    /// room's "Keep as my defaults"): its next match's rules, and the
    /// room's settings where the room has them; what the room does not
    /// offer kept as it was here.
    pub fn from_room(&self, room: &super::room::RoomClient) -> HostDefaults {
        let mut d = self.clone();
        let rules = room.state().next.rules.clone();
        let kept = d.clone();
        d.take_rules(&rules);
        if !room.attacks_offered() {
            d.attacks = kept.attacks;
            d.at_once = kept.at_once;
            d.shocks = kept.shocks;
        }
        if !room.adaptive_offered() {
            d.charts = kept.charts;
        }
        if !room.has_song_list() {
            d.choice = kept.choice;
            d.repeats = kept.repeats;
        }
        if room.is_online() {
            d.host_leaves = room.if_host_leaves();
            if room.has_song_list() {
                d.who_adds = room.who_adds();
                d.list = room.song_list_rules();
            }
            if room.may_set_twitch() {
                let (mirror, chat) = room.twitch_shown();
                d.twitch = Some(HostTwitch { mirror, chat });
            }
        }
        d
    }

    /// The room's Twitch setting a new room asks for: as kept, else the
    /// game's.
    pub fn twitch_or_default(&self) -> HostTwitch {
        self.twitch.unwrap_or(super::twitch::HOST_DEFAULT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_rules_a_new_room_had() {
        let d = HostDefaults::default();
        let all = Offers {
            attacks: true,
            adaptive: true,
            choice: true,
            max_stages: 64,
        };
        let base = base_rules();
        assert_eq!(d.rules_for(base.clone(), all), base.clone().normalized());
        let hosted = MatchRules::hosted();
        // Where the room offers neither, they stay as it made them.
        let none = Offers {
            max_stages: 64,
            ..Offers::default()
        };
        let got = d.rules_for(hosted.clone(), none);
        assert_eq!(got.attacks(), hosted.attacks());
        assert_eq!(got.charts, hosted.charts);
    }

    #[test]
    fn a_rule_the_room_does_not_offer_is_left_out_and_kept() {
        let d = HostDefaults {
            attacks: false,
            charts: Charts::AsPicked,
            choice: SongChoice::Group,
            stages: 99,
            ..HostDefaults::default()
        };
        let practice = base_rules();
        let got = d.rules_for(
            practice.clone(),
            Offers {
                attacks: false,
                adaptive: false,
                choice: false,
                max_stages: 10,
            },
        );
        assert_eq!(got.attacks(), practice.attacks(), "not offered: as made");
        assert_eq!(got.charts, practice.charts);
        assert_eq!(got.choice, SongChoice::Host);
        assert_eq!(got.stages, 10, "held to the room's most");
    }

    #[test]
    fn stored_defaults_read_back_and_unknown_values_fall_back() {
        let d = HostDefaults {
            stages: 7,
            boos: true,
            ..HostDefaults::default()
        };
        let text = serde_json::to_string(&d).expect("as JSON");
        let back: HostDefaults = serde_json::from_str(&text).expect("read back");
        assert_eq!(back, d);
        let partial: HostDefaults = serde_json::from_str(r#"{"stages":2}"#).expect("partial");
        assert_eq!(partial.stages, 2);
        assert_eq!(partial.points, HostDefaults::default().points);
    }
}
