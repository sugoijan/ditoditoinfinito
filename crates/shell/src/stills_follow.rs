//! Drawing Settings' pictures ahead as both shells follow it (round PL,
//! round PA2, `docs/plans/ui-levels.md` section 45; round S6A: one owner
//! of what each shell kept a copy of): whether it is open this frame,
//! what its list is made from and the list itself. A shell says what only
//! it knows ([`Said`]: its gates, whether memory is tight, the system's
//! reduced motion, the skins it could list) and how to make the options'
//! model; it keeps its own device's reset.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_ui::screens::Env;
use ddi_ui::screens::options::ahead;
use ddi_ui::screens::options_model::{OptionsModel, SystemMotion};
use ddi_ui::state::settings::Settings;

use super::{SkinLoad, Stills, ahead_inputs};

/// What a shell says of drawing ahead this frame.
pub struct Said<'a> {
    /// Its gates: the loader gone, no room's stage due, the window or the
    /// page seen (on the web's play route, only its own screens).
    pub gates: bool,
    /// Gameplay shows on its side (desktop's play host's prompt or play,
    /// the web's play route's).
    pub play: bool,
    /// Memory is tight here: drawn ahead only while Settings shows, the
    /// home's and the section last visited's alone.
    pub small: bool,
    /// What the system says of reduced motion (Reduced motion's tiles
    /// draw it), asked only as the list is looked at.
    pub system: &'a dyn Fn() -> SystemMotion,
    /// Every skin it could list `(key, name)`, as read already (`None`:
    /// not read yet), asked only as the list is looked at; the list
    /// draws with [`ahead::skins`] of them.
    pub skins: &'a dyn Fn() -> Option<Vec<(String, String)>>,
}

/// Drawing ahead as a shell follows it: open last frame, the screens'
/// answer then, the switch (read as the screens' answer changes), what
/// the list was made from, the screen it was last looked at for and the
/// list being made.
#[derive(Default)]
pub struct AheadFollow {
    open: bool,
    screens: bool,
    off: Option<bool>,
    key: Option<u64>,
    /// The screen's size and scale the list was last looked at for
    /// while open (code review 4: a resize or a change of scale makes
    /// it again, no input coming with it).
    viewport: Option<[f32; 4]>,
    /// The shell's gates last frame, memory's rule applied.
    gates: bool,
    /// The list being made, a part a frame open (round S6A: the whole in
    /// one frame took 40 to 70 ms optimized), until it is all there.
    planner: Option<ahead::Planner>,
    /// The images the home's drawings take from files, given the shell
    /// once as a list begins ([`AheadFollow::take_images`]).
    images: Vec<(String, f32)>,
}

impl AheadFollow {
    /// Drawing ahead this frame: open where the shell's gates hold (where
    /// memory is tight, only while Settings shows), no gameplay shows
    /// (the shell's, or a screen's, [`ddi_ui::Ahead::Play`]: the skin
    /// drawing ahead readied let go, [`Stills::set_play`]) and the screens
    /// let it ([`ddi_ui::Ui::ahead`]: revealed, at rest, waiting on the
    /// player, a second after any input or a screen's coming or going),
    /// the experimental switch on. Its list made from the options' model
    /// (`model`, over the settings and the skins the list may draw with)
    /// as it opens where what it is made from changed ([`Self::key_for`]),
    /// where there is an `env`: its first part that frame, each next part
    /// a frame of its own while open (the stills told until it is all
    /// there, [`Stills::extend_ahead`]). The UI told whether to wake an idle shell
    /// when its second has passed.
    pub fn follow<L: SkinLoad>(
        &mut self,
        stills: &mut Stills<L>,
        ui: &mut ddi_ui::Ui,
        env: Option<&Env>,
        said: Said<'_>,
        model: impl FnOnce(Settings, Option<&[(String, String)]>) -> Rc<RefCell<OptionsModel>>,
    ) {
        let gates = said.gates && (!said.small || ui.settings_shown());
        let now = ui.ahead();
        let play = said.play || now == ddi_ui::Ahead::Play;
        let screens = now == ddi_ui::Ahead::Open;
        if self.off.is_none() || screens != self.screens {
            self.off = Some(Settings::cached().stills_ahead_off);
            self.screens = screens;
        }
        let off = self.off.unwrap_or(false);
        let open = gates && !play && screens && !off;
        stills.set_small(said.small);
        stills.set_play(play);
        let vp = ui.viewport();
        let viewport = Some([vp.screen.width, vp.screen.height, vp.scale, vp.ratio]);
        let mut begun = false;
        if open && (!self.open || self.viewport != viewport) {
            self.viewport = viewport;
            let settings = Settings::cached();
            let skins = (said.skins)().map(|all| ahead::skins(&all, &settings));
            let key = Self::key_for(&settings, ui.viewport(), skins.as_deref(), &(said.system)());
            if let Some(env) = env
                && self.key != Some(key)
            {
                let model = model(settings, skins.as_deref());
                let mut planner = ahead::Planner::new(env, &model, ui.viewport(), said.small);
                self.images = planner.images().to_vec();
                let first = planner.step().unwrap_or_default();
                stills.begin_ahead(&list_of(first), planner.done());
                self.planner = (!planner.done()).then_some(planner);
                self.key = Some(key);
                begun = true;
            }
        }
        // The list's next part, a part a frame open (not the frame that
        // began it).
        if open
            && !begun
            && let Some(planner) = &mut self.planner
        {
            let part = planner.step().unwrap_or_default();
            stills.extend_ahead(&list_of(part), planner.done());
            if planner.done() {
                self.planner = None;
            }
        }
        if off && self.key.take().is_some() {
            self.planner = None;
            stills.set_ahead(&[]);
        }
        stills.set_ahead_open(open);
        self.open = open;
        self.gates = gates;
        ui.set_ahead_wanted(gates && !play && !off);
    }

    /// What the list is made from, in one number: [`ahead::key`] (the
    /// settings, the language, the section last visited, the screen, the
    /// skins the list draws with) and [`ahead_inputs`] (the skins
    /// replaced, the emotes, the system's reduced motion).
    pub(super) fn key_for(
        settings: &Settings,
        viewport: &ddi_actor::screen::Viewport,
        skins: Option<&[(String, String)]>,
        system: &SystemMotion,
    ) -> u64 {
        ahead::key(settings, viewport, skins) ^ ahead_inputs(system)
    }

    /// The images files give Settings' home's drawings, at the virtual
    /// sides it draws them (`ahead::Planner::images`), once as a list
    /// begins (round VF): the shell loads them into its painter with the
    /// home's stills, so Settings' first frame has them.
    pub fn take_images(&mut self) -> Vec<(String, f32)> {
        std::mem::take(&mut self.images)
    }

    /// Whether a list is being made, a part a frame.
    pub fn planning(&self) -> bool {
        self.planner.is_some()
    }

    /// Whether drawing ahead was open last frame.
    pub fn open(&self) -> bool {
        self.open
    }

    /// The shell's gates last frame, memory's rule applied; whether the
    /// screens let it; whether the switch is off (the web's debug state).
    pub fn said(&self) -> [bool; 3] {
        [self.gates, self.screens, self.off.unwrap_or(false)]
    }
}

/// The stills of a part of the list, in order.
fn list_of(part: Vec<ahead::Planned>) -> Vec<ddi_ui::screens::chooser::Still> {
    part.into_iter().map(|p| p.still).collect()
}
