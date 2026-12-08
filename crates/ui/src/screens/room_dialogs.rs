//! The room's pop-ups (`docs/plans/multiplayer-ui.md`, "Room creation and
//! rules study"; M7b's flow): the CPU opponents' roster ([`RosterDialog`],
//! opened from Settings' CPU opponents cards since round ST3, when the
//! Rules pop-up and Host options' settings went to Settings → This room),
//! Add random and Add custom by level or name ([`AddCpuDialog`]); the
//! players and the match's picks ([`PlayersDialog`]), from which an online
//! room's host opens Roles ([`HostDialog`]: co-hosts made and removed, the
//! room handed over, someone held to watching let play); a stage's
//! standings and the match's results ([`StandingsDialog`]); and a refusal
//! said ([`NoticeDialog`]). The room validates what is applied; the
//! dialogs only word its answer.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::Actor;
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, room as m};
use ddi_room::{
    HostLeaves, MatchRules, OpponentSpec, ParticipantId, Phase, Role, StageStanding,
};

use super::dialog::{button, fitted_dialog, shell, stepper};
use super::room::{
    PanelRow, cpu_level, cpu_name, cpu_sub, level_line, mark_text, panel, person_name,
    players_first_rows, publish_dialog,
};
use super::{Env, left, right, scrolled};
use crate::look;
use crate::nav::{Focusable, MenuAction};
use crate::screen::{Cx, Handled, Input, Screen};
use crate::state::cpu_roster::{self, RosterAim};
use crate::state::room::{Refusal, SharedRoom, cpu_levels};

/// Broadcast when Add custom changed the roster's draft.
const ROSTER_CHANGED: &str = "Room.RosterChanged";
/// The restart's question among the layers.
pub const RESTART_QUESTION: &str = "room-restart";

const ROW: f32 = 40.0;
/// The row a scrolled roster's "more" mark takes, above and below it.
const MARK: f32 = 24.0;

/// A refusal said in a pop-up (song select picking a song: a chart the
/// CPUs cannot play): its title, its words, Close.
pub struct NoticeDialog {
    env: Env,
    title: String,
    body: String,
}

impl NoticeDialog {
    pub fn new(env: Env, title: &str, body: &str) -> NoticeDialog {
        NoticeDialog {
            env,
            title: title.into(),
            body: body.into(),
        }
    }

    /// The room refused `why`: the refusal taken from the room and said
    /// in this notice over the screen.
    pub fn show_refusal(env: Env, room: &SharedRoom, why: &Refusal, cx: &mut Cx) {
        room.borrow_mut().clear_refusal();
        cx.overlay(NoticeDialog::refusal(env, why), true);
    }

    /// A pick refused, as `why` says.
    pub fn refusal(env: Env, why: &Refusal) -> NoticeDialog {
        let body: String = super::room::refusal_text(why).into();
        let title = match why {
            Refusal::Chart(_) => m::chart_unsupported_title(),
            _ => m::refused_title(),
        };
        NoticeDialog::new(env, &title, &body)
    }
}

impl Screen for NoticeDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "room-notice"
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        let vp = cx.viewport().screen;
        let (screen, scale) = super::narrow_fit(&self.env, vp);
        let env = self.env.clone();
        let w = 480.0_f32.min(screen[0] - 32.0);
        let body = super::dialog::wrap_lines(&self.body, w - 48.0, 14.0);
        let h = 150.0 + body.len() as f32 * 18.0;
        let (mut c, [x, y]) = shell(&env, screen, [w, h], &self.title);
        super::dialog::dialog_body(&env, &mut c, &body, [x, y], w, |_| "Secondary");
        c.push(super::dialog::foot_button(&env, "Close", &common::close(), [x, y, w, h]));
        self.env.state.borrow_mut().page_items = vec!["Close".into()];
        fitted_dialog(c, screen, h, scale)
    }

    fn focusables(&self) -> Vec<Focusable> {
        vec![Focusable::new("Close")]
    }

    fn input(&mut self, input: &Input, _root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            Input::Activate { .. } | Input::Outside => {
                cx.close(true);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

/// `rules` seating `roster` in `room` (`cpu_roster::with_roster`): an
/// online room keeps its seats for the people still to come (its CPUs
/// count toward the cap all the same).
fn seat_roster(room: &SharedRoom, rules: MatchRules, roster: Vec<OpponentSpec>) -> MatchRules {
    let r = room.borrow();
    let seats = rules.seats;
    let mut rules = cpu_roster::with_roster(rules, roster, r.humans());
    if r.is_online() {
        rules.seats = seats.max(rules.seats);
    }
    rules
}


/// The CPU opponents' roster (round ST3: the Rules pop-up's CPU rows, a
/// dialog of their own opened from Settings' CPU opponents card): each
/// CPU with its level's stars and its ×, then Add random and Add custom
/// ([`AddCpuDialog`]); `draft` edited as it goes, `done` told when it
/// closes (Done, Back, a press outside). This room's holds the room's
/// next match's rules (applied with the others); When you host's CPU
/// practice's roster (kept at once).
pub struct RosterDialog {
    env: Env,
    room: SharedRoom,
    draft: Rc<RefCell<MatchRules>>,
    done: Rc<dyn Fn(&mut Cx)>,
    /// Draws for Add random, one more each.
    draws: u64,
    /// The first CPU row shown, and how many fit.
    first: usize,
    fit: usize,
}

impl RosterDialog {
    pub fn new(
        env: Env,
        room: SharedRoom,
        draft: Rc<RefCell<MatchRules>>,
        draws: u64,
        done: Rc<dyn Fn(&mut Cx)>,
    ) -> RosterDialog {
        RosterDialog {
            env,
            room,
            draft,
            done,
            draws,
            first: 0,
            fit: 1,
        }
    }

    fn roster(&self) -> Vec<OpponentSpec> {
        cpu_roster::roster_of(&self.draft.borrow(), self.room.borrow().humans())
    }

    fn set_roster(&self, roster: Vec<OpponentSpec>) {
        let rules = self.draft.borrow().clone();
        *self.draft.borrow_mut() = seat_roster(&self.room, rules, roster);
    }

    fn free_seats(&self) -> usize {
        usize::from(self.room.borrow().max_cpus()).saturating_sub(self.roster().len())
    }

    fn close(&self, cx: &mut Cx) {
        (self.done)(cx);
        cx.close(false);
    }

    fn rebuild(&mut self, root: &mut Actor, cx: &mut Cx, focus: &str) {
        *root = self.build(cx);
        let to = if self.focusables().iter().any(|f| f.name == focus) {
            focus.to_string()
        } else {
            "Done".into()
        };
        cx.focus(to.clone());
        super::restore_focus(root, Some(&to));
    }
}

impl Screen for RosterDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "room-roster"
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        let vp = cx.viewport().screen;
        let (screen, scale) = super::narrow_fit(&self.env, vp);
        let env = self.env.clone();
        let w = 520.0_f32.min(screen[0] - 16.0);
        let inner = w - 48.0;
        let roster = self.roster();
        let note: Vec<String> = if roster.is_empty() {
            Vec::new()
        } else {
            super::dialog::wrap_lines(&String::from(m::rules_level_note()), inner, 12.0)
        };
        let fixed = 64.0 + ROW + 8.0 + note.len() as f32 * 17.0 + 12.0 + 72.0;
        let room_for = screen[1] - 32.0 - fixed;
        self.fit = ((room_for / ROW).floor().max(1.0) as usize).min(8);
        if roster.len() > self.fit {
            self.fit = (((room_for - 2.0 * MARK) / ROW).floor().max(1.0) as usize).min(8);
        }
        let shown = roster.len().min(self.fit);
        self.first = scrolled(self.first, 0, roster.len(), shown);
        let marks = if roster.len() > shown { 2.0 * MARK } else { 0.0 };
        let h = fixed + shown.max(1) as f32 * ROW + marks;
        let (mut c, [x, y]) = shell(&env, screen, [w, h], &m::rules_cpus());
        c.push(right(
            env.text(
                "Cpus.Count",
                &m::players_count(roster.len(), self.room.borrow().max_cpus()),
                13.0,
                400,
                "Muted",
            ),
            x + w - 24.0,
            y + 30.0,
        ));
        let x0 = x + 24.0;
        let mut ry = y + 64.0;
        if roster.is_empty() {
            c.push(left(
                env.text("Cpus.None", &m::rules_no_cpus(), 13.0, 400, "Faint"),
                x0,
                ry + ROW / 2.0,
            ));
        }
        if roster.len() > shown {
            c.push(super::room::more_mark(
                &env,
                "Cpus.Up",
                &m::panel_more_above(self.first),
                [inner, 22.0],
                [x0 + inner / 2.0, ry + MARK / 2.0],
            ));
            ry += MARK;
        }
        for (k, spec) in roster.iter().enumerate().skip(self.first).take(shown) {
            let row_y = ry + ROW / 2.0;
            let ordinal = u16::try_from(k + 1).unwrap_or(u16::MAX);
            let mut n = env.text(&format!("Cpu{k}.Name"), &cpu_name(spec, ordinal), 14.0, 600, "Text");
            look::ellipsized(&mut n, inner * 0.45);
            c.push(left(n, x0, row_y));
            level_line(
                &env,
                &mut c,
                &format!("Cpu{k}"),
                (cpu_level(spec), &cpu_sub(spec)),
                [x0 + inner - 48.0, row_y],
                inner * 0.55 - 48.0,
                true,
            );
            c.push(button(
                &env,
                &format!("Remove.{k}"),
                &m::rules_remove(),
                [x0 + inner - 18.0, row_y],
                36.0,
                "Button",
            ));
            ry += ROW;
        }
        if roster.is_empty() {
            ry += ROW;
        }
        if roster.len() > shown {
            let below = roster.len() - self.first - shown;
            c.push(super::room::more_mark(
                &env,
                "Cpus.Down",
                &m::panel_more_below(below),
                [inner, 22.0],
                [x0 + inner / 2.0, ry + MARK / 2.0],
            ));
            ry += MARK;
        }
        let free = self.free_seats() > 0;
        let kind = if free { "Button" } else { "Button.Disabled" };
        let bw = (inner - 10.0) / 2.0;
        c.push(button(&env, "AddRandom", &m::rules_add_random(), [x0 + bw / 2.0, ry + 4.0 + ROW / 2.0], bw, kind));
        c.push(button(&env, "AddCustom", &m::rules_add_custom(), [x0 + inner - bw / 2.0, ry + 4.0 + ROW / 2.0], bw, kind));
        ry += ROW + 8.0;
        let mut ny = ry + 8.0;
        for (k, line) in note.iter().enumerate() {
            let mut t = env.text(&format!("Note{k}"), line, 12.0, 400, "Muted");
            look::ellipsized(&mut t, inner);
            c.push(left(t, x0, ny));
            ny += 17.0;
        }
        c.push(super::dialog::foot_button(&env, "Done", &common::done(), [x, y, w, h]));
        self.env.state.borrow_mut().page_items =
            self.focusables().into_iter().map(|f| f.name).collect();
        publish_dialog(&env, |v| v.roster_open = true);
        fitted_dialog(c, screen, h, scale)
    }

    fn focusables(&self) -> Vec<Focusable> {
        let roster = self.roster();
        let shown = roster.len().min(self.fit);
        let mut v = Vec::new();
        if roster.len() > shown {
            v.push(Focusable::new("Cpus.Up"));
        }
        for k in (self.first..roster.len()).take(shown) {
            v.push(Focusable::new(format!("Remove.{k}")));
        }
        if roster.len() > shown {
            v.push(Focusable::new("Cpus.Down"));
        }
        v.push(Focusable {
            right: Some("AddCustom".into()),
            ..Focusable::new("AddRandom")
        });
        v.push(Focusable {
            left: Some("AddRandom".into()),
            ..Focusable::new("AddCustom")
        });
        v.push(Focusable::new("Done"));
        v
    }

    fn message(&mut self, msg: &crate::Message, root: &mut Actor, cx: &mut Cx) {
        if msg.name == ROSTER_CHANGED {
            let focused = cx.focused().unwrap_or("Done").to_string();
            self.rebuild(root, cx, &focused);
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            Input::Wheel { delta, .. } => {
                let n = self.roster().len();
                self.first = scrolled(self.first, super::wheel_step(*delta), n, n.min(self.fit));
                let focused = cx.focused().unwrap_or("Done").to_string();
                self.rebuild(root, cx, &focused);
                Handled::Yes
            }
            Input::Activate { name } => {
                let n = self.roster().len();
                match name.as_str() {
                    "Cpus.Up" | "Cpus.Down" => {
                        let by = if name == "Cpus.Down" { 1 } else { -1 };
                        self.first = scrolled(self.first, by, n, n.min(self.fit));
                    }
                    "AddRandom" if self.free_seats() > 0 => {
                        let mut roster = self.roster();
                        self.draws = self.draws.wrapping_add(1);
                        if let Some(spec) = cpu_roster::random_cpu(&roster, RosterAim::Any, self.draws) {
                            roster.push(spec);
                            self.set_roster(roster);
                        }
                        // The new one in view.
                        let n = self.roster().len();
                        self.first = scrolled(n, 0, n, n.min(self.fit));
                    }
                    "AddCustom" if self.free_seats() > 0 => {
                        cx.overlay(
                            AddCpuDialog::new(
                                self.env.clone(),
                                self.room.clone(),
                                self.draft.clone(),
                                self.draws,
                            ),
                            true,
                        );
                        return Handled::Yes;
                    }
                    "Done" => {
                        self.close(cx);
                        return Handled::Yes;
                    }
                    other => {
                        if let Some(k) = other
                            .strip_prefix("Remove.")
                            .and_then(|k| k.parse::<usize>().ok())
                        {
                            let mut roster = self.roster();
                            if k < roster.len() {
                                roster.remove(k);
                                self.set_roster(roster);
                            }
                            // The row that took its place, else the one
                            // before it, else Add random.
                            *root = self.build(cx);
                            let names: Vec<String> =
                                self.focusables().into_iter().map(|f| f.name).collect();
                            let to = [format!("Remove.{k}"), format!("Remove.{}", k.saturating_sub(1))]
                                .into_iter()
                                .find(|n| names.contains(n))
                                .unwrap_or_else(|| "AddRandom".to_string());
                            self.rebuild(root, cx, &to);
                            return Handled::Yes;
                        }
                    }
                }
                let name = name.clone();
                self.rebuild(root, cx, &name);
                Handled::Yes
            }
            Input::Outside
            | Input::Menu {
                action: MenuAction::Back,
                ..
            } => {
                self.close(cx);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl Drop for RosterDialog {
    fn drop(&mut self) {
        publish_dialog(&self.env, |v| v.roster_open = false);
    }
}

/// Add custom (M7b): several CPUs at a level at once, or one by its name,
/// into the roster's draft (`draft`, [`RosterDialog`]'s).
pub struct AddCpuDialog {
    env: Env,
    room: SharedRoom,
    draft: Rc<RefCell<MatchRules>>,
    /// The level (the engine's index) and how many to add by level.
    level: u8,
    count: usize,
    /// The first catalog row shown.
    first: usize,
    seed: u64,
}

/// Catalog rows Add custom shows at once.
const NAME_ROWS: usize = 5;
/// The level's stars between Add custom's two level buttons.
const LEVEL_STARS: f32 = 15.0;

impl AddCpuDialog {
    pub fn new(
        env: Env,
        room: SharedRoom,
        draft: Rc<RefCell<MatchRules>>,
        seed: u64,
    ) -> AddCpuDialog {
        AddCpuDialog {
            env,
            room,
            draft,
            level: crate::state::room::DEFAULT_CPU_LEVEL,
            count: 1,
            first: 0,
            seed,
        }
    }

    fn roster(&self) -> Vec<OpponentSpec> {
        cpu_roster::roster_of(&self.draft.borrow(), self.room.borrow().humans())
    }

    fn free(&self) -> usize {
        usize::from(self.room.borrow().max_cpus()).saturating_sub(self.roster().len())
    }

    fn add(&mut self, more: Vec<OpponentSpec>, cx: &mut Cx) {
        if more.is_empty() {
            return;
        }
        let mut roster = self.roster();
        roster.extend(more);
        let rules = self.draft.borrow().clone();
        *self.draft.borrow_mut() = seat_roster(&self.room, rules, roster);
        self.seed = self.seed.wrapping_add(1);
        cx.broadcast(crate::Message::new(ROSTER_CHANGED));
    }

    fn names(&self) -> Vec<&'static cpu_roster::RosterCpu> {
        cpu_roster::unseated(&self.roster())
    }
}

impl Screen for AddCpuDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "room-add-cpus"
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        let vp = cx.viewport().screen;
        let (screen, scale) = super::narrow_fit(&self.env, vp);
        let env = self.env.clone();
        let w = 520.0_f32.min(screen[0] - 16.0);
        let inner = w - 48.0;
        let free = self.free();
        self.count = self.count.clamp(1, free.max(1));
        let names = self.names();
        let shown = names.len().min(NAME_ROWS);
        self.first = scrolled(self.first, 0, names.len(), shown);
        let h = 64.0 + 2.0 * ROW + ROW + 12.0 + 28.0 + shown.max(1) as f32 * ROW + 24.0 + 72.0;
        let (mut c, [x, y]) = shell(&env, screen, [w, h], &m::add_cpus_title());
        let x0 = x + 24.0;
        let mut ry = y + 64.0;
        let levels = cpu_levels();
        for (id, label, value, lo, hi) in [
            // The level: its stars between the two buttons, no number.
            (
                "level",
                m::rules_level(),
                None,
                self.level > 0,
                self.level + 1 < levels,
            ),
            (
                "count",
                m::add_cpus_count(),
                Some(UiText::data(self.count.to_string())),
                self.count > 1,
                self.count < free,
            ),
        ] {
            let row_y = ry + ROW / 2.0;
            c.push(left(
                env.text(&format!("Add.{id}"), &label, 14.0, 400, "Secondary"),
                x0,
                row_y,
            ));
            let v = match value {
                Some(value) => env.text(&format!("Add.{id}.Value"), &value, 14.0, 600, "Text"),
                None => crate::stars::stars(
                    &env,
                    &format!("Add.{id}.Stars"),
                    self.level + 1,
                    LEVEL_STARS,
                ),
            };
            let at = [x0 + inner - 150.0, x0 + inner - 84.0, x0 + inner - 18.0, row_y];
            let labels = (&*m::rules_less(), &*m::rules_more());
            stepper(&env, &mut c, id, labels, v, (lo, hi), at);
            ry += ROW;
        }
        let label = m::add_cpus_add(self.count);
        c.push(button(
            &env,
            "Add.ByLevel",
            &label,
            [x0 + inner / 2.0, ry + ROW / 2.0],
            inner,
            if free > 0 {
                "Button"
            } else {
                "Button.Disabled"
            },
        ));
        ry += ROW + 12.0;
        c.push(left(
            env.text("Add.ByName", &m::add_cpus_by_name(), 13.0, 700, "Muted"),
            x0,
            ry + 14.0,
        ));
        ry += 28.0;
        if self.first > 0 {
            c.push(super::room::more_mark(
                &env,
                "Name.Up",
                &m::panel_more_above(self.first),
                [inner, 20.0],
                [x0 + inner / 2.0, ry - 4.0],
            ));
        }
        if names.is_empty() || free == 0 {
            let words = if free == 0 {
                m::add_cpus_full()
            } else {
                m::add_cpus_none_left()
            };
            c.push(left(
                env.text("Add.None", &words, 13.0, 400, "Faint"),
                x0,
                ry + ROW / 2.0,
            ));
        } else {
            for (k, cpu) in names.iter().enumerate().skip(self.first).take(shown) {
                let row_y = ry + ROW / 2.0;
                // A list row's origin is its top left.
                let mut row = env.component(
                    "List.Row",
                    "Button",
                    &look::Spec::new([inner, ROW - 4.0], ""),
                    &format!("Name.{k}"),
                    [x0, row_y - (ROW - 4.0) / 2.0],
                );
                crate::widgets::set_text(&mut row, "Title", "");
                crate::widgets::set_text(&mut row, "Subtitle", "");
                // No picture: a CPU's row is its name and stars.
                for part in ["Banner", "BannerBack"] {
                    if let Some(banner) = crate::widgets::part(&mut row, part) {
                        banner.visible = false;
                    }
                }
                c.push(row);
                let spec = cpu.spec(0);
                let mut n = env.text(
                    &format!("Name.{k}.Name"),
                    &UiText::data(&cpu.name),
                    14.0,
                    600,
                    "Text",
                );
                look::ellipsized(&mut n, inner * 0.5);
                c.push(left(n, x0 + 12.0, row_y));
                level_line(
                    &env,
                    &mut c,
                    &format!("Name.{k}"),
                    (cpu_level(&spec), &cpu_sub(&spec)),
                    [x0 + inner - 12.0, row_y],
                    inner * 0.5 - 24.0,
                    true,
                );
                ry += ROW;
            }
        }
        if names.len() > self.first + shown {
            c.push(super::room::more_mark(
                &env,
                "Name.Down",
                &m::panel_more_below(names.len() - self.first - shown),
                [inner, 20.0],
                [x0 + inner / 2.0, ry + 10.0],
            ));
        }
        c.push(super::dialog::foot_button(&env, "Close", &common::close(), [x, y, w, h]));
        let items: Vec<String> = self.focusables().into_iter().map(|f| f.name).collect();
        self.env.state.borrow_mut().page_items = items;
        publish_dialog(&env, |v| v.add_open = true);
        fitted_dialog(c, screen, h, scale)
    }

    fn focusables(&self) -> Vec<Focusable> {
        let mut v: Vec<Focusable> = [
            "Dec.level",
            "Inc.level",
            "Dec.count",
            "Inc.count",
            "Add.ByLevel",
        ]
        .into_iter()
        .map(Focusable::new)
        .collect();
        if self.free() > 0 {
            let n = self.names().len();
            for k in (self.first..n).take(NAME_ROWS) {
                v.push(Focusable::new(format!("Name.{k}")));
            }
        }
        v.push(Focusable::new("Close"));
        v
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        let rebuild = |this: &mut Self, root: &mut Actor, cx: &mut Cx, name: &str| {
            *root = this.build(cx);
            let to = if this.focusables().iter().any(|f| f.name == name) {
                name.to_string()
            } else {
                "Close".into()
            };
            cx.focus(to.clone());
            super::restore_focus(root, Some(&to));
        };
        match input {
            Input::Wheel { delta, .. } => {
                let n = self.names().len();
                let by = super::wheel_step(*delta);
                self.first = scrolled(self.first, by, n, n.min(NAME_ROWS));
                let focused = cx.focused().unwrap_or("Close").to_string();
                rebuild(self, root, cx, &focused);
                Handled::Yes
            }
            Input::Focus { to: Some(to), .. } => {
                // Moving onto the last row shown scrolls the next one in.
                if let Some(k) = to
                    .strip_prefix("Name.")
                    .and_then(|k| k.parse::<usize>().ok())
                {
                    let n = self.names().len();
                    let before = self.first;
                    if k + 1 >= self.first + NAME_ROWS && k + 1 < n {
                        self.first = scrolled(self.first, 1, n, NAME_ROWS);
                    } else if k == self.first && k > 0 {
                        self.first = scrolled(self.first, -1, n, NAME_ROWS);
                    }
                    if before != self.first {
                        let to = to.clone();
                        rebuild(self, root, cx, &to);
                    }
                }
                Handled::No
            }
            Input::Activate { name } => {
                let levels = cpu_levels();
                let free = self.free();
                match name.as_str() {
                    "Dec.level" => self.level = self.level.saturating_sub(1),
                    "Inc.level" => self.level = (self.level + 1).min(levels - 1),
                    "Dec.count" => self.count = self.count.saturating_sub(1).max(1),
                    "Inc.count" => self.count = (self.count + 1).min(free.max(1)),
                    "Add.ByLevel" if free > 0 => {
                        let more = cpu_roster::at_level(
                            &self.roster(),
                            self.level,
                            self.count.min(free),
                            self.seed,
                        );
                        self.add(more, cx);
                        if self.free() == 0 {
                            cx.close(false);
                            return Handled::Yes;
                        }
                    }
                    "Name.Up" | "Name.Down" => {
                        let n = self.names().len();
                        let by = if name == "Name.Down" { 1 } else { -1 };
                        self.first = scrolled(self.first, by, n, n.min(NAME_ROWS));
                    }
                    "Close" => {
                        cx.close(true);
                        return Handled::Yes;
                    }
                    other => {
                        if let Some(k) = other
                            .strip_prefix("Name.")
                            .and_then(|k| k.parse::<usize>().ok())
                            && free > 0
                        {
                            let names = self.names();
                            if let Some(cpu) = names.get(k) {
                                let spec =
                                    cpu_roster::by_name(&self.roster(), &cpu.name, self.seed);
                                self.add(spec.into_iter().collect(), cx);
                            }
                            if self.free() == 0 {
                                cx.close(false);
                                return Handled::Yes;
                            }
                        }
                    }
                }
                let name = name.clone();
                rebuild(self, root, cx, &name);
                Handled::Yes
            }
            Input::Outside => {
                cx.close(true);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl Drop for AddCpuDialog {
    fn drop(&mut self) {
        publish_dialog(&self.env, |v| v.add_open = false);
    }
}

/// The players, then the match's picks (M7b: the host's view of what the
/// others see beside song select; the players first since 2026-11-12:
/// their rows are what an online room's host acts on), scrolling: Up and
/// Down, the wheel, or the marks. Everyone's says what the room does when
/// its host leaves; the host's has Roles ([`HostDialog`]) and a
/// tap on another person's row opens it on them.
pub struct PlayersDialog {
    env: Env,
    room: SharedRoom,
    first: usize,
    /// The room's version built.
    seen: u64,
    /// The local player may change the room's hosts (as built): Host
    /// options is offered.
    manages: bool,
    /// The local player may change between Play and Watch now (as
    /// built): its button is offered.
    chooses: bool,
    /// The person each of the panel's rows is about where the operator
    /// may act on them (as built): a tap anywhere on the row, its name
    /// and words included, opens Roles on them.
    managed: Vec<Option<u64>>,
    /// The local player may remove people (revision 18, as built): the
    /// Moderate toggle is offered (never in CPU practice).
    moderates: bool,
    /// Moderate is on: each row they may remove has Kick. Off each time
    /// the pop-up opens, so nobody is removed by a slip.
    moderate: bool,
    /// The Kick buttons shown (as built), by person.
    kicks: Vec<u64>,
}

impl PlayersDialog {
    pub fn new(env: Env, room: SharedRoom) -> PlayersDialog {
        PlayersDialog {
            env,
            room,
            first: 0,
            seen: u64::MAX,
            manages: false,
            chooses: false,
            managed: Vec::new(),
            moderates: false,
            moderate: false,
            kicks: Vec::new(),
        }
    }

    /// The person a tap on `t` is on: the row's plate, or any of the
    /// row's own parts (`Panel{k}.…`), where they may be managed.
    fn person_tapped(&self, t: &crate::Target) -> Option<Option<u64>> {
        t.chain.iter().find_map(|n| {
            if let Some(id) = n.strip_prefix("Person.") {
                return Some(id.parse().ok());
            }
            let k: usize = n.strip_prefix("Panel")?.split('.').next()?.parse().ok()?;
            self.managed.get(k).copied().flatten().map(Some)
        })
    }

    fn scroll(&mut self, by: i32, root: &mut Actor, cx: &mut Cx) {
        self.first = (self.first as i64 + i64::from(by)).max(0) as usize;
        let focused = cx.focused().map(str::to_string);
        *root = self.build(cx);
        super::restore_focus(root, focused.as_deref().or(Some("Close")));
    }
}

impl Screen for PlayersDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "room-players"
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        let vp = cx.viewport().screen;
        let (screen, scale) = super::narrow_fit(&self.env, vp);
        let env = self.env.clone();
        let w = 560.0_f32.min(screen[0] - 16.0);
        let h = (screen[1] - 32.0).min(620.0);
        let (mut c, [x, y]) = shell(&env, screen, [w, h], &m::players());
        let r = self.room.borrow();
        self.seen = r.version();
        let mut rows = players_first_rows(&r);
        let status: String = super::room::status(&r).into();
        // What the room does when its host leaves, said to everyone
        // (online: practice is never passed on).
        let about: Option<String> = r.is_online().then(|| host_leaves_about(&r).into());
        // An operator's: Roles, and a tap on another person's row
        // (the owner's on anyone's; a co-host's on those they may let
        // play, round B1).
        self.manages = r.may_host_options();
        self.chooses = r.may_choose_intent();
        if self.manages {
            let others: Vec<u64> = super::room::manageable(&r)
                .iter()
                .map(|mb| mb.id.0)
                .collect();
            for row in &mut rows {
                if let PanelRow::Player(p) = row
                    && p.id.is_some_and(|id| others.contains(&id))
                {
                    p.manage = true;
                }
            }
        }
        // Revision 18: Moderate, and while it is on Kick on each row the
        // local player may remove.
        self.moderates = r.may_moderate();
        self.moderate &= self.moderates;
        self.kicks.clear();
        if self.moderate {
            for row in &mut rows {
                if let PanelRow::Player(p) = row
                    && let Some(id) = p.id
                    && r.may_kick(ddi_room::ParticipantId(id))
                {
                    p.kick = true;
                    self.kicks.push(id);
                }
            }
        }
        drop(r);
        self.managed = rows
            .iter()
            .map(|row| match row {
                PanelRow::Player(p) if p.manage => p.id,
                _ => None,
            })
            .collect();
        let mut sy = y + 64.0;
        for (i, line) in super::dialog::wrap_lines(&status, w - 48.0, 13.0)
            .iter()
            .take(2)
            .enumerate()
        {
            let mut t = env.text(&format!("Status{i}"), line, 13.0, 400, "Secondary");
            look::ellipsized(&mut t, w - 48.0);
            c.push(left(t, x + 24.0, sy + 8.0));
            sy += 18.0;
        }
        if let Some(about) = &about {
            for (i, line) in super::dialog::wrap_lines(about, w - 48.0, 12.0)
                .iter()
                .take(2)
                .enumerate()
            {
                let mut t = env.text(&format!("HostLeaves{i}"), line, 12.0, 400, "Muted");
                look::ellipsized(&mut t, w - 48.0);
                c.push(left(t, x + 24.0, sy + 10.0));
                sy += 17.0;
            }
            sy += 2.0;
        }
        let (p, first) = panel(
            &env,
            &rows,
            self.first,
            [x + 24.0, sy + 8.0, w - 48.0, y + h - 72.0 - sy - 8.0],
        );
        self.first = first;
        c.push(p);
        c.push(super::dialog::foot_button(&env, "Close", &common::close(), [x, y, w, h]));
        if self.moderates {
            // The title's row, at the right: Moderate On or Off.
            let label = m::moderate(u32::from(self.moderate));
            let bw = (look::mono_width(&label, 15.0) + 32.0).clamp(120.0, w * 0.45);
            c.push(button(
                &env,
                MODERATE,
                &label,
                [x + w - 24.0 - bw / 2.0, y + 30.0],
                bw,
                "Button",
            ));
        }
        // The foot's buttons from the left: Play or Watch (the player's
        // own), then the host's Roles.
        let mut bx = x + 24.0;
        let room_left = w - 48.0 - 150.0;
        if self.chooses {
            let label = super::room::intent_label(&self.room.borrow());
            let share = if self.manages { 0.5 } else { 1.0 };
            let bw = (look::mono_width(&label, 15.0) + 32.0).clamp(96.0, room_left * share - 4.0);
            c.push(button(
                &env,
                INTENT,
                &label,
                [bx + bw / 2.0, y + h - 36.0],
                bw,
                "Button",
            ));
            bx += bw + 8.0;
        }
        if self.manages {
            let label = m::roles();
            let bw = (look::mono_width(&label, 15.0) + 32.0)
                .clamp(96.0, (x + 24.0 + room_left - bx).max(96.0));
            c.push(button(
                &env,
                HOST_OPTIONS,
                &label,
                [bx + bw / 2.0, y + h - 36.0],
                bw,
                "Button",
            ));
        }
        self.env.state.borrow_mut().page_items =
            self.focusables().into_iter().map(|f| f.name).collect();
        publish_dialog(&env, |v| v.players_open = true);
        fitted_dialog(c, screen, h, scale)
    }

    fn focusables(&self) -> Vec<Focusable> {
        // Close first: the pop-up opens on it, as everyone's; the foot's
        // other buttons to its left, in their order.
        let kicks: Vec<String> = self
            .kicks
            .iter()
            .map(|&id| super::room::kick_button_name(id))
            .collect();
        let mut row: Vec<&str> = kicks.iter().map(String::as_str).collect();
        if self.chooses {
            row.push(INTENT);
        }
        if self.manages {
            row.push(HOST_OPTIONS);
        }
        if self.moderates {
            row.push(MODERATE);
        }
        row.push("Close");
        let link = |i: usize| Focusable {
            left: i.checked_sub(1).map(|k| row[k].to_string()),
            right: row.get(i + 1).map(|n| n.to_string()),
            ..Focusable::new(row[i])
        };
        let last = row.len() - 1;
        std::iter::once(link(last))
            .chain((0..last).map(link))
            .collect()
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        if self.room.borrow().version() != self.seen {
            // The host's button goes with the role.
            super::rebuild_keeping_focus(self, root, cx, "Close");
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            Input::Menu {
                action: MenuAction::Up | MenuAction::Down,
                ..
            } => {
                self.scroll(super::scroll_step(input).unwrap_or(0), root, cx);
                Handled::Yes
            }
            Input::Wheel { delta, .. } => {
                self.scroll(super::wheel_step(*delta), root, cx);
                Handled::Yes
            }
            Input::Activate { name } if name == "Panel.Up" || name == "Panel.Down" => {
                let by = if name == "Panel.Down" { 3 } else { -3 };
                self.scroll(by, root, cx);
                Handled::Yes
            }
            Input::Activate { name } if name == INTENT => {
                super::room::toggle_intent(&self.room);
                Handled::Yes
            }
            Input::Activate { name } if name == MODERATE => {
                self.moderate = !self.moderate;
                super::rebuild_keeping_focus(self, root, cx, MODERATE);
                Handled::Yes
            }
            Input::Activate { name } if name.starts_with("Kick.") => {
                if let Some(id) = name.strip_prefix("Kick.").and_then(|n| n.parse().ok())
                    && self.moderate
                {
                    let _ = self.room.borrow_mut().kick(ddi_room::ParticipantId(id));
                    super::rebuild_keeping_focus(self, root, cx, MODERATE);
                }
                Handled::Yes
            }
            Input::Activate { name } if name == HOST_OPTIONS => {
                if self.manages {
                    cx.overlay(
                        HostDialog::new(self.env.clone(), self.room.clone(), None),
                        true,
                    );
                }
                Handled::Yes
            }
            // An operator taps another person's row: Roles, on
            // them (rows they can do nothing for are not marked).
            Input::Pointer {
                target: Some(t),
                gesture: crate::Gesture::Tap,
                ..
            } if self.manages && self.person_tapped(t).is_some() => {
                let id = self.person_tapped(t).flatten();
                cx.overlay(
                    HostDialog::new(self.env.clone(), self.room.clone(), id),
                    true,
                );
                Handled::Yes
            }
            Input::Activate { .. } | Input::Outside => {
                cx.close(true);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

/// What the room does when its host leaves, in a sentence.
fn host_leaves_about(r: &crate::state::room::RoomClient) -> UiText {
    match r.if_host_leaves() {
        HostLeaves::PassOn => m::host_leaves_pass_about(),
        HostLeaves::Close => m::host_leaves_close_about(),
    }
}

/// The Players pop-up's button that opens Roles (the host's).
pub const HOST_OPTIONS: &str = "HostOptions";

/// The Players pop-up's Moderate toggle (revision 18): the host's and the
/// co-hosts', off each time it opens; while on, rows have Kick.
pub const MODERATE: &str = "Moderate";


/// The Players pop-up's button that changes the local player between
/// Play and Watch (`watch-v0`): it says what a press does.
pub const INTENT: &str = "Intent";

/// A person's row in Roles: its height with the buttons beside
/// the name, and with them under it (a narrow pop-up).
const PERSON_ROW: f32 = 48.0;
const PERSON_ROW_TALL: f32 = 80.0;

/// Roles (Host options from 2026-11-12; its room settings went to
/// Settings → This room in round ST3): the other people in an online
/// room, each with Make co-host or Remove co-host and Make host (asked
/// once more: the giver cannot undo it alone), the owner's. Never a bot
/// or a CPU: they follow a room. The room decides; the rows follow it. A
/// co-host (round B1) has Let play for those held to watching, nothing
/// of the owner's.
pub struct HostDialog {
    env: Env,
    room: SharedRoom,
    /// The people's first row shown.
    first: usize,
    /// The person to show first (their row tapped).
    at: Option<u64>,
    /// What to focus on opening: that person's first button, else Close
    /// (nothing changes by a press too many).
    focus_first: Option<String>,
    /// The room's version built.
    seen: u64,
    /// The rows that fit.
    fit: usize,
    /// Opened as the owner's (all of it), else as a co-host's: it closes
    /// when that changes (the room handed over or passed on).
    as_owner: Option<bool>,
    /// The people as last built ([`HostDialog::gather`]).
    people: Vec<Person>,
}


/// One of the other people, as Roles lists them.
struct Person {
    id: u64,
    name: String,
    sub: String,
    co_host: bool,
    /// A site administrator.
    admin: bool,
    /// Came by the watch-only link and held to watching: the first
    /// button lets them play (`RoomClient::let_play`) in the place of
    /// Make co-host, until it is pressed.
    watch_only: bool,
    /// The room may be handed to them now (there, connected).
    can_host: bool,
}

impl HostDialog {
    pub fn new(env: Env, room: SharedRoom, at: Option<u64>) -> HostDialog {
        HostDialog {
            env,
            room,
            first: 0,
            at,
            focus_first: Some(at.map_or_else(|| "Close".to_string(), |id| format!("CoHost.{id}"))),
            seen: u64::MAX,
            fit: 1,
            as_owner: None,
            people: Vec::new(),
        }
    }

    /// The other people the player may act for, as the room has them now.
    fn gather(&self) -> Vec<Person> {
        let r = self.room.borrow();
        // A co-host's: only those they may let play.
        let mut people = super::room::manageable(&r)
            .into_iter()
            .map(|mb| {
                let role: Option<String> = match (mb.role, mb.admin) {
                    (Role::CoHost, _) => Some(m::role_co_host().into()),
                    (_, true) => Some(m::role_admin().into()),
                    _ => None,
                };
                let held: Option<String> =
                    (mb.watch_only && mb.role != Role::Owner).then(|| m::host_watch_only().into());
                let away = super::room::conn_word(mb.connection);
                Person {
                    id: mb.id.0,
                    name: person_name(mb),
                    sub: [role, held, away]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · "),
                    co_host: mb.role == Role::CoHost,
                    admin: mb.admin,
                    watch_only: mb.watch_only && mb.role != Role::Owner,
                    can_host: r.may_make_host(mb.id),
                }
            })
            .collect::<Vec<_>>();
        // A large room: its co-hosts and administrators first.
        if people.len() > super::room::ROOM_OF_NINE {
            people.sort_by_key(|p| !(p.co_host || p.admin));
        }
        people
    }

    fn rebuild(&mut self, root: &mut Actor, cx: &mut Cx) {
        super::rebuild_keeping_focus(self, root, cx, "Close");
    }

    fn scroll(&mut self, by: i32, root: &mut Actor, cx: &mut Cx) {
        let len = self.people.len();
        self.first = scrolled(self.first, by, len, len.min(self.fit));
        self.rebuild(root, cx);
    }
}

impl Screen for HostDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "room-host"
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        let vp = cx.viewport().screen;
        let (screen, scale) = super::narrow_fit(&self.env, vp);
        let env = self.env.clone();
        let w = 560.0_f32.min(screen[0] - 16.0);
        let inner = w - 48.0;
        self.people = self.gather();
        let people = &self.people;
        let owner = {
            let r = self.room.borrow();
            self.seen = r.version();
            r.manages_hosts()
        };
        // Make host: the owner's alone (round ST3: the room's settings
        // went to Settings → This room; the people stay here).
        let succession = owner;
        // The buttons beside the name where there is room, else under it.
        let one_line = inner >= 500.0;
        let row_h = if one_line { PERSON_ROW } else { PERSON_ROW_TALL };
        let fixed = 64.0 + 28.0 + 72.0;
        // As many rows as the screen has room for (six at most); where
        // not everyone fits, the marks that scroll them take their room.
        let rows_in = |h: f32| ((h / row_h).floor().max(1.0) as usize).min(6);
        let room_for = screen[1] - 32.0 - fixed;
        self.fit = rows_in(room_for);
        if people.len() > self.fit {
            self.fit = rows_in(room_for - 2.0 * MARK);
        }
        let shown = people.len().min(self.fit);
        // The person whose row was tapped is in view.
        if let Some(at) = self.at
            && let Some(k) = people.iter().position(|p| p.id == at)
            && !(self.first..self.first + shown).contains(&k)
        {
            self.first = k;
        }
        self.first = scrolled(self.first, 0, people.len(), shown);
        let marks = if people.len() > shown { 2.0 * MARK } else { 0.0 };
        let h = fixed + shown.max(1) as f32 * row_h + marks;
        let (mut c, [x, y]) = shell(&env, screen, [w, h], &m::roles());
        let x0 = x + 24.0;
        let mut ry = y + 64.0;
        c.push(left(
            look::tracked(
                env.text("People.Heading", &m::host_people(), 11.0, 700, "Faint"),
                120,
            ),
            x0,
            ry + 12.0,
        ));
        ry += 28.0;
        if people.is_empty() {
            c.push(left(
                env.text("People.None", &m::host_nobody(), 14.0, 400, "Muted"),
                x0,
                ry + row_h / 2.0,
            ));
        }
        if people.len() > shown {
            c.push(super::room::more_mark(
                &env,
                "People.Up",
                &m::panel_more_above(self.first),
                [inner, 22.0],
                [x0 + inner / 2.0, ry + MARK / 2.0],
            ));
            ry += MARK;
        }
        // The two buttons' widths, as wide as their longer labels.
        let width = |t: &str| look::mono_width(t, 15.0) + 28.0;
        let co_w = width(&m::make_co_host())
            .max(width(&m::remove_co_host()))
            .max(width(&m::let_play()))
            .min((inner - 10.0) * 0.58);
        let host_w = width(&m::make_host()).min((inner - 10.0) * 0.42);
        for p in people.iter().skip(self.first).take(shown) {
            let name_w = if one_line {
                (inner - co_w - host_w - 28.0).max(60.0)
            } else {
                inner
            };
            let (name_y, sub_y) = if one_line {
                (ry + row_h / 2.0 - 9.0, ry + row_h / 2.0 + 10.0)
            } else {
                (ry + 12.0, ry + 30.0)
            };
            let alone = p.sub.is_empty() && one_line;
            let mut name = env.text(&format!("Person{}.Name", p.id), &p.name, 15.0, 600, "Text");
            look::ellipsized(&mut name, name_w);
            c.push(left(
                name,
                x0,
                if alone { ry + row_h / 2.0 } else { name_y },
            ));
            if !p.sub.is_empty() {
                let mut sub = env.text(&format!("Person{}.Sub", p.id), &p.sub, 12.0, 400, "Muted");
                look::ellipsized(&mut sub, name_w);
                c.push(left(sub, x0, sub_y));
            }
            let by = if one_line {
                ry + row_h / 2.0
            } else {
                ry + row_h - 26.0
            };
            let co_label = if p.watch_only {
                m::let_play()
            } else if p.co_host {
                m::remove_co_host()
            } else {
                m::make_co_host()
            };
            // A co-host's one button stands where the owner's two end.
            let co_x = if owner {
                x0 + inner - host_w - 10.0 - co_w / 2.0
            } else {
                x0 + inner - co_w / 2.0
            };
            c.push(button(
                &env,
                &format!("CoHost.{}", p.id),
                &co_label,
                [co_x, by],
                co_w,
                "Button",
            ));
            if succession {
                c.push(button(
                    &env,
                    &format!("MakeHost.{}", p.id),
                    &m::make_host(),
                    [x0 + inner - host_w / 2.0, by],
                    host_w,
                    if p.can_host {
                        "Button"
                    } else {
                        "Button.Disabled"
                    },
                ));
            }
            ry += row_h;
        }
        if people.len() > shown {
            let below = people.len() - self.first - shown;
            c.push(super::room::more_mark(
                &env,
                "People.Down",
                &m::panel_more_below(below),
                [inner, 22.0],
                [x0 + inner / 2.0, ry + MARK / 2.0],
            ));
        }
        c.push(super::dialog::foot_button(&env, "Close", &common::close(), [x, y, w, h]));
        self.env.state.borrow_mut().page_items =
            self.focusables().into_iter().map(|f| f.name).collect();
        publish_dialog(&env, |v| v.host_open = true);
        fitted_dialog(c, screen, h, scale)
    }

    fn focusables(&self) -> Vec<Focusable> {
        let pair = |v: &mut Vec<Focusable>, a: String, b: String| {
            v.push(Focusable {
                right: Some(b.clone()),
                ..Focusable::new(a.clone())
            });
            v.push(Focusable {
                left: Some(a),
                ..Focusable::new(b)
            });
        };
        let mut v = Vec::new();
        let succession = self.room.borrow().manages_hosts();
        let people = &self.people;
        let shown = people.len().min(self.fit);
        if people.len() > shown {
            v.push(Focusable::new("People.Up"));
        }
        for p in people.iter().skip(self.first).take(shown) {
            if succession {
                pair(
                    &mut v,
                    format!("CoHost.{}", p.id),
                    format!("MakeHost.{}", p.id),
                );
            } else {
                v.push(Focusable::new(format!("CoHost.{}", p.id)));
            }
        }
        if people.len() > shown {
            v.push(Focusable::new("People.Down"));
        }
        v.push(Focusable::new("Close"));
        v
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        // No longer an operator's (the role gone, the link gone, nothing
        // left for a co-host to do), or no longer the owner's it was
        // opened as.
        let (may, owner) = {
            let r = self.room.borrow();
            (r.may_host_options(), r.manages_hosts())
        };
        if !may || *self.as_owner.get_or_insert(owner) != owner {
            cx.close(true);
            return;
        }
        if let Some(name) = self.focus_first.take() {
            self.at = None;
            if self.focusables().iter().any(|f| f.name == name) {
                cx.focus(name);
            }
            self.rebuild(root, cx);
            return;
        }
        if self.room.borrow().version() != self.seen {
            self.rebuild(root, cx);
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            Input::Wheel { delta, .. } => {
                self.scroll(super::wheel_step(*delta), root, cx);
                Handled::Yes
            }
            Input::Activate { name } => {
                match name.as_str() {
                    "People.Up" => self.scroll(-1, root, cx),
                    "People.Down" => self.scroll(1, root, cx),
                    "Close" => cx.close(true),
                    other => {
                        // The person pressed for, as the room has them now.
                        let people = self.gather();
                        let person = |prefix: &str| {
                            let id = other.strip_prefix(prefix)?.parse::<u64>().ok()?;
                            people.iter().find(|p| p.id == id)
                        };
                        if let Some(p) = person("CoHost.")
                            && p.watch_only
                        {
                            let _ = self.room.borrow_mut().let_play(ParticipantId(p.id));
                            self.rebuild(root, cx);
                        } else if let Some(p) = person("CoHost.")
                            && self.room.borrow().manages_hosts()
                        {
                            let _ = self
                                .room
                                .borrow_mut()
                                .set_co_host(ParticipantId(p.id), !p.co_host);
                            self.rebuild(root, cx);
                        } else if let Some(p) = person("MakeHost.")
                            && p.can_host
                        {
                            // Asked once more: the giver cannot take it
                            // back alone.
                            let room = self.room.clone();
                            let id = ParticipantId(p.id);
                            cx.overlay(
                                super::dialog::ConfirmDialog::new(
                                    self.env.clone(),
                                    &m::make_host_title(p.name.as_str()),
                                    &m::make_host_body(p.name.as_str()),
                                    &m::make_host(),
                                    Rc::new(move |_| {
                                        let _ = room.borrow_mut().make_host(id);
                                    }),
                                ),
                                true,
                            );
                        }
                    }
                }
                Handled::Yes
            }
            Input::Outside => {
                cx.close(true);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl Drop for HostDialog {
    fn drop(&mut self) {
        publish_dialog(&self.env, |v| v.host_open = false);
    }
}

impl Drop for PlayersDialog {
    fn drop(&mut self) {
        publish_dialog(&self.env, |v| v.players_open = false);
    }
}

/// A stage's standings after its results, or the match's results (M7b:
/// results, then standings and points, then song select): the player's
/// result, everyone's place, each stage's points and the total; Continue.
pub struct StandingsDialog {
    env: Env,
    room: SharedRoom,
    /// The stage's number, or `None`: the match's results.
    stage: Option<u16>,
    first: usize,
}

const STANDING_ROWS: usize = 9;

impl StandingsDialog {
    pub fn new(env: Env, room: SharedRoom, stage: Option<u16>) -> StandingsDialog {
        StandingsDialog {
            env,
            room,
            stage,
            first: 0,
        }
    }
}

impl Screen for StandingsDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        "room-standings"
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        let vp = cx.viewport().screen;
        let (screen, scale) = super::narrow_fit(&self.env, vp);
        let env = self.env.clone();
        let r = self.room.borrow();
        let s = r.state();
        let standings = s.standings().unwrap_or_default();
        let shown = standings.len().min(STANDING_ROWS);
        self.first = scrolled(self.first, 0, standings.len(), shown);
        let w = 600.0_f32.min(screen[0] - 16.0);
        let inner = w - 48.0;
        let row = 30.0;
        let mark = match self.stage {
            Some(_) => r.last_mark().map(|mk| mark_text(&mk)),
            None => None,
        };
        let completed = s.phase == Phase::MatchResults;
        // The stage the lines are after: this one, or a later one the
        // room confirmed while the pop-up stayed open (its lines are the
        // match's standings as they are, so its title and moves follow
        // them); for the match's results the last confirmed.
        let last = s.current.as_ref().and_then(|m| {
            m.stages
                .iter()
                .rposition(|st| st.play.as_ref().is_some_and(|p| p.result.is_some()))
        });
        let index = match self.stage {
            Some(n) => usize::from(n).checked_sub(1).map(|i| last.map_or(i, |l| l.max(i))),
            None => last,
        };
        // Each line's move with that stage (round SR): its place in the
        // match before it and now, as its standings' icons say it.
        let before = s
            .current
            .as_ref()
            .zip(index)
            .map(|(m, index)| crate::state::room::places_before(m, index));
        let title: String = match self.stage {
            Some(n) => m::standings_title(index.map_or(n, |i| u16::try_from(i + 1).unwrap_or(n))).into(),
            None if completed => m::results_title().into(),
            None => m::results_stopped().into(),
        };
        let name = |id| super::room::participant_label(&r, s.member(id)).0;
        let mut lines: Vec<(String, &str)> = Vec::new();
        if let Some(mark) = &mark {
            lines.push((mark.clone(), "Secondary"));
        }
        if self.stage.is_none() && completed {
            let winners: Vec<String> = standings
                .iter()
                .filter(|st| st.rank == 1)
                .map(|st| name(st.participant))
                .collect();
            lines.push((
                m::results_winners(winners.len(), UiText::data(winners.join(", "))).into(),
                "Gold",
            ));
        }
        // The stages from which the rules changed during the match: a
        // line each, their columns marked.
        let changed_cols: Vec<bool> = s.current.as_ref().map_or_else(Vec::new, |m| {
            m.stages.iter().map(|st| m.stage_rules_changed(st.id)).collect()
        });
        if let Some(m) = s.current.as_ref() {
            for c in &m.changes {
                let Some(i) = m.stage_index(c.from) else {
                    continue;
                };
                let rules = m.rules_for(c.from);
                lines.push((
                    m::results_rules_changed(
                        i + 1,
                        super::room::match_rules_words(&r, &rules),
                    )
                    .into(),
                    "Gold",
                ));
            }
        }
        let wrapped: Vec<(String, &str)> = lines
            .iter()
            .flat_map(|(t, c)| {
                super::dialog::wrap_lines(t, inner, 14.0)
                    .into_iter()
                    .map(move |l| (l, *c))
            })
            .collect();
        let more = standings.len() > shown;
        let h = 64.0
            + wrapped.len() as f32 * 20.0
            + 30.0
            + shown as f32 * row
            + if more { 24.0 } else { 0.0 }
            + 72.0;
        let (mut c, [x, y]) = shell(&env, screen, [w, h], &title);
        let x0 = x + 24.0;
        let mut ry = y + 64.0;
        for (k, (line, color)) in wrapped.iter().enumerate() {
            let mut t = env.text(&format!("Line{k}"), line, 14.0, 600, color);
            look::ellipsized(&mut t, inner);
            c.push(left(t, x0, ry + 10.0));
            ry += 20.0;
        }
        // The table: place, name, each stage (where they fit), the total.
        let stages = standings.first().map_or(0, |st| st.stages.len());
        let cell = 40.0;
        let total_w = 64.0;
        // The place, its move's icon and the places moved, then the name.
        let lead = 52.0;
        let show_stages = inner - lead - 120.0 - total_w >= cell * stages as f32;
        let hy = ry + 15.0;
        c.push(right(
            env.text("Total", &m::results_total(), 11.0, 700, "Muted"),
            x0 + inner,
            hy,
        ));
        if show_stages {
            for i in 0..stages {
                let at = x0 + inner - total_w - cell * (stages - 1 - i) as f32;
                let marked = changed_cols.get(i).copied().unwrap_or(false);
                c.push(right(
                    env.text(
                        &format!("S{i}"),
                        &m::results_stage(i + 1),
                        11.0,
                        700,
                        if marked { "Gold" } else { "Muted" },
                    ),
                    at,
                    hy,
                ));
                if marked {
                    c.push(right(
                        env.text(&format!("S{i}.Changed"), "●", 8.0, 400, "Gold"),
                        at - look::mono_width(&m::results_stage(i + 1), 11.0) - 3.0,
                        hy,
                    ));
                }
            }
        }
        ry += 30.0;
        // The local player's line stays in view however far it is
        // scrolled (a large room's).
        let me_at = standings.iter().position(|st| st.participant == r.me());
        let window = super::room::window_keeping(standings.len(), self.first, shown, me_at);
        for (k, st) in window.into_iter().map(|k| (k, &standings[k])) {
            let cy = ry + row / 2.0;
            let me = st.participant == r.me();
            let color = if me { "Text" } else { "Secondary" };
            c.push(left(
                env.numbers(&format!("Rank{k}"), &st.rank.to_string(), 14.0, "Muted"),
                x0,
                cy,
            ));
            let moved = before.as_ref().and_then(|b| {
                crate::screens::results_reorder::Move::of(b.get(&st.participant).copied(), Some(st.rank))
            });
            if let Some(mv) = moved {
                c.extend(super::results::stage_move_icon(&env, &format!("Move{k}"), mv, [x0, cy]));
            }
            let room = inner
                - lead
                - total_w
                - if show_stages {
                    cell * stages as f32
                } else {
                    0.0
                };
            let (parts, _) = super::room::name_and_badge(
                &env,
                &format!("Name{k}"),
                &name(st.participant),
                me && r.own_name().is_some(),
                (14.0, 600, color),
                [x0 + lead, cy],
                room.max(40.0),
            );
            c.extend(parts);
            c.push(right(
                env.numbers(
                    &format!("Total{k}"),
                    &super::room::points_text(st.total),
                    14.0,
                    color,
                ),
                x0 + inner,
                cy,
            ));
            if show_stages {
                for (i, cell_of) in st.stages.iter().enumerate() {
                    let text: String = match cell_of {
                        StageStanding::Placed(p) => super::room::points_text(p.points).into(),
                        _ => m::results_none().into(),
                    };
                    let at = x0 + inner - total_w - cell * (stages - 1 - i) as f32;
                    c.push(right(
                        env.numbers(&format!("Cell{k}.{i}"), &text, 13.0, "Muted"),
                        at,
                        cy,
                    ));
                }
            }
            ry += row;
        }
        if more {
            let words = m::panel_more_below(standings.len().saturating_sub(self.first + shown));
            c.push(left(
                env.text("More", &words, 12.0, 400, "Faint"),
                x0,
                ry + 12.0,
            ));
        }
        drop(r);
        c.push(super::dialog::foot_button(&env, "Continue", &m::standings_continue(), [x, y, w, h]));
        self.env.state.borrow_mut().page_items = vec!["Continue".into()];
        publish_dialog(&env, |v| v.standings_open = true);
        fitted_dialog(c, screen, h, scale)
    }

    fn focusables(&self) -> Vec<Focusable> {
        vec![Focusable::new("Continue")]
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        let len = self
            .room
            .borrow()
            .state()
            .standings()
            .map_or(0, |s| s.len());
        let fit = len.min(STANDING_ROWS);
        let by = match input {
            Input::Menu {
                action: MenuAction::Down | MenuAction::Up,
                ..
            } => super::scroll_step(input).unwrap_or(0),
            Input::Wheel { delta, .. } => super::wheel_step(*delta),
            // Back (Escape, a pad's, the browser's) is Continue too: the
            // results were seen, and are not popped up again.
            Input::Activate { .. }
            | Input::Outside
            | Input::Menu {
                action: MenuAction::Back,
                ..
            } => {
                self.room.borrow_mut().results_shown();
                cx.close(false);
                return Handled::Yes;
            }
            _ => return Handled::No,
        };
        self.first = scrolled(self.first, by, len, fit);
        *root = self.build(cx);
        super::restore_focus(root, Some("Continue"));
        Handled::Yes
    }
}

impl Drop for StandingsDialog {
    fn drop(&mut self) {
        publish_dialog(&self.env, |v| v.standings_open = false);
    }
}
