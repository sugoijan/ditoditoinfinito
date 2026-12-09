# The start prompt, loading in the background (2026-10-24)

The maintainer's request (2026-10-24): a heavier default noteskin takes a
while to load, and Start on a song's prompt waits for it. So:

1. The prompt readies everything a play needs in the background and never
   blocks Start; a loading screen shows only when Start comes before that
   work is done.
2. The loading screen is discreet: "Loading" with animated dots over the
   play's background, whose transition into the play already runs there,
   so it idles on a ready background and only the dots move.
3. A song chosen in song select starts by itself after a countdown (3 s by
   default, set in Options only): Enter skips it, anything else cancels it.
4. The prompt offers a few play options for this play (and its retry)
   only, with a discreet way to keep them as the defaults.

Both shells, one screen: the UI core's prompt (`ddi_ui::screens::prompt`)
holds the countdown, the loading screen and the options' rows; each shell
says what still loads and starts the play once nothing does.

## What "ready" means

Ready is the play's own condition, now checked after Start instead of
before it. Nothing the play waits for changed:

- **Desktop** (`crates/desktop/src/play/host.rs`): the song read and its
  view made, the noteskin read and built (its Lua, SVG and models on its
  thread), the song's pictures (or 5 s, `PICTURES_WAIT`), the scripted
  backgrounds readied (their Lua in slices), the play's sound running (or
  3 s, `SOUND_WAIT`, after which a play that cannot run stops as
  interrupted). A work's layers and movies come as they come, as before.
- **Web** (`crates/web/src/components/game_canvas.rs`): the song read, the
  GPU, the noteskin readied, the music decoded (before Start on song
  select's context, else after it), and now the song's pictures and its
  scripts too, for at most 5 s after the song was read
  (`PICTURES_WAIT_MS`), so the loading screen's picture is the play's.
  Movies open as their changes come, as before (the opening still stands
  for the first).

A load that fails is what it was: the song's error replaces the loading
screen with the prompt's error; a skin that fails draws the built-in
arrows; pictures and scripts that never come are given up after their
wait. The loading screen therefore always ends, in the play or an error.

From song select, the diagram's skin is readied on the app's preview
ahead and uploaded to the device as soon as its load ends
(`FieldPreviewHost::show_skin` from the load's completion, not from
the preview's next draw: that draw was the prompt's first frame, which
went without the diagram while 400 textures uploaded, a second in
Firefox). The prompt opens before the song is read, and its first
frame used to lack the song's lines, the diagram and the options'
skin row, each coming a frame or two later and pushing the modifiers
and Start down; so song select leaves the chart it shows (its entry
and layout, `songs::note_shown_chart`) and the skins one can pick are
read under the boot shell (`noteskins::choices_cached`), and the web
lays the prompt out from those until `SongLoaded` takes over
(`prompt_info`, the bindings, `PlayOptions::set_layout`): the card has
its size and its contents from the first frame. The diagram's picture
fades in over 0.15 s once its texture is there (`receptors_fade_at`,
set each frame since the card is built again as the state changes;
none under reduced motion). Opened as the page's first screen (a direct `#/play?…`), the prompt
comes up under the web's loader, which waits for it as for a page's
screen (its textures and its diagram's skin, `boot::expect_host`,
`docs/plans/start-menu.md`), the card's entrance held unseen until the
loader fades (`Ui::hold_entrances`, as any screen's) and played then.
The card's fade is the screen's entrance (`screens::transitions`, its
`Off` empty: it goes at once), taking keys as it plays, as every screen
does since 2026-10-30 (`ui-core-mechanics.md`). The play's own skin
load begins once that entrance is over (`boot::entrance_over`, at once
from song select) and after the preview's load of the same skin for the
diagram (one load of a skin at a time), whose drawings and component
parts it takes rather than drawing them again (`noteskin_cache`,
`docs/plans/shell-sharing.md`; it used to poll the preview every 100 ms
and then sleep 800 ms).

## The loading screen

`PromptStep::Loading` now means only this screen (it no longer stands
for "Start not offered"). The card fades out (`Motion.Screen`), the
picture finishes the entrance the play would have run at its first frame
(the framed copy to its place and the 300 ms unblur, `PLAY_SECONDS`, a
sharp layer added under the blurred ones as the play's renderer draws
them), a song without a picture keeps its one ground (the song list's
base fading out, as the play draws none), and "Loading" with three dots
shows in the lower right corner (`Prompt.Loading`, theme's `Muted`, 15 px)
once the unblur is done, so a short wait looks like the transition alone.
The dots step every 0.4 s. Under reduced motion everything settles at once
and the dots step once a second: still live, no motion beyond a glyph
appearing.

The play continues from where the screen left the backdrop
(`ddi_actor::background::Entrance::resume`): position and clarity both at
1 after a wait, so its first frame draws the same picture and nothing
moves. Escape (or a pad's Back) still leaves.

## The countdown

`Settings::start_countdown` (seconds, 0 off), Options → Song list →
Start countdown: Off, 3 s (default, also for settings stored before it),
5 s, 10 s. There is no switch on song select or the prompt.

It runs from when the prompt shows Start, on the prompt of a play chosen
in song select. Start's background fills from left to right as the countdown
advances, beneath its label, with no separate bar or countdown text. The
full-size rounded fill is clipped to the elapsed fraction; reduced motion
uses whole-second steps. At zero it presses Start for the player
(the loading screen follows if loading is not done).

- **Skips it** (starts now): Enter, Space or Numpad Enter; a pad's
  confirm or Start (the menu's Start); a tap or click on Start.
- **Cancels it** (Start then waits as before): any other fresh key press
  (but a modifier alone: switching windows is not a choice), a menu
  direction or Select from a key or a pad, a tap, click, long press or
  drag start anywhere but Start, a change to a play option, Save.
- **Leaves**: Escape, Backspace or a pad's Back, as before.
- **Not counted**: key releases (the screen never sees them), the OS's
  key repeats and our own direction repeats (`repeat`), mouse movement
  (hover), the wheel (a trackpad's inertia from song select's list can
  outlast the press that chose the song), pad axes inside the menu's
  dead zone (they never become a menu action). The press that chose the
  song was song select's: its release and repeats are among the above.

**Entry points.** Song select's play call asks for it (desktop's
`Request::countdown`; on the web, a play that took song select's audio
context, `web::audio::take_for_play`). Not for a direct `#/play?…` URL or
`--play` (the web makes the context at Start there: an automatic Start is
no user gesture), replays, the editor's playtests, calibration, the
prompt after an interruption, nor where the testing flags start the play
(`--start` presses Start once the prompt is up, as before). The results'
Retry asks for it too (2026-10-28, the maintainer's wish): on the web its
press makes and starts a context and keeps it for the play as song select
does (`keep_for_play`; `Msg::Retry` takes it, decodes the music on it
ahead and sets the prompt's countdown), on desktop the retry sets the
prompt's countdown from the settings again.

**Web gesture rule.** The countdown's Start is not a gesture. It only
runs where song select handed over a running context (`hand_over`, made
or resumed in the press that chose the song): the music decodes on it
before Start and the countdown's Start only starts the sound
(`BeginDecoded`, the context already running). If that context is not
running when the countdown ends (Safari suspended it), the prompt asks
for a tap or key as for a pad's Start (`NeedsGesture`).

## Play options on the prompt

Rows under the chart, as StepMania's player options come before each song
(`ScreenPlayerOptions`): Speed, Reverse, Turn, Appearance, Lane cover and
Arrows (the noteskin that draws the chart: the pump skin row for a pump
layout when pump skins exist; shown once every skin is listed, so a skin
from a folder not read yet never reads as Dito). These are the options a
player changes between songs; rules, timing and the display stay in
Options (a ruleset changes how the play is scored and its bests, a choice
for a session, not a song). They sit under a faint "THIS PLAY" heading, in
two columns where the card is wide (read down the first, then the
second), else one. Left and Right (or ◀ ▶) change the focused row, held
ones repeating, clamped as Options' rows are; a tap on the row cycles it.
Start keeps the focus first; Up from the buttons reaches "Save as default"
(when shown) and the last row, Up and Down go through the rows in reading
order, and Enter still starts from a row. Only on a song's prompt: a
replay is drawn with its own settings, a test with the game's.

They come from Options' own rows and logic (`OptionsModel` without
saving), so names, choices and ranges match. A change applies to this play
and the results' Retry, never to the stored settings; the summary line,
the picture's filter band and the noteskin (read again, its Lua with the
new direction) follow. When a row differs from the stored settings a
discreet "Save as default" button sits on the heading's line; it writes
those rows (and only those) over the settings stored now and then says
"Saved as default" there until the next change.

The play runs with the stored settings and these over them
(`PlayOverrides`), and records them so: the settings snapshot in the play
history has them (its replay is drawn with the skin and direction it was
played with), the engine's options (speed, turn, appearance, cover) are
those played, bests and the results' mod line are the play's.

## Tests and debug

- The UI core's harness: the countdown at zero, skipped, cancelled by each
  input class, not by the uncounted ones; the loading screen and its
  entrance; the rows applied and not saved, saved when asked, merged into
  a record's settings.
- Desktop offscreen: prompt → loading → play with a slow skin
  (`DDI_SKIN_DELAY_MS`, a test-only delay read by the skin's thread).
- Web: `window.__DDI_SKIN_DELAY_MS` delays the noteskin's readying the
  same way (read once a load starts). `__DDI_DEBUG.ui.theme.prompt`:
  `countdown` (seconds left, or null), `countdownState` (`running`,
  `cancelled`, `done`, `off`), `loading` (the loading screen shows),
  `label` (it says "Loading"), `options` (`id=value`), `optionsDiffer`,
  `saved`, `waiting`; `__DDI_DEBUG.prompt` `waiting` (what still loads; a
  change wakes a frame so it is current), `clarity`. The rows' places are
  `ui.rects["Opt.<id>"]`, `.Down`, `.Up` and `SaveOptions`.
- Headless Chrome (WebGPU and `gfx=gl`) and Playwright's Firefox, scripts
  kept in `target/scratch/prestart/` (`step1.mjs`: Start during a 3 s skin
  delay, the loading screen's picture pixel-equal to the play's first
  frames around the field; `step2.mjs`: the countdown left alone, skipped,
  cancelled by a key and by a click, none on a direct address, and with
  `gesture` under `--autoplay-policy=document-user-activation-required`;
  `step3.mjs`: options changed by keys and the mouse, played, kept in the
  record, not stored, saved; `step3b.mjs`: the noteskin changed on the
  prompt read again and played).

## Steps

1. Background loading, Start never blocked, the loading screen.
2. The countdown and its setting.
3. Per-play options.

## Controls preview (2026-10-27)

The card shows every receptor of the selected chart, with its primary
keyboard binding underneath and the per-play modifiers directly below.
There are no tabs, binding captions or start/quit/loading instructions on
this ready-to-start card. The separate loading screen after an early Start
and errors keep their status messages; an active countdown uses Start's
background fill.
The controls use the resolved saved keyboard table (including explicitly
unbound lanes), not the currently selected menu style. Save as default
remains beside the modifiers.

A brief demonstration presses each key and its receptor together, at 140 ms
per key, then loops after a one-second pause, without a replay button. It uses
the actual noteskin through the shared field preview renderer. The diagram
wraps large layouts into balanced rows; it never feeds events to gameplay.
Reduced motion keeps a still diagram. Start stays immediate and the existing
countdown/gesture contract remains; the automatic demo never delays or resets
it. The preview uses an independent skin instance so its clock and demonstration
presses cannot leak into the song.

Readied ahead (2026-10-27): the diagram's skin used to load when the prompt
opened, its receptors appearing a moment later (hidden until then). Now song
select's place report (the song, chart and style shown) has each shell
ready the diagram's skin for that chart (`Controls::for_chart`,
`ddi_shell::receptor_skin`; desktop's `Field::warm`, the web's
`FieldPreviewHost::warm` on the app's one preview, which outlives the
pages), so the prompt's first frame has it; a chart whose skin was not
ready yet (Start pressed at once) shows it as before, when it comes.

Coverage: the UI harness checks chart-specific defaults, saved primary and
unbound keys, the combined diagram/modifier layout, synchronized key travel, the looping clock, reduced motion
and auto-start taking priority while a skin loads. Native GPU tests check
transparent receptor images, per-lane presses, skin readiness and cleanup;
the existing prompt countdown/loading/options tests cover the play handoff.
Browser checks cover DanOni-7, saved mappings on WebGL2, wrapped Pump Double,
Retina sizing and phone layouts.

## A room's Ready card (2026-11-15)

A room's stage's prompt (`PromptScreen::with_room`) is a larger card
since the feedback round I (`ready-card-v1`,
`docs/plans/multiplayer-prototype-progress.md`): most of the screen with
a margin on a desktop, the whole safe area on a phone, its plate
translucent over the song's darkened backdrop (the look's
`Dialog.Glass`); the players in columns beside the classic card's parts
where it is wide enough (`room::players_part`, the players panel's line),
else under the diagram filling the card; Page Up and Page Down scroll
them a column at a time, as do the wheel and the mark under them. What
the card holds and its focus order are unchanged; a solo play's prompt is
not changed.

## The music's volume (round AB, 2026-11-19)

A player who muted the music on song select met a silent play with no way
back short of Options, which a room's stage does not leave room for. Every
card but the arrows-only calibration's (`PromptState::without_volume`:
muted by design; until round AD, 2026-11-19, every calibration's) and,
since round SB3 (2026-12-09), a watched stage's (`PromptInfo::watched`) has
song select's quick
volume (`ddi_ui::widgets::volume`, the same component) in its top right
corner, the classic part's on a room's Ready card, beside the players: the
song's title is cut shorter for it, nothing else moves (the buttons, the
countdown, the rows). While the music is muted or at zero, one quiet line
left of it says "Sound is muted" (`prompt-sound-muted`; "Music is muted"
until round AD, 2026-11-19: the volume is every sound's, the music, the
event sounds, scripts' sounds and the announcer at its share).

- The pointer as on song select: the mouse over it shows its slider, a
  click mutes or brings the level back (the level the last mute kept, the
  game's, `kept_level`), a tap shows it and the next tap mutes, a press
  or drag along the slider sets it, the wheel steps it; a press elsewhere
  while a tap holds it open only closes it (its tap starts nothing).
- Keys and controllers: it is never the first focus; Up from the top row
  (from the buttons where there are no rows) reaches it, Up and Down (and
  the menu's Previous and Next) step it by 5%, Start mutes or brings the
  level back, Back takes the focus back to Start without leaving.
- None of it is a choice the countdown hears: the countdown runs on
  (the direction that brought the focus there stops it, as any does).
- The level is the Volume setting (`Settings::volume`), kept when it settles; the play
  reads it as it starts (the web reads it again then), and song select
  shows it, and tells its preview, when the player is back.
- Calibration's sound tests (sound only, and the combined check) have it
  too (round AD, the maintainer: "Say it is muted"): their click track
  plays at the volume, so a person muted on song select hears nothing
  without being told; moved there it changes the click's level alone,
  never what is measured or settled (desktop's
  `the_volume_moved_before_a_run_settles_the_same`). The play itself has
  no volume button in calibration.
- `ui.theme.prompt.volume` (percent, null without the control) and
  `musicMuted` for tests.
