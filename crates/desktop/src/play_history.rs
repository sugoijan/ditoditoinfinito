//! The play history (`ddi_ui::screens::history`,
//! `docs/plans/play-history.md`, "The history screen") on desktop: every
//! kept play over the library and the bundled songs, its results and
//! replays through the play's host (`crate::play::replays`), a play
//! removed as song select's plays list removes one, "Go to the song"
//! through song select's place, and a found song's Play through Find
//! songs (`crate::sources::find`).
//!
//! Opened from song select it takes song select's place on the stack
//! (`Cx::replace`), and its Back and Go to the song bring song select
//! back, built from the place; `--screen history` opens it so too.

use std::rc::Rc;

use ddi_ui::Cx;
use ddi_ui::screens::Env;
use ddi_ui::screens::history::{HistoryCall, HistoryScreen, HistorySource, SongsRead};
use ddi_ui::state::history::PlayOrigin;
use ddi_ui::state::history::list::Found;
use ddi_ui::state::select_view;
use ddi_ui::state::settings::Settings;

use crate::preview::SharedPlayer;
use crate::songs::Songs;
use crate::sources::this_computer;

/// The play history over `songs`' plays; `over_select`: opened in song
/// select's place. None where no history is kept (a run without a data
/// folder).
pub fn screen(
    env: &Env,
    songs: &Rc<Songs>,
    sound: Option<SharedPlayer>,
    over_select: bool,
) -> Option<HistoryScreen> {
    let plays = songs.plays.clone()?;
    Some(screen_over(env, songs, plays, sound, over_select))
}

/// [`screen`] over `plays` (the history kept, or other plays: the
/// offscreen pictures' made-up ones), named from `songs`' library.
pub fn screen_over(
    env: &Env,
    songs: &Rc<Songs>,
    plays: Rc<ddi_ui::state::history::Plays>,
    sound: Option<SharedPlayer>,
    over_select: bool,
) -> HistoryScreen {
    let shell = {
        let (env, songs, plays) = (env.clone(), songs.clone(), plays.clone());
        Rc::new(move |call: HistoryCall, cx: &mut Cx| {
            act(&env, &songs, &plays, sound.as_ref(), over_select, call, cx);
            true
        })
    };
    let mut source = HistorySource::new(
        plays,
        Rc::new({
            let songs = songs.clone();
            move || {
                let settings = Settings::cached();
                songs.listed(|l| select_view::history_songs(l, &settings))
            }
        }),
        shell,
    );
    source.library = Rc::new({
        let songs = songs.clone();
        move || songs.listing.get()
    });
    // Until the library lists its songs no play is named (round R4).
    source.songs_read = Rc::new({
        let songs = songs.clone();
        move || {
            if songs.has_list() {
                SongsRead::In
            } else {
                SongsRead::Reading
            }
        }
    });
    source.tz = Rc::new(crate::play::replays::tz_minutes);
    source.now = Rc::new(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(f64::NAN, |d| d.as_secs_f64() * 1000.0)
    });
    source.found = Rc::new({
        let songs = songs.clone();
        move |origin: &PlayOrigin| Some(found(&songs, &origin.source))
    });
    source.source_name = Rc::new({
        let songs = songs.clone();
        move |id: &str| source_name(&songs, id)
    });
    HistoryScreen::new(env.clone(), source)
}

/// What the screen asked for.
fn act(
    env: &Env,
    songs: &Rc<Songs>,
    plays: &Rc<ddi_ui::state::history::Plays>,
    sound: Option<&SharedPlayer>,
    over_select: bool,
    call: HistoryCall,
    cx: &mut Cx,
) {
    match call {
        // Through the play's host, as song select's plays list does;
        // back here once it ends.
        HistoryCall::Results(id) => {
            *songs.play.borrow_mut() = Some(crate::play::replays::request(plays, &id, true));
        }
        HistoryCall::Watch(id) => {
            *songs.play.borrow_mut() = Some(crate::play::replays::request(plays, &id, false));
        }
        HistoryCall::GoToSong {
            song,
            chart,
            pack,
            style,
        } => {
            songs.go_to(&song, chart, pack.as_deref(), &style);
            cx.replace(crate::songs::screen(env, songs, sound.cloned()));
        }
        HistoryCall::Play { origin, .. } => {
            if let Some(screen) =
                crate::sources::find::play_again_screen(env, songs, sound.cloned(), origin)
            {
                cx.push(screen);
            }
        }
        HistoryCall::Remove(id) => {
            plays.remove_play(&id, |r| {
                if let Err(e) = r {
                    ddi_log::warn!(target: "ddi::history", error = %ddi_session::said::other(&e), "a play was not removed");
                }
            });
        }
        HistoryCall::Leave if over_select => {
            cx.replace(crate::songs::screen(env, songs, sound.cloned()));
        }
        HistoryCall::Leave => cx.close(true),
    }
}

/// Whether a found song's source can be asked for it now: on (offered),
/// installed and off, or not installed any more.
fn found(songs: &Songs, source: &str) -> Found {
    let sources = songs.sources.borrow();
    let Some(sources) = sources.as_ref() else {
        return if source == this_computer::ID {
            Found::SourceOff
        } else {
            Found::NotInstalled
        };
    };
    if sources.offered().iter().any(|(id, _)| id == source) {
        Found::Ready
    } else if source == this_computer::ID || sources.host.plugins().any(|p| p.id() == source) {
        Found::SourceOff
    } else {
        Found::NotInstalled
    }
}

/// A source's name as Find songs says it: This computer's message, a
/// plugin's own name, or its id where it is not installed.
fn source_name(songs: &Songs, id: &str) -> String {
    if id == this_computer::ID {
        return ddi_l10n::msg::sources::this_computer().into();
    }
    let sources = songs.sources.borrow();
    let language = ddi_l10n::current().tag;
    sources
        .as_ref()
        .and_then(|s| s.host.plugins().find(|p| p.id() == id).cloned())
        .map_or_else(
            || id.to_string(),
            |p| p.manifest.name.get(language).to_string(),
        )
}
