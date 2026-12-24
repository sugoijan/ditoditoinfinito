//! State the screens need, out of the web app (plan `ui-core`,
//! P12): plain data, kept through [`ddi_platform::storage`] under the
//! web's keys, so both shells read and write the same values.

pub mod achievements;
pub mod audience;
pub mod battle_plan;
pub mod bind;
pub mod cpu_roster;
pub mod editor;
pub mod expected;
pub mod experimental;
pub mod favorites;
pub mod history;
pub mod hosting;
pub mod online;
pub mod place;
pub mod presses;
pub mod ratings;
pub mod room;
pub mod select_view;
pub mod settings;
pub mod share_access;
pub mod sound_check;
pub mod sound_preview;
pub mod twitch;
