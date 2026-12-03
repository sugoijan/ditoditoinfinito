//! The text's fonts, read once a run on a thread of their own started
//! before the window (round DS-A): the system's fonts and the bundled
//! faces ([`crate::gpu::faces`]) into one rasterizer for the menus, its
//! attribute sets matched for the theme's faces at the weights the
//! screens use (cosmic-text matches each set against every system face
//! the first time it lays one out, which took near 100 ms on the start
//! menu's first frame), then a sibling of it for scenes' lyrics, the
//! database copied rather than read again.
//!
//! The window's painter takes the menus' one when it comes
//! ([`Gpu::new`](crate::gpu::Gpu::new) without one draws no text until
//! then: the loader's first frame needs none); a run that started no
//! thread (the offscreen tests, the tools) reads its fonts where it
//! needs them, as before.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use ddi_render::RunRasterizer;
use ddi_render::cosmic::CosmicRasterizer;

/// What the thread hands over, each once.
struct Coming {
    menus: Option<Receiver<CosmicRasterizer>>,
    lyrics: Option<Receiver<CosmicRasterizer>>,
}

static COMING: Mutex<Option<Coming>> = Mutex::new(None);

/// Starts the thread, the fonts matched for `language` (the UI's, as
/// chosen before the window: its Han forms and its faces in the theme's
/// stack). Once a run.
pub fn start(language: &'static ddi_l10n::Language) {
    let mut coming = COMING.lock().unwrap_or_else(|e| e.into_inner());
    if coming.is_some() {
        return;
    }
    let (menus_tx, menus_rx) = channel();
    let (lyrics_tx, lyrics_rx) = channel();
    let started = std::thread::Builder::new()
        .name("ddi-fonts".into())
        .spawn(move || {
            use crate::start_log::span;
            let mut raster = span("fonts read (the system's and the bundled)", || {
                CosmicRasterizer::with_families(&crate::gpu::faces(), true)
            });
            span("fonts matched for the menus' text", || {
                warm(&mut raster, language)
            });
            let lyrics = raster.sibling();
            // TESTS ONLY: the fonts held back (`crate::boot::hold`).
            crate::boot::hold::wait(crate::boot::hold::Step::Fonts);
            let _ = menus_tx.send(raster);
            let lyrics = span("fonts matched for scenes' lyrics", || {
                let mut raster = lyrics;
                warm_lyrics(&mut raster);
                raster
            });
            let _ = lyrics_tx.send(lyrics);
        });
    if started.is_ok() {
        *coming = Some(Coming {
            menus: Some(menus_rx),
            lyrics: Some(lyrics_rx),
        });
    }
}

/// TESTS ONLY: the thread started again for another shell in the same
/// process (each window run starts it once).
pub fn start_for_tests(language: &'static ddi_l10n::Language) {
    *COMING.lock().unwrap_or_else(|e| e.into_inner()) = None;
    start(language);
}

/// The menus' fonts as they stand: in, coming, or never asked for.
pub enum Menus {
    In(Box<CosmicRasterizer>),
    Coming(Receiver<CosmicRasterizer>),
    /// No thread reads them (a run with no window): read them now.
    NotStarted,
}

/// The menus' fonts, taken once: read now where no thread was started.
pub fn menus() -> Menus {
    let rx = COMING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
        .and_then(|c| c.menus.take());
    match rx {
        None => Menus::NotStarted,
        Some(rx) => match rx.try_recv() {
            Ok(r) => Menus::In(Box::new(r)),
            Err(_) => Menus::Coming(rx),
        },
    }
}

/// What a look at the thread's answer finds.
pub enum Taken {
    Fonts(Box<CosmicRasterizer>),
    NotYet,
    /// The thread is gone without them.
    Never,
}

/// The fonts in from `rx`, if they are.
pub fn try_take(rx: &Receiver<CosmicRasterizer>) -> Taken {
    match rx.try_recv() {
        Ok(r) => Taken::Fonts(Box::new(r)),
        Err(TryRecvError::Empty) => Taken::NotYet,
        Err(TryRecvError::Disconnected) => Taken::Never,
    }
}

/// The lyrics' fonts, taken once (`None`: no thread was started).
pub fn lyrics() -> Option<Receiver<CosmicRasterizer>> {
    COMING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
        .and_then(|c| c.lyrics.take())
}

/// The weights the start menu sets the theme's text face at: its first
/// choice's (700) and the others' (600). Every other style is matched
/// where it is first laid out, as before: matching more here held the
/// fonts back from the window by half a second on a busy machine (each
/// style's glyphs drawn too).
const WEIGHTS: [u16; 2] = [700, 600];

/// `raster` matched for the theme's text face in `language` at each of
/// [`WEIGHTS`], laid out once with the start menu's words, so that the
/// frame that brings them in only draws them.
fn warm(raster: &mut CosmicRasterizer, language: &'static ddi_l10n::Language) {
    use ddi_actor::text::TextStyle;
    use ddi_l10n::msg::start;
    use ddi_ui::look::Look;
    raster.set_language(language.tag);
    let (stack, numbers, words) = ddi_l10n::in_language(language, || {
        let look = ddi_theme::Infinito::new();
        let stack = look.font_for("Text");
        let numbers = look
            .font_for("Numbers")
            .zip(look.metric("Numbers.Weight"));
        let words = [
            start::singleplayer(),
            start::multiplayer_open(),
            start::options(),
            start::credits(),
            start::quit(),
        ]
        .map(|t| t.as_str().to_string())
        .join(" ");
        (stack, numbers, words)
    });
    if let Some((stack, weight)) = numbers {
        let mut style = TextStyle::new(stack, 20.0);
        style.weight = weight as u16;
        raster.measure("0123456789.,%:+-x", &style, 1.0);
    }
    if let Some(stack) = stack {
        for weight in WEIGHTS {
            let mut style = TextStyle::new(stack.clone(), 20.0);
            style.weight = weight;
            raster.measure(&words, &style, 1.0);
        }
        // Song select's and Settings' text too, so that their first frames
        // only draw (round DS-A's follow-up: song select's first frame
        // 168 to 185 ms, then 66 to 71; Settings' 64 to 81, then under
        // 40; 110 to 750 ms more on this thread, under the bar).
        let ascii: String = (' '..='~').collect();
        for italic in [false, true] {
            for weight in [400, 500, 600, 700, 800] {
                let mut style = TextStyle::new(stack.clone(), 20.0);
                style.weight = weight;
                style.italic = italic;
                raster.measure(&ascii, &style, 1.0);
            }
        }
    }
}

/// `raster` matched for the lyrics' face, in both scripts, as its first
/// measure would on the frame.
fn warm_lyrics(raster: &mut CosmicRasterizer) {
    let style = ddi_actor::text::TextStyle::new(ddi_render::lyrics::FONT, 40.0);
    for words in ["Under the neon rain", "ネオンの雨の下で"] {
        raster.measure(words, &style, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The thread's rasterizers measure as fonts read where they are
    /// needed, in English and in Japanese, the language's faces in the
    /// theme's stack (`ddi_l10n::font_stack`) included.
    #[test]
    fn the_thread_s_fonts_measure_as_fonts_read_in_place() {
        for tag in ["en", "ja"] {
            let language = ddi_l10n::offered(false)
                .into_iter()
                .find(|l| l.tag == tag)
                .unwrap();
            let mut warmed = CosmicRasterizer::with_families(&crate::gpu::faces(), false);
            warm(&mut warmed, language);
            let mut plain = CosmicRasterizer::with_families(&crate::gpu::faces(), false);
            plain.set_language(tag);
            let stack = ddi_l10n::in_language(language, || {
                ddi_l10n::font_stack("Iosevka Term, system-ui, sans-serif")
            });
            let style = ddi_actor::text::TextStyle::new(stack, 24.0);
            for words in ["Freeplay", "フリープレイ", "設定"] {
                assert_eq!(
                    warmed.measure(words, &style, 1.0).advance,
                    plain.measure(words, &style, 1.0).advance,
                    "{tag}: {words}"
                );
            }
            let mut sibling = warmed.sibling();
            assert_eq!(
                sibling.measure("フリープレイ", &style, 1.0).advance,
                plain.measure("フリープレイ", &style, 1.0).advance
            );
        }
    }
}
