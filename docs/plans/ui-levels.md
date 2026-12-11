# Basic and Advanced, the settings' hierarchy and a hidden settings screen (2026-11-26)

A design for the maintainer to decide; its stage 1 is built (section 9,
2026-11-26) on the plan's own recommendations, then on the maintainer's
answers to open questions 1 and 2 the same day (the switch's words, and
the rows leaned toward Advanced), and its stage 2, the words (section
10, 2026-11-26), on the recommendations for questions 6 to 8, and its
stage 3, the hierarchy (section 11, 2026-11-27), on the recommendation
for question 9, and its stage 4, the hidden settings screen (section 13,
2026-11-28), on the recommendations for questions 10 to 12, and its
stage 5, choices side by side (section 15, 2026-11-29), on the
recommendation for question 13 and the maintainer's request for Limit
jumps; the other open questions of section 8 still open. It covers items 3,
7 and 8 of `docs/PLAN.md`'s "What comes next" together, since they
decide the same screen: two levels of the interface, a better hierarchy
for Options with choices shown side by side where the look matters, and
a hidden screen for experimental and developer switches. The Plugins
page of [Song sources: native plugins](source-plugins.md) waits on the
levels (its open question 2).

Every statement about today's UI was read in the code at `dev`'s tip
of 2026-11-26 (commit `7b4e22ab`); the counts are from there.

## The request

The maintainer's words:

- (2026-11-25) "Split the UI into 2 'levels', a basic level and an
  advanced level, toggled from an option in the settings, basic is the
  default and avoids jargons and technical details, advanced is aimed
  at users already familiar with the genre and other games like
  StepMania/Etterna/ITGMania/etc".
- (2026-11-25) "Provide a hidden 'about:config' like settings UI, so
  some experimental/advanced options are easier to toggle without a UI
  that needlessly pollutes the settings".
- (2026-11-25) "Revamp the settings, I want a better hierarchy and
  better preview/visualization for what each option changes, not just a
  'live preview update' but more like seeing each choice side-by-side
  before picking one (in cases where the visual matters most), many of
  these are highly specific to the option being affected and I predict
  that most of the work will be deciding what interface each option
  will have".
- (2026-11-26, on source plugins) "Maybe we should hide the plugin page
  behind an 'advanced' toggle, and we could also start that design,
  otherwise how can a plugin be added for the first time if it is
  hidden?"

## In short

- **Today**: Options has 126 kinds of row in 9 sections (11 with
  desktop's Songs and the hidden Sharing), built from 93 stored settings;
  about 69 of the rows suit anyone, 53 assume the genre or a technical
  reader, and 4 belong to a hidden switch. Outside Options, 52 places
  show the genre's jargon or technical detail (song select's ratings and
  radar, the results' timing panels, calibration's page, the modifiers
  line, the editor, rooms' rules). The web reads 31 testing parameters
  from an address, and desktop about fifty flags.
- **The rule**: a row is Basic when someone who has never played a
  rhythm game can tell from its name and one plain sentence what it
  changes, would want to change it, and can see, hear or feel the
  change, leaning toward Advanced in doubt (the maintainer, 2026-11-26:
  "lean into erring more towards marking a simple option as advanced
  than marking a complex option as basic"); privacy, consent, resets, volume, language, accessibility,
  controls and calibration are always Basic. A row is Advanced when it
  names a genre or another game's concept, moves judging or scoring away
  from the game's own, tunes a mechanism by a number, or serves content
  brought from other games. A switch for testing, an experiment or a
  few people goes to the hidden screen.
- **The toggle**: an ordinary switch, "Show advanced options: Off / On"
  (Off by default; the maintainer's choice of 2026-11-26, section 9),
  first in a new Interface section, and an item in Options' More. Basic hides,
  never removes: a section at Basic ends with a line counting the
  settings changed at Advanced, with Reset and Show.
- **Words**: one message, two wordings: a Fluent attribute `.advanced`
  on the messages whose words differ, chosen by `ddi_l10n` from the
  level as it chooses the language. Ten pairs are proposed (section
  2.4).
- **The hierarchy**: 12 sections at Advanced (13 with desktop's
  Plugins), the same sections with fewer rows at Basic: Play, Arrows,
  Screen, Backgrounds, Rules, Timing, Sound, Controls, Song list,
  Multiplayer, Interface, Data and privacy. Display's 28 rows are split
  among them.
- **Side by side**: a chooser that opens over Options from a row: tiles,
  one per choice, the focused one live in the existing field preview,
  the rest stills drawn once by that same preview or drawn by the 2D
  pass alone. The first five: Arrows, Note colors, Behind the field,
  Judgment words, Touch controls.
- **The hidden screen**: "Experimental settings", reached by a typed
  address (`#/experimental`) or a flag (`--screen experimental`), then
  found again from the end of Advanced Options once used. Entries
  defined in one data file, English only as data; its frame translated.
- **Plugins**: their page under Advanced Options on desktop; "This
  computer" is Basic; a switched-on plugin's source stays in Find songs
  at Basic.

## 1. What is there today

### 1.1 Options as built

`ddi_ui::screens::options_model::OptionsModel::data` builds the rows
from `Settings` and the shell's `World` every time something changes;
`options.rs` draws them in layout A: the sections down the left (a strip
of tabs on a compact screen), the rows in the middle, the field preview
on the right (344 virtual px wide and up to 500 tall on a wide screen;
up to 320 wide sideways; the full width and 200–320 tall on an upright
phone), the focused row's sentence below. A row (`data::OptionDef`) is
an id, a label, a kind (`Choices`, `Stepper`, `Slider`, or `Actions`:
buttons, or none for a row that only says something), the index chosen,
a note beside it, one description, and an optional heading above it.
A section (`OptionSection`) is an id (its English name, which the shells,
the tests and the saved position use), a name and its rows. That is all
the structure there is: no folds, no pages within a section, no search.

The start prompt's play options (`prompt_options.rs`) are Options' own
rows taken by id from the Scroll, Notes and Arrows sections plus the
touch rows (`speed`, `reverse`, `turn`, `appearance`, `lane_cover`,
`noteskin` or `pump_noteskin`, `touch_controls`, `touch_size`), changed
for this play alone until "Save as default". A room's Rules and Host
options (`room_dialogs.rs`) are separate dialogs with rows of their own,
not the options model.

### 1.2 Every option

Columns: **who** needs it: *anyone*, someone who knows the *genre*, a
*developer* or tester; **effect**: visual, audible, feel (timing,
speed), or invisible; **today**: a row, conditional (shown only when
another row or the world says so), on the prompt too, hidden; **level**:
the level the rule of section 2 gives it (B Basic, A Advanced, H the
hidden screen), applied in section 2.2.

**Scroll** (4)

| Row | What it does | Who | Effect | Today | Level |
|---|---|---|---|---|---|
| `speed` | How fast the notes travel (×0.25 to ×10, the chart's tempo times this). | anyone | feel | row, prompt | B |
| `speed_source` | Charts with a speed of their own (Dancing☆Onigiri works) play at it or at mine. | genre | feel | row | A |
| `reverse` | Notes travel down to targets at the bottom. | anyone | visual | row, prompt | B |
| `scroll_action` | Boost, Brake or Wave: notes speed up, slow down or sway on the way. | genre | visual | row | A |

**Notes** (13)

| Row | What it does | Who | Effect | Today | Level |
|---|---|---|---|---|---|
| `turn` | Mirror, Left, Right, Shuffle: every note moved to another lane. | genre | feel | row, prompt | A |
| `appearance` | Hidden, Sudden, Both, Stealth: notes vanish or appear late. | genre | visual | row, prompt | A |
| `lane_cover` | Sudden+, Hidden+, Both: a panel over one end of the lanes. | genre | visual | row, prompt | A |
| `cover_sudden`, `cover_hidden` | How much of the lane each cover hides. | genre | visual | conditional | A |
| `cut` | Leaves out the faster notes (all, quarters, quarters and eighths); the play marked assisted. | anyone | feel | row | B |
| `simplify_onigiri` | Adds Dancing☆Onigiri charts without the onigiri lane to other styles. | genre | invisible (song list) | row | A |
| `simplify_center` | Adds Pump charts without their center to Single and Double. | genre | invisible (song list) | row | A |
| `at_once` | At most two (or one) notes pressed together. | anyone | feel | row | B |
| `no_stretch` | Leaves out wide combinations on the double layouts. | genre | feel | row | A |
| `no_holds` | Holds and rolls become taps. | anyone | feel | row | B |
| `convert_pump_single` | Adds Pump single charts to 5 keys. | genre | invisible (song list) | row | A |
| `convert_five_keys` | Adds 5-key charts to Pump single. | genre | invisible (song list) | row | A |

**Rules** (18; 11 shown under DDI, 17 under another ruleset)

| Row | What it does | Who | Effect | Today | Level |
|---|---|---|---|---|---|
| `ruleset_mode` | One ruleset for every chart, each chart's own game's, or Dancing☆Onigiri's. | genre | feel, scoring | row | A |
| `ruleset` | DDI, ITG, ITG FA+, StepMania 5, DDR A, DDR X, DDR EXTREME, FFR. | genre | feel, scoring | row | A |
| `ddi.difficulty` | Timing difficulty: Easy, Normal, Hard. | anyone | feel | under DDI | B |
| `ddi.boos` | A press on no note costs life and points. | genre | feel, scoring | under DDI | A |
| `ddi.practice` | An empty life does not end the play. | anyone | feel | under DDI | B |
| `ddi.score` | The score as points or as a percent. | anyone | visual | under DDI | B |
| `ddi.words` | The judgment words in English, Japanese, or the menus' language. | anyone | visual | under DDI | B |
| `holds` | Ticked or dance-style holds. | genre | scoring | not DDI | A |
| `fail` | When an empty life bar fails the play. | genre | feel | not DDI | A |
| `life` | StepMania's life difficulty 1–8. | genre | feel | not DDI | A |
| `judge` | StepMania's judge difficulty 1–8 and Justice. | genre | feel | not DDI | A |
| `life_type` | Bar or battery. | genre | feel | not DDI | A |
| `lives` | The battery's lives. | genre | feel | not DDI | A |
| `ddr_gauge` | DDR A's gauges (LIFE4, RISKY, FLARE…). | genre | feel | not DDI | A |
| `rejudge` | Judges every kept play again under the rules chosen. | genre | invisible | row | A |
| `danoni.gauge` | Dancing☆Onigiri's gauge. | genre | feel | row | A |
| `danoni.range` | Dancing☆Onigiri's judge range. | genre | feel | row | A |
| `danoni.excessive` | Dancing☆Onigiri's Excessive (early stray presses cost life). | genre | feel | row | A |

**Timing** (5 kinds)

| Row | What it does | Who | Effect | Today | Level |
|---|---|---|---|---|---|
| `calibrate` | Opens calibration. | anyone | feel | row (and the footer) | B |
| `audio_offset` | The audio offset for devices without a profile, by hand. | genre, technical | feel | row | A |
| `visual_offset` | The visual offset for displays without a profile, by hand. | genre, technical | feel | row | A |
| `profile.{audio,display}.N` | Each known device's offset ("48 kHz, 20 ms, wired"). | technical | feel | a row a device | A |
| `forget.{audio,display}.N` | Forgets a device. | technical | invisible | a row a device | A |

**Sound** (11 kinds)

| Row | What it does | Who | Effect | Today | Level |
|---|---|---|---|---|---|
| `volume` | Every sound's volume. | anyone | audible | row | B |
| `sample` | Plays a song's preview at this volume. | anyone | audible | where a song is there | B |
| `assist_clap` | A clap on every row of notes. | anyone | audible | row | B |
| `mine_sound` | A sound when a mine or shock is stepped on. | anyone | audible | row | B |
| `announcer` | The voice: off, ours, or a pack. | anyone | audible | row | B |
| `announcer.language` | The voice's language. | anyone | audible | where the pack has several | B |
| announcer tags (`announcer.tag.*`) | Lines a pack lets the player switch off (the pack's words, data). | genre | audible | a row each | A |
| announcer parameters (`announcer.param.*`) | A pack's other choices (data). | genre | audible | a row each | A |
| `announcer_volume` | The voice's share of the volume. | anyone | audible | with an announcer | B |
| `announcer.remove` | Removes an imported or studio-made announcer. | anyone | invisible | conditional | B |
| `announcer.studio` | Opens the announcer studio. | anyone | — | row | B |

**Display** (33: 28 always, 5 conditional)

| Row | What it does | Who | Effect | Today | Level |
|---|---|---|---|---|---|
| `field_place` | Where the lanes sit across the screen. | anyone | visual | row | B |
| `show_deltas` | Each hit's timing error in milliseconds under the judgment. | genre | visual | row | A |
| `opponent_fields` | Opponents' fields: as many as fit, or eight. | anyone | visual | row | B |
| `twitch_chat` | A room host's Twitch chat behind the play. | anyone | visual | row | B |
| `chat_style`, `chat_names`, `chat_emotes_from`, `chat_opacity` | The chat's motion, names, emote providers (privacy: other services see the address), opacity. | anyone | visual | with the chat | B |
| `dancing_hand` | The dancing hand beside the field. | anyone | visual | row | B |
| `dancing_hand_multiplayer` | The hand in a multiplayer stage too. | anyone | visual | with the hand | B |
| `hand_layout` | Where the field and the hand stand together. | anyone (fine tuning) | visual | row | A |
| `hand_frame_width`, `hand_frame_height` | The hand's camera frame. | anyone (fine tuning) | visual | row | A |
| `ghost` | How far ahead of or behind one's best. | anyone | visual | row | B |
| `receptor_snap` | Draws a note exactly on the receptor in its closest frame. | technical | visual (subtle) | row | A |
| `lyrics` | Shows songs' lyrics. | anyone | visual | row | B |
| `bg_brightness` | How bright songs' backgrounds are. | anyone | visual | row | B |
| `video` | Background videos: automatic, on, off. | anyone | visual | row | B |
| `random_movies` | StepMania's RandomMovies folder's videos. | genre | visual | row | A |
| `generated_background` | What a song without a background shows. | anyone | visual | row | B |
| `generated_over_pictures` | The generated background over songs' own pictures too. | anyone (fine tuning) | visual | row | A |
| `generated_palette` | The generated background's colors. | anyone | visual | row | B |
| `background_frame` | The shape backgrounds fill (4:3, 16:9, the screen). | genre | visual | row | A |
| `field_filter` | Darkens the background behind the lanes. | anyone | visual | row | B |
| `language` | The menus' language. | anyone | visual | row | B |
| `reduced_motion` | No slides in the menus, the art held still. | anyone | visual | row | B |
| `cursor_style`, `cursor_size` | The menu pointer and its size. | anyone | visual | row | B |
| `start_countdown` | A song starts by itself after this long. | anyone | feel | row | B |
| `chart_ratings` | The chart's number: the song's, MSD, the DDI estimate. | genre | visual | row | A |
| `graphics` | WebGPU or WebGL2 (web; on desktop the row shows and does nothing, 1.7). | technical | invisible | row | A |
| `debug` | The debug overlay. | developer | visual | row | A |
| `demo` | An autoplayed bundled song, on WebGL2 too. | developer | visual | row | A |

**Arrows** (12 kinds, with Infinito's seven parameters)

| Row | What it does | Who | Effect | Today | Level |
|---|---|---|---|---|---|
| `noteskin` | The arrows' look: Infinito, 8 more bundled, imported ones. | anyone | visual | row, prompt | B |
| Infinito's `Colors` | Vivid, Rainbow, Flat. | anyone | visual | row (skin's data) | B |
| Infinito's `NoteTimedCharge` | Each note's own charge cycle. | anyone (fine tuning) | visual | row | A |
| Infinito's `Onigiri` | The onigiri lane's shape. | genre | visual | row | A |
| Infinito's `ShockArrows` | Lane-shaped shocks in battles. | anyone (fine tuning) | visual | row | A |
| Infinito's `Explosions` | Hit flashes. | anyone | visual | row | B |
| Infinito's `ReceptorFill` | A faint fill in the receptors. | anyone (fine tuning) | visual | row | A |
| Infinito's `HitVariation` | Randomized burst rotation. | anyone (fine tuning) | visual | row | A |
| `noteskin.remove` | Removes an imported noteskin (web). | anyone | invisible | conditional | B |
| `pump_noteskin` | A separate skin for the Pump layouts. | genre | visual | where pump skins exist | A |
| `pump_noteskin.remove` | Removes an imported pump skin (web). | genre | invisible | conditional | A |
| pump skin parameters | That skin's declared parameters (data). | genre | visual | conditional | A |

Plus `preview_layout` (the preview's style, P; not saved): anyone, B.

**Controls** (14 kinds)

| Row | What it does | Who | Effect | Today | Level |
|---|---|---|---|---|---|
| `bind_layout` | Which style's bindings are shown. | anyone | — | row | B |
| `bind.any` | Binds the next device pressed. | anyone | feel | row | B |
| `keys`, `keys.lane.N` | The keyboard's bindings, a row a lane. | anyone | feel | row | B |
| `touch_controls`, `touch_hand`, `touch_size` | How a touch screen plays. | anyone | visual, feel | row, prompt | B |
| `pad.N`, `pad_style.N`, `pad.N.lane.M`, `pad.N.start`, `pad.N.back` | Each controller: bind, clear, defaults, forget; its button hints; its lanes; Start and Back. | anyone | feel | a group a controller | B |
| `fast_pad_poll` | Polls controllers every millisecond in play. | technical | feel | row | A |
| `pads.none` | Says the platform reads no controllers. | anyone | — | conditional | B |

**Data** (9; 8 on desktop) all B: `history.export` (export, import,
reset), `reset.settings`, `reset.songs`, `room_ahead`, `twitch` (Twitch
access), `privacy`, `usage_stats`, `error_reports` (web), and
`reset.everything`.

**Songs** (desktop, 2 kinds) both B: `folders.N` and `folders.add`.

**Sharing** (only with the hidden switch `Settings::sharing`, 4) all H:
`share.token`, `share.shares`, `share.server`, `share.about`.

### 1.3 Settings with no row in Options

Of `Settings`' 93 fields, these are stored without an Options row:

| Field | Where it is set | Level |
|---|---|---|
| `style` | song select's style | (song select) |
| `import_details`, `import_copy`, `import_videos` | the import dialog's toggles | details A; copy and videos B |
| `results_panels` | nothing (no picker since the panel sets' tabs went) | H |
| `song_offsets` | the results' offset editor | A |
| `players_folded`, `practice_roster`, `room_twitch` | a room's screens | (rooms) |
| `sharing`, `share_token` | `--sharing`, the web's `#/?share=1` for the page; the token in Sharing | H |
| `multiplayer_rules_first`, `multiplayer_watch_link` | `--mp-rules-first`, `--mp-watch-link`; the web's `mprules`, `mpwatchlink` for the page | H |
| `twitch_used` | kept by sign-ins | internal |
| `rules_moved`, `defaults_reset_2026_11_17`, `rejudge_from`, `announcer_moved`, `announcer_notice`, `ratings_moved` | migrations' marks | internal |

### 1.4 Jargon and technical detail outside Options

What a person who has never played the genre would not understand, or
a number only a technical reader uses. "Both" in the last column: the
same at both levels (a readout, or allowed by the rule); otherwise what
Basic does with it (section 2.5).

| # | Where | What shows | Kind | At Basic |
|---|---|---|---|---|
| 1 | Song select, chart rows and strip | The chart's number: the DDI estimate by default, else MSD or the song's own, the song's fainter where none | a rating whose source is technical | the number, whole |
| 2 | Song select | Difficulty names Beginner…Challenge, Edit (data, StepMania's) | the charts' own names | both |
| 3 | Song select, style button | Single, Solo, Double, Techno 8-panel, Pump single/half-double/double, N keys | layouts by their games' names (allowed) | both |
| 4 | Song select, radar | Its middle label: MSD, DDI or Song | jargon | plain word (pair 8) |
| 5 | Song select, radar | MSD's seven skillsets: Stream, Jumps, Hands, Stamina, Jacks, Chordjacks, Tech (and their long names) | Etterna's jargon | plain words (pair 7) |
| 6 | Song select, radar | The estimate's eight, with Evasion, and "Skills, compared with charts this hard" | jargon | plain words |
| 7 | Song select, radar | Groove's Stream, Voltage, Air, Freeze, Chaos (From the song) | DDR's jargon | plain words |
| 8 | Song select, radar | A number on each spoke | detail | none |
| 9 | Song select, info line | "{artist} · {bpm} BPM · {length}" | musical, common | both |
| 10 | Song select | Version marks: Without onigiri, Without center, From Pump single, From 5 keys | genre (on by default: section 2.8) | both |
| 11 | Song select | ASSIST, AUTOPLAY marks | plain | both |
| 12 | Song select, More | Chart history, Watch best, Edit chart | plain | both |
| 13 | Start prompt | The modifiers line: ×2.5, C400, mirror, sudden+ 30%, battery 3 lives, life 5, judge 6… (`mods.ftl`, 32 messages) | genre | plain words where pairs exist (pair 9) |
| 14 | Start prompt | "Hits run 12 ms late", "Timing not calibrated" | technical, plain enough | both |
| 15 | Start prompt | The solo CPU's "CPU · Tap-only · No fail · Strength 1.5× · Seed 7" (address-only) | developer | both (unreached at Basic) |
| 16 | Play HUD | Judgment words (DDI's twelve; other rulesets' own) | readouts (data) | both |
| 17 | Play HUD | Early and late | readout | both |
| 18 | Play HUD | Each hit's error in ms (option) | technical | where set |
| 19 | Play HUD | Debug overlay (option) | developer | where set |
| 20 | Play HUD | Score (about 7,060,000 for 1,000 notes) or percent | readout | both |
| 21 | Results | Grades (SSS…D, F, QUIT, Absolute Dito, Absolute Bot), lamps | readouts | both |
| 22 | Results | The tiers' counts | readouts | both |
| 23 | Results | Early / late (Fast / slow under StepMania's) | readout | both |
| 24 | Results | Max combo, Accuracy, Combo score, the next grade's line | readouts | both |
| 25 | Results | Ticks hit / missed, Mines hit, Stray presses | readouts where they apply | both |
| 26 | Results | Flare skill, Total score, Raw goods (DDR A, FFR) | a ruleset's own | both (Advanced rulesets) |
| 27 | Results, Timing panel | "mean 4 ms · σ 9" | statistics | histogram without σ |
| 28 | Results | Life panel, "largest drop 23% at 1:02" | plain | both |
| 29 | Results | Offsets over the song, ± ms | technical | not shown |
| 30 | Results | By beat, "16th 96 −11.2 σ 9.9" | technical | not shown |
| 31 | Results | By lane (the Song set, no picker today) | technical | not shown |
| 32 | Results | The song's offset editor: Offset −1 ms, +1 ms, Use mean offset, Reset | technical | conditional (open question 7) |
| 33 | Results | Mean offset line | technical | plain words (pair 6) |
| 34 | Results, notes | fail delayed, fail at end, fail off; "judged again here by X rules" | genre | both |
| 35 | Results, notes | Video turned off for dropped frames, decoder behind; scripts stopped (string grew too long…); sound dropped | technical | both (they explain what happened) |
| 36 | Results, replays | "judged differently… inputs judged at once differ", judge versions | technical | both (replays are rare) |
| 37 | Calibration page | "100 BPM, three clicks and a rest… 95% confidence", "±250 ms", "audio path" | technical | the plain lines only |
| 38 | Calibration page | Each device's offset in ms, defaults, Reset offsets to 0 | technical | the current device in a sentence |
| 39 | Calibration runs | "the test adjusts itself and stops once it converges" | technical word | plain word |
| 40 | Options' preview caption | "Infinito · Single · ×2.5 · Reverse" | genre (×) | both |
| 41 | Options' headings | DANCING☆ONIGIRI RULES, KNOWN DEVICES, DIAGNOSTICS | genre, technical | their rows' level |
| 42 | Options, devices | "48 kHz, 20 ms, wired", "1920×1080 @2×, 120 Hz" | technical | not shown (A rows) |
| 43 | Options, controllers | The controller's id as it reports it, numbered buttons and axes (round PC: its short name; the whole id in its Details, Advanced) | technical, unavoidable | both |
| 44 | Options, Infinito's parameters | English data from its metrics: "Original SVG flashes", "inset charge regions", "broad-burst rotation" | technical, untranslated | proposal in 1.7 |
| 45 | Import dialog | ".sm, .ssc, .dwi", FFR's ".swf", Dancing☆Onigiri | formats by name (allowed) | both |
| 46 | Import dialog | "Details for pack authors" and the report's details | technical | A |
| 47 | Import dialog (desktop) | The DanOni URL tab, "Allow files from this address?" | genre, network | both |
| 48 | Chart editor | BPM, stops, delays, warps, speeds, scrolls, fakes, ticks, combos, labels, snap, waveform, spectrogram (236 messages) | the format's own | both (section 2.6) |
| 49 | Room Rules | Boos, Shocks per attack, Attacks at once, Charts: Adaptive, Points Strong/Medium/Mild, When life runs out | partly jargon | words only (pair 10) |
| 50 | Room | A CPU's stars and level, "not a skill rating" | plain | both |
| 51 | Room Rules | "Everyone plays the match under DDI" | a ruleset by name | both |
| 52 | Announcer studio | Tags, StepMania's layout export, Tidy (under its Advanced fold already) | technical | both (the page has its own fold) |

52 places. Besides these, about 20 messages and the privacy note name
a place in Options ("Options → Data → Send usage statistics"), which
the hierarchy of section 3 moves (stage 3).

### 1.5 Testing and developer switches

- **The web's address** (the verify skill's "What an address can
  carry", round HY): 31 parameters read on any route at load: `gfx`,
  `auto`, `bias`, `slow`, `perf`, `load`, `msdslow`, `touchlook`,
  `lang`, `share`, `mp`, `mprules`, `mpwatchlink`, `mpattacks`,
  `mpcpus`, `mpdevmines`, `mpfakeseat`, `mpfakeend`, `mpfakematch`,
  `mpfakeroom`, `mpfakeready`, `mpfakelive`, `mpfakefail`,
  `mpfakeslow`, `mpfakeelsewhere`, `mpfakechat`, `mpfakechatimg`,
  `mpfakechaturl`, `mpfakechatlook`, `mpfakechatrules`, `signin`; and
  the routes' own (`#/play`'s `song`, `chart`, `cpu`, `level`…). Since
  round HY none is stored: each lasts the page or the tab.
- **Script switches**: `window.__DDI_*` set by an init script
  (`__DDI_FORCE_WASM_DECODE`, `__DDI_FORCE_WASM_ENCODE`,
  `__DDI_SKIN_DELAY_MS`, `__DDI_FAKE_PAD`…), never in an address.
- **Desktop's flags** (`ddi_desktop::args`): about fifty, in groups: what
  to open (`--screen`, `--play`, `--edit`, `--replay`, `--calibrate`,
  `--shared`, `--join`), three saved switches (`--sharing`,
  `--mp-rules-first`, `--mp-watch-link`) and a dead one
  (`--multiplayer`), development (`--mp-dev-cpus`, `--mp-dev-mines`,
  `--mp-dev-chat` and its socket, providers and recording, `--dev`,
  `--widgets`, `--load-ms`), measurement (`--pacing`, `--in-flight`,
  `--pacing-report`, `--seconds`, `--video-check`, `--decoder`),
  utilities (`--share`, `--shares`, `--delete-share`, `--mp-bots` with
  its own twenty, the DanOni checks), the CPU (`--cpu*`) and the test
  rig's (`--silent`, `--volume`, `--fake-pad`, `--lang`,
  `--lose-device-after`).
- **Environment**: `DDI_TOUCH_LOOK`, `DDI_VIDEO_DECODER`,
  `DDI_VIDEO_PLANES`, `DDI_SKIN_DELAY_MS`, `DDI_SYSTEM_LANGUAGES`,
  `DDI_CPU_SCALE`, `DDI_CPU_PLAY`, and the tests' own.
- **The developer screen** (`crates/ui/src/dev.rs`, `#/ui-dev`,
  `--dev`): the UI core's primitives, not settings.

### 1.6 Counts

| What | Count |
|---|---|
| Stored settings (`Settings`' fields) | 93 |
| Options' sections | 9, plus Songs (desktop) and Sharing (hidden switch) |
| Kinds of row (a family of rows, as a device's or a lane's, counted once; Infinito's seven parameters counted) | 126 |
| Of them, by the rule of section 2: Basic / Advanced / hidden | 69 / 53 / 4 |
| Settings stored with no Options row (beside migration marks and room state) | 11 |
| Places outside Options with jargon or technical detail | 52 |
| Messages naming a place in Options | about 20, and the privacy note |
| The web's address parameters (general) | 31 |
| Desktop's flags | about 50 |
| Prompt rows | 8 (6 shown without touch) |

### 1.7 Found on the way

- **Graphics on desktop.** Display's `graphics` row ("WebGL2… Takes
  effect when the page is loaded again") and the demo's "On WebGL2"
  button are built on both shells; the desktop shell never reads
  `Settings::graphics`. They belong to the web alone.
- **Unused messages.** `options-skill-radar` and its description stayed
  after round SLB took the option away; no code calls them.
- **Infinito's parameter texts are English data.** Skins' parameters
  show their metrics' own words as data (right for third-party skins);
  Infinito is ours, and its seven labels and descriptions are never
  translated and say "SVG", "inset charge regions". Proposal: Infinito's
  parameters, and any skin's that name a message id in an
  `L10nLabel=`/`L10nDescription=` key of ours, show messages.
- **A default and a choice cannot be told apart** (`Settings::ruleset`'s
  comment). The levels lean on "different from the default" (Basic's
  count of changes, the hidden screen's marks); a person who chose the
  default counts as unchanged, which is what they would expect.

## 2. The two levels

### 2.1 The rule

An option, a word or a detail is **Basic** when all three hold:

1. Someone who has never played a rhythm game can tell from its name
   and one plain sentence what it changes.
2. They could want to change it, and they can see, hear or feel the
   change in the game.
3. A wrong value cannot quietly make the game worse in a way they
   cannot trace back (a hand-set offset, a poll rate).

Whatever the three say, these are **always Basic**: privacy and
consent (usage statistics, error reports, the privacy note, Twitch
access, the emote providers), resets and removing what one added, the
volume, the language, accessibility (reduced motion, the cursor's size),
controls and bindings, calibration itself.

It is **Advanced** when any of these holds:

- it names a concept of the genre or of another game (X-mod, Sudden+,
  Boos, jacks, judge 4, MSD, a gauge's name);
- it moves judging or scoring away from the game's own (another
  ruleset, a fail type, a life or judge level);
- it tunes a mechanism by a number whose effect needs explaining (an
  offset by hand, a frame or a poll rate, a camera frame's width);
- it serves content brought from other games (a pump skin, StepMania's
  RandomMovies, the versions made from other games' charts);
- it is a finer control under a Basic one (a cover's height, the
  hand's frame).

It goes to the **hidden screen** when it is for developing or testing
the game, is an experiment not yet decided, or is a switch kept for a
few people (the watch-only link's Copy).

Tie-breakers: in doubt, an option goes to Advanced and is promoted later
(a Basic row is a promise to every player); but anything a person needs
to fix a problem stays Basic. The maintainer leaned this further on
2026-11-26: "I think we should lean into erring more towards marking a
simple option as advanced than marking a complex option as basic." So a
row stays Basic only where one is confident that a person new to rhythm
games understands its name and its one-line description without knowing
the genre, would plausibly want it, and cannot quietly make their game
worse or confusing with it; anything one hesitates on is Advanced. The
always-Basic list above stands. A readout (a judgment, a grade, a score)
is the same at both levels: it is what happened, not a word to choose.
A ruleset or a layout named by its own game's name is allowed at both
levels (as `AGENTS.md` allows it now); what Basic leaves out is the
genre's community vocabulary and the technical numbers.

### 2.2 Applied

(Before the maintainer's lean of 2026-11-26; section 9 has the rows as
leaned, 18 of them moved from Basic to Advanced.) The level column of
the tables in 1.2 applies the rule: 69 Basic, 53
Advanced, 4 hidden. By section (Basic of the whole): Scroll 2 of 4,
Notes 3 of 13, Rules 4 of 18, Timing 1 of 5, Sound 9 of 11, Display
21 of 33, Arrows 4 of 12 and the preview's selector, Controls 13 of 14,
Data 9 of 9, Songs 2 of 2, Sharing 0 of 4 (hidden).

The rows whose placement is a judgment call, for the maintainer to
check first: `turn` and `appearance` (classic modifiers on the prompt,
Advanced here), `cut`, `at_once` and `no_holds` (assists a beginner
wants, Basic), `assist_clap` (a learning aid under StepMania's name,
Basic with a plain name), `ghost` (Basic with a plain name),
`chart_ratings` (Advanced: Basic keeps the default's number),
`chat_emotes_from` (Basic, for privacy), `hand_layout` (Advanced).

A skin's parameter takes a level from its metrics (`Level=Basic`, our
extension, read by `ddi_noteskin::params`); without one it is Advanced,
so imported skins show their parameters at Advanced. An announcer's
tags and parameters are Advanced.

### 2.3 The toggle

(The maintainer chose a switch on 2026-11-26, "Show advanced options:
Off / On": section 9. The proposal as it was:) An ordinary row, first in the Interface section of section 3 (until
that exists, under Display's MENUS heading beside Language), and an item
in Options' More ("Show advanced options" / "Show basic options"), so a
site's instructions can say either way.

- **English draft**
  - Label: "Detail"
  - Choices: "Basic", "Advanced"
  - Description: "Basic shows the options most players need, in plain
    words. Advanced shows every option and more numbers, with the terms
    players of StepMania, ITGmania and Etterna know. Nothing about how
    you play changes."
- **Japanese draft** (unverified, by `locales/ja/GLOSSARY.md`)
  - Label: 「表示の詳しさ」
  - Choices: 「基本」「上級」
  - Description: 「基本では、多くのプレイヤーに必要なオプションだけを、
    わかりやすい言葉で表示します。上級では、すべてのオプションと細かい
    数値を、StepMania・ITGmania・Etternaのプレイヤーになじみのある用語で
    表示します。プレイの内容は変わりません。」

Other names weighed: "Options shown" (says too little: the words
outside Options change too), "Advanced options: On/Off" (an ordinary
switch, but "Advanced: Off" reads oddly when the words change too),
"Interface: Basic/Advanced" (clear, but the section is named Interface
already). "Detail" with its two choices reads right in a row and in
instructions ("set Detail to Advanced").

Flipping it rebuilds every screen in place, as a language change does
(`Effect::Language`, `Cx::rebuild_screens`), and keeps Options' place:
the focused row where it is still shown, else the toggle.

### 2.4 What changes when it flips

**Which options appear.** At Basic, Options and the prompt show the
Basic rows. Basic hides, never removes: every setting keeps its effect
whatever the level. Two ways to show that something is set:

- *Options* (recommended): each section at Basic ends with one row
  where it has Advanced rows changed from their defaults: "Changed in
  Advanced: 3", with **Reset them** (asked once, naming the count) and
  **Show** (sets Detail to Advanced and focuses the first of them). No
  jargon at Basic: the row counts, it does not name. Other way: the
  changed Advanced rows stay shown at Basic, marked; simpler, but
  brings the jargon back exactly for those who had it.
- *The start prompt* (recommended): an Advanced prompt row (Turn,
  Appearance, Lane cover) changed from its default stays on the prompt
  at Basic, since the prompt is about this play and a modifier in
  effect must be visible and undoable there.

"Changed" is "different from `Settings::default()`" row by row: the
model builds the default's rows once (`OptionsModel::new(Settings::default(),
world).data()`) and compares indices by id; device rows, skin and
announcer parameters compare with their declared defaults.

**Which words change: the mechanism.** Four ways, weighed:

| Way | How | Translators | The `qps-ploc` walk | Code |
|---|---|---|---|---|
| A. Two messages | `options-reverse-description` and `options-reverse-description-advanced`; the code picks | two entries apart; easy to change one and forget the other | both reached only if the walk runs at both levels | every call site picks by level |
| B. A `$level` selector | `{ $level -> [advanced] … *[basic] … }`, passed by the caller as `$platform` is | both wordings in one message | as A | every call site passes the level; every signature that varies changes |
| C. An attribute `.advanced` (recommended) | the message's value is Basic's; `.advanced` the genre's; the generated function returns the attribute where the level is Advanced and the message has one, as the language is chosen today, implicitly | both wordings in one entry, the attribute only where they differ | runs at both levels | no call site changes; `crates/l10n/build.rs` (which refuses attributes today, "the generated functions do not take yet"), `xtask l10n check` (a language gives `.advanced` exactly where English does), `ddi_l10n::set_level` beside `set_language` |
| D. An implicit `$level` | `ddi_l10n::format` adds `level` to every message's arguments | a selector inside any message, so half a sentence can vary | runs at both levels | breaks the build's rule that a message's variables are declared; invites building sentences from pieces |

C keeps whole sentences (the localization rule), costs translators
only the messages that differ, and needs no call site to know the
level. A review's hash already covers attributes (`xtask/src/l10n.rs`
hashes the serialized message), so a message given an `.advanced`
becomes unverified by itself. Japanese may make the two equal where its
words already say both.

```ftl
# Options → Play, Reverse's description.
options-reverse-description = Arrows move down to targets at the bottom.
    .advanced = Arrows scroll down to receptors at the bottom.
```

**Ten pairs** (Basic, then Advanced; the Advanced wording is today's
unless marked new):

| # | Message | Where | Basic | Advanced |
|---|---|---|---|---|
| 1 | `options-reverse-description` | Options, Play | Arrows move down to targets at the bottom. | Arrows scroll down to receptors at the bottom. |
| 2 | `options-speed-description` | Options, Play; the prompt | How fast the arrows move. Faster spreads them further apart, which can make busy songs easier to read. | (new) Scroll speed as a multiple of the chart's tempo (an X-mod): ×2.5 on a 150 BPM chart scrolls as 375. |
| 3 | `options-cut`, `-quarters`, `-eighths` | Options, Play | Fewer notes: All / On the beat / On and between beats | Notes: All / Quarters / Quarters and eighths |
| 4 | `options-ghost` | Options, Screen | Compare with your best | Ghost of your best |
| 5 | `options-field-filter` | Options, Backgrounds | Darken behind the arrows | Field filter |
| 6 | `results-mean-offset` | Results | Average timing | Mean offset |
| 7 | `select-radar-jackspeed`, `-chordjack` | Song select's radar | Repeats / Chord repeats | Jacks / Chordjacks |
| 8 | `select-radar-overall`, `-estimate-overall` | Song select's radar | Overall | MSD / DDI |
| 9 | `mods-cover-sudden`, `-hidden`, `-both` | The prompt's modifiers line | cover (incoming) 30% | sudden+ 30% |
| 10 | `room-rules-boos` | A room's Rules | Stray presses | Boos |

More of the same kind, for the stage that writes them: the
results' "Offsets over the song" (Basic "Timing through the song"),
calibration's "stops once it converges" ("stops once it is sure"), the
visual and audio offsets' names ("Picture delay", "Sound delay"), the
radar's other skill names, Groove's five, the Turn and Appearance
choices on the prompt, "Assist clap" ("Clap on every note").

**Which details show outside Options.**

| Place | Basic | Advanced |
|---|---|---|
| Song select's number | the rating chosen, whole | MSD to a tenth where shown (today's `meter_text_fine`) |
| Song select's radar | the shape and plain names, no numbers | today's: names and numbers |
| The prompt | Basic rows, and changed Advanced ones | every prompt row |
| The HUD | identical (its options decide) | identical |
| Results | grade, score or percent, tiers, max combo, early and late, accuracy, combo score, the next grade's line, the Life panel, the Timing histogram without σ, the notes | today's: also Offsets over the song, By beat, σ, the mean offset, the offset editor |
| The song's offset editor | shown only where the song has an offset already or the suggestion is large (open question 7) | always, as today |
| Calibration's page | the three tests in plain words and "Last test"; the current devices' result in a sentence | today's: the about paragraph, every device's offset in ms, the defaults, Reset offsets |
| Rulesets by name | DDI's own rows only; a ruleset's name where a readout gives it (the rejudged note, the room's note) | every ruleset |
| Judgment windows in ms | shown nowhere | as today (descriptions; the debug overlay) |
| The import dialog | Details for pack authors hidden | shown |

**What is the same at both levels.** Everything a play does: judging,
scoring, what is kept, the bests, the replays; the screens and their
order, the routes, keys, controller and touch; the HUD; the readouts;
rooms' rules and what they decide.

### 2.5 Per device, the first run, and those who play already

- **Per device.** The settings are kept per browser profile and per
  desktop data folder, with no sync, so the level is per device as
  everything else is. Nothing to decide.
- **The first run.** Three ways:
  - start Basic, no question (recommended): the start menu stays as it
    is, the first screens are readied before the loader fades
    (`AGENTS.md`, "Deployment") and a dialog would come before the game;
  - one skippable question at the first start ("Have you played games
    like StepMania, ITGmania or Etterna?"): quick, but one more thing
    before the first song, and on the web the loader's fade would
    reveal a dialog;
  - offer it where the person showed they know the genre (recommended
    with the first): desktop's first start already offers other games'
    song folders (`folders_offer.rs`, StepMania 5, ITGmania, OutFox);
    after "Add them", one line in song select: "You play other dance
    games: Options → Interface → Show advanced options uses their
    terms." The
    web's Add songs of a StepMania pack could do the same once.
- **Those who play already.** Their settings were stored before the
  level existed. Recommended: a settings migration with its own mark,
  as the moves before it (`ratings_moved`): settings with any Advanced
  row changed from its default start at Advanced; the rest at Basic.
  The maintainer and testers keep everything; a casual player meets
  Basic once. Other way: everyone at Basic, told once.

### 2.6 Places: Basic forms or Advanced only

| Place | Recommended | Why |
|---|---|---|
| Rooms | the same at both levels, words only (pair 10) | a room's rules are everyone's; a member must see what the host set |
| The chart editor | the same at both levels; its entry ("Edit chart", "New song from a music file") at both | an authoring tool whose words are its file format's; hiding it hides a feature, and a Basic form would be a second editor |
| The announcer studio | the same at both levels | already plain, with its own Advanced fold |
| Calibration | a Basic form (2.4) | everyone may need it; its numbers are for the few |
| The import dialog | the same, Details for pack authors at Advanced | |
| Plugins (desktop) | Advanced only (section 6) | |
| The hidden screen | neither (section 5) | |

### 2.7 Today's defaults that assume knowledge

Not changed by this plan; listed for the maintainer:

- Speed ×2.5, an X-mod whose description speaks of "the chart's tempo".
- The chart's number is the DDI estimate, and the radar always shows
  Etterna's skillset names.
- DDI's judgment words in English, twelve of them (Absolute, Awesome,
  Amazing, Fantastic, Glorious…), early and late told apart by word.
- The score display is the sum (about 7,060,000 for 1,000 notes).
- Without center versions are listed where missing (pump charts turned
  into Single for everyone, marked "Without center"), and both
  conversions are on.
- Practice is off: an empty life ends the play, for a first-time player
  too.
- Controllers polled every millisecond; receptor snap on (invisible,
  right).
- The announcer, the dancing hand, the generated background and the
  start countdown are on (plain, fine).

### 2.8 The convention in `AGENTS.md`, reworded (a proposal)

Today: "UI text avoids jargon from specific games except where naming a
ruleset or a layout by StepMania's own name for its game". Proposed,
once the levels exist:

> UI text at the Basic level uses no terms of the genre's community or
> of other games (X-mod, Sudden+, MSD, jacks, Boos, judge 4) and no
> technical numbers, except a ruleset, a layout or a file format named
> by its own game's name. Such terms are the Advanced level's: on a row
> the levels show at Advanced only, or as a message's `.advanced`
> wording (`locales/README.md`), using the names players of StepMania,
> ITGmania and Etterna know.

## 3. The hierarchy

### 3.1 Today

| Section | Rows | What is in it |
|---|---|---|
| Scroll | 4 | speed and how notes move |
| Notes | 11, 13 with covers | per-play modifiers, assists, and what the song list offers (versions, conversions) |
| Rules | 11 under DDI, 17 otherwise | rulesets, DDI's, StepMania's, Dancing☆Onigiri's, judgment words, score display, kept plays |
| Timing | 3, and 2 a device | calibration, offsets, devices |
| Sound | 6 to 11 | volume, sounds, the announcer |
| Display | 28, 33 with the chat and the hand | the field's place, HUD parts, opponents, Twitch chat, the hand, backgrounds, the menus' language and motion, the cursor, the countdown, chart ratings, graphics, debug |
| Arrows | 8 with Infinito | the skins and their parameters |
| Controls | 7, a row a lane, 5 a controller | bindings, touch, controllers |
| Data | 9 | the history, resets, room songs ahead, Twitch access, privacy |
| Songs | desktop | song folders |
| Sharing | hidden switch | the uploader |

What goes wrong: Display is eight topics in one list; the song list's
settings sit in Notes (versions) and Display (chart ratings, countdown);
judgment words and score display, which only change what is drawn, sit
in Rules; Room songs ahead sits in Data; the language is under a heading
halfway down Display; the hand's five rows are among the HUD's.

### 3.2 Principles

- **Where a person looks.** By what they see change: the play (speed,
  assists), the arrows, the screen around them, the background, the
  sounds, the menus. Rules, timing and data are their own places.
- **Scope.** Per play (the prompt's rows: chosen per song, saved as
  default), per device (offsets, graphics, touch size, poll rate, room
  songs ahead's device default), per skin (parameters), per song (its
  offset, on the results), per room (the room's rules, never Options).
  The section says where it applies in its first line where that is
  not obvious ("This device only").
- **The prompt.** The prompt keeps the per-play rows. Proposed
  addition at both levels: "Fewer notes" (`cut`), an assist chosen song
  by song.
- **The same sections at both levels.** A path in instructions stays
  true at either level; a section with no Basic row is Advanced only.
- **Two levels deep.** Sections and headings, as now; the choosers
  (section 4) are the only thing that opens over a row.

### 3.3 The proposed tree

Advanced (13 on desktop, 12 on the web); Basic shows the rows marked B.

1. **Play** (per play; the prompt's rows come from here)
   - B Speed, Reverse; A Charts with their own speed, Scroll action,
     Turn, Appearance, Lane cover (and its heights)
   - EASIER: B Fewer notes, At once, No holds; A No stretch
2. **Arrows** (how the notes look; the preview's home)
   - B Arrows (the chooser, 4.4), Note colors, Explosions; A
     Infinito's other parameters, Pump arrows and theirs; B Remove
3. **Screen** (what play draws around the notes)
   - B Field position, Judgment words, Score display, Compare with your
     best, Lyrics; A Timing error of each hit, Receptor snap
   - DANCING HAND: B Dancing hand; A Field + hand layout, hand frame
     width and height
4. **Backgrounds**
   - B Background brightness, Darken behind the arrows, Background
     videos, Generated background, Generated colors; A Random movies,
     Over song backgrounds, Background frame
5. **Rules**
   - B Timing difficulty, Practice; A Boos, Rules for each chart,
     Ruleset, StepMania's rows, Dancing☆Onigiri's rows, Kept plays
6. **Timing**
   - B Calibrate, and this device's result in a sentence (new); A
     Default audio and visual offsets, known devices
7. **Sound**
   - B Volume, Sample, Clap on every note, Mine sound, Announcer, its
     language and volume, Your own announcer; A the pack's tags and
     parameters
8. **Controls** (as today)
   - B everything; A Poll every millisecond
9. **Song list**
   - B Start countdown, Song folders (desktop); A Chart ratings,
     Without onigiri, Without center, Pump on 5 keys, 5 keys on Pump
10. **Multiplayer**
    - B Opponents' fields, Dancing hand in multiplayer, Room songs
      ahead, Twitch chat in rooms and its four rows
11. **Interface**
    - B Show advanced options (the toggle), Language, Reduced motion, Cursor, Cursor
      size
    - TROUBLESHOOTING: A Graphics (web), Debug overlay, Autoplay demo,
      Experimental settings (section 5, once used)
12. **Data and privacy**
    - B Play history, Twitch access, Privacy note, Terms of use (round
      TU2, 2026-11-27), Send usage statistics, Send error reports,
      Settings, Imported songs (or Song folders), Everything
13. **Plugins** (desktop, Advanced only; section 6; built 2026-11-28,
    section 13)

Sharing, today a section behind its switch, becomes the hidden
screen's switch; while it is on, its four rows show at the end of Data
and privacy at Advanced.

Basic, as a person sees it on the web: Play (5 rows), Arrows (3 with
Infinito), Screen (6), Backgrounds (5), Rules (2), Timing (2), Sound
(8), Controls (7 and a row a lane, more with controllers), Song list
(1), Multiplayer (4, 8 with the chat), Interface (5), Data and privacy
(9): about 60 rows against today's 90 or so shown at once.

### 3.4 What moves

| Row | From | To |
|---|---|---|
| `speed`, `speed_source`, `reverse`, `scroll_action` | Scroll | Play |
| `turn`, `appearance`, `lane_cover`, heights, `cut`, `at_once`, `no_holds`, `no_stretch` | Notes | Play |
| `simplify_onigiri`, `simplify_center`, `convert_*` | Notes | Song list |
| `ddi.words`, `ddi.score` | Rules | Screen |
| `field_place`, `show_deltas`, `ghost`, `receptor_snap`, `lyrics`, the hand's five | Display | Screen |
| `bg_brightness`, `video`, `random_movies`, `generated_*`, `background_frame`, `field_filter` | Display | Backgrounds |
| `opponent_fields`, `twitch_chat` and the chat's four, `dancing_hand_multiplayer` | Display | Multiplayer |
| `room_ahead` | Data | Multiplayer |
| `language`, `reduced_motion`, `cursor_style`, `cursor_size` | Display | Interface |
| `graphics`, `debug`, `demo` | Display | Interface, Troubleshooting |
| `start_countdown`, `chart_ratings` | Display | Song list |
| `folders.*` | Songs (desktop) | Song list |
| `share.*` | Sharing | Data and privacy, behind the switch |

Sections Scroll, Notes, Display and Songs go; their ids are kept as
aliases for a saved position (`OptionsScreen::with_position` by section
id) and for tests.

### 3.5 What the options model lacks

1. **A level per row** (`OptionDef::level`), per skin parameter (the
   metrics key) and per announcer parameter; `OptionsModel::data` and
   `prompt_rows` filter by it.
2. **A default per row**, to count and mark what is changed:
   `OptionDef::default: Option<usize>`, from `Settings::default()` or a
   declared default.
3. **A presentation per row**: `OptionDef::chooser: Option<Chooser>`
   (which tiles, section 4); Left and Right still step the row, Enter or
   a tap opens the chooser.
4. **Prompt rows by id**, not by section: `prompt_rows` takes the
   Scroll, Notes and Arrows sections today.
5. **Section ids that can change**: they are the English names, used by
   the saved position and the tests; aliases for the old ones.
6. **Room for explaining**: one sentence a row, the panel sized for the
   longest (`desc_height`); rules that need a paragraph and an example
   ("explained", 4.1) need a second line of text or a fold in the
   description panel.
7. **Search**: none; not proposed now (Advanced's 120-odd rows in 13
   sections are findable; revisit with plugins' growth).
8. **Messages that name places**: about 20 and the privacy note
   ("Options → Data → …") must follow the tree (stage 3).
9. **Rooms' dialogs** keep their own rows; only their words take the
   level.

## 4. Choices side by side

### 4.1 Sorting the options

| How a choice is best shown | Options |
|---|---|
| **The live field preview is enough** (one value at a time, the change visible at once) | Speed, Reverse, Turn, Fewer notes, At once, No holds, No stretch, the covers' heights, Field position, Timing error, Score display, Compare with your best, Receptor snap, Explosions and Infinito's other toggles, Background brightness alone |
| **Side by side, before picking** (the look matters most, and a moving preview of one choice at a time hides the comparison) | Arrows (noteskin), Note colors, Pump arrows, Appearance, Lane cover mode, Darken behind the arrows with Background brightness, Background frame, Generated background and its colors, Judgment words, Cursor, Touch controls (style, extra button, size), Opponents' fields, Chat style, Field + hand layout |
| **Heard** | Volume (the sample), Clap on every note, Mine sound, Announcer, its language and tags (a line said per choice) |
| **Felt: a try-it strip** (playing a few seconds yourself) | Speed between two values, Timing difficulty, Scroll action, offsets (calibration is the existing form) |
| **Explained rather than shown** (a sentence and an example) | Rulesets and Rules for each chart, Fail, Life, Judge, Battery, DDR's gauges, Dancing☆Onigiri's rows, Boos, Practice, Holds, Chart ratings, the versions and conversions (what the song list gains), Kept plays, Room songs ahead, Usage statistics, Error reports, Video's Automatic |
| **Nothing to show** | Language, Start countdown, bindings, Graphics, Debug overlay, the resets |

### 4.2 What it costs to draw

What exists:

- **The field preview** (`ddi_render::field_preview::FieldPreview`)
  owns a whole `Renderer` (its pipelines, its HUD text atlas, a plate
  for the background), plays the demo chart with the options and draws
  it, HUD and all, into a texture the 2D pass shows; it can seek to a
  time and draw that frame (its snapshots); one is made for the app and,
  on the web, outlives the pages. Its skin is readied as a play's,
  through the shared skin cache, one load of a skin at a time.
- **Miniatures** (`scene::Miniature`): the renderer already draws up to
  72 small fields in two runs, with the play's one noteskin and note
  colors and no Lua per field.
- **The skin preview** (`RenderOptions::preview`, `#/skin-preview`):
  a skin's elements alone at a given geometry.
- **Generated stills** (`ddi_shell::generative::Stills`): the generated
  background's frame at a song second, one source at a time; it needs
  the music's analysis.
- **The 2D pass** draws images, text and quads cheaply: the touch
  glyphs' atlas, the cursors' SVG, the HUD's faces.

Four ways to draw N tiles:

| Way | Cost | Fits |
|---|---|---|
| N live previews | N renderers, N skin loads, N targets each frame; not measured, too heavy for a phone or WebGL2 | none |
| One preview, stills (recommended) | each choice drawn once by the existing preview (ready the choice, seek to a fixed demo time, copy the frame into a painter texture), cached for the session; the focused tile live in the preview itself; memory a small texture a tile (9 tiles of 160×240 at 4 bytes: about 1.4 MB) | anything the field preview draws: skins, their parameters, appearance, covers |
| Miniatures | N live small fields in one renderer, one skin, one set of note colors | choices that change where notes are drawn (Appearance, Lane cover), to verify |
| The 2D pass alone | quads, images and text | judgment words, the cursor, touch controls, darkening composed over one shared still |

On WebGL2 and a phone, stills cost a render each when the chooser
opens (then nothing), and the skin loads, which are the slow part:
Infinito's SVG drawings go through the SVG worker on the web. Tiles
fill in as they are drawn, each showing its name meanwhile.

### 4.3 The chooser

One generic dialog in `ddi_ui`, opened by Enter, Start or a tap on a
row that has one (Left and Right still step the row in place):

- A grid of tiles, the chosen one marked, focus on it at first; the
  arrows, a pad's directions and the shoulders move; Enter, Start or a
  tap picks and closes; Back or a tap outside closes without a change.
- The focused tile is shown live in the field preview's panel (the
  preview follows the focused choice while the chooser is open, and
  returns to the setting when it closes without a pick).
- Each tile's name under it (a message, or data for a skin's or a
  pack's name); a one-line note where a choice needs one.
- Wide screen: the grid over the rows' area, the preview panel beside
  it as now. Sideways phone: the grid over the rows, the preview to its
  right. Upright phone: two columns, scrolled, the preview at the
  bottom as now.
- Reduced motion: stills only, the preview as it is today.
- It joins the `qps-ploc` walk and the controller reachability rules
  (`docs/plans/controller-hints.md`).

### 4.4 The first five

Chosen for the visual mattering most, for being at Basic, and for
building on what exists, one at a time.

**1. Arrows** (the `noteskin` row; later the prompt's).

- Tiles: one a skin offered for the style shown: Infinito first, the
  eight other bundled ones (Alpha-Arrows, CF_ALLOY, CF_CHROME,
  CF_VIBRANT, Dake, DanOni, Delta, Peters-DDR), then imported or song
  folders' ones; today nine on a fresh web profile.
- Each tile: the style's receptors (Single: Left, Down, Up, Right) and
  one tap below each, a quarter of a beat before the receptors, on the
  preview's plate at the background brightness chosen, drawn by the
  field preview with that skin and the player's parameters for it,
  frozen at a fixed demo time; the skin's name under it, its credit
  line small (from the bundled index's `credit`, "shakesoda · CC BY
  3.0") at Advanced; "Imported" for one the player added.
- Tile size: 180×200 virtual px, four columns on a wide screen (three
  rows show nine).
- The focused tile live in the preview panel, with the demo's holds,
  mines and hit effects.
- Cost: one skin load and one render a tile, sequential, through the
  shared skin cache; stills kept for the session by (skin key, style,
  parameters, Reverse).
- New: the chooser, `OptionDef::chooser`, a stills service in
  `ddi_shell` over the field preview for both shells.

**2. Note colors** (Infinito's `Colors`; any skin's Choice parameter
that declares `Preview=Tiles` in its metrics, our extension: Peters-DDR's
Colors next).

- Tiles: Vivid, Rainbow, Flat.
- Each tile: four lanes with a run of notes at different timings
  (a quarter, an eighth, a sixteenth, a triplet), so the color by
  timing reads, no receptors, frozen mid-cycle; the choice's label (the
  skin's word, data).
- Size: three tiles side by side, 220×260 each.
- Focused live in the preview.
- Cost: Infinito readied three times with each value (the parameter is
  part of what a skin is readied with); three stills.

**3. Behind the field** (one chooser for `field_filter` and
`bg_brightness`, opened from either row).

- Two strips: Background brightness (Off, 20, 40, 60, 100%) above,
  Darken behind the arrows (Off, 40, 60, 80%) below; the pair chosen
  marked in each.
- Each tile: the same picture (the song last chosen in song select's
  background if known, else a bundled song's), at that brightness,
  with the filter's band over the lanes and one shared still of the
  field over it: one field still, composed nine times by the 2D pass.
- The large preview shows the pair focused, live.
- Cost: one field still and one picture; the rest is the painter's.

**4. Judgment words** (`ddi.words`).

- Tiles: English, each other language (日本語 today), Same as game
  language.
- Each tile: DDI's words stacked in their tier colors (the DDI palette,
  `rules::colors::DDI`) as the HUD draws them, in its judgment face:
  Absolute, then Awesome and Amazing side by side (early, late), down to
  Too early and Too late and Miss; the language's name above.
- No field: the 2D pass and the HUD's faces; the Japanese bold face is
  fetched on the web where the menus speak another language (as
  `RunRasterizer::words_language` does for play).
- Size: one column a choice, the full height of the rows' area.

**5. Touch controls** (`touch_controls`, with `touch_hand` and
`touch_size` inside it).

- Tiles: Buttons, Pad, Columns (old).
- Each tile: a frame of this device's screen shape, small, with the
  style's receptors where play puts them and the controls as play draws
  them (`touch_controls::place`, the glyph atlas `ddi:touch-glyphs`);
  Double shows two pads.
- Under the tiles: Extra button (left, right; where the style has an
  odd number of lanes) and Size (Smaller, Standard, Larger), changing
  the tiles as they change.
- No field and no renderer: pure placement and the 2D pass.
- Shown from Controls at both levels; on a device that is not touched
  it still opens, framed as a phone held upright.

### 4.5 The rest, a line each

- **Generated background**: five tiles (Off and the four looks) as
  stills at one moment of a bundled song, the focused one live; needs
  `Stills` to hold several sources and a music analysis in Options (the
  volume sample decodes a song's preview already; to measure).
- **Generated colors**: five tiles of the chosen look in each palette;
  as above.
- **Cursor**: three tiles of the cursors' art at the size chosen, the
  Infinito cursor charging; System drawn as a plain outline with "Your
  system's pointer".
- **Appearance and Lane cover**: live miniatures in one renderer (to
  verify), or stills at three moments.
- **Background frame**: four tiles of one movie still fitted each way.
- **Opponents' fields**: two tiles drawing eight and twenty miniatures
  beside a field, as stills.
- **Chat style**: two short loops of the scripted chat's emotes.
- **Field + hand layout**: seven small frames of the field and the
  hand's place, drawn as boxes.
- **Pump arrows**: as Arrows, on Pump single.

Every line of this list is built (rounds CH5 and ST5; the table in
section 20 and section 25 say how each came out).

## 5. The hidden settings screen

**What it is for**: switches for developing and testing the game,
experiments not yet decided, and the few kept for a few people (today's
hidden settings), and those address parameters that would be saner as
switches the person sets on the screen. **What it is not**: a second
Options. Nothing a player needs is only there; an entry that proves
itself becomes an Options row and leaves.

**Its name**: "Experimental settings" (「実験的な設定」).

**How it is reached**, three ways weighed:

| Way | For | Against |
|---|---|---|
| A typed address and a flag: `#/experimental` on the web, `--screen experimental` on desktop | as `about:config`; never met by accident; easy to give a tester | a person who used it once must remember the address |
| A gesture (the header's wordmark pressed five times) | needs nothing typed, works on a phone | undiscoverable for testers too; met by accident on touch |
| A row at the very end of Advanced Options | findable | not hidden; it invites everyone in |

Recommended: the address and the flag, and once the screen has been
opened on this device or any entry differs from its default, a row at
the end of Advanced Options' Troubleshooting, "Experimental settings…",
so a person finds their way back and sees that something is set. The
row goes when every entry is back at its default and the person resets
it ("Forget this screen").

**An entry** is a key (`rooms.rules_first`), a type (on/off, a choice,
a number in a range, text), a default, a scope (stored, or this session
only), the platforms it exists on, and one line of what it does. The
entries are written in one data file (`crates/ui/src/state/experimental.toml`),
read at build time into a table, each bound in code to a `Settings`
field or to a new `Settings::experiments` map (values at their default
not kept, as skins' parameters are).

**Language**: the entries' keys and lines are English data from that
file; the screen's frame is messages in every language (its title, the
warning, the search field, "Changed", "This session only", "Reset",
"Reset all", "Not on this platform"). That fits the rules as they
stand: what is not ours to translate is data and comes from a file, as
the announcer examples' text does (`announcer/examples.toml`), so the
check's lint (no literal handed to `UiText::data`) holds, and the walk
reads it as data. It is a decision to record (open question 11): these
lines are for developers and testers, and translating them would cost
every entry a message in every language.

**The page**: a page (`PageScreen`) with the warning first ("These
switches are for testing the game. They can break things, and they
change or go away without notice."), a search field filtering keys and
lines (free text needs a keyboard, as elsewhere; a controller scrolls),
the entries grouped (Rooms, Video, Frames, Testing), each with its key,
its control, its line, a mark where it differs from its default and a
Reset; "Reset all" at the end. A session entry says so and shows a
value an address gave ("from the address"). Changes take effect as
Options' do, saved at once where stored. Reset settings in Options
resets stored entries too (they are settings).

**The addresses stay as they are.** Round HY made every address
parameter last the page or the tab and never be stored, because a link
from a stranger could change a player's settings. The screen does not
undo that: an address still never writes a stored setting; a person on
the screen can set a stored switch themselves.

**Day one**:

| Key | Type | Default | Today | Scope | Platforms |
|---|---|---|---|---|---|
| `share.uploader` | on/off | off | `Settings::sharing`; `--sharing`, `#/?share=1` | stored | both |
| `rooms.rules_first` | on/off | off | `multiplayer_rules_first`; `--mp-rules-first`, `mprules` | stored | both |
| `rooms.watch_link` | on/off | off | `multiplayer_watch_link`; `--mp-watch-link`, `mpwatchlink` | stored | both |
| `results.panels` | Overview, Timing, Song | Overview | `results_panels`, no picker | stored | both |
| `touch.look` | glass, mat, glyphs | the default | `touchlook=`, `DDI_TOUCH_LOOK` | stored | both |
| `language.pseudo` | on/off | off | `lang=qps-ploc`, `--lang` | stored (offers the pseudo-languages in Language) | both |
| `rooms.practice_cpus` | number 0–128 | 0 | `mpcpus`, `--mp-dev-cpus` | session | both |
| `rooms.dev_mines` | number (a beat) | none | `mpdevmines`, `--mp-dev-mines` | session | both |
| `chat.script` | text | none | `mpfakechat`, `--mp-dev-chat` | session | both |
| `perf.record` | on/off | off | `perf=1` | session | web |
| `ratings.slow_ms` | number | 0 | `msdslow` | session | web |
| `play.load_ms` | number 0–50 | 0 | `load=`, `--load-ms` | session | both |
| `pacing.mode` | block, late | as now | `--pacing` | stored | desktop |
| `pacing.in_flight` | 1, 2 | as now | `--in-flight` | stored | desktop |
| `video.decoder` | auto, software, the OS's | auto | `DDI_VIDEO_DECODER` | stored | desktop |
| `video.planes` | copy, metal | copy | `DDI_VIDEO_PLANES` (a build with `video-metal`) | stored | macOS |

Not on it: the fake rooms (`mpfakeroom` and the rest), `auto`, `bias`,
`slow`, `gfx` (Graphics is an Advanced row), and the script switches:
they are test drivers, kept in addresses and scripts.

## 6. Plugins' place

- **The Plugins page** ([source-plugins.md](source-plugins.md),
  section 6): a section of Options on desktop, after Data and privacy,
  shown at Advanced only: the sentence of its section 3, the list with
  switches, details with the digest, Remove, "Add plugin…".
- **What a Basic player sees of sources**: Find songs with "This
  computer", which is built in and Basic. A plugin switched on at
  Advanced keeps its source in Find songs at Basic (hiding a source
  someone chose would make their songs vanish from a search); turning
  plugins on or off is Advanced.
- **The path from a site's instructions**: "Open Options. In Interface,
  turn Show advanced options On. Open Plugins and choose Add plugin…". Or
  Options' More: "Show advanced options".
- **Until the levels exist**, the source plugins plan's interim stands
  (the page shows once the plugins folder holds a plugin); the hidden
  screen is not needed for plugins, since Advanced is an ordinary
  choice.

## 7. Stages

Each useful alone and small; the first is what plugins wait for.

| Stage | What | Needs decided | Size |
|---|---|---|---|
| 1 | The level: `Settings::detail` (Basic by default) and its migration mark; the Detail row (under Display's MENUS until stage 3) and Options' More item; `OptionDef::level` and `default`; Basic's filter in `OptionsModel::data` and `prompt_rows`; each section's "Changed in Advanced" row with Reset and Show; changed Advanced rows kept on the prompt; skin parameters' `Level=`; the walk at both levels; tests that every row has a level and that a hidden row keeps its effect | the rule and the level table (2.2), the toggle's name and place, those who play already, the first run | small to medium |
| 2 | The words: attributes in `crates/l10n/build.rs`, `ddi_l10n::set_level`, the check's parity rule, `locales/README.md`; the ten pairs in English and Japanese; the details of 2.4 (radar numbers, results' panels, calibration's page, the offset editor) | the mechanism, the pairs' wording, Basic's results | medium |
| 3 | The hierarchy: the new sections and their ids with aliases, rows moved, `prompt_rows` by id, the messages naming places and the privacy note's page, `AGENTS.md` and the verify skill's paths | the tree | medium |
| 4 | The hidden screen: the entries' file and table, the page, `#/experimental` and `--screen experimental`, the row once used, the day-one entries, Sharing behind its switch in Data and privacy | how it is reached, the day-one list, English-only entries | small to medium |
| 5 | The chooser and the stills service, with Arrows | the five | medium |
| 6… | Note colors, Behind the field, Judgment words, Touch controls, one each; then the rest of 4.5 one option at a time | each one's tiles | small each |

Source plugins' stage 4 (the Plugins page) lands at Advanced any time
after stage 1.

## 8. Open questions for the maintainer

In the order they block work.

1. **The rule, and the level of each row** (blocks stage 1). The rule
   of 2.1 and the table of 1.2; first the judgment calls of 2.2.
   - **Answered 2026-11-26**: "I think we should lean into erring more
     towards marking a simple option as advanced than marking a complex
     option as basic." Applied in section 9; the rows' table for the
     maintainer to mark up is generated by `options_levels`'
     `rows_table`.
   - **Recommended**: as written; Turn and Appearance Advanced,
     Fewer notes, At once and No holds Basic.
2. **The toggle's name and place** (blocks stage 1).
   - **Answered 2026-11-26**: "I want the toggle to read something to
     the tone of 'Enable advanced options: On / Off'." Built as "Show
     advanced options: Off / On" (section 9).
   - **Recommended**: "Detail: Basic / Advanced" (「表示の詳しさ：基本／
     上級」), first in Interface, and Options' More. Others: "Options
     shown", "Advanced options: On/Off".
3. **Those who play already** (blocks stage 1).
   - **Recommended**: Advanced where any Advanced row differs from its
     default, else Basic; once, with a mark. Other: everyone Basic.
4. **The first run** (blocks stage 1).
   - **Recommended**: start Basic with no question; after desktop's
     folders offer is accepted, one line suggesting Advanced. Other: a
     skippable first question.
5. **What Basic shows of Advanced settings in effect** (blocks stage 1).
   - **Recommended**: a counting row a section with Reset and Show;
     changed Advanced rows stay on the prompt. Other: changed rows stay
     shown at Basic, marked.
6. **The wording mechanism** (blocks stage 2).
   - **Recommended**: the `.advanced` attribute (C). Others: two
     messages (A), a `$level` selector (B).
7. **Basic's results and the offset editor** (blocks stage 2).
   - **Recommended**: no σ, By beat or Offsets over the song at Basic;
     the offset editor only where the song has an offset or the
     suggestion passes 15 ms, worded plainly ("This song's notes seemed
     18 ms late. Fix it for this song"). Other: the editor at Advanced
     only.
8. **Rooms, the editor, the studio and calibration** (blocks stage 2).
   - **Recommended**: rooms, the editor and the studio the same at both
     levels (rooms' words only); calibration with a Basic form.
9. **The tree** (blocks stage 3).
   - **Recommended**: section 3.3; with "Fewer notes" added to the
     prompt.
   - **Built on the recommendation, 2026-11-27** (section 11), the
     maintainer's answer still to come.
10. **How the hidden screen is reached** (blocks stage 4).
    - **Recommended**: `#/experimental` and `--screen experimental`, and
      a row in Advanced's Troubleshooting once used.
11. **English-only entries** (blocks stage 4).
    - **Recommended**: the entries' lines as English data from a file,
      the frame translated; recorded in `locales/README.md`.
12. **The day-one entries, and which become stored** (blocks stage 4).
    - **Recommended**: the table of section 5; the three hidden switches
      and the desktop's pacing and video switches stored, the testing
      ones for the session.
13. **The first five choosers** (blocks stage 5).
    - **Recommended**: Arrows, Note colors, Behind the field, Judgment
      words, Touch controls; then Generated background and Cursor.
14. **Plugins at Basic** (blocks source plugins' stage 4 only in its
    wording).
    - **Recommended**: the Plugins page at Advanced; a switched-on
      plugin's source stays in Find songs at Basic; "This computer"
      Basic.
15. **`AGENTS.md`'s convention** (with stage 2).
    - **Recommended**: the wording of 2.8.
16. **Small things found** (any time): the Graphics row and "On
    WebGL2" on desktop; the unused skill radar messages; Infinito's
    parameters as messages (1.7).

## 9. Stage 1 as built (2026-11-26)

The maintainer approved starting stage 1 before going through section
8. It rests on the plan's recommendations for the questions that block
it, each kept in one place so that an answer is applied there; the
answers to questions 1 and 2 came the same day and are applied (below,
"The switch and the lean"):

| Question | What was built | Where to change it |
|---|---|---|
| 1, the rule and each row's level | the levels of section 1.2's tables leaned toward Advanced by the maintainer's answer: Turn, Appearance and Lane cover Advanced, and since the answer Notes, At once and No holds too, with 15 other rows (below) | `crates/ui/src/screens/options_levels.rs`, `LEVELS`: one entry a row or a family of rows (an id ending in `.`); a row not in it is Advanced, and a test holds every row the model makes to an entry |
| 2, the toggle's name and place | by the maintainer's answer, a switch: "Show advanced options: Off / On" (「上級オプションを表示：オフ／オン」, a draft), Off by default, under Display's MENUS heading before Language until stage 3 makes Interface; and Options' More, "Show advanced options" / "Hide advanced options" | `SHOW_ADVANCED_PLACE` (the section and the row it comes before; since stage 3 the tree's table, `options_tree::TREE`, first in Interface); the words are `options-show-advanced*`, `options-more-show-advanced`, `options-more-hide-advanced`, `options-advanced-changed*` |
| 3, those who play already | settings stored before the level start at Advanced where an Advanced row differs from its default, else Basic; decided once at load, marked `level_decided` | `options_levels::advanced_in_effect`, called by `Settings::load` |
| 4, the first run | Basic, nothing asked | `Settings::default().level` |
| 5, Basic's view of Advanced settings in effect | each section at Basic ends with "Advanced changes: N", Reset them (asked once, naming the count and the section) and Show (Show advanced options On, focused on the first of them; lit first, so a press of Start shows rather than resets); a changed Advanced row stays on the start prompt | `options_model::basic_view`; `prompt_options::PlayOptions::rows` |

**What a person sees.** A new player (no stored settings) is at Basic.
A player whose settings were stored before is at Advanced if any of
these differ from the default (and sees exactly what they saw), else
at Basic: an Advanced row of Options (by its value against the default
settings', the rows shown only under another value too: StepMania's
rules under another ruleset, the covers' heights, the chat's rows), a
pump skin chosen, a skin's parameter (none is Basic since the lean), an
announcer's tag or parameter (its Language is Basic). Flipping the
switch, by its row or More's item, rebuilds Options in place: the
focused row where it still shows, else the nearest shown above it, else
below it; where its section is not shown at Basic (Notes), the first row
of the section in its place.

**Rows at each level** (a fresh profile, a controller-reading
platform, nothing connected; the switch counted in Display; `cargo test
-p ddi-ui --lib rows_per_section -- --ignored --nocapture`):

| Section | Basic as first built | Basic since the lean | Advanced |
|---|---|---|---|
| Scroll | 2 | 2 | 4 |
| Notes | 3 | 0 (left out) | 11 (13 with both covers) |
| Rules | 4 | 4 | 11 under DDI (17 under another ruleset) |
| Timing | 1 | 1 | 3, and 2 a known device |
| Sound | 7 | 5 | 7 (more with a pack's tags and parameters) |
| Display | 18 | 10 (11 with the chat) | 30 (35 with the chat and the hand's multiplayer row) |
| Arrows | 3 | 1 | 8 |
| Controls | 10 | 10 | 11 (with each controller's rows at both) |
| Data | 9 (8 on desktop) | 9 (8 on desktop) | 9 (8 on desktop) |
| Songs (desktop) | 2 | 2 | 2 |
| Total | 57 (58 on desktop) | 42 (43 on desktop) | 94 (95 on desktop) |

**Choices made beyond the plan, for the maintainer to check:**

- A known device's offset rows (Timing) have no default to count: their
  values are calibration's results, calibration is Basic, and every
  device gets a profile by playing; counting them would put every
  player who calibrated at Advanced and leave Timing's count lit for
  good. The default offsets for devices without a profile, set only by
  hand, count.
- Sharing's four rows (behind their hidden switch) show at both levels
  until the hidden screen (stage 4) takes them: hiding a section a
  person turned on by a switch would lose it.
- A section with no Basic row and nothing changed is left out at Basic
  (none today); with something changed it shows its count alone. The
  place for desktop's Plugins page is `World::sections`, sections a
  shell adds with their rows' levels; a test proves it with a
  test-only Advanced section.
- A skin's parameter is Basic where its metrics say `Level=Basic` (our
  extension, read by `ddi_noteskin::params`; `skin-parameters.md`):
  Infinito's Note colors and Explosions until the lean, then none, and
  Note colors again since 2026-11-27 (the maintainer: "Bring back the
  Note colors"; a look a newcomer enjoys choosing, as the radar stayed).
  A pump skin's are Advanced whatever they say, as its row is.
- "Changed" is row by row against `OptionDef::default`: the row's value
  under the default settings, or its declared default for a skin's and
  an announcer's parameters. Reset sets each changed Advanced row of the
  section to its default as its row would (so the field's place stays
  where Hand layout put it, as a change of that row leaves it).
- The start prompt's skin row on a pump layout is the pump skins' at
  Basic only where a pump skin is chosen (stored or for this play), else
  the arrows' row, which then draws the pump layouts.
- Settings reset ("Settings" in Data) puts the level back to Basic with
  everything else.

**Tests.** The level's own (`options_levels::tests`): every row has a
level; Basic hides and never removes (the setting still in effect,
stored, in the preview's settings; its count; Show; Reset asked and
done); headings carried to the next row shown; an Advanced-only
section; skins' parameters' levels and defaults; the decision for those
who play already, from stored blobs. The screen's: `options_tests::
show_advanced_flips_the_level_in_place` (the row, More's item, the count and
Show by Start). The prompt's: `prompt_options::tests::
basic_shows_its_rows_and_a_changed_advanced_one`. The `qps-ploc` walk
reads Options at both levels and the new confirmation. Tests that were
about rows rather than the level (the options model's and screen's
tests, the prompt's navigation, the developer sample `sample::options`,
which the theme's tests and the developer routes draw) keep today's
full view by setting Advanced in their helpers, so no drawn pin moved;
Basic has tests and pictures of its own.

**The switch and the lean (2026-11-26).** The maintainer's answers to
questions 1 and 2, applied before stage 1 reached any player (so no
settings needed moving again):

- *The words.* "I want the toggle to read something to the tone of
  'Enable advanced options: On / Off'." Options' On/Off rows are named
  either by a thing (Reverse, Lyrics, Practice) or by what the game does
  when On (Send usage statistics, Poll every millisecond), and no row
  says "Enable". A thing's name would read "Advanced options: Off",
  which says they are off, while they still apply; so the row says what
  On does: **"Show advanced options: Off / On"**, Off by default; its
  sentence "On, every option shows, including those for players who already know rhythm
  games. Off, only
  the options most players need; hidden ones still apply, and each
  section counts those changed."
  More's item says "Show advanced options" or "Hide advanced options";
  a section's count "Advanced changes: N" (Show, Reset them; short enough
  that a phone's row keeps the count beside its two buttons).
  Japanese drafts: 「上級オプションを表示」 (オフ／オン; as
  「タイミング誤差の表示」, short enough for a phone's row), More's
  「上級オプションを表示」／「上級オプションを非表示」, 「上級の変更：N件」.
  The setting is still the level (`Settings::level`, Basic and
  Advanced) and the code's row id
  `show_advanced`.
- *The lean.* Every row was gone through again (the table is printed by
  `options_levels`' `rows_table` test). 18 rows moved from Basic to
  Advanced, none the other way: Notes (`cut`, today's "Quarters"
  wording, and it marks plays assisted), At once, No holds (the genre's
  holds, rolls and jumps); Assist clap (StepMania's name), Mine sound (a
  newcomer knows no mine, and Off takes a warning away quietly); Field
  position, Opponents' fields (a performance knob), Chat style, Chatter
  names, Chat opacity, Dancing hand in multiplayer (finer controls under
  a Basic row), Ghost of your best ("ghost"), Background videos ("costs
  frames", "the decoder"; Automatic already handles a costly video),
  Generated background and Generated colors (looks a newcomer need not
  choose; Background brightness keeps the way to have none), Field
  filter (our jargon); Infinito's Note colors and Explosions (their
  words are a skin's English data: "timing-color families", "SVG
  flashes", so its metrics declare no `Level=Basic` now). Kept Basic
  with a reason each beyond the always-Basic list: Speed, Reverse,
  Timing difficulty, Practice, Score display, Judgment words, Announcer
  and its language and volume, Your own announcer, Twitch chat in rooms
  (the privacy note and Host options send players to it), Dancing hand,
  Lyrics, Background brightness, Start countdown, Arrows, Room songs
  ahead (data use).
- *What it makes awkward.* Notes has no Basic row and is left out at
  Basic unless something in it is changed: a newcomer's assists are
  Timing difficulty's Easy and Practice until stage 2's plain words
  ("Fewer notes") can bring Notes back. Arrows at Basic is one row.
  Calibration's page still tells a player to set an offset "by hand in
  the options" and to turn on "Timing error of each hit", Advanced rows
  since stage 1 (stage 2's calibration page). More players carry a
  hidden setting: the counts, the prompt's rule and the one-time
  placement read the same table, and the stored-settings tests have a
  case for each moved row.

**Not done in stage 1** (as the stages say): no wording changes (stage
2), no section moved (stage 3), nothing outside Options and the start
prompt (song select, the results, calibration: stage 2), no hidden
settings screen (stage 4), no choosers (stage 5). The import dialog's
"Details for pack authors" and a song's offset (the results) are
Advanced settings outside Options and are not counted.

## 10. Stage 2 as built (2026-11-26)

The words, on the plan's recommendations for its open questions 6
(the mechanism), 7 (Basic's results) and 8 (calibration's Basic form,
rooms' words only), with the maintainer's lean still applied.

**The mechanism (way C of 2.4).** A message whose words differ between
the levels gives its Advanced wording, the genre's terms, as its
`.advanced` attribute; its value is the plain wording of the Basic
level. `ddi_l10n::set_advanced` chooses, beside the language
(`Settings::choose_language` sets both; Options sets it again and
rebuilds every screen in place when the level flips, by its row,
More's item, a section's Show or a reset of the settings:
`options_shell::follow_level`), and every function of `ddi_l10n::msg`
returns the wording chosen; no call site knows. Until it is set the
Advanced wording (what every message said before), so tests and tools
that never set a level read the game's words as they were. Options'
rows and the start prompt's are made at the level they show at
(`ddi_l10n::at_level` in `OptionsModel::data_at` and
`PlayOptions::rows`). `crates/l10n/build.rs` takes the attribute (no
other) and the variables of both wordings; `xtask l10n check` holds
every language to giving `.advanced` exactly where English does (Japanese
may make the two equal) and none in `boot.ftl`; the faces' cut reads
both wordings. **Advanced is today's text, byte for byte**: `xtask`'s
ignored `advanced_wordings_keep_the_text_before`
(`DDI_L10N_BEFORE=<a copy of locales/ from before>`) compares every
message of English and Japanese with its text before: an `.advanced`
must be it exactly, any other message unchanged (160 wordings checked).
How to write one: `locales/README.md`, "Two wordings".

**The words.** 79 messages have two wordings (the maintainer's table to
mark up: the round's `words.md`): the plan's ten pairs (pair 2 with
today's text as its Advanced wording rather than a new one, which would
have changed Advanced), the rows brought back, the Basic rows'
sentences that used the genre's terms (Speed, Reverse, Timing
difficulty, Calibration, Background brightness, Arrows, whose sentence
pointed at "its options below", which Basic hides), the modifiers line,
the results' timing words, song select's radar names and captions,
calibration's page and its runs' lines and hints, and a room's Boos
(its row, a change's words, the summary). Two new messages are Basic's
alone: `results-average-timing` ("2.1 ms early") and
`pages-calibration-this-device`.

**Rows brought back to Basic** (`options_levels::LEVELS`), each for its
words alone, each passing the lean once plainly named: Fewer notes
(`cut`), Limit jumps (`at_once`; "Notes together" until 2026-11-27) and No long notes (`no_holds`),
whose sentences say the play is marked ASSIST on the results and its
best kept apart; Clap on each note (`assist_clap`); Compare with your
best (`ghost`); Darken behind the arrows (`field_filter`). Notes shows
at Basic again (its three assists under SIMPLIFY).

| Section | Basic, stage 1 as leaned | Basic, stage 2 | Advanced |
|---|---|---|---|
| Scroll | 2 | 2 | 4 |
| Notes | 0 (left out) | 3 | 11 |
| Rules | 4 | 4 | 11 |
| Timing | 1 | 1 | 3 |
| Sound | 5 | 6 | 7 |
| Display | 10 | 12 | 30 |
| Arrows | 1 | 1 | 8 |
| Controls | 10 | 10 | 11 |
| Data | 9 (8 on desktop) | 9 (8) | 9 (8) |
| Songs (desktop) | 2 | 2 | 2 |
| Total | 42 (43 on desktop) | 48 (49) | 94 (95) |

The one-time placement of those who play already reads the same
table, so a changed row brought back no longer counts as an Advanced
setting changed; everyone placed since stage 1 keeps the level the mark
holds (nobody moves), and settings not opened since then with only such
a row changed are placed at Basic, where the row now shows
(`options_levels::tests::those_who_play_already_keep_what_they_see`).

**Outside Options** (the level the messages are spoken at,
`ddi_l10n::advanced`; Advanced as before):

- *Song select*: a chart's number whole at Basic (`meter_text_fine`; MSD
  whole, the DDI estimate's tenth kept, round AD); the radar's shape
  with plain names and no spoke's number, its caption "Overall" with
  the chart's number as its row shows it.
- *The results*: every panel, as at Advanced (stage 2 showed the Timing
  and Life panels alone; the maintainer put the rest back on 2026-11-29:
  "the results should show all the graphs even some of them aren't
  considered 'simple'… the result screen looks a bit more empty without
  them"; `panel_sets_shown`),
  "Average timing" in words without σ, the Timing panel's note without
  σ, and the song's timing editor only where the song has an offset or
  this play suggests one 15 ms or more away (`offset_shown`; open
  question 7 as recommended), in plain words.
- *Calibration's page*: plain words; this device's delays in one
  sentence (the sound output and display in use, as the shell says,
  `calibration::InUse`, round SF; else those seen last) in place of the
  defaults and every device's list; where it sent the player to rows
  Basic hides ("by hand in the options", "Timing error of each hit") it
  says how to show them (Show advanced options, Options → Display, then
  Options → Timing); Reset stays, a way out of a bad calibration.
- *The start prompt*: its rows' words and the modifiers line.
- *A room*: "Stray presses" for Boos (pair 10); nothing else of rooms.

**Tests.** `ddi_l10n`'s `the_level_chooses_a_message_s_wording` and
every message formatted at both wordings in every language; the walk in
`qps-ploc` again at Basic (`every_text_shown_at_basic_is_a_message_or_data`);
`play::tests::basic_results_show_less_in_plain_words`;
`ratings_tests::the_radar_at_basic_has_plain_names_and_no_numbers`;
calibration's `the_menu_lists_the_offsets_and_resets_them` at both
levels; the levels' tests for the rows brought back. No drawn pin moved:
the pins draw at the Advanced wording, unset.

**Not done in stage 2**: Turn and Appearance's words and their
modifiers (Advanced rows, shown at Basic only where changed), the
results' notes and the editor (both levels alike, as 2.6 says), the
messages naming places in Options (stage 3), the hidden screen, the
choosers.

## 11. Stage 3 as built (2026-11-27)

The hierarchy, on the plan's recommendation for open question 9
(section 3.3, with Fewer notes on the start prompt); the maintainer
said on 2026-11-27 to start it, and the question itself is still
theirs. Nothing is lost or renamed: every row is there as before, with
the same id, stored key, words, values, level and effect; only its
section, its place in it and the heading over it changed.

**One table.** `crates/ui/src/screens/options_tree.rs`'s `TREE` lists
the sections in their order, each with its id (its English name, which
the saved position, a section's count row and the tests know it by),
its name's message, the old sections whose rows it took (`was`) and its
entries: a heading, a row by id, or a family of rows by their ids'
prefixes (a device's offset and its Forget, a controller's rows). The
model still makes its rows in parts by topic (the sections before);
`options_tree::arrange` takes each row out and puts it where the table
says, with the table's heading (a controller keeps its name as its
own). A row the table does not place would go to the end of the
section that took its part, never lost; a test holds every row the
model makes to exactly one entry. Changing where a row shows is one
line of that table.

**The tree as built.** The same twelve sections at both levels (a path
in instructions stays true at either), then any a shell adds
(`World::sections`, desktop's Plugins page, section 6):

| # | Section (id) | Took from | Basic (web, desktop) | Advanced (web, desktop) |
|---|---|---|---|---|
| 1 | Play | Scroll; Notes' modifiers and assists | 5 | 11 |
| 2 | Arrows | Arrows | 1 | 8 |
| 3 | Screen | Display's play rows and the hand; Rules' Judgment words and Score display | 5 | 11 |
| 4 | Backgrounds | Display's backgrounds | 2 | 8 |
| 5 | Rules | Rules | 2 | 9 under DDI |
| 6 | Timing | Timing | 1 | 3, and 2 a known device |
| 7 | Sound | Sound | 6 | 7 |
| 8 | Controls | Controls | 10 | 11, with each controller's rows |
| 9 | Song list | Display's countdown and ratings; Notes' versions; desktop's Songs | 1, 3 | 6, 8 |
| 10 | Multiplayer | Display's opponents, chat and hand in multiplayer; Data's Room songs ahead | 2 | 4 (8 with the chat on) |
| 11 | Interface | Display's menus and diagnostics, the switch | 5 | 8 |
| 12 | Data and privacy (Data) | Data; Sharing's four at its end | 8, 7 | 8, 7 |
| | Total | | 48, 49 | 94, 95 |

A fresh profile, as stage 2 counted it: the same totals as before (48
and 94 on the web, 49 and 95 on desktop); `cargo test -p ddi-ui --lib
tree_map -- --ignored --nocapture` prints the tree at both levels for
six worlds.

**Where each choice rests.**

| Choice | Rests on |
|---|---|
| The twelve sections, their names and order | open question 9: section 3.3 |
| Show advanced options first in Interface, with no heading | open question 2's place: "first in Interface" (its words the maintainer's answer) |
| Play's order: Speed, Reverse, then the Advanced modifiers; EASIER over Fewer notes, Limit jumps, No long notes, No stretch | 3.3's Play |
| Fewer notes on the start prompt (after Lane cover, before the arrows) | open question 9: "with Fewer notes added to the prompt"; 3.2 |
| Screen: Field position, Judgment words, Score display, Compare with your best, Lyrics, Timing error, Receptor snap; DANCING HAND over the hand's four | 3.3's Screen; 3.4 (`ddi.words`, `ddi.score` from Rules) |
| Backgrounds: Background brightness, Darken behind the arrows, Background videos, Random movies, Generated background, Over song backgrounds, Generated colors, Background frame | 3.3's Backgrounds; a finer row kept right under the row it refines (as the model already puts the covers' heights and the chat's rows) |
| Rules: Timing difficulty, Practice, Boos, then Rules for each chart and Ruleset, StepMania's rows, Kept plays, DANCING☆ONIGIRI RULES | 3.3's Rules (Kept plays kept before Dancing☆Onigiri's heading, so it does not read as theirs) |
| Timing, Sound and Controls as before | 3.3 ("as today"); Timing's sentence for this device (new, 3.3) not built: it would add a row |
| Song list: Start countdown, Chart ratings, SIMPLIFY (Without onigiri, Without center), CONVERT, SONG FOLDERS (desktop) | 3.3's Song list; 3.4 |
| Multiplayer: Opponents' fields, Dancing hand in multiplayer, Room songs ahead, Twitch chat in rooms and its four | 3.3's Multiplayer; 3.4 |
| Interface: the switch, Language, Reduced motion, Cursor, Cursor size; TROUBLESHOOTING over Graphics, Debug overlay, Autoplay demo | 3.3's Interface; Experimental settings waits for stage 4 |
| Data and privacy: Play history, Twitch access, Privacy note, Send usage statistics, Send error reports, Settings, Imported songs (Song folders), Everything; SHARING over Sharing's four at its end | 3.3's Data and privacy; Sharing's rows still at both levels behind their switch, as stage 1 left them, until stage 4 |
| Section ids: the English names; Data kept as Data (named "Data and privacy"); Scroll, Notes, Display, Songs and Sharing gone, kept as `was` | 3.4 and 3.5, point 5 |
| The prompt's rows taken by id | 3.5, point 4 |
| The levels unchanged | section 9's lean (open question 1's answer): the tree's B and A marks in 3.3 predate it |

**Under an existing player's hands.** A row is where 3.4 moves it, and
the game helps a player find it:

- *A place Options remembered* (the web's history entry, `ddiOptions`:
  a section and a row, written as the player moves): the row is looked
  for where it is now, so a place saved in Display on Language opens
  Interface on Language; a row the level hides opens the first row of
  the section that took its old section's rows (`options_tree::
  section_for`: Scroll and Notes to Play, Display to Screen, Songs to
  Song list, Sharing to Data and privacy); the scroll is kept only in
  the same section, else the row is scrolled into view
  (`OptionsScreen::with_position`). Desktop keeps Options on its stack
  for the run and saves no place.
- *Keys, pads and taps*: Tab and the shoulders go through the twelve in
  their order and wrap; a tap's targets are `Section0` to `Section11`
  (Timing `Section5`, Controls `Section7`); the web's rectangles list
  sixteen, room for a shell's own.
- *Every pointer in the game's messages*: both wordings, both
  languages, "Options → Interface" for Show advanced options,
  "Options → Multiplayer → Twitch chat in rooms", "Options → Data and
  privacy" for Twitch access and the upload token. The privacy note's
  sentences (`pages-privacy-*` and `site/privacy.html`) wait for the
  maintainer: the proposed change is a patch outside the repository.
- *A section's count at Basic* counts the same settings as before, in
  the sections that now hold them (the record's sum, below).

**Tests.** `options_rows_tests.rs` holds the rows to
`options_rows_before.tsv`, written by the code before the regrouping:
six worlds (both shells, under DDI and StepMania's rules, Options as
full as the model makes them, and a new player's), at Advanced each
row's id, level, label, values, value, default and the settings stored
after a change to its next value (a digest), at Basic each row's id and
the sum of the sections' counts; the sets are equal, only the section
differs. `options_tree::tests`: every row placed once, the twelve in
order, the saved places' successors. `options_tests::
a_place_saved_before_the_regrouping_finds_its_row`; the levels', the
prompt's and the screens' tests on the new places; the desktop's
`options_levels_offscreen` draws every section at both levels in
English and Japanese.

**Pins.** `room_tests::the_rooms_screens_draw_as_pinned`'s "host":
Host options' line under Show my Twitch chat names Options →
Multiplayer. No other drawn pin moved (the theme's Options pictures
are checked by layout, not by hash).

**Not done in stage 3**: Timing's sentence for this device (a new row);
the Experimental settings row (stage 4); the privacy note's sentences
(the maintainer's); the Plugins page (source plugins' stage 4). A
thirteenth section (desktop's Plugins) will not fit the 1280×720 rail
as it is (twelve reach its foot): it will need the rail to scroll or
its items closer.

## 12. After stage 3: the maintainer's answers (2026-11-27)

- Note colors is Basic again (Infinito's `Level=Basic`); Generated
  background, Generated colors, Explosions and Field position stay
  Advanced.
- Background videos is Basic again, with a plain description beside
  today's (its `.advanced`): "in practice it's a very useful performance
  toggle". Basic shows 50 rows on the web, 51 on desktop.
- **A simplified performance selector, to design later** (the
  maintainer, 2026-11-27): a Performance section, a setting allowed to
  appear in more than one section, and a simplified option ("low quality
  graphics") that prioritizes performance and changes other options
  under the hood, behind which Background videos might then live. "Let's
  design it first, with a bit more care. I have some ideas to how we can
  abstract this nicely, but it's best to go through it as part of the
  design. Which we don't have to do now": after the two fronts under way
  (these levels and the source plugins) are done. Until then Background
  videos shows at Basic so this front keeps going. Notes for that
  design: an override held at play time (stored settings untouched, the
  rows it holds off saying so) against a preset that rewrites them; what
  each effect costs, measured (the web's frame recorder), before
  choosing what it holds off; the rail, which twelve sections fill at
  1280×720.
- `at_once` at Basic reads "Limit jumps: Off / Only allow pairs / No
  jumps" (the maintainer: "'Limit jumps' is simple and descriptive, even
  if 'jump' is a genre term, but it's a potentially important setting
  for users who aren't advanced and the visual for that setting (which
  is something I want to touch on the settings revamp) should
  communicate the behavior much better than the terms themselves"). Its
  description says what a jump is. The chooser's picture for it is the
  revamp's (stage 5).

## 13. Stage 4 as built (2026-11-28)

The hidden settings screen, on the plan's recommendations for open
questions 10 (how it is reached), 11 (English-only entries) and 12 (the
day-one entries); none answered yet. Every setting was confirmed in the
code at `dev`'s tip of 2026-11-28 rather than taken from section 5's
table. Nothing a player has changes: the settings keep their keys,
values and effects, and the flags and addresses that set them work as
before.

**Where each part rests.**

| Part | What was built | Rests on | Where to change it |
|---|---|---|---|
| Its name | "Experimental settings" (「実験的な設定」, a draft) | section 5 | `pages-experimental-title`, `-heading` |
| How it is reached | `#/experimental` on the web (`Route::Experimental`), `--screen experimental` on desktop, over the start menu | open question 10 | `crates/web/src/route.rs`; desktop's `shell::LIBRARY_SCREENS`, `experimental_screen` |
| Found again | a row "Experimental settings" (Open) at the end of Options → Interface → Troubleshooting, Advanced only, once the screen was opened on this device (`Settings::experimental_seen`) or while any switch differs; it says how many differ; "Forget this screen" (asked once) puts everything back and takes the row away | open question 10, section 5 | `state::experimental::in_options`; the row in `options_model::display`, its place in `options_tree::TREE`, its level in `options_levels::LEVELS` |
| Nothing acts unseen | at Basic, each switch that differs counts among Interface's "Advanced changes: N" (its Show focuses the row, its Reset puts the switches back); a value an address gave the page counts too, since it acts there | the brief; section 2.4's count | `options_model::basic_view`, `changed_count_in` |
| The entries | one data file, `crates/ui/src/state/experimental.toml`, made a table by `crates/ui/build.rs` (the game carries no TOML parser); each bound in code to its setting, and a test holds the two to each other | section 5 | the file; `state::experimental::switch` |
| Their words | names and lines English data, shown as data in every language (a line under the warning says so outside English); the frame, the warning, the states and the buttons are messages in both languages | open question 11 | `locales/README.md`, "Writing a screen's text" |
| The day-one list | three switches, the stored hidden settings there are today: `rooms.rules_first` (`multiplayer_rules_first`), `rooms.watch_link` (`multiplayer_watch_link`), `share.uploader` (`sharing`) | open question 12, narrowed by the brief to settings stored today | the file |
| Sharing's rows | in Data and privacy while sharing is on, now at Advanced alone: their switch is the screen's | section 3.3 | `options_levels::LEVELS`' `share.` |
| Search | none: three entries need none; easy to add as a `Block::Field` when the list grows | section 5's search, judged against the list's length | `screens::experimental::doc` |
| Groups | ROOMS and SHARING, the file's `group`, written as headings | section 5 | the file |
| Reset all | asks once (Cancel first), as the game's other resets do | the coordinator, 2026-11-28 | `screens::experimental::confirm` |

**The page** (`ddi_ui::screens::experimental`, a `PageScreen` both
shells push): the warning first, in gold ("These switches are for
testing the game. Nothing here is needed to play. They can break
things, and they may change or go away without notice."); then each
switch under its group: its name, its key, its line, its state ("Off,
as by default."; in gold "On: changed from its default, Off."; on the
web, where the page's address gave it otherwise than kept, in gold "On
for this page alone, because its address says so. Kept in the
settings: Off."), how the platform's flag or address sets it, and Turn
on or Turn off with Reset (grayed at its default); then Reset all
(grayed when nothing differs) and Forget this screen, with a line on
what Forget does and how to open the page again. A change is kept at
once. The player's own change to a switch the page's address gave lets
the address's value go for that page (round HY's rule stands: an
address never writes a stored setting; the person on the screen does).
On desktop the screen opened from Options changes Options' own model
(`options_shell::experimental_store`), so that Options, under it on the
stack, neither shows nor saves the value from before.

**Left a flag, and why.**

- *The testing parameters and flags that are not settings* (`perf`,
  `load`/`--load-ms`, `msdslow`, `touchlook`/`DDI_TOUCH_LOOK`, `lang`/
  `--lang`, `mpcpus`/`--mp-dev-cpus`, `mpdevmines`/`--mp-dev-mines`,
  `mpfakechat`/`--mp-dev-chat`, the fake rooms, `--pacing`,
  `--in-flight`, `DDI_VIDEO_DECODER`, `DDI_VIDEO_PLANES`): each lasts a
  run, a page or a tab and is stored nowhere; making one a stored
  setting is a change of its own (section 5's table proposed several).
- *`results_panels`*: stored, but nothing reads it since the panel
  sets' tabs went; a switch that does nothing would mislead.
- *Desktop's "This computer" (`--sources on|off`)*: stored apart from
  the settings (`ddi.desktop.sources.v1`) and the song sources' own
  code, which the Plugins round is changing; it could join the file
  later.

None of the three switches changes how a play is played, judged or
kept, so none can make a kept play wrong; the file's `play` field makes
the screen say so on an entry that would (a test refuses one today).

**Tests.** `state::experimental::tests` (every entry bound with its
default, an address's value counted and let go, the seen mark stored
only when set), `screens::experimental::tests` (the page's states and
buttons, a switch turned on and reset, an address's value as the
page's, Forget; the screen by keys, Reset all asked with Cancel first),
`options_levels::tests::experimental_settings_are_listed_once_seen_and_counted_at_basic`,
the `qps-ploc` walk (the screen on both shells, its pages in each
state, the questions), `route::tests::the_experimental_settings_have_their_address`,
desktop's `experimental_offscreen` (both sizes, both languages, the
row in Options, Open and Back). `options_rows_before.tsv` was written
again for Sharing's four rows, Advanced now (no other line moved).

**A size and an action (round CC, 2026-11-28).** The file's entries
have a `kind`: `switch`, or `gigabytes` (a size, its `default` a number
and its `choices` rising, `state::experimental::Kind`, `Value`). The
first size is desktop's **Cache size** (`cache.cap`, group CACHE,
`Settings::cache_cap_gb`: 1, 2, 4, 8, 16, 32 or 64 GB, 4 by default, the
least the floor; `docs/plans/desktop.md`, "The cache folder's size"): a
row of its choices, the one chosen drawn as the primary button, with
Reset; its state as a switch's ("4 GB, as by default.", in gold
"16 GB: changed from its default, 4 GB."); and from the shell's
`screens::experimental::CacheHost` (desktop's `cache::DesktopCache`; the
screen is a `FedPage` following it) what the cache folder holds ("The
cache folder holds 1.2 GB now, 230 MB of it in use or always kept.",
measured as the page opens) and **Clear now**, unasked, its result
under it ("Cleared 900 MB."). A fixed row of sizes rather than a free
number: no field to type into, and a controller reaches each choice.
Reset all and Forget this screen put the size back too (their words
still say "switch"). Tests: `state::experimental::tests::the_cache_cap_is_desktop_s_with_a_floor`,
`screens::experimental::tests::the_cache_size_shows_its_use_and_clears`,
`the_screen_measures_clears_and_follows_the_cache`, the `qps-ploc` walk
with the cache's three views.

## 14. Plugins in the tree (2026-11-28, source plugins' stage 4)

Desktop's Plugins page is the thirteenth section, id `Plugins`, after
Data and privacy, added by the shell (`World::sections`,
`ddi_ui::screens::options_plugins`); every row of it Advanced, its
switches (This computer's and each plugin's) Off by default, so at Basic
it shows only "Advanced changes: N" where one is on, its Reset handed to
the shell (`OptionsModel::shell_changes`, `OptionsPlatform::section_row`).
The web has twelve sections at both levels, as before. The rows' record
(`options_rows_tests.rs`) holds the model's rows alone; the section a
shell adds is held by its own tests (`options_plugins_tests.rs`) and the
`qps-ploc` walk.

**The rail.** It runs down to the footer now (it stopped at the
description's top, which sits beside it), keeps its 48 px pitch while its
sections fit, sits closer down to 40 px where they do not (thirteen at
45 px at 1280×720, the smallest a full window's layout gets: a wider
window keeps 720 lines, a narrower one has more), and past what fits at
40 px it scrolls with the chosen section kept in view (Tab, the
shoulders), a section focused by keys scrolled into view, the wheel and a
drag moving it. The compact layout's strip of tabs scrolled already. A
section may have a lead, a paragraph above its rows (`OptionSection::lead`,
Plugins' alone), and a row of choices may show a note beside them (a
plugin's state).


## 15. Stage 5 as built (2026-11-29): choices side by side

The chooser of section 4.3 and its first choosers, on the plan's
recommendation for open question 13 (the first five, in their order)
and on the maintainer's request for Limit jumps, said again on
2026-11-29 ("Go ahead with Stage 5 of Levels"). A chooser is another
way to pick the same values: every row works as before by Left and
Right at both levels, nothing stored changes, and no row moved.

**The chooser** (`ddi_ui::screens::chooser`, `ChooserDialog`): one
generic dialog opened over Options from a row that has one, by Enter,
a controller's confirm, or a tap on the row's label, value or its mark
(four small tiles at the row's end, drawn on rows that have a chooser
alone); Left and Right still step the row in place, a tap on one of a
row's choices still sets it. A grid of tiles, one a choice, the chosen
one ringed in the accent and focused first; the arrows (a pad's
directions) move, the shoulders and Tab go to the previous and the
next tile, Enter (a confirm, a tap) picks and closes, Back (Escape,
a pad's Back, Close, a tap outside) closes with nothing changed. The
focused choice is shown live in the field preview's panel, which the
chooser leaves uncovered (`OptionsModel::preview_choice`,
`preview_settings_with`: the row changed on a copy, never stored), and
the setting again on a close without a pick. Its rows and words come
from the row itself (`OptionsModel::rows_by_id`), so a tile is named as
the row names the value, at the level shown.

- *Where it goes* (`OptionsScreen::chooser_area`): on a wide screen over
  the rail and the rows down to the footer, the preview and its layout
  selector beside it; on a phone held sideways over the rows, the
  preview to its right; held upright over the rows down to the preview,
  in two columns, scrolled (focus scrolls a tile into view; a wheel or a
  drag scrolls it). A window too narrow for both covers the preview too.
- *Groups*: a chooser may set more than one row (Behind the field's two
  strips, Touch controls' style and size), each under its heading; a
  pick sets its own row and closes, as every pick does (open question
  below).
- *Reduced motion*: nothing of the chooser moves but the dialog's fade,
  which the look holds as it holds every dialog's; under reduced motion
  the web's live preview is the still it is today.
- *Words*: the chooser's own are five messages in `options.ftl`
  (`options-chooser-*`: "Drawing…", "Imported" / "In your song
  folders", "Faint notes are the ones left out.", and Behind the field's
  title and line), English and Japanese (drafts); the walk in `qps-ploc`
  opens every chooser on both platforms at both levels.

**How tiles are drawn** (4.2's recommendation, followed): a tile's
picture is either a still of the field preview or a drawing of the 2D
pass.

- *Stills* (`ddi_shell::stills`, the web's `chooser_stills`, desktop's
  `Gpu::want_stills`): the chooser asks the shell for each still
  (`UiRequest::Stills`: a source, the settings that choice gives and a
  size in physical pixels); a field preview of their own, beside
  Options' (which keeps following the focus live), readies each still's
  skin as Options' preview readies one (the shell's own skin load, the
  shared skin cache), draws one still a frame at most at the demo's 2.5
  seconds without the HUD (`FieldPreviewOptions::still`,
  `RenderOptions::no_hud`: the field over its plate at the player's
  brightness and filter), and gives it to the painter as the image of
  the tile's source; the tile shows its name and "Drawing…" until then
  and fills in when it comes, never waiting for the others, the focused
  tile's first. Stills are kept for the session by what they show (64
  at most), so a chooser opened again shows its tiles at once; one that
  closes gives up what it had not drawn. Its preview is made with the
  first still and kept.
- *The 2D pass*: Limit jumps, Fewer notes, No long notes, Judgment words
  and Touch controls draw nothing with the renderer.

**The choosers** (`ddi_ui::screens::options_choosers`: which rows have
one, `kind`, and what their tiles show, `spec`), each tile drawn from
the settings its choice gives, so it shows the player's own other
options (their style, their skin and its parameters, their Reverse,
their background's brightness and darkening):

| # | Chooser | Opened from | Tiles | Drawn by |
|---|---|---|---|---|
| 1 | Arrows | `noteskin` | each skin offered for the style, Infinito first; "Imported" (web) or "In your song folders" (desktop) under one the player brought | stills |
| 2 | Note colors | `skin.Colors`, and any skin's choice that says `Preview=Tiles` (our extension, `ddi_noteskin::params`; Infinito's metrics say it) | Vivid, Rainbow, Flat, three side by side | stills |
| 3 | Behind the arrows | `bg_brightness` and `field_filter`, either | two strips: Background brightness (Off, 20, 40, 60, 100 %, and the one chosen where it is another) and Darken behind the arrows (Off, 40, 60, 80 %), each tile the other's value as it is | stills |
| 4 | Limit jumps (the maintainer's request) | `at_once` | Off, Only allow pairs, No jumps: one phrase of Single notes over three beats (a single, a pair, a single, three at once, a single, a pair), each tile as the game's own transform leaves it (`ddi_engine::transform::apply`, as a play's would), the notes it leaves out faint; "Faint notes are the ones left out." over them | 2D pass |
| 4b | Fewer notes, No long notes (its neighbors under EASIER, almost free once Limit jumps was built) | `cut`, `no_holds` | the same way, each its own phrase: notes on the beat, between beats and between those; two long notes among taps, their bodies gone where they become taps | 2D pass |
| 5 | Judgment words | `ddi.words` | English, each other language's (日本語), the menus' language: DDI's words in their tiers' colors (`rules::colors::DDI`), the best word, each tier's early and late side by side, the miss's | 2D pass |
| 6 | Touch controls | `touch_controls`, `touch_size`, `touch_hand` | a phone held upright with the style's receptors and the controls as play places them (`touch_controls::plan`, the glyphs' atlas): Buttons, Pad, Columns (old); under them Size (Smaller, Standard, Larger) and, where the style has an odd number of lanes, Extra button | 2D pass |

**Where each choice rests.**

| Choice | Rests on |
|---|---|
| The five, in their order, and Limit jumps with them | open question 13 (recommended: the five); the maintainer's request for Limit jumps (2026-11-27, section 12), built right after Note colors once the chooser could draw a phrase by the 2D pass; Fewer notes and No long notes with it, the same drawing |
| Stills from a preview of their own, the focused choice live in Options' | 4.2's "one preview, stills", with one departure: a second `FieldPreview` (a renderer of its own) draws the stills, so that Options' preview never waits for a still's skin nor a still for the live skin; made with the first still, kept |
| Stills without the HUD, at the demo's 2.5 s | the brief's "each drawn as it would look in the game": the HUD's judgment, combo and score covered the notes at a tile's size; 2.5 s is the moment the web's still preview holds |
| Behind the field as one chooser with two strips | 4.4's third |
| A pick closes, in a chooser of two strips too | 4.3's "Enter, Start or a tap picks and closes"; open question below |
| Touch controls' size (and Extra button) as strips under the styles, rather than rows | 4.4's fifth, "changing the tiles as they change": each strip's tiles drawn with the others' values as they are |
| The row's mark | 3.5's `OptionDef::chooser`, made a list in `OptionsData::choosers` (no row literal changed) |
| The start prompt's rows | 4.4: "later the prompt's": not built; the prompt's rows open nothing new |

**What opening one costs** (measured 2026-11-29 on the maintainer's Mac
under a heavy load from other work, load average 40 to 150: the times
are upper bounds; headless browsers, the release build; the walk
`target/scratch/mp/ch/walks/choosers.mjs`, frame intervals from
`requestAnimationFrame`, every chooser opened by key, then by a pad's A,
picked by a tap, left by Escape, at 1280×720, 390×844 at 3× and 844×390
at 3×, in English and Japanese):

| | Chrome, WebGPU | Chrome, WebGL2 (`gfx=gl`) | Firefox, WebGL2 |
|---|---|---|---|
| Arrows, nine stills: until the last is in | 1.4–1.8 s | 1.7–2.7 s | 2.4–3.0 s |
| … its longest frame meanwhile | 167–200 ms | 233 ms; 1,067 ms the first time (the stills' renderer made) | 229–295 ms |
| … frames over 50 ms | 5–6 | 4 | 7–10 |
| Note colors (three stills) | 0.85 s, 3 frames over 50 ms | 0.95 s | 1.3 s, 6 |
| Behind the arrows (nine stills, one skin) | 0.5 s, 1 | 0.5 s, 1 | 0.55 s, 1–2 |
| Opened again (kept stills) | 1–5 ms (a few 50–150 ms) | 1–9 ms | 1–32 ms |
| The 2D pass's choosers | no frame over 17 ms | the same | the same |

Natively (desktop, offscreen) every chooser fills in well under a
second; the whole offscreen test, 48 openings, takes 23 s. The skins'
loads are most of the time; the longer frames are a skin's textures
put on the stills' preview and, the first time, that preview's renderer
being made (on WebGL2 its shaders). Nothing of it runs in a play: no
chooser opens there.

**Tests.** `options_tests::a_chooser_opens_from_its_row_moves_its_focus_and_picks`,
`back_leaves_a_chooser_with_nothing_changed_and_its_stills_given_up`
(a controller's confirm and Back, the stills asked for and one filled
in), `a_tap_on_a_rows_mark_opens_its_chooser_and_a_tap_outside_closes_it`,
`a_chooser_on_an_upright_phone_has_two_columns_and_scrolls`; the
`qps-ploc` walk at both levels; `ddi_shell::stills`' queue (drawn in
turn, kept, given at once after, given up); `ddi_noteskin::params`'
`Preview=Tiles`; desktop's `choosers_offscreen` (every chooser at the
three shapes in English and Japanese on the GPU, its stills waited for
as a state, the focus moved, Escape leaving the settings as they were;
`DDI_OFFSCREEN_PPM` keeps the pictures). No drawn pin moved: the
row's mark is drawn only where Options has a shell, and the pins draw
the developer routes' sample, which has none.

**Not done in stage 5, and questions.**

- The start prompt's rows open no chooser yet (4.4: "later the
  prompt's").
- Arrows' credit line at Advanced (4.4) is not shown: the shells do not
  hand the bundled index's credit to the options model yet.
- The rest of 4.5 (Generated background, Generated colors, Cursor,
  Appearance and Lane cover, Background frame, Opponents' fields, Chat
  style, Field + hand layout, Pump arrows) waits; the framework takes
  each as a `kind` and a `spec` in `options_choosers.rs`.
- *Question*: in a chooser of two strips, should a pick close it (as
  built) or stay open for the other strip with a Done?
- *Question*: the stills show the demo at 2.5 s; a moment with more
  notes of mixed timings would show Note colors' differences better.
- *To change first*: make the stills' preview ahead of the first chooser
  (once Options is idle), and spread a skin's upload over frames, so
  that opening Arrows has no frame over 50 ms.
- **The direction** (the maintainer, before stage 5 and again 2026-11-30):
  this kind of picker is to become the main and only interface for
  options; the tree may go a level deeper, and an option may be in more
  than one place. "The overall direction of the tweaks is to make the
  visualization more focused on what's relevant to the option at
  hand." So every later chooser follows this one as a template: its
  framing and whether its tiles are still or live are properties of
  its entry (`StillPicture::field` or `field_alone`,
  `chooser::Liveness`; section 17), never special cases.
- **Later: the sound options' own visualizations** (the maintainer,
  2026-11-30: "Eventually even the sound options could get their own
  visualizations too, in 2 ways: with audio previews (for music and
  announcer) and with a simple audio visualizer so that it's possible
  to see that music/announcer should be playing"): a chooser for the
  sound rows whose tiles play an audio preview of the choice (the
  music's, the announcer's lines), and a simple visualizer in each
  tile showing that the music or the announcer should be playing (so
  that a muted device or a silent output reads at a glance). Recorded,
  not built.

## 16. Stage 5, after the maintainer looked (2026-11-29)

The maintainer: "it's really good. The noteskin chooser looks really
good, the 'limit jumps' could use some tweaks (like instead of a line
connecting the notes we could outline the notes, or maybe darken
everything else except the affected rows; and also draw it using the
selected noteskin)." And of a chooser of two strips: "I guess I'll need
to use it live to get a better feel if the Done button works well".

- **The phrases in the player's skin.** Limit jumps, Fewer notes and No
  long notes draw their phrase as stills of the stills' preview, as the
  Arrows tiles are: a made-up chart a chooser
  (`ddi_engine::demo::Phrase`), each note drawn by the player's skin
  with its parameters and note colors, below the receptors at rest,
  without the HUD (`FieldPreview::draw_phrase`, over a clear ground).
  A note the choice leaves out is drawn faint through the frame's own
  per-note opacity (`NoteSprite::alpha`, 0.22; the skin's drawing takes
  it as it takes Hidden's): no second still, no new renderer path. A
  long note made a tap is its long note faint with a bright tap over its
  head. The phrase is Single's, read downwards (the player's style and
  Reverse are not taken: the phrase is the same everywhere). Stills are
  kept for the session by the settings, the skin with its parameters
  and the phrase, so another skin draws them again.
- **No line joining the notes**: two marks drawn by the 2D pass over the
  still, at the notes' places (the phrase's places are fractions of the
  picture the shell draws it at, `Phrase::at`), the rows some choice
  changes marked in every tile alike:
  - *Outline*: a ring round each note of those rows, in the accent where
    this choice keeps the row as it was, faint where it changes it.
  - *Darken*: everything but those rows darkened (a long note's band down
    to its tail).
  One constant chooses (`options_choosers::PHRASE_MARK`), the other one
  value away. **Outline** is the default: with a real skin's notes on
  the tile's dark ground the rings say at once which notes are pressed
  together and which groups a choice breaks up (pink to grey), where the
  darkening only dims the rows around them a little.
- **Two strips stay open** (`chooser::STAYS_OPEN`, one line to flip to
  Never or Always): in Behind the arrows and Touch controls a pick is
  stored and shown at once, the picked tile marked, the other strips'
  stills drawn again with it (`Host::respec`), the focus where it was;
  Done (`common-done`, new) in Close's place closes it, reached by Up
  from the first row of tiles, a tap, or a controller's Up; Back (a
  pad's B, Escape, a tap outside) closes it too, keeping what was
  picked, as each pick was applied. A chooser of one strip closes on its
  pick as before.
- **The lead wraps** to the lines it needs, four at most, where the
  panel is tall (Limit jumps' sentence whole at 1280×720), one where it
  is short (a phone held sideways).
- **Arrows' tiles** name a bundled skin without the list's "(with the
  game)" (`ddi_noteskin::bundled::BUNDLED_SUFFIX`).
- **What Limit jumps costs now** (it opened at once as a drawing of the
  2D pass; release build, headless, the same loaded Mac, 2026-11-29):
  its three stills are in 0.25–0.45 s after Enter (0.7 s on an upright
  phone's WebGL2), the dialog up at once with each tile's name and
  "Drawing…" meanwhile; as the first chooser of a session it has one
  frame of about 200 ms (the stills' preview made, Infinito's textures
  put on it), opened after another chooser none over 33 ms (Chrome
  WebGPU and WebGL2, Firefox); opened again, at once. Fewer notes and No
  long notes the same.

## 17. Stage 5, round CH3: tiles about the option, larger, some live (2026-11-30)

The maintainer tried the choosers live: "The overall direction of the
tweaks is to make the visualization more focused on what's relevant to
the option at hand: for the arrows (noteskins) the arrows are too
small, we should show a zoomed in view such that only the field is
visible and the notes are vertically closer so everything still fits;
for the note colors maybe the same 'zoom' would be useful, but also
animating them is much more relevant (than in the noteskin) because the
colors themselves aren't static through time and how they change is one
of the main aspects of this option. Maybe the 'fewer notes' has a good
zoom level, but if we could make it even larger it'd be better. I think
we don't need to show the 'preview pane' and then we'd have more space
for the choices." This round is the template later choosers follow
(section 15, "The direction").

- **No preview pane while a chooser is open.** The chooser takes the
  whole area between the header and the footer on every layout (on a
  phone, which has no footer, from the sections' strip down;
  `OptionsScreen::chooser_area`), over a solid ground (the dialog's
  glass would show the rows through it). Options' field preview is told
  nowhere while a chooser is up (`UiRequest::FieldPreview(None)`): the
  shells neither draw nor advance it, and it comes back where it was on
  the close. The focused tile no longer drives it:
  `OptionsModel::preview_choice` and `Host::follow` are gone.
- **Framings, an entry's property** (`StillPicture::field` and
  `StillPicture::field_alone`). *The field alone*: the lanes the tile's
  width, no margins, no HUD, a made-up phrase in the player's skin
  (`FieldPreview::draw_phrase`): Arrows and Note colors show a showcase
  (`options_choosers::showcase`: the receptors, a quarter, an eighth, a
  sixteenth, two triplets, a long note with its head, body and end, a
  mine, over three beats, the beats a lane apart or so); the phrases of
  Limit jumps, Fewer notes and No long notes as before, larger. *The
  field with its background*: Behind the arrows, the field preview as
  Options draws it, the background at each side of the lanes, its tiles
  wider. Judgment words and Touch controls simply larger. Sizes: Arrows
  220×330 (five a row at 1280×720, a second row scrolled to), Note
  colors 300×390 (three), the phrases 270×380, Behind the arrows
  224×150 (both strips whole), Judgment words 290×400, Touch controls
  170×310.
- **Live tiles, an entry's property** (`chooser::Liveness`: `Stills`,
  `All`, `Focused`). Note colors: every tile live, on one clock (the
  chooser's, `Stills::clock`), the showcase scrolling up and round every
  four beats (`Phrase::period`, `Phrase::arrows_at`), a note gone at the
  receptors as if hit and a long note held there to its end, the skin's
  clocks running on (Vivid's paint evolving). Arrows: the focused tile
  live, the others stills; the tile left shows its still again at once
  (it was drawn first and kept: no flash). Everything else stills;
  reduced motion stills everywhere. A live tile is drawn every frame by
  a field preview of its own (`ddi_shell::stills`, at most
  `LIVE_MOST`, four), given to the painter once as the image of its live
  source (`chooser::live_source`), which the tile shows in its still's
  place once its first frame is in; a preview no longer live has its
  skin let go and waits as a spare (two at most).
- **The first opening's hitch** (item 4): the stills' renderer and one
  spare are made ahead once Options has been up a second with no input
  (`Stills::warm`, one a frame; never during a play, never before
  Options is open). Spreading a skin's texture uploads over frames is a
  larger job than it looks (the renderer installs a skin's textures in
  one call, `Renderer::install_noteskin`, and a partly installed skin
  cannot draw; staging it means a skin that becomes drawable later, in
  both shells' upload paths): not done.
- **The note choosers' Outline, the maintainer's way** (2026-11-30: "I'm
  leaning towards the outline, but with modifications, instead of
  outlining the notes individually it'd look better if the notes in a
  group were outlined together (which indicates the 'jump'), also
  instead of using red for the original notes and dark gray for the
  simplified notes, we should do the opposite and use red to indicate
  when the notes have been simplified"): one outline round each row some
  choice changes, as the row is in the original phrase, from its first
  lane to its last (the lanes between included); a long note's round its
  head's row, its body outside. Quiet (`Chooser.Kept`, a light grey line)
  where this tile keeps the group as it was, the accent
  (`Chooser.Simplified`) where its choice simplified it; the notes left
  out faint inside it as before. Darken stays one constant away.
- **Options → Plugins**: a plugin's Details row is labeled with the
  plugin's name, the description panel's title while it is focused.

**What it costs** (2026-11-30, this Mac under other work, load average
20 to 105 during the runs; headless browsers on the release bundle;
desktop offscreen on the test build, dependencies optimized, our crates
at `opt-level` 1; frame intervals from `requestAnimationFrame`, which
headless Chrome holds at 60 Hz and Firefox at 120):

| | Chrome WebGPU | Chrome WebGL2 | Firefox WebGL2 | Desktop (Metal, test build) |
|---|---|---|---|---|
| Arrows (nine stills): until the last is in | 1.4–1.5 s | 1.5–1.6 s | 1.9–2.4 s | 0.6–1.3 s |
| … its longest frame meanwhile | 167–183 ms | 200–217 ms | 159–166 ms | 96–271 ms (the run's first skin loads) |
| Note colors (three stills, three live): until the last still | 1.7–1.8 s | 1.9–2.0 s | 2.7 s, 13 frames over 50 ms | 0.9–1.3 s |
| A frame with Arrows' one tile live | 16.7 ms (vsync), none over 17 | the same | 8.4 ms, as idle | 2.1–2.4 ms (idle 1.6–1.9) |
| A frame with Note colors' three tiles live | 16.7 ms (vsync), none over 17 | the same | 8.3–8.4 ms, as idle | 3.4–3.7 ms |
| The focus moved in Arrows (the live tile follows) | answered in 6–7 ms; one 33–67 ms frame on a phone shape | 6–7 ms; up to 33 ms | 22–25 ms; none over 17 | — |
| The phrases, Judgment words, Touch controls | at most 0.12 s; no frame over 17 ms (Words one of 50) | the same | the same | 0.26 s for the phrases |
| First chooser of a page, opened at once | 2.1 s; 6 frames over 50 ms, longest 183 | 2.2 s; 6, longest 217 | 3.2 s; 11, longest 177 | — |
| … opened after Options idled (made ahead) | 1.4 s; 4, longest 183; Options' idle took one 117 ms frame | 1.6 s; 4, longest 200; idle 133 ms | 2.0 s; 8, longest 150; idle 175 ms | — |

No fallback was needed for the live tiles' frame cost: three live tiles
cost nothing visible in the browsers at their frame rates and under
2 ms natively. The longer frames while a chooser fills are each still's
skin put on its preview (Infinito's textures); making the renderers
ahead takes the renderers out of the opening (fill time down by 0.6 to
1.2 s) but not those. **Memory is the open cost**: Infinito's images
are about 60 Mpx (its report, `ddi_noteskin::report`), and each preview
holding the skin uploads its own copy: Note colors open holds it in
five (Options', the stills', three live), about 1.2 GB of textures at
four bytes a pixel, where two held it before. A phone may not have
that. The remedy is a skin's textures shared between the previews on
one device (keyed by the image's hash); the cheaper alternative is the
brief's last fallback for Note colors on phones (the focused tile live,
the others stills). Neither is done; the maintainer's call.

**Tests.** `options_tests::a_chooser_covers_the_field_preview_until_it_closes`,
`a_choosers_entry_says_which_tiles_are_live` (Note colors all, Arrows
the focused one, the rest and reduced motion none),
`options_choosers::tests::the_outline_is_one_a_group_in_the_accent_where_simplified`,
`options_plugins_tests::a_details_row_is_named_after_its_plugin_in_the_description`,
`ddi_engine::demo`'s `a_moving_phrase_scrolls_round_its_period`, and
the earlier chooser tests moved to it (no preview following; the live
tile moving with the focus). Desktop's `choosers_offscreen` waits for
the live tiles as a state (`ChooserState::live`) and checks the field
preview covered while the chooser is up and back after; its opt-in
`costs` measures the table's desktop column and writes the clips'
frames (`DDI_CHOOSER_COSTS=1`, `DDI_CHOOSER_CLIPS=<dir>`).

## 18. Stage 5, round CH4: the code review's findings, one copy of a skin (2026-11-30)

A code review of rounds CH1 to CH3 (two high findings, live tiles that
leaked and kept drawing after their chooser was gone, and several
medium ones) and the sharing of a skin's textures its design note
outlined. Each finding was first made a test that failed.

- **A chooser's give-up kept** (the review's 1): a frame's Stills
  requests are merged alike by both shells (`chooser::StillsInbox`): a
  warm, Options making the renderers ahead, is a flag of its own and
  never erases the chooser's last want or give-up. The web kept only the
  last request of a frame, so closing a chooser in the frame Options
  warmed left its live tiles drawn for the session.
- **However it goes** (2): a chooser's stills name it (`Stills::owner`,
  a token the dialog holds); a shell gives up what a chooser that is
  gone had asked for, however it went (its own Back, a `surface` such
  as a room's due stage's Go, its page dropped), and the debug state's
  chooser goes with the dialog, so Options shows its preview again.
- **The stills' preview's skin** (3) is let go once no chooser wants a
  still: nothing of a chooser holds a skin through a play.
- **A pump layout** (4): Arrows' and Note colors' tiles are drawn on a
  dance layout where the style (or the preview's layout by P) would
  draw a pump skin, so each tile shows the skin it names.
- **The focus after a pick** (5) in a chooser that stays open is on the
  choice picked, by its value (Behind the arrows' strip loses a
  brightness shown only while chosen).
- **A new device** (6): the open chooser asks again for every tile on
  desktop's `DeviceRecovered` and the web's `DeviceChanged`.
- **A resize** (7): Options keeps where a chooser goes current
  (`chooser::ChooserArea`) and an open chooser lays itself out again,
  its stills asked at their new sizes.
- **An idle chooser rests** (8): Options asks for no wake-up while a
  chooser covers it (Judgment words and Touch controls opened before
  Options warmed drew 150 frames in three idle seconds).
- **The low ones** (9, the review's 9 to 11): reduced motion turned on
  stills an open chooser's live tiles at once; a live tile kept for a
  new request is told to it; the docs and a test's name that still said
  the preview follows the focus.
- **One copy of a skin's textures a device** (`ddi_render::skin_store`):
  the first renderer to install a skin shares its uploaded and packed
  textures once a frame has packed them; every other renderer on the
  device that installs the same skin adopts them, making only its own
  bind groups (`Renderer::adopt_noteskin`), and uploads nothing. A skin
  is known by its textures and their images' pixels' hashes (which the
  loaders computed already, to share textures within a skin), and by
  the format its textures are made in; a skin with an image of unknown
  pixels (a PNG on the web) shares nothing. The store holds skins
  weakly: a skin's textures go with the last renderer using them, and a
  lost device's go with its renderers. Options' preview, a chooser's
  stills and live tiles, the chart editor's field and a play all install
  through it (`ddi_shell::stage::upload_noteskin`); a play shares with
  Options' preview where its textures are made alike, which since round
  SKM is wherever a texture may have a second view (all but WebGL2):
  a picture's renderer, drawn offscreen, makes them as a play on a plain
  view does, sRGB with that plain view, which every quad samples (before,
  plain textures, a second copy of Infinito's 163 MB from the prompt to
  the results). What is drawn is
  the same (the tests compare a chooser's tiles drawn both ways, pixel
  for pixel). The web's loads give each load its own copies of a cached
  drawing's bitmap (`createImageBitmap` from the kept one), so two loads
  of a skin at once never close a bitmap the other needs; with the
  sharing, a load that adopts closes its own unused bitmaps after the
  frame, as before.

**Held and costs** (desktop offscreen, the test build; Infinito on
default settings; load average 35 to 80 during the runs):

| | Before (each renderer its own copy) | Now (one a skin) |
|---|---|---|
| Options | 1 copy, 163 MB | 1 copy, 163 MB |
| Limit jumps open | 2 copies, 327 MB | 1 copy, 163 MB (2 renderers) |
| Note colors open | 5 copies, 817 MB | 1 copy, 163 MB (5 renderers) |
| Arrows open | 3 copies, 381 MB | 2 copies, 218 MB (the focused skin's and Infinito) |
| After a chooser closed | 1 copy (the stills' preview's skin was kept too before the fix of finding 3: 2) | 1 copy |
| Note colors: last still in / longest frame | 1.17–1.25 s / 117–137 ms | 1.03–1.10 s / 73–87 ms |
| Arrows | 0.87–0.97 s / 99–121 ms | 0.81–0.92 s / 55–93 ms |
| Limit jumps | 0.26–0.28 s / 95–105 ms | 0.22 s / 50–52 ms |

The web's numbers are in the round's note (`target/scratch/mp/ch/NOTE.md`).

**A skin's load on a machine at its limits** (the coordinator's
addition: `choosers_offscreen` and `options_levels_offscreen` once waited
for Infinito in vain at a load average of about 90). Reproduced without
loading the machine (`crates/desktop/tests/skin_load_deadline.rs`):

- A skin read whose thread the system refuses, or whose read panics,
  ends as "no skin" (the state those tests were stuck in); it said
  nothing. It now says why (`library::noteskins::lua_stops`), and the
  offscreen tests waiting for a skin fail at once with it, or after at
  most `common::SKIN_FRAMES` frames, instead of waiting for hours.
- The skin's Lua has 5 s of the host's clock for a whole load
  (`ddi_noteskin::lua::LoadBudget`) and 50 ms a frame of a play
  (`FrameBudget`). On a slow or busy device a load runs out of it and
  Infinito is built without its Lua (a few fallback images, none of its
  components) in Options' preview, a chooser's tiles (kept so for the
  session) and a play; the stop counts as a strike, the second turns the
  skin's Lua off for the run, and on the web an imported skin is marked
  broken in its stored record for good. Not changed in this round (the
  limits are the sandbox's, `docs/plans/lua.md`; a retry or a limit in
  fuel alone would lengthen how long a hostile skin holds desktop's UI
  thread, where the second pass runs): for a round of its own, a
  deadline alone never striking nor marking a skin broken, the load's
  limit in fuel with the wall clock a far backstop, and desktop's second
  pass given pauses or a thread.
## 19. Review fixes (2026-11-30)

The second code review's findings for the levels and the results'
reveal (round RL), a line each:

- A section's Reset resets its rows last first, so a row's dependents
  go before the row they depend on: a pump skin's parameters go back
  with the pump skin (they were counted and left changed: the pump skin
  went back first, and its parameters' rows then set nothing),
  `options_levels::tests::a_sections_reset_puts_back_a_pump_skins_parameters`.
- `level_decided`, `experimental_seen` and `cache_cap_gb` read
  leniently (a wrong type their default, the cap's 4 GB), so one such
  field no longer loses every setting for the run,
  `settings::tests::the_newer_fields_read_leniently`.
- The upload token cleared (its Clear or the dialog left empty) lets go
  of the web's `#/?share=1` for the page and refreshes the page's world,
  so the Sharing rows and song select's Share… go at once (a token set
  lets it go too: the person's own choice is stored),
  `options_tests::clearing_the_token_ends_sharing_given_for_the_page`.
- The thin tests: `options_tests::a_switch_set_over_options_survives_its_next_change`
  (desktop's `experimental_store` without a GPU: with the screen's own
  store the switch is undone, which the test catches);
  `options_rows_tests::effect` puts the thread's judgment words back
  (`an_effect_leaves_the_threads_judgment_words`); the offscreen Options
  tests wait for the skin a frame at a time, as `choosers_offscreen`
  does, rather than for 2.5 s.
- Options' long value lists are formatted once per language and level
  (`formatted()`; latent: neither list has an `.advanced` wording yet),
  `options_model::tests::a_formatted_list_is_kept_per_level`;
  `advanced_in_effect` says what a desktop-only Advanced row would need.
  Calibration's Basic sentence still names the devices seen last, not
  those in use: the web knows a device only from a play's sound, and
  desktop's current one (`devices::Devices`' last) would have to reach
  the page's builder through both shells; left as it is. (Round SF:
  done. Both shells tell the page the devices in use,
  `calibration::set_in_use`: desktop each second as it looks at them,
  the web its screen when the page opens and the sound output as the
  last play this session probed it; a sound output the web has not
  probed yet, before any play, is still the one seen last.
  `the_basic_sentence_names_the_devices_in_use`.)
- The results' reveal holds a grade's floor exactly (`Counted::text_at`
  forgives floating point's last bits before its cut and holds the
  number between 0 and its value; another ruleset's percent is the
  grades' basis as written, so ITG's 55.004 % holds C at 55.00, not
  54.99), `play::tests::a_grade_held_shows_its_floor_for_every_ddi_percent`
  (every DDI percent, the Accuracy line exact in whole numbers) and
  `a_grade_held_never_shows_more_than_the_percent_elsewhere` (ITG, SM5).
- The HUD's score count agrees between frame rates within a frame, not
  exactly: it starts at the first frame that sees a change, and the
  frame does not carry when the score changed (more plumbing than the
  claim is worth); `ddi_actor::count`'s doc and `play-hud.md` say so,
  `count::tests::a_change_between_frames_counts_from_the_next_frame`
  shows it, and the old test is named for what it shows.
- The results ask for frames while their line waits its beat after the
  reveal (`Reveal.SayAfter`, 0 in the theme: latent), so it is said
  without another event, `screens::tests::a_results_line_waiting_its_beat_is_said_without_another_event`.
- Another ruleset's percent counts on the hundredths it is written with
  at rest (`ddi_engine::rules::written_hundredths`, `"{:.2}%"`'s), in
  the HUD and the reveal alike: a count no longer starts a hundredth
  back from the 96.77 % shown at rest (the cut fraction, 96.766),
  `score_count::tests::another_rulesets_percent_counts_from_the_text_shown_at_rest`.
- A results page whose embedding fails on the web (a card in its place)
  says the line held for the grade's landing at once (wasm only,
  unverified by a test). The web's `landed` callback finding the game
  borrowed: no path found (the play's frames stop before the results'
  host runs, the pads' hub and the results' frames run on their own
  callbacks); nothing changed.

## 20. Stage 5, round CH5: more choosers, and the start prompt's (2026-11-30)

The maintainer tried rounds CH3 and CH4 live ("I've checked the tweaks
and they seem great"); this round adds the next choosers of section 4.5
and opens them from the start prompt. Every one follows the template of
section 17: its framing (`StillPicture`) and whether its tiles move
(`chooser::Liveness`) are its entry's, never special cases in the
dialog; a tile shows what the option changes, as large as the tile
allows.

**The start prompt's rows open their choosers.** A play option's row
that has a chooser in Options (Arrows, Pump single, Appearance, Lane
cover, Fewer notes, and on a touch screen the touch controls and their
size) opens the same chooser over the prompt, by the same presses:
Enter or a controller's confirm on the row (never Start there now), a
tap on its label, its value or its mark (the four small tiles before
◀, drawn on those rows alone); Left, Right, ◀ and ▶ still step the
row. The chooser is made from the prompt's own `PlayOptions`
(`PlayOptions::chooser`, `prompt_options::chooser_source`,
`PromptScreen::with_choosers`, handed by both shells), worded at the
level shown, with only the strips of rows the prompt shows (Touch
controls' Extra button is Options' alone), and a pick is this play's
option (`PromptChoice::Option`), as a step of the row is: nothing
stored until Save as default.

- *The countdown*: opening a chooser stops it, as any other choice than
  Start does (`Countdown::Cancelled`); while one is open nothing starts
  the play (Start waits, as after any other press). Back (Escape, a
  pad's Back, Close, a tap outside) returns to the row, focused, nothing
  changed; a pick closes the chooser on the row, its value changed.
- *The play starting* closes a chooser over the prompt (a flag the
  prompt sets as Start is chosen or the loading screen comes,
  `ChooserDialog::dismissed_by`): it is never over the loading screen,
  and its tiles are given up as for any chooser gone (`Stills::owner`).
- *A room's stage's prompt and a watched one* have no play options'
  rows (the player's options there are not offered: unchanged), so no
  chooser opens on them; the flag above would close one if one ever
  did, as the stage's start closes the prompt and what it owns.
- *Covered*: the prompt's controls diagram is not drawn under a chooser
  (its picture told nowhere, its demo standing), and the prompt asks no
  frames for it meanwhile.
- *Where*: the whole screen but a margin (32 px on a wide screen, 12 on
  a phone), down over the prompt's key hints (which are not the
  chooser's).

**The new choosers** (`options_choosers.rs`):

| Chooser | Row | Tiles | Framing | Live |
|---|---|---|---|---|
| Pump arrows | `pump_noteskin` (Pump single; shown where pump skins are there) | "As above" (the arrows' skin drawn on the pump layout) and each pump skin, "Imported" (web) or "In your song folders" (desktop) under one the player brought | `field_alone`, the showcase on Pump single's five lanes | the focused one |
| Cursor | `cursor_style` | Infinito cursor, Infinito arrow, System | a drawing of the 2D pass (`Picture::Moving`): the look's pointer art at four times the size chosen (within the tile), the System tile a plain outline with "Your system's pointer" | the focused one charging, as the pointer does over a button (stage 3, fully charged, where still) |
| Appearance | `appearance` | Normal, Hidden, Sudden, Both, Stealth | `field_alone`: a stream of eighths stepping across the lanes the whole height of the field (`options_choosers::travel`), in the player's skin, the choice's visibility on each note | the focused one (five choices) |
| Lane cover | `lane_cover` | Off, Sudden+, Hidden+, Both, at the heights the player has (25 % each by default; the heights are numbers, their own rows) | as Appearance, the covers drawn over the lanes | all four (four or fewer: `LIVE_MOST`) |
| Generated background | `generated_background` | Off (the play's plain ground, a drawing of the 2D pass) and the four looks | `StillPicture::generated`: the look alone filling the tile, no field, at full light | the focused one, running on the music from its still's moment |
| Generated colors | `generated_palette` | the chosen look (Field and lines where it is Off) in each of the five palettes | the same | the focused one |

Under reduced motion every tile is a still (the cursor fully charged).
Each tile is named as its row names the value, at the level shown, in
the UI's language. Arrows', Pump single's, Note colors' and the
phrases' tiles now leave the player's Appearance and Lane cover out (a
Hidden player's arrows tiles were half empty): those tiles are about
the notes. The field preview's phrase (`FieldPreview::draw_phrase`)
draws the player's Appearance on its taps as a play's frame does (the
long notes' bodies it cut already); the lane covers come with the
demo's frame.

**The music for the generated tiles** (4.5: "a music analysis in
Options"): an excerpt of the first bundled song's preview (Beatucada:
from its preview's start, 12 s, `ddi_shell::stills::MusicExcerpt`,
`EXCERPT_SECONDS`), analyzed once a session off the frame the first
time a chooser's generated tile wants it (`Stills::wants_music`, then
the shell's `Sources` given by `Stills::set_sources`): desktop decodes it and analyzes it on a thread of its own
(`crate::chooser_music`); the web reads the file, decodes it on an
`OfflineAudioContext` (no audio starts, no gesture needed) and
analyzes it 3 ms an animation frame (`crate::chooser_music`). The
stills show the excerpt's loudest moment in its middle half
(`ChooserMusic::moment`); a live tile runs on from it round the
excerpt; the beat is the song's tempo there. Where none can be had the
looks are drawn on the beat alone. No sound plays (the chooser is
silent; sound previews stay recorded for later, section 15). The tiles
are drawn by the generative pass of the stills' service
(`ddi_shell::stills`: one `GenerativePipeline`, each draw its own
submission, kept by look, palette and size; no skin, no field preview).

**Section 4.5, as it stands:**

| Line of 4.5 | Built |
|---|---|
| Generated background | built (CH5) |
| Generated colors | built (CH5) |
| Cursor | built (CH5) |
| Appearance and Lane cover | built (CH5): stills of the field alone, the focused tile live (Lane cover's four all live), not miniatures |
| Pump arrows | built (CH5) |
| Background frame | built (ST5, section 25): the generated background's still on a wide screen, the frame's shape lit and the rest darkened |
| Opponents' fields | built (ST5): drawings of the 2D pass, twelve a side or four, not stills |
| Chat style | built (ST5): both tiles moving, drawings of the 2D pass |
| Field + hand layout | built (ST5): the screen, the field and the hand's frame, drawn |

**What it costs** (desktop offscreen on the test build, dependencies
optimized, our crates at `opt-level` 1; this Mac under other work, load
average 110 to 150 during the runs: the times are upper bounds; a frame
is the UI updated, drawn, submitted and waited for; `costs` in
`choosers_offscreen`, `DDI_CHOOSER_COSTS=1`):

| 1280×720 (1688×780, 780×1688) | Last still in | Longest frame filling | A frame open (mean, p95) | Live | Skins held |
|---|---|---|---|---|---|
| Options idle | | | 2.4 ms, 2.8 (3.5, 3.1 ms) | | 1 copy, 163 MB |
| Arrows (for comparison) | 0.96 s (1.10, 0.96) | 87 ms (64, 98) | 3.6 ms, 5.2 | 1 | 2 copies, 218 MB |
| Note colors (for comparison) | 1.28 s (1.24, 1.22) | 92 ms (86, 80) | 8.2 ms, 16.5 | 3 | 1 copy, 163 MB, 5 renderers |
| Appearance | 0.24 s (0.27, 0.26) | 53 ms (56, 54) | 3.5 ms, 5.0 | 1 | 1 copy, 3 renderers |
| Lane cover | 0.47 s (0.25, 0.24), its four live 0.7–1.1 s later | 65 ms (54, 53) | 5.1 ms, 7.5 (8.0, 5.3) | 4 | 1 copy, 6 renderers |
| Generated background (its music made on its thread: 190–220 ms, once a run) | 0.25 s the first time, 0.02–0.03 s after | 9 ms (8, 5) | 3.3 ms, 6.1 | 1 | no skin |
| Generated colors | 0.02 s | 4 ms | 2.8 ms, 3.7 | 1 | no skin |
| Cursor | at once (a drawing) | 3 ms | 2.7 ms, 3.3 | 1 (the 2D pass) | no skin |
| The prompt's Arrows chooser | as Arrows'; the first opening makes the stills' renderers (the prompt does not make them ahead as Options does) | | | 1 | |

The web's numbers are in the round's note
(`target/scratch/mp/ch/NOTE.md`, "Round 5").

**Tests.** `prompt::chooser_tests` (Enter on a row opens its chooser,
never Start; the countdown stopped and nothing started under it for
four seconds; Back to the row, nothing changed; a pick this play's,
nothing stored; a tap on a label or a mark opens it, ◀ ▶ still step, a
row without one still cycles; the play starting closes it and gives its
stills up; at Basic only the rows shown; the touch chooser with the
prompt's strips alone), `options_tests`'
`pump_arrows_open_a_chooser_of_the_pump_skins_on_a_pump_layout` (an
imported pump skin, `pump/cmd`), `the_cursor_chooser_is_drawn_and_its_focused_tile_charges`,
`appearance_and_lane_cover_show_notes_travelling_down_the_lanes`,
`the_note_choosers_draw_their_notes_without_hidden_or_a_cover`,
`the_generated_backgrounds_choosers_show_each_look_and_palette`;
`ddi_shell::stills`' `generated_tiles_wait_for_their_music_asked_once`,
`an_excerpts_moment_is_its_loudest_and_a_live_tile_runs_round_it`,
`an_excerpt_is_the_preview_at_the_display_tempo`; the `qps-ploc` walk
opens every new chooser on both platforms; desktop's
`choosers_offscreen` (every chooser, now at Advanced, the new ones
included, their live tiles waited for as a state) and
`prompt_choosers_offscreen` (the prompt's Arrows chooser at the three
shapes on the GPU: opened, filled, Back, a pick this play's alone).

**Choices made where the brief left them** (each one line to change):

- The cursor's tiles draw the art at four times the size chosen (the
  sizes read against each other), within the tile; no real-size copy.
- The generated tiles are drawn at full light, not at the player's
  background brightness (the look is the subject; Behind the arrows is
  the brightness's chooser).
- The excerpt is Beatucada's preview, 12 s from its start; its stills'
  moment the loudest in its middle half; the beat from its tempo there
  (desktop) or its display tempo (the web).
- Lane cover's tiles are all live (four, `LIVE_MOST`; their frame cost
  under 8 ms here); Appearance's five, the focused one.
- The prompt's chooser covers the prompt's key hints (they say Start,
  which Enter is not there).

**Not done, and questions.**

- The rest of 4.5 (Background frame, Opponents' fields, Chat style,
  Field + hand layout), sound previews and visualizers, the skin's
  credit line: not this round.
- The prompt does not make the stills' renderers ahead (Options does,
  once idle a second): the first chooser opened on a prompt makes them
  as it opens (one frame of 100–200 ms on the web, section 17).
- *Question*: Lane cover's heights are numbers, their own rows; the
  chooser shows the modes at the heights the player has. Should a mode
  chosen there with heights of 0 show the default 25 % instead?
- *Question*: the cursor's System tile is words in an outline; a
  drawing of a generic arrow outline would read sooner, but is ours to
  draw, not the system's.

## 21. Settings: the tree and the home (round ST1)

The first round of the options redesign the maintainer approved on
2026-12-01 (the proposal "Options as choosers", third draft, its
"Decided" answers and "Decided: names and the shortcut"). Every row is
there as before, with the same id, stored key, words (but the switch's
label, below), values, level and effect; what changed is the screen's
name, its sections, their groups, a few second places, a home before
the sections, and two ways to open it from anywhere.

**The name.** The screen is "Settings" (設定, a draft) wherever a person
sees it: its header and title, the start menu's choice, song select's
link and More item, calibration's button, every sentence that names it
or its sections ("Settings → General", "Settings → Sound"), and the
switch "Show advanced settings". "Options" stays only for what a player
chooses for one play on the start prompt. The code keeps `options`
(modules, ids, `ThemeState`'s fields, `OptionsScreen`): no rename.
The web's route is `#/settings`; `#/options` is still read, and the
router puts `#/settings` in its place in the same history entry
(`router::settings_address`). Desktop's `--screen settings`, `options`
still taken.

**The tree** (`options_tree.rs`'s `TREE`: home → section → group → row):

| Section | Groups (rows) | Also shown here |
|---|---|---|
| Gameplay | Speed and direction (Speed, Reverse, Charts with their own speed, Scroll action); Easier (Fewer notes, Limit jumps, No long notes, No stretch); Twists (Turn, Appearance, Lane cover, its two heights); How strict (Timing difficulty, Practice, Boos); Other rulesets (Rules for each chart, Ruleset, StepMania's seven rows, Kept plays); Dancing☆Onigiri rules (its three) | Start countdown |
| Look | Arrows (Arrows, the skin's parameters, its Remove, Pump arrows, its Remove and parameters); On the field (Field position, Judgment words, Score display, Ghost of your best, Lyrics, Timing error of each hit, Receptor snap); Background (Background brightness, Field filter, Background videos, Random movies, Generated background, Over song backgrounds, Generated colors, Background frame); Dancing hand (its four) | Reduced motion, Opponents' fields, Dancing hand in Battle |
| Sound | Volume (Volume, Sample); Game sounds (Assist clap, Mine sound); Announcer (its rows, Your own announcer); In time with the music (Calibration, the two default offsets); Known devices (each device's offset and Forget) | |
| Controls | Keyboard (Bindings for, Any device, Keyboard, a key a lane); Touch screens (its three); Controllers (Poll every millisecond, none connected, each controller's rows under its name) | Calibration |
| Songs | Before a song (Start countdown, Chart ratings); More charts (Without onigiri, Without center, Pump on 5 keys, 5 keys on Pump); Where songs come from (desktop: song folders, then the plugins, a group the shell adds) | |
| Battle (id `Multiplayer`) | During a stage (Opponents' fields, Dancing hand in Battle); Room songs (Room songs ahead); Twitch chat (Twitch chat in rooms and its four) | Twitch access |
| General | Level and language (Show advanced settings, Language); Menus (Reduced motion, Cursor, Cursor size); Your data (Play history, the three resets); Online and privacy (Twitch access, Send usage statistics, Send error reports, Privacy, Terms of use, Sharing's four behind their switch); Troubleshooting (Graphics, Debug overlay, Autoplay demo, Experimental settings) | |

**Placed by judgment** where the proposal's tree and the code differ
(the code is right about which rows exist):

- Dancing☆Onigiri's three rows ("Gauge", "Judge range", "Excessive")
  keep a group of their own after Other rulesets: their labels do not
  say whose they are without it.
- Known devices is a group of its own after In time with the music
  (the proposal listed it as a row of that group): a device's rows have
  no name of their own but the device's.
- Controllers' group puts Poll every millisecond and the "none
  connected" row first, each connected controller's rows after them
  under the controller's name (a group's name over its first row would
  otherwise take the controller's).
- Keyboard holds Bindings for and Any device, as the proposal drew it,
  though both serve controllers too.
- More charts holds the four versions together (no Simplify and
  Convert headings, which went).
- Sharing's four are the last rows of Online and privacy.

**Second places** (`Branch::also`): the same row, the same id, words,
values, chooser and effect, under a last group "From other sections"
(ほかの分類から), marked `OptionDef::also` with its home. A change in
one place shows in the other at once (it is one setting). A section's
count of changed settings and its Reset count a row in its home alone
(`basic_view`, `changed_in`, `OptionSection::changed`); the find lists
it once; the start prompt takes rows from their homes
(`rows_by_id`); the record (`options_rows_tests.rs`) holds each row in
its home. The theme's state says a second showing's home
(`ThemeState::option_also`, the web's `ui.theme.optionAlso`), and the
saved place of a row in its second place is that section's.

**Shell groups.** A section a shell adds (`World::sections`, desktop's
Plugins) is placed by `Entry::Shell` as a group of the tree's: the
plugins in Songs' Where songs come from, after the song folders, their
name ("PLUGINS") over their first row and their lead (what a plugin is)
under it (`OptionDef::lead`, a paragraph over a row, in place of a
section's). A shell section the tree does not place is a section of its
own after the seven. Songs' Reset at Basic hands the plugins' switches to
the shell (`shell_changes`).

**The home** (`options_home.rs`, a view of `OptionsScreen`): under the
shared bars (the header "SETTINGS"), the find field at the top, then a
tile a section (four a row on a wide screen, two sideways on a phone,
one upright): its name, a line of what is in it
(`options-about-*`, plain words), a value now where it reads well
(`Branch::glance`: Gameplay's speed, Look's arrows, Sound's volume,
Songs' countdown, General's language), and "N settings changed" where
any differ (`OptionSection::changed`, counted in their homes at both
levels); then the level's tile, "Show advanced settings" On or Off, the
same setting as General's first row, with "N hidden settings changed"
at Basic. The arrows and W A S D move in the grid (Up from its top row
to the find field, Down from it back to the tile it came from), Enter, a
confirm or a tap opens a section (the level's tile flips the level and
stays), the shoulders and Tab step the tiles, Back leaves Settings to
its caller. Inside a section the rail stays and Back returns to the
home on that section's tile. The home opens on the section last visited
(`options::last_section`, for the session); a place saved on the home
(the web's history state: its tile's section, no row) opens it there,
one saved in a section opens that section on its row, as before. The
home shows no field preview (`UiRequest::FieldPreview(None)`); P and
the preview stay as they were inside a section. Between home and
section the bars stay and only what is in them changes; the other
view's parts come in (`swap_view`), fades alone under reduced motion.

**History.** A section is one step of its own over Settings' route
(`Screen::back_steps`): the web keeps one history entry over the route
while a section shows, so the browser's Back returns to the home (the
menu's Back reaching the screen) and from the home to the caller. The
browser's Forward into a section's entry is refused as for a dialog's
(the host goes back over it): a Forward does not open the section
again. A reload in a section opens that section on its row.

**The find field.** `/` starts typing (as song select's search); Up
from the top row of tiles reaches it, Enter types into it. As it is
typed, the tiles give way to what it finds: each setting by its label
in the language shown in both its wordings (the plain one and
`.advanced`), or by its section's or group's name, folded as song
select folds (`ddi_library::search::Query`, the env's `fold`), those
named so first. A row lists its name, its section and group, its value
now and, at Basic, a quiet "Advanced" on one shown only at Advanced.
Down (from the field or its last character) reaches the results, Enter
opens the focused one (the first from the field): its home section on
its row. At Basic an Advanced result is shown in its section for the
rest of the visit (`OptionsModel::reveal`, `OptionsCall::Reveal`; its
level and the stored level unchanged), hidden again once Settings is
left (`end_visit`); the section's "Show" could not do it, since Show
turns the level to Advanced for good. Back from the section returns to
the results, the field's text kept; its × clears it. Nothing found:
"No setting has that name." The index of every row is made only once
the field is typed into (`OptionsCall::Index`, `OptionsModel::index`:
the rows made at both wordings), so a change of a row makes them once as
before (`options_makes_its_rows_once_a_change`); each row's names are
folded once with it, not at each key (`Home::folded`).

**The shortcut and the Mac's menu item** (`Ui::open_settings`,
`Ui::settings_available`, `Screen::settings_target`): from the screens
that open Settings today, as their own button does (the start menu's
choice, song select's link, a room's song select's, calibration's
menu's button), and from the results (`ResultsScreen::with_settings`:
desktop over them, the web from a kept play's results with that play's
results' address put in the entry's place so Back returns to them; a
play not kept, a scene and a stage's results on the web have none).
Never with Settings open (anywhere on the stack), a dialog, popup or
chooser over the screen, a field typed into, a control being bound, the
chrome focused; never on a play's prompt or during a play, a replay, a
stage or its Ready card, the editor or a calibration test (their screens
offer none). Matched by the comma's character (`KeyEvent::key`), never
its key's place. The web and Windows and Linux: Ctrl+Comma
(`SettingsKey::Ctrl`); on a Mac the browser keeps ⌘, (never prevented).
macOS app: "Settings…" (`shell-menu-settings`) in the app menu directly
under About and its separator, ⌘, as its key equivalent, named in the
UI's language with the menu's other items, enabled by
`validateMenuItem:` from `settings_available` every turn of the loop;
the window has no settings key on macOS, so the menu's ⌘, and the
window's keys never both fire. No key hint shows it (none fitted beside
a Settings button without crowding song select's footer at 1024 px).

**Round ST1b (2026-12-01): the modes' names.** The maintainer named the
modes: "Battle" (バトル) for what the screens called Multiplayer, and
"Freeplay" (フリープレイ, one word) for Singleplayer; "Arcade" is
reserved. The start menu's choices, the Battle home's title and header,
the Settings section (its id stays `Multiplayer`), its row "Dancing hand
in Battle" and every "Settings → Battle → …" path say so; sentences that
describe playing with others ("an online room", "a host's chat") or
alone keep their words, and the Infinito skin's Shock arrows description
keeps "a multiplayer stage" (its English must be its `metrics.ini`'s).
Code ids, routes (`#/mp…`), flags and debug fields are unchanged. The
rows record changed by the one label. A section's first group heading has
10 px of room above it (`FIRST_HEADING_ROOM`): its top was cut under the
focused row's ring in Japanese.

## 22. Settings: cards (round ST2)

The second round of the redesign the maintainer approved on 2026-12-01
(the proposal's Mock A, its "What it costs" and the decided answers 6
and 7: "Acceptable" for Left and Right no longer stepping a value, "Yes,
replaced" for the field preview beside the list). Every row is still
there with the same id, words, values, level and effect
(`options_rows_tests.rs`'s record unchanged); what changed is how a
section shows them and how they are moved through and changed.

**Bands and cards** (`options_cards.rs`, a view of `OptionsScreen`). A
section's groups are bands in the tree's order, each band's name over it
(the group's heading, as before), each row a card in a grid. A band starts
a line of its own, but for one that fits whole in what is left of the line
before it (Look's Dancing hand beside Background at 1280×720); a band's
cards wrap. Four cards a line at 1280×720 (as many as are 210 wide or
more), two sideways on a phone, one or two upright. A card is 100 tall
(92 upright): on its left the picture of its current choice (66 wide,
the card's height less 16) where it has one, then its name (on two lines
at most, muted) and its current choice in words, larger where there is no
picture. The count of the settings changed at Advanced, with Reset and
Show, is a strip across the section's end, as it was its last row. A
group's lead (the plugins' paragraph) is over its band.

**A card's states.** Focused: the active outline (as every focused thing).
Changed from its default: an accent dot at its top right (never on a
second place: a row is counted in its home). A second place: its edge
dashed and, under its value, its home ("In General", `options-card-home`).
Unavailable (no choice and no button, as the Imported songs row with
nothing imported): dimmed, its note saying why. A number's card has − and
+ at its right (a tap steps it); a slider's (the volumes) its track along
its foot, dragged or tapped as before; a card of buttons shows them along
its foot, the one minus and plus light lit while focused.

**What a card opens** (Enter, a controller's confirm, a tap or a click on
it):

| Row | Opens |
|---|---|
| With a chooser of pictures (`data.choosers`) | the chooser, as before |
| On and Off with no chooser | flips in place |
| Any other with choices or a number | the chooser dialog with its choices as tiles of words (`options_choosers::words`: no pictures, nothing for the shell to draw; a list longer than 40, the speeds, offsets and volumes, shows 40 of its values evenly spaced, its ends and the value chosen among them, the rest a step away by minus and plus) |
| Buttons | the lit one pressed (its dialog, its page, as before); a tap on a button presses that one |
| The count's strip | its lit button (Show, as before; Reset by minus) |

The interim chooser of words is the same `ChooserDialog`; the start
prompt's rows are untouched (they open what they opened: `spec` alone).

**The keys.** The arrows and W A S D move between cards by where they
are: Left and Right along the cards in their order (on round the lines and
across bands), Up and Down to the nearest card of the line above or below,
across bands; Up from the first line reaches the header's buttons as
before. Minus and plus (`-` and `=`/`+`, the number pad's, and a standard
controller's triggers, LT and RT, which no menu action took:
`Input::Step`, `Hints::triggers`) step the focused card's value by one
where it has an order, stopping at its ends, without opening it; on a card
of buttons they move the lit one. Tab and the shoulders change section;
Back returns to the home. The footer says ↑↓←→ Setting, − + Change, ENTER
Open, P Preview, TAB Section, ESC Back (a controller's: its directions,
its triggers, its confirm, its shoulders, More, Back), and links Back,
Calibrate and Preview. The mouse over a card focuses it (never scrolling;
not for half a second after a key, so that cards built again under a
still pointer do not take the focus from the keys); touch scrolls the
cards and taps them. The saved place is the card focused, as the row was,
and the find field opens on its card.

**The Preview key** (`OptionsScreen::preview_pane`). The field preview is
no longer beside the list: nothing of it is drawn while the cards show
(`UiRequest::FieldPreview(None)`). P, the footer's Preview link or, on a
phone, the Preview button beside More shows it over the whole area between
the header and the footer (a phone's: from the sections' strip down), with
every setting applied, the whole play in the screen's proportion where the
dancing hand's layout asks (`preview_whole_play`); its title row says the
layout shown with ◀ ▶ and its line of tags, Close at its end. Left and
Right, P and Shift+P, ◀ ▶, a controller's directions and triggers change
the layout (no setting: the preview's own, as before); Back, Close or a
tap outside closes it on the card it was opened from. A chooser open still
covers everything. The start prompt's diagram and its own preview are
untouched.

**Upright (Mock F).** The bands fold: the focused card's band open, its
line marked ▾; every other a line with its name and its settings' current
choices ("ON THE FIELD  Center · English · Score · Off · On…"), ▸; a tap on one opens it on its first card; the
arrows move by the bands all open, so Down past a band's last line opens
the next. The count's strip shows as it is. Preview from the button beside
More.

**Pictures** (`Art`, made again with the rows): a row whose chooser has
stills shows its current choice's still, the chooser's own tile
(`options_choosers::current_in`, made from the rows shown: no rows made
again), asked of the shell as a chooser asks (`UiRequest::Stills`, its
owner the screen, its sources `card-still/<row>`, at the chooser's natural
size, so a chooser opened on it may find it kept), shown whole in the
card's picture; a chooser's drawing of the 2D pass is drawn as its tile
draws it (Judgment words, Touch controls, the cursor standing still,
Generated background's Off); the switches shown at Basic without a chooser
draw the thing they add (`options_cards_art.rs`), faded and struck through
when Off; every other card its value in words. Nothing on a card moves.
The cards ask for their stills while no chooser is up; a chooser asks for
its own (which replace theirs at the shell), and once it is gone the cards
ask again (kept ones come at once). A section without stills asks nothing
and gives nothing up, so the stills' preview keeps the cards' skin while
Settings is up, as Options' preview kept it before (one copy, shared:
going back to Look uploads nothing); it goes with the screen
(`Stills::owner`). The stills' preview lets any other skin go once nothing
waits (`ddi_shell::stills`): after Arrows' chooser, its last tile's skin
is not kept.

**The home (Mock G).** Look's tile shows its arrows' still, the Arrows
card's own, asked once the home has idled a second (with the choosers'
renderers made ahead), so nothing loads under the home's entrance; Look's
Arrows card then has it at once.

**What it cost, and the frame Firefox stopped for.** The chooser rounds
left Firefox's 150 to 200 ms frames while a chooser filled (Arrows 156,
Note colors 166). A Gecko profile of a page of cards filling (Firefox
headless, WebGL2) put them in synchronous waits on the GPU process for
shader programs: `getShaderParameter(COMPILE_STATUS)` 274 samples,
`getProgramParameter(LINK_STATUS)` 90, against 56 for texture uploads.
Installing a skin on a renderer made every material's twelve pipelines in
one frame (`TexturedPipeline::add_material` from `skin_material`).
`Renderer::warm` (a play's renderer's, behind the start prompt) now
registers a material's shader alone and its pipelines come three a frame
(`warm_pipelines`); the stills' preview and the live tiles draw a still
only once their renderer is warm (`FieldPreview::warm`, `ddi_shell::stills`).
The same page then filled with no frame over 60 ms (it had one of 337).

Measured 2026-12-01, this Mac under other work (load average 8 to 19
during the runs); headless browsers on the release bundle, walk
`target/scratch/mp/st/walks/cards.mjs`, every section opened from the home
by Enter, at Advanced and Basic, 1280×720, 390×844 at 3×, 844×390 at 3×;
frames from `requestAnimationFrame` (Chrome holds 60 Hz, Firefox 120);
desktop offscreen on the test build (`costs`, `DDI_CARDS_COSTS=1`):

| | Chrome WebGPU | Chrome WebGL2 | Firefox WebGL2 | Desktop (Metal) |
|---|---|---|---|---|
| Stills a page asks for | Gameplay 5 (Basic 3), Look 6 (Basic 4), the rest none | the same | the same | the same |
| Gameplay's cards filled (the first section with stills) | 0.08–0.13 s, no frame over 17 ms (33 once) | 0.07–0.09 s, none over 33 | 0.05–0.37 s, longest 10–81 ms (over 50 ms in two runs of twelve) | 2.2 s cold, one 358 ms frame (the skin read and its textures uploaded, as Options' preview's first load was before); after, 0.01–0.12 s, longest 4–96 ms |
| Look's (its Generated tiles wait for the music) | 0.09 s Basic; 0.49–0.6 s Advanced, none over 17 | 0.07 s; 0.43–0.49 s, none over 17 | 0.03–0.11 s Basic; 0.7–2.4 s Advanced, longest 11–51 ms | 0.01–0.3 s, longest 6–82 ms |
| The same page before the warming (first build) | 0.35–0.5 s, longest 133–150 ms | 0.4–0.48 s, 133–150 ms | 0.65–2.2 s, 183–366 ms | — |
| GPU held in Settings | one copy of Infinito, 78–93 MB | the same | 80–93 MB | 163 MB (one copy) |
| A frame at rest on cards | 16.7 ms (vsync) | 16.7 | 8.7–12 ms mean | 2.4–4.8 ms mean |
| The Preview opened (P) | 0.06–0.08 s, none over 17 | 0.1 s, one 83–100 ms frame | 0.2–0.33 s, one 190–300 ms frame | — |
| The home idle (renderers made ahead, Look's picture) | none over 17 | 33 once | one 35–250 ms frame | — |

The cards fill well under CH5's chooser costs in every browser; nothing
was lowered from what a page asks for. Left: the Preview's first opening
(Options' field preview made and its skin put on it in one frame: 190 to
300 ms in Firefox) and the home's idle frame (the stills' renderer made
ahead, and Look's picture's skin read) are single frames off any press's
path but P's; staging a skin's texture uploads over frames (desktop's
cold 358 ms) is still not done (section 17).

**Tests.** `options_tests`: `a_cards_picture_is_its_choosers_still_a_drawing_or_its_words`,
`every_basic_switch_without_a_chooser_has_a_drawing`,
`the_arrows_move_between_cards_by_where_they_are`,
`minus_and_plus_step_a_card_and_a_pads_triggers_do_too`,
`a_second_place_is_dashed_with_its_home_and_a_changed_card_marked`,
`a_chooser_over_the_cards_asks_for_its_stills_and_the_cards_theirs_after`,
`upright_the_bands_fold_one_open`,
`the_homes_look_tile_shows_its_arrows_once_idle`,
`a_tap_on_a_card_opens_its_chooser_and_a_tap_outside_closes_it` (the
chooser of words and a switch flipped), the Preview's
(`the_preview_is_told_once_and_again_when_it_moves`,
`the_preview_layout_is_available_in_every_section_without_changing_play`);
every earlier test driven by cards (minus and plus where they stepped,
Right and Left along the cards where they went down the rows); the theme's
`options_fit_every_size` and `a_focus_moved_along_the_rows_matches_a_screen_built_with_it`;
the `qps-ploc` walk over every section's cards, the Preview and the
chooser of words; desktop's `settings_cards_offscreen` (every section at
both levels from its top to its end, the shapes, a second place, a changed
card, the chooser of words, the Preview at three layouts, the clips, the
costs), and the earlier offscreen tests opening the Preview where they
waited for Options' preview.

**Choices made where the brief left them** (each a line or two to change):

- A card is horizontal (Mock A): its picture at its left, 66 wide, the
  chooser's still shown whole in it (portrait stills are small there).
- A band inline beside the one before only where it fits whole and both
  have headings.
- A long list's chooser of words: 40 of its values evenly spaced.
- Minus and plus stop at a value's ends (no wrap); Enter on a switch wraps.
- The hover takes the focus but for half a second after a key.
- A card of several buttons: Enter presses the lit one, minus and plus
  light another (its buttons tapped directly).
- The home's picture is Look's alone, on the wide home's tiles (a phone's
  are too short), asked once the home idled.
- The keyboard's minus and plus: `-` and `=`/`+` and the number pad's.

**Not done, and questions.**

- The picture backlog: every card in words (the list in the round's note,
  `target/scratch/mp/st/NOTE.md`, "Round 2"), Dial, On/Off tiles and
  Explained (rounds 4 and 5).
- *Question*: a folded band's line lists its values without names; with
  long values (Background's "Field and lines") it cuts. Names, or fewer?
- *Question*: Settings' first opening on a fresh session still reads and
  uploads the skin in one frame (desktop 358 ms cold); staging uploads
  over frames is the remedy (section 17).

## 23. Settings: the room (round ST3)

The third round of the redesign the maintainer approved on 2026-12-01
(the proposal's "The room in Options", Mock H, and the decided answers 2
to 5). A room's rules (the Rules pop-up) and its host's settings (Host
options) became settings like any other, in two places; the Rules pop-up
and Host options' settings rows are gone.

**This room** (`options_room.rs`'s `RoomPart`, the tree's first branch,
`Room`): the first section of Settings while it is opened from a room, a
CPU practice or an online room (`OptionsModel::with_room`). Opened from
the room's **Room settings** button (a footer link in the Rules link's
place, its key R; a phone's More item), from the room's Settings link and
the shortcut, and by the hidden option that opened the Rules pop-up on
entering (`Settings::multiplayer_rules_first`), it opens on This room
(`OptionsScreen::on_room`) and Back there returns to the room; elsewhere
Settings opens on its home as before. Its groups:

| Group | Cards (ids `room.*`) | Takes effect |
|---|---|---|
| Match rules | Changes apply (during a match), Stages, Timing difficulty, Stray presses, Attacks (and while On Shocks per attack, Attacks at once), Charts, When life runs out, Points, Song choice and under Group Repeats (a room with a song list), Joining during a match, CPU opponents (practice, and an online room that plays live) | with the bar |
| (the bar) | how many changes wait and from which stage, or the room's refusal; Apply and restart (during a match, where it may), Discard, Apply | |
| Room settings (an online room's) | If the host leaves, Who can add songs, Room songs at most, When the list is full, Twitch bans, Show my Twitch chat, Audience | at once |
| You | Play or watch, Targeting (where attacks are offered) | at once |
| When you host | Keep as my defaults | at once |

Every card's words are the room's own messages (labels, values, the
sentences under the Rules pop-up's rows and Host options' as each card's
description, each only where it applied); new words only for the
section, its groups, Play or watch, Keep, the bar, the notes on a card
read alone and a sentence for the cards that had none.

**It reads and writes the room.** The rows are made from the room each
time they show, and followed each frame (`OptionsCall::Tick`: the room's
version moved, the rows again; a refusal the room holds said in a notice
over Settings, in the room's words; a trip through Twitch a Twitch card
asked for shows its code on desktop as Host options did). Who may change
a card is the room's (`ddi_room::can` through `RoomClient::may` and its
`may_…`): one the player may not change is read and never opened
(`OptionDef::locked`: no minus and plus, Enter and a tap open nothing, a
locked card of buttons shows none), its note saying why ("The room's
hosts change this." for the rules, "The room's host changes this." for
the owner's settings, the Rules pop-up's note on what cannot change from a
later stage); a member reads every rule and has no bar.

**The bar** (`options_room::APPLY`, a strip under the match rules): the
rules changed are held by the screen (the next match's draft and, during a
match, the draft of the stage a change lands on) and marked (the card's
changed dot against the room's rules); the bar says "N changes wait ·
apply to the next match" or "· apply from stage N". Apply sends them as
the Rules pop-up did (`save_rules_at`, `change_stage_rules_at` on the
stage named, each based on the revision the drafts were copied at); Apply
and restart is asked once ("Restart the match?"); Discard puts the room's
back. A save someone else made meanwhile is the pop-up's case: the room's
rules shown as they are, the changes gone, said in the bar
(`Rejection::Stale`'s words). Until the room answers an online Apply the
cards show what was sent. With no change of the player's waiting, the
cards follow the room (another host's change, a stage beginning, a role
lost); with some, they are kept and only where they land is read again.
A pick is no one's save (round RHC, the maintainer's decision of
2026-12-10, undoing round DR's of 2026-12-08, which loaded the room's
rules over changes held as a match started): changes held as a match
starts (a pick or a draw's pick in the lobby, an Apply on its way
refused as stale for it alone) stay held, based on the room as it is
now (`RoomPart::follow_start`), moved where they can land: all a stage's
own, to the match from its next stage not begun (the room's
`rules_land_on`, "Changes apply" on it), else on the next match; a
change for a later stage whose stage began before it was applied lands
from a later one, and with no stage left on the next match. One quiet
line under the bar's count (the strip's note, first in its sentence)
says where they went until they are applied or discarded ("The match
started before you applied these changes. They now apply from stage
2.", "…to the next match, or to this one with Apply and restart.",
"Stage 1 started before you applied these changes. They now apply from
stage 2.", "No stage of this match is left for these changes. They now
apply to the next match."; one change "this change… It now applies",
round R4), and, while a group's draw counts down for the stage they
would land on, that it is being drawn and where a change applied now
lands ("Stage 1's song is being drawn. Changes applied now apply from
that stage."; "…from stage 3, after it.", a line the room never shows
today: the reducer ends a draw whose stage can no longer be drawn for,
so a draw's stage is always the one a change lands on). A value held that the room
now has is no longer a change; with none left the cards follow the room.
All of it is this device's: nothing sent, stored or seen by anyone else
before Apply. A hold of the room's own while a host edits (proposed as
`rules-hold-v0`, a room model revision 26: picks and draws waiting a
bounded time for an open edit) is not built.
Leaving Settings with changes waiting asks first ("Leave without
applying?", Cancel first; Discard and leave), the browser's Back too
(`Screen::guards_leaving`).

**When you host** (`state/hosting.rs`, `Settings::hosting`; rows
`host.*` in Battle's groups "When you host: match rules" and "When you
host: room settings"): the whole set a new room of the player's starts
with, changed in a room or out of one, saved as any setting. Before it
only the room's Twitch setting (`Settings::room_twitch`) and practice's
roster (`Settings::practice_roster`) were kept: both are read from their
old keys where the set has none (`Settings::host_defaults`) and written
into it from then on (the old keys left for an older build). A new CPU
practice room starts from it (`RoomClient::practice`, `host_rules`: a
rule the room does not offer left out and kept), its CPU players kept
apart as before (the last practice room's roster, the CPU opponents card
under When you host editing it); a new online room made here sends them
as its owner's first changes in its lobby once the room has answered
(`RoomClient::start_from_defaults` where `Online::take_made` says it was
made here: `SaveNextRules`, `SetHostLeaves`, `SetWhoAdds`,
`SetSongList`), its Twitch setting going with its making as before
(`POST /rooms {twitch}`): no room model revision, no server change. A
rule changed in a room is never a default by itself (Twitch rows
included: Host options' rows once were); Keep as my defaults copies the
room's (`HostDefaults::from_room`). Round RD2's rule stays: a trip for
the bans declined or failed leaves the defaults' bans Off.

**Roles.** What is done to a person stays with the Players pop-up: its
Host options button is Roles (`HostDialog` with the people alone: Make
co-host or Remove co-host or Let play, Make host), a tap on a person's
row opening it on them; a co-host has it only while someone may be let
play.

**The record** (`options_rows_tests.rs`): When you host's rows added at
its end (216 lines: 18 rows in six worlds at both levels); nothing else of
it changed. This room is in no recorded world (no room).

**Tests.** `room_settings_tests` (the button and R, the hidden option,
rules held marked and applied, the attacks rows, a room's missing rules
read, the roster, a match's From stage N, Next match and restart, each
kind of member, a stale Apply, leaving asked, Keep as my defaults and a
new practice from them, When you host and its old keys, a refusal said,
an online room made here starting from the defaults); the earlier room
tests driven through This room and Roles; the `qps-ploc` walk over This
room (owner, member, a running match, the roster) and Battle; desktop's
`room_settings_offscreen` over the fake room (pictures, and the clips
under `DDI_ST3_CLIP`).

**Choices made where the brief left them.** The button "Room settings"
with the key R; the room's Settings link kept beside it (both open This
room). The bar a strip under the match rules (scrolled with them), not
pinned to the screen's foot. "Keep as my defaults" a card of its own
under a last group "When you host". When you host has the list's size and
what a full list does too (Host options' rows), and the CPU opponents'
card; no Audience (a room's own). Back on This room opened from the room
returns to the room. The header's "Saved as you change them" is not said
on This room. The Players pop-up's button is "Roles".

**Not done, and questions.** The cards are words (the picture backlog;
the proposal's Dial, On/Off and Explained choosers are rounds 4 and 5).
The room's view's debug fields of the Rules pop-up (`RoomView::rules_*`)
stay, never set. *Question*: should the room's Settings link go, Room
settings being the one way in from a room? *Question*: round RD2 still
writes the declined bans into When you host from a room's trip.

## 24. Settings: the Dial and On/Off choosers (round ST4)

The fourth round of the redesign the maintainer approved on 2026-12-01
(the proposal's "Five kinds of chooser", Mock C and Mock D, and Mock G
for the home): the chooser is to be the one way a setting is set, and
this round replaces round ST2's interim chooser of words for the numbers
and for the On/Off rows. Every row keeps its id, words, values, level and
effect (`options_rows_tests.rs`'s record unchanged); a chooser's kind,
framing and liveness are its entry's (`options_choosers::entry`), never
special cases in the dialog.

**The Dial** (`ddi_ui::screens::dial`, `DialDialog` over a `DialSpec`;
which rows and what each draws, `options_dials.rs`). Opened from a
number's card as a chooser is (Enter, a confirm, a tap), over the same
area: the row's name and Done, its description, then one large picture of
the number's effect that follows the value shown, the number set large
with a sentence of what it means where the row has one, and a track with
marked stops along the foot, the value's knob on it.

- *Keys*: Left and Right (a pad's directions) step by the entry's step
  (Speed half a speed, a volume or a cover 5 %, an offset 10 ms, a
  cursor 4 px, the rest one value); with Shift, minus and plus (the
  number pad's too) and a pad's triggers, by one value; the shoulders
  and Tab by one too. A tap or a drag on the track sets the value under
  it, a tap on a stop's name that stop. Enter (a confirm, Done) keeps the
  value shown, set as the card's
  minus and plus set it (`OptionsCall::Change`; in This room held with the
  other rules for the bar); Back (Escape, a pad's Back, a tap outside)
  closes with nothing stored, as every chooser's Back does. Up reaches
  Done. While a dial or a chooser is up the footer's keys are its own
  (`OptionsScreen::chooser_footer`: ←→ Change, − + Finer, Enter Done, Esc
  Back; a chooser's ↑↓←→ Choice, Enter Choose, Esc Back).
- *Reduced motion*: every picture still.

| Row | Its picture | Live | Sentence | Stops, step |
|---|---|---|---|---|
| Speed (`speed`) | the field alone in the player's skin (Single, read downwards, no Appearance or cover), quarter notes stepping across the lanes a beat `speed` lane widths apart (an x-mod's arrow heights a beat), a still the shell draws (`StillPicture` with a `Phrase`, `options_dials::speed_phrase`) | yes: the notes move at the speed shown, at the field's demo tempo (150 beats a minute) | "In a song of average tempo, an arrow is on screen for about N seconds before you hit it." (Advanced: "At 150 BPM, a note is in view for about N s before its beat."), N the engine's own reading horizon (`ddi_engine::battle::reading_horizon`) for the player's play options at that speed, their scroll action and Appearance included, over a steady 150 beats a minute | each whole speed; ½ |
| Volume (`volume`) | a level meter: sixteen bars under a line at the level | while the sample can play | "A song's preview plays at this volume while this is open." ("How loud…" where none can play; "No sound at all." at 0) | 0, 25, 50, 75, 100 %; 5 |
| Announcer volume (`announcer_volume`) | the meter, standing | no | "The announcer says a line at this volume as you change it." | the same |
| Sudden+ and Hidden+ heights (`cover_sudden`, `cover_hidden`) | notes travelling down the lanes under that cover alone at the height shown (`options_choosers::travel`) | yes | none | 0–100 %; 5 |
| Hand frame width and height | the screen (16:9), the field's targets and the hand's frame at the share shown, aligned to the bottom, the hand inside | no | none | each; 1 |
| Cursor size (`cursor_size`) | the chosen pointer's art at the size shown, as it will be (not magnified) | no | none | 16, 32, 48, 64 px; 4 |
| Default audio and visual offsets, each device's (`profile.*`) | none | — | which way and by how much, from the description's sign rule ("You hear the music 12 ms later than the game's clock says.", "Arrows are drawn as if the song were 12 ms ahead.") | −250, −100, 0, +100, +250 ms; 10 |
| Chat opacity (`chat_opacity`) | lanes and their targets with chat messages across them at the opacity shown | no | none | each; 1 |
| Start countdown (`start_countdown`) | the Start button, its background filling over the seconds shown, round and round (Off: unfilled) | yes | "A song you choose starts by itself after N seconds." / "You start each song yourself." | each; 1 |
| A room's Stages (`room.stages`, `host.stages`) | the room's Picks part-way through a match of that many stages under "Stage 2 of N" (round BP; Open: "Stage 2", the stages to come fading out) | no | "A match of N stages." / "The match goes on until the host ends it." | each; 1 |
| Room songs at most (`*.list_size`) | a dot a song of a hundred, those the list holds lit | no | "The room's list holds at most N songs." | each; 1 |
| Shocks per attack (`*.shocks`) | as many shocks in four lanes | no | "Each attack puts N shocks into its target's lanes." | each; 1 |
| Attacks at once (`*.at_once`) | as many attacks coming at one field (No limit: more, fading) | no | "At most N attacks wait…" / "Any number of attacks may wait…" | each; 1 |

Background brightness and Darken behind the arrows keep their chooser of
pictures (Behind the arrows); the minus and plus on a card are round ST2's.
A number's card shows its dial's picture standing still (Speed's and the
covers' as stills the shell draws, at the dial's natural size, so the dial
opened on it may find it kept; the rest drawings), or its words where the
dial has no picture (the offsets).

**The sample** (`options_shell::dial_host`). Volume's dial starts the
row's own sample (the song preview the Sample row plays) inside the press
that opened it, at the volume stored, where it is ready; each value shown
is told to the platform (`OptionsPlatform::volume`, the sample following
it); as the dial closes the sample stops and the platform's volume is put
back to the setting (the value kept, or the one it opened with). A sample
already playing goes on. The announcer volume's dial says a line of the
chosen announcer at once, inside the press, and again as the value
changes, a line at most every 1.2 s (`ANNOUNCER_EVERY`). This is where
sound previews begin (section 15's "Later"). Nothing of it is heard in a
test: the tests' platform writes down what it is asked
(`options_tests`' `Fake`), desktop's offscreen tests have no sound
device, and the browser walks run muted.

**On/Off** (`options_choosers::switch_spec`; the drawings,
`options_cards_art.rs` and `options_switch_art.rs`). A row Off and On with
a drawing opens two tiles, Off then On, each drawing its side, its value's
name and under it a line of what that side means (`options-side-*`, made
from the row's own description: "Arrows rise to the top." / "Arrows fall
to the bottom."; two lines where they need them). A pick sets it and
closes. A row whose Off is the thing absent draws the On picture faded and
struck through for Off (`options_cards_art::struck`); a row whose two
states are each a thing draws each (Reverse: arrows rising to the targets
at the top, falling to them at the bottom, the game's own arrow outlines;
Play or watch: your field with its notes, an eye over the others' fields).
The card shows the same art: the drawing of its side, faded and struck by
the card when Off.

Every Off/On row at either level has its drawing but those that flip in
place on their card (`options_tests::FLIPS`, held by
`every_switch_has_its_drawing_or_flips_for_a_reason`):

| Rows that still flip in place | Why |
|---|---|
| An announcer pack's tag that no take of the language spoken carries (`announcer.tag.*`) | no take to show; a tag a take carries shows the pack's own takes (round PN, section 43) |
| A skin the player brought: its parameters (`skin.*`) | its own choices, nothing known to draw; the game's own skins' (Infinito's six, Peters-DDR's Explosions) are drawn |
| A pump skin's parameters (`pump_skin.*`) | the same |

The start prompt's rows are untouched: its Reverse still steps and its
Speed too (`options_choosers::spec`, the prompt's, gives no On/Off tiles
and no dial).

**The home** (Mock G): every section's tile shows a picture of a current
choice where it has one, a drawing of the 2D pass so that the home asks
for no more stills than round ST2's (Look's arrows): Gameplay Reverse's,
Sound the volume's meter, Controls the touch controls (where shown),
Songs the countdown's button, Battle the hand in Battle (Advanced) or the
chatter names, General the cursor (each section's
`options_tree::Branch::picture`), This room Attacks.

**What it costs.** Measured 2026-12-01 on this Mac under other work (load
average 7 to 12 during the runs); desktop offscreen on the test build
(`costs` in `settings_dials_offscreen`, `DDI_DIALS_COSTS=1`; "drawn" is
the time until the dial's still is in and moving, or the drawing's state
is set); headless browsers on the release bundle, walk
`target/scratch/mp/st/walks/dials.mjs`, frames from
`requestAnimationFrame` (Chrome holds 60 Hz, Firefox 120), in English and
Japanese at 1280×720, 390×844 at 3× and 844×390 at 3×:

| | Desktop (Metal, test build) | Chrome WebGPU | Chrome WebGL2 | Firefox WebGL2 |
|---|---|---|---|---|
| Speed's dial opened: its still in and moving | 0.21–0.40 s, longest frame 45–56 ms | 0.89–0.94 s, one 133–150 ms frame (the session's first still: the stills' preview made and its skin put on it) | 0.92–0.97 s, one 133–150 ms frame | 0.70–0.93 s, longest 149–174 ms, 1–4 frames over 50 ms |
| A frame with Speed's notes moving | 2.3–4.2 ms mean, p95 2.6–4.6 | 16.7 ms (vsync), none over 17 | the same | 8.0–8.5 ms mean, p95 about 10, longest 23–32 |
| A step (Right): the next value's still in | 0.21 s (its still, then its first live frame) | 57–62 ms, no frame over 17 | 62–65 ms | 39–79 ms, none over 18 |
| Cover heights' dial (a still, moving) | 0.21–0.22 s, longest 45–53 ms | — | — | — |
| An On/Off chooser (Reverse; Dancing hand on desktop) | at once (drawings), a frame open 1.9–3.8 ms | 8–11 ms, none over 17 | 8–9 ms | 11–18 ms, none over 10 |
| Volume's dial (a drawing; the sample asked in the press) | at once, 2.0–3.6 ms a frame | 17–173 ms; once 133 ms (the sample's decode starting) | 19–221 ms; once 200 ms | 24–36 ms, none over 17 |
| The other dials (offsets, cursor size, start countdown) | at once, 1.7–3.1 ms a frame | — | — | — |

Nothing was lowered: a dial asks for one still at a time (the value
shown), kept for the session as every still is; the drawings cost nothing
the cards did not. The one long frame left is the session's first still
in a browser (section 22's, unchanged).

**Tests.** `options_tests`:
`the_speed_dial_moves_its_notes_at_the_speed_shown_and_keeps_it_on_enter`,
`the_volume_dial_plays_its_sample_at_the_level_shown_and_stops_it`,
`the_announcer_volume_dial_says_a_line_as_it_changes`,
`an_offsets_dial_says_what_its_number_means_and_its_track_takes_taps`,
`a_dials_picture_stands_still_under_reduced_motion`,
`every_number_opens_a_dial`,
`every_switch_has_its_drawing_or_flips_for_a_reason`, and the earlier
switch tests driven through the On/Off tiles; `room_settings_tests`'
`this_rooms_dials_and_on_off_tiles_hold_their_change_until_apply`; the
`qps-ploc` walk over every On/Off chooser and every dial at three values;
the room's pins moved (This room's cards draw their pictures); desktop's
`settings_dials_offscreen` (every dial and On/Off chooser, five of them in
Japanese and at the phone shapes, the cards and the home at both levels,
the clips, the costs); the web walk `target/scratch/mp/st/walks/dials.mjs`.

**Choices made where the brief left them** (each a line or two to change):

- Back cancels to the value the dial opened with (nothing stored until
  Enter), as every chooser's Back does.
- Left and Right step by the entry's coarse step, Shift by one; a pad's
  finer step is its triggers (minus and plus), as on a card.
- Speed's sentence is the engine's reading horizon (the 12 arrow heights
  a play shows notes over) at 150 beats a minute, the field preview's
  demo tempo, which the live notes move at too; the plain wording calls
  it "a song of average tempo".
- The announcer's dial says a line at most every 1.2 s.
- An On/Off tile is upright (340 × 400), as the drawings were made for a
  card's upright picture.
- A two-sided row's card shows its Off side unstruck (Reverse Off: arrows
  rising); a presence row's is struck.
- The home's pictures are drawings only.

**Not done, and questions.**

- *The picture backlog for round ST5* (`options_tests::picture_backlog`,
  printed by `--ignored`): 45 rows still open their choices as tiles of
  words, most of them the Explained kind (Timing difficulty, Score
  display, Turn, Scroll action, Charts with their own speed, Rules for
  each chart, Ruleset and StepMania's six rows, Dancing☆Onigiri's three,
  Field position, Background videos, Reduced motion, Language, Graphics,
  Chart ratings, Without center, Room songs ahead, Twitch chat in rooms,
  Emotes from, the announcer and its Mood, a controller's button hints,
  Bindings for, and When you host's and This room's Charts, Song choice,
  When life runs out, Points, Timing difficulty, If the host leaves, Who
  can add songs, When the list is full, Twitch bans, Show my Twitch
  chat), with the four picture choosers still unbuilt (Background frame,
  Opponents' fields, Chat style, Field + hand layout); 39 rows are
  Things (buttons: folders, bindings, devices, resets, the history,
  Twitch access, sharing).
- The volume's meter is a drawing scaled by the level, moving while the
  sample plays, not the sound's measured level: the shells do not hand
  the output's peak to the screens. *Question*: measure it?
- Upright, an On/Off chooser's two tiles are small (two columns, the
  drawings upright); one column would show one tile at a time.
- Speed's picture is upright and narrow at 1280×720; the cursor's at its
  own size is small in a large picture (it is the truth of the size).
- The start prompt's Speed and Reverse step as before. *Question*: should
  the prompt open the dial and the On/Off tiles too?
- *Question*: Speed's sentence says the time at 150 beats a minute (the
  field's demo tempo, "a song of average tempo" in the plain words); the
  selected song's tempo would be truer where one is known.
- *Question*: a two-sided row's card shows its Off side unstruck (Reverse
  Off: arrows rising), every presence row's Off faded and struck. Strike
  them all?

## 25. Settings: the Explained choosers, the last pictures, lists and actions (round ST5)

The fifth and last round of the redesign the maintainer approved on
2026-12-01 (the proposal's "Five kinds of chooser": Mock E, Explained,
and "Things"; the rest of section 4.5). The direction stands: the
chooser is the one way a setting is set, a tile shows what the setting
changes and nothing else, and a chooser's kind, framing and liveness are
its entry's (`options_choosers::kind`: `Explained` and `Pictures` join
`Switch` and `Dial`, all Settings' alone: the start prompt's rows step
as before). Every row keeps its id, words, values, level and effect
(`options_rows_tests.rs`'s record unchanged); the per-choice sentences
are new messages (`options-explain-*`, English and a Japanese draft).

**Explained** (`options_explained.rs`; its drawings
`options_explained_art.rs`). A tile a choice: a small diagram of what it
means, a drawing of the 2D pass, or none where it would only repeat the
sentence (`Diagram::None`); the value's name; under it one plain
sentence, on as many lines as it needs (`chooser::Spec::notes`, four,
five for a room's rules, whose lines are long). The sentence is the
row's own words for that choice where it has them (a room's rules and
settings: the lines the Rules pop-up and Host options said under each,
`options_room::explains`; the announcer's "Imported"), else a message
of its own. The chooser's lead is the row's description, but for a room
rule whose description is the chosen value's sentence, which the tiles
now say each (its further lines alone). A pick sets the row and closes,
as every chooser of one strip; in This room it is held for the bar. A
card shows its diagram in its own shape within the card's picture
(`options_choosers::current_in`), or its words where there is none.

| Row | Diagram (true to what) |
|---|---|
| Timing difficulty (`ddi.difficulty`, a room's and When you host's `*.difficulty`) | the windows around the beat, a band a tier in DDI's colors, from the ruleset's own judge table at each difficulty (`ddi::ruleset`), one scale for the three; under them a life bar with the share a miss takes in red (`LIFE_MISS × loss_factor`) |
| Judge difficulty, Ruleset, Dancing☆Onigiri's Judge range | the same windows from each choice's ruleset (`presets::by_id` with the player's StepMania and DDI options; `danoni::ruleset`), in its palette |
| Turn | the chart's arrows in four colors above, and where each comes below (the engine's `transform::lane_map` for the player's style; Shuffle one such order, its lines faint) |
| Scroll action | one lane, notes a beat apart in time drawn where `ScrollAction::adjust` puts them, faint marks where one steady speed would |
| Holds | since round PN (section 43) the game's play judged under the rule, Single beside Pump single, still just after a long note's end: OK at its end, or the combo counting each tick |
| Life (`life_type`), Battery lives | a bar, or the lives (one gone) |
| Fail, a room's When life runs out | Fail since round PN (section 43) the game's play, a while after its life ran out beside the song's end; When life runs out a stage the game plays (round PX-H) |
| Score display | the number as a play shows it (a score, a percent) |
| Chart ratings | the radar each comes with (five spokes, seven, eight) |
| Without center | a song's Single charts by difficulty, and the Pump-made ones added (none, where it has none, every one) |
| Room songs ahead | the room's list, the songs fetched ahead lit (all, eight, none) |
| Twitch chat in rooms, Show my Twitch chat | the chat behind the lanes: nothing, emotes, emotes and messages |
| Emotes from | one set of emotes, or four |
| Reduced motion | the device, a card standing, a card sliding in |
| A room's Charts | a song's charts as rungs, the chart picked all along or up and down with the play |
| Points | what each place of a stage of 36 earns, from the room's own table (`TopBiased::awards`) |
| Song choice | the host picking one song; each player choosing, one drawn |
| Repeats | five stages' songs as letters under each rule |
| If the host leaves | the hosting passed on, or the room closed |
| Who can add songs | a plus over who may: the hosts, or everyone |
| When the list is full | the oldest lifted out and the new one in, or the new one refused |
| Twitch bans | the room's door: nobody kept out, the banned, the banned and the blocked |
| Attack policy (`room.policy`) | you and three rivals, your attack to whom the policy picks |

Words alone (a diagram would only repeat the sentence): Charts with
their own speed (the difference is a number), Rules for each chart,
Dancing☆Onigiri's Gauge (each gauge's numbers from
danoniplus's table in words) and Excessive, Background videos, the
announcer (where each comes from), Language (the tile is its name in its
own language; the first says it follows the device) and Graphics (the
same game drawn either way). A number that says itself has no sentence
(Battery lives, Judge and Life difficulty but their ruleset's own level
and Justice). Life difficulty and DDR gauge were words alone here
until round LR (section 42), which draws each one's gauge over a run.

**The last choosers of pictures** (`options_pictures.rs`, `Kind::Pictures`):

| Row | Tiles | Drawn by | Live |
|---|---|---|---|
| Background frame | a generated background (the player's look, else the default one) on a wide screen, the frame's shape lit and the rest darkened as a play shows it blurred; Automatic a dashed 4:3 (most songs' pictures) | still (`StillPicture::generated` with a drawing over it, as the Generated background chooser's) | no |
| Opponents' fields | a Battle stage's screen: your field and twelve small fields a side, or four | 2D pass | no |
| Chat style | emotes and messages crossing from the right, or falling, behind the field | 2D pass (`Picture::Moving`) | both (stills under reduced motion) |
| Field + hand layout | the screen, the field where the layout puts it and the hand's frame (`Settings::hand_frame`) | 2D pass | no |
| Field position | the screen and the field at `FieldPlace::center` | 2D pass | no |
| Bindings for | the style's targets in its lanes' shapes (the touch controls' glyphs) | 2D pass | no |
| A controller's Button hints | its four face buttons in that family's art, where the families differ (the hints' atlas; Auto the family detected) | 2D pass | no |

The wide screen of Background frame's tiles is about a phone held
sideways (2.17:1): on a 16:9 screen 16:9 and the whole screen look the
same, which the tiles would then not show.

**Lists and actions** (`options_things.rs`). A card of two buttons or
more (Keyboard, each lane's keys, each controller and its lanes, Play
history, Song folders, the plugins' folder, the Autoplay demo…) opens
the way every card opens, Enter, a confirm or a tap on it, into the
chooser's frame over Settings: its name as the title, its state (the
card's note: bound or not, which keys, how many plays) and what it does
as the lead, Close, the chooser's keys in the footer, a tile an action,
the card's lit one focused and none ringed. A pick closes it and presses
that button as the card's own did, in the same press
(`options::THINGS_PRESS`, broadcast to the screen once the panel goes,
so a browser still lets it start a sound, a picker or a page and what it
opens comes over Settings): the bind flow and its capture, the key and
control dialogs, the questions (reset, the history's), the pages and
the pickers are the ones they were, step for step. A card of one action
(Calibration, a reset, Remove, the announcer studio, Read, the sample,
Judge again, CPU opponents' Change…, Keep as my defaults, the token's
Set…) opens what that action opens at once, as it did: a panel of one
tile would be a press more for nothing. A tap on a button along a card's
foot presses that button at once, as before; the count's strip and This
room's bar keep their buttons along them. The questions and dialogs the
actions open keep their own look (the dialog's panel, title and
buttons: changing them is changing a flow's look the brief kept).

**Volume's dial** says its meaning once: where no preview can play here
the line under the number is gone (the description over the dial says
what the volume is); "No sound at all." at 0 and the preview's line
where one plays stay.

**The backlog's end** (`options_tests::picture_backlog`, printed with
`--ignored`): of the rows at Advanced in every recorded world, 27 open
an Explained chooser with diagrams, 10 one of words alone, 23 a chooser
of pictures (7 of them this round's), 18 a dial, 27 an On/Off chooser,
13 a panel of actions, 19 do their one action, 7 only say something
(a controller's Start and Back, Controllers on a shell without them,
Sharing's server, shares and what a share is, Twitch access while it has
nothing to do); one alone opens the interim chooser of words: an
announcer pack's own parameter (Mood), whose choices the pack names
itself, as its own tags flip in place. This room's rows (not in a
recorded world) open Explained choosers too.

**What it costs** (desktop offscreen, the test build, `costs` in
`settings_explained_offscreen`, `DDI_ST5_COSTS=1`; load average 7 to 11):
every new chooser is drawn at once (a drawing) or, Background frame,
from its four stills in 5–11 ms once the session's music excerpt is
analyzed (its first opening asks the analysis, about 0.2 s on its
thread, as the Generated background chooser does); a frame open
2.0–4.3 ms (p95 2.3–5.0) at 1280×720, 1688×780 and 780×1688; Chat
style's two moving tiles 2.3–4.3 ms. The browsers' numbers are in the
round's note (`target/scratch/mp/st/NOTE.md`, "Round 5").

**Tests.** `options_tests::every_explained_row_opens_a_tile_a_choice_with_its_sentence`
(every Explained row in every recorded world, a tile a choice with its
sentence, its card's picture where it has a diagram, the start prompt's
rows untouched), `a_cards_picture_is_its_choosers_still_a_drawing_or_its_words`
(Field position drawn, Background videos words), the earlier tests that
pressed a card of several buttons by Enter now through its panel
(`Rig::press_lit`), the plugins' test the same; the `qps-ploc` walk over
every Explained chooser, chooser of pictures and panel of actions in the
fullest worlds; the room's pins moved (This room's cards draw their
diagrams); desktop's `settings_explained_offscreen` (every Explained and
picture chooser under DDI, StepMania's and Dancing☆Onigiri's rules,
five in Japanese and at the phone shapes, each panel of actions and each
question a card opens, the cards at both levels, the clips, the costs)
and `room_settings_offscreen::this_rooms_explained_choosers` (This
room's eleven, nothing changed by looking); the web walk
`target/scratch/mp/st/walks/explained.mjs`.

**Choices made where the brief left them** (each a line or two to
change):

- A card of one action opens what it opens at once; a panel only where
  there is a choice of actions.
- Words alone for the rows listed above, each for its reason.
- The windows drawn as bands, the narrowest tallest, on one scale for a
  chooser's tiles; no numbers (a technical number is Advanced's, and the
  bands show the proportion).
- Points drawn for a stage of 36 (where the three choices differ; at
  eight or fewer they are the same, which the row's note says).
- Background frame on a wide screen (above).
- The panel of actions focuses the card's lit button and rings none.

**Not done, and questions.**

- *Question*: a card of one action opens it at once; should it open a
  panel of one too, so that every card of actions opens the same way?
- *Question*: the dialogs an action opens (the questions, the bind flow)
  keep their look; restyle them as the chooser (full area, Close) too?
- *Question*: Background frame's tiles on a wide screen; on the
  player's own screen's shape instead (where 16:9 and Whole screen are
  the same on a 16:9 display)?
- The cards of Explained rows draw the diagram in the card's 66-wide
  picture: the wide ones (the windows, the room's rules) are small there.
- Upright, a tall Explained tile (Scroll action) is shrunk to the room's
  floor and scrolled; held sideways its top shows only when scrolled to.

## 26. Settings: the field's pictures drawn by the game (round PX-A)

The maintainer reviewed every picture of Settings on 2026-12-02 (part 1:
Home, Gameplay, Look, Sound) and asked that a setting changing what a
play looks like be shown by **the game itself**, drawn by its renderer in
a small realistic scenario, not by a schematic drawing ("Many of those
look too close to the mock"). This round redoes Gameplay's eight rows and
Look's eleven so; Sound's Assist clap and Mine sound get their scenes
(the picture only: playing their sounds is a later round's). Every row
keeps its id, words, values, level and effect (`options_rows_tests.rs`'s
record unchanged); one message is new (`options-scene-lyric`, a line of
invented lyrics, English and a Japanese draft).

**One mechanism: a scene** (`ddi_engine::demo::scene`). A `Scene` is a
few notes and the presses that judge them (each at its tick with an
offset: some late, a stray one, a mine stepped on, a note left to pass;
in the chart's lanes, turned as the play turns them), its tempo, a loop
and the moment its still shows, what of the play its picture frames
(`Framing`: the field alone; the field and the HUD placed round it as a
play places it; the whole screen; a strip of frames), and where it needs
them a best play's presses (the ghost) and a line of lyrics. `ScenePlay`
plays it on the engine's own `Player` under the rules and options the
tile's settings give (their ruleset, fail policy included, their scroll,
turn, receptor snap…), staged from part-way as the announcer studio's
plays are (`Player::start_staged`: a scene may begin with the life low),
looped. Why this one: the Options demo (`Demo`) plays one fixed chart
and the phrases (`Phrase`) judge nothing; a scene is the cheapest way
that is still the real thing (the real judge, life, score, judgments
and the skin's hit effects), and it reuses the field preview, its skin
loading and the stills' queue as they are. Presentation only: nothing
judged in a scene is kept, counted, logged or heard.

**Drawn by the field preview** (`ddi_render::field_preview::draw_scene`,
`field_preview/scene.rs`): a still is the scene at its moment, its skin's
effects played in over the second before; a live tile runs on the
chooser's clock round the loop. `RenderOptions::preview_hud` draws the
play's HUD (gauge, judgment and its timing error, combo, score and the
ghost's line) around a preview's geometry. The whole screen is drawn over
a mock background of our own (`field_preview::mock`: a dusk, lights,
hills; since round SK the dusk sky drawn for real, section 39). A strip renders a frame of the play a drawn frame into a cell
(a renderer's buffers hold one frame's data per submission) and copies
the cells in. A scene's lyric is drawn over its picture by the lyrics'
own 2D pass (`ddi_render::lyrics`, StepMania's look, the bright copy
wiping across as the loop goes), with each shell's text
(`ddi_shell::stills::Stills::set_text`). The shells' stills
(`ddi_shell::stills`) take a still's scene (`Subject::Scene`), keep it by
what it shows, and ready one live tile a frame.

| Row | Its tiles now | Framing | Moving | Still's moment |
|---|---|---|---|---|
| Reverse | a stream of eighths hit on time, notes rising to the receptors or falling to them | the field | both, one clock | a beat into the loop |
| Scroll action (Explained) | quarter notes stepping across the lanes under each action | the field | every tile | a beat in |
| No stretch | a phrase of wide jumps on Double through the game's own transform, what is left out faint and outlined as Limit jumps' tiles show it (`options_choosers::stretch_phrase`) | the phrase (real skin) | no | — |
| Turn (Explained) | a staircase, a jump and a hold through each turn | the field | the focused one | a beat in |
| Practice | the life emptied by misses (four before the loop, two in it), then notes hit: Off FAILED and the field cleared, On the play going on | field and HUD | both | after three hits past zero |
| Boos | quarter notes hit and two stray presses: On "Boo" in its color, the life and the score lower; Off the hit's word | field and HUD | both | just after the first stray press |
| Dancing☆Onigiri's Gauge (Explained) | eighths hit, four missed, hit again, under each gauge (SuddenDeath FAILED) | field and HUD | the focused one | just after the misses |
| Dancing☆Onigiri's Excessive (Explained) | notes pressed twelve frames early, then on time: the life lower where it counts (the game draws no word for it) | field and HUD | every tile | just after the third early press |
| Charge by note timing | notes of every timing at 60 beats a minute | the field | both | half a beat in |
| Onigiri note | notes in Dancing☆Onigiri 5's onigiri lane and around it | the field | both | a beat in |
| Shock arrows | mines coming down every lane between taps (lane-shaped where On) | the field | both | a beat in |
| Explosions | jumps and taps hit | the field | both | just after a jump |
| Receptor interior | notes reaching two receptors, close up | receptors | both | half a beat before a hit |
| Vary bursts | every lane at once, again and again, close up | receptors | both | just after a quad |
| Field position (Pictures) | a stream hit, the whole play screen, the field where each place puts it, over the mock background, the field's band at least 80 % dark | whole screen | the focused one | a beat in |
| Ghost of your best | a stream hit better than a best with three late presses: the lead under the score (On alone) | field and HUD, the field left of the middle | both | three and a half beats in |
| Lyrics | a stream and the invented line wiping across (On alone) | whole screen | both | two beats in |
| Timing error of each hit | hits a little late and early: the milliseconds under the judgment (On alone) | field and HUD | both | just after a hit |
| Receptor snap | a note at 8x and 180 beats a minute at 60 frames a second: five frames side by side, the middle one the closest to its arrival (On: on the receptor; Off: a third of a frame short) | a strip | both: stepped slowly, a frame of the play every 0.4 s round the arrival, scrolling | the five frames round the arrival |
| Assist clap, Mine sound | rows hit on the beat; mines between taps, one stepped on (the life drops, the skin's discharge) | field and HUD | both | after a row; just after the mine |

Where each scene's sounds fall is said (`ScenePlay::sounds`,
`options_scenes::scene_sounds`: the clap on each row of notes, the mine
sound where one is stepped on, the row's sound by `options_sounds`'
table, heard only on its On tile), for the round
that plays them in step with the picture. The two tiles of Assist clap
and of Mine sound are the same picture until then.

**What it costs.** Desktop offscreen (the test build, Metal), load
average 16 to 23: a chooser drawn in 0.01–0.46 s (0.01–0.03 s where its
stills came with the cards), its longest frame 4–206 ms; a frame with its
live tiles 2.7–8.3 ms (p95 3.0–14.3). Look's cards fill with 18 stills in
1.22 s (round ST2: 6), Gameplay's 14 in 2.13 s cold (one 338 ms frame, the
skin read and uploaded, as before). One copy of the skin's textures held
(163 MB), as before. Headless browsers on the release bundle under a load
average of 23 to 68 (the walk, `target/scratch/mp/px/a/walks/scenes.mjs`):
a chooser drawn in 41–732 ms; Chrome's longest frame while it comes
133–167 ms where the tiles want another skin variant or layout, 17 ms
where not; Firefox's 150–193 ms and 17–51 ms; a second with the live
tiles 8.4–22 ms mean, but a single 150–240 ms frame in most rows. The
target of a frame under 50 ms while pictures come is **not met** where a
chooser's tiles need a skin the stills' previews do not hold yet (a
parameter's other value, Reverse, Double, Dancing☆Onigiri 5, Dancing☆
Onigiri's colors): that skin's load and upload in one frame, the staging
section 17 and 22 left open. Reading one live tile a frame halved the
openings' long frames' count; the skin's upload over frames is the
remedy.

**Tests.** `options_scenes::tests` (every scene plays for each value;
Practice Off fails and On goes on; Boos judged; the timing error at its
moment; the ghost's lead and none Off; the lyric On alone; the sounds'
times; receptor snap's middle frame on the receptor); the engine's
`demo::scene::tests` (presses judged and looped, staging, sounds, the
ghost from two plays, presses through a turn); `field_preview::scene`'s;
the earlier tests where a row's picture became a scene; desktop's
`settings_scenes_offscreen` (every scene row opened from its card, its
stills and live tiles waited for as states; `DDI_SCENES_CLIP`,
`DDI_SCENES_COSTS`); the gallery takes `DDI_GALLERY_STILLS=1` (motion
reduced, every tile its still).

A card whose still is asked anew (Look's scenes change with Background
brightness) is now filled in again when it comes: its source was left
among those shown, so the cards' state never told it came
(`options_cards::ask_card_stills`).

**Choices made where the brief left them** (each a line or two):

- A scene, not the play's own `PlayView`: the field preview already draws
  a play's frame in the player's skin into a texture; the play view needs
  a session, its audio and a shell's host.
- The HUD in a scene follows its preview's geometry (`preview_hud`): the
  gauge over the field, the judgment in the picture's middle, the score at
  its right edge, as a narrow screen shows them.
- Receptor snap: still, five frames side by side; live, the same strip
  scrolling a frame of the play every 0.4 s round the arrival (both
  shown).
- Field position: the band at least 80 % dark and the background at least
  80 % bright in its tiles, whatever the player chose.
- Practice's scene is played at Normal's drain whatever the player's
  Timing difficulty, so that the same misses empty the life.
- Reverse's drawing stays as Gameplay's home tile (marked fine; round
  PX-B's); its card and tiles are the scene.

**Not done, and questions.**

- The long frames above (a skin variant's upload in one frame).
- *Question*: the game draws no word for Dancing☆Onigiri's Excessive
  (its judge names have no stray word): its tiles show the life alone.
  Should it show one, as danoniplus does?
- The HUD's timing error says "ms early"/"ms late" in English in every
  language (`ddi_render::scene`): not a message.
- Vary bursts' difference is small at a tile's size (the burst's rays
  turned); the live tiles show it better than the still.
- Assist clap's and Mine sound's tiles are the same picture until their
  sounds play.

## 27. Settings: sound you can hear, and the home's tiles (round PX-B)

The maintainer reviewed every picture Settings shows (2026-12-02, the
gallery of `3cea5ffd`): "for some of the sound 'wave' depictions we
should use curves instead of stitched segments", the Volume dial's meter
"isn't great and the dB count is overlapped by the slider … being able
to actually hear what the result of the volume sounds like is something
that no visual can replace, so we should have a preview with both music
and the announcer, but then it'd be useful to show a waveform
visualization of the audio preview that's being played"; the announcer
shown as `bundled:clank` in one place and "Mr. Clank" in another; and
five of the home's tiles "wrong idea". This round does those; the
field's pictures are round PX-A's.

**A curve in the 2D pass** (`ddi_actor::curve`, `ddi_actor::Graph`,
`ddi_ui::look::curve`). A sprite's quad may be cut to a piece of a curve:
a cubic `y(u)` over the quad's width, stroked, filled below it or between
it and its mirror (an envelope). A curve through values at equally spaced
places is the uniform Catmull–Rom spline through them, one quad a span,
each span's cubic meeting the next with its slope: no corner anywhere and
no straight segment to count. The painter carries the cubic in the
instance's `shape`, its stroke and fill in `shape2` (mode bit 512), and
`painter.wgsl`'s `graph` works out each pixel's coverage from the
curve's own distance (to first order along its normal), anti-aliased.
Shapes without a curve print and draw exactly as before (their debug
text unchanged, so no pin moved).

**The sound preview** (`ddi_ui::state::sound_preview`). A *scene* is a
loop of a few seconds: the sample song's excerpt (the bundled song the
Sample row and the generated backgrounds' choosers use, from its
preview's start, faded over 80 ms at the loop's ends) and *cues* at
seconds of it: a line of the announcer chosen (`Part::Line`, on the
voice's bus), the assist clap and the mine sound
(`ddi_session::sounds::clap`, `mine`, made in code). *Levels*: the game's
Volume (the master's gain; muted is 0) and the announcer's share. Each
shell plays a scene on its audio clock, each loop scheduled a second
ahead of its start (`sound_preview::plays`: a line only once the one
before has ended), and while it plays answers *what is heard*
(`sound_preview::heard`, through the listener the shell installs): the
loop's second at the clock's now less the output's latency, the levels,
and the *waves*, each part's mean square in 10 ms bins of the loop made
from the very samples handed to the mixer. Both shells schedule, record
and follow the levels through one mix over their audio
(`ddi_session::preview::mix`), each keeping where its sounds come from,
how its music's ends are faded and how it stops. Desktop: `preview::Player`'s
`mix` (`crates/desktop/src/preview/mix.rs`; the music decoded on the
decoder's thread, the line read and decoded on a thread, the voice's
share followed by `gain_to`). The web: `crate::sound_preview`, an audio
context of its own made and resumed inside the press, the buffers
decoded after, the loops scheduled from a 100 ms timer;
`__DDI_DEBUG.options.preview` says the scene, the context's state, what
the graph was given and what is heard. Nothing plays on the start menu;
leaving Settings, opening Calibrate, the studio or a demo, or the page
going away stops it.

**The volumes' dials.** Volume's and Announcer volume's dials play the
same scene (`sound_preview::mix`: eight seconds of music, a line a second
and a half in), started inside the press that opened the dial at the
levels stored (a song sample playing gives way); each value shown is the
level it plays at (Volume's the game's Volume, Announcer volume's the
voice's share), nothing stored until Enter; however the dial closes the
preview stops and the volume is put back. The picture is the waveform of
the last three seconds heard, the newest at the right edge: the music's
envelope (its RMS, smoothed) mirrored about the middle line in the
accent's color, the voice's over it in gold, the event sounds over both,
each at the level heard on a scale of decibels (54 dB from silence at the
middle line to full scale), in smooth curves; each sound drawn where it
sounds (no line where it is silent). Where nothing is heard (not decoded
yet, the browser refused the sound) the middle line rests alone; standing
still (a card, reduced motion) a still wave at the levels. The decibels
are a line of their own under the number; the sentence says what plays
(Announcer volume at 0: "The announcer says nothing; the music plays
on."). On a card the note (the decibels) sits above a slider's track,
never under its knob.

**A chooser's tiles' sounds** (for the next round). `chooser::Host` has
`sound`: told the focused tile's row and value as the chooser opens
(`ChooserDialog::sound_now`, called by Settings inside the opening press)
and as the focus moves, `None` as it closes however it closes.
`options_shell::tile_sound` plays `options_sounds::tile_scene(row, value)`
at the settings' levels through `OptionsPlatform::preview`. No row has a
scene yet (`options_sounds::TILES` is empty): Assist clap's tile gets one
by a line there, its cues `Part::Clap` at the seconds its picture's notes
are hit, the picture reading `sound_preview::heard()`'s `at` to follow
what is heard.

**The announcer's name.** Shown by its name in the UI's language wherever
a person sees it; before the shell has listed the announcers the
built-in's comes from its own `announcer.ini`
(`ddi_library::announcer::built_in_name`). The rows' record changed in
those two lines alone.

**The home's tiles** (`options_home_art.rs`; Gameplay's, Look's and the
level's as they were):

| Tile | Its picture |
|---|---|
| Sound | the quick volume's speaker at the level set (`ui/volume.svg`'s cell) over a still waveform in curves as loud as the level set (muted: the middle line) |
| Controls | a controller (body and grips in the plates' colors, the hints' plus-shaped D-pad and A B X Y from `ui/controllers.png`) over the arrow keys as the footer's caps draw them |
| Songs | song select's list in small: five rows' plates, banners, titles and artists in the look's row colors, the chosen one raised and outlined |
| Battle | Gameplay's tile's field (Reverse's drawing) with four smaller ones, two a side, each with its life above it |
| General | 語 (`ui/language.svg`: the glyph's outline cut from the bundled Noto Sans CJK JP Bold, so it shows in every language and on the web before the Japanese faces load; OFL-1.1, `REUSE.toml`, `credits/THIRD_PARTY.toml`), an eye struck through, the cursor chosen as its chooser draws it |

A phone's home has no pictures (its tiles are too short), as before.

**Tests.** `sound_preview`'s own (levels by bin, round the loop, the
levels heard, the clock's loop second, a line waiting for the one before,
the ends faded, the listener); `curve`'s (through every value, slopes
meeting, boxed about the base); `options_tests`'
`the_volume_dial_plays_its_preview_at_the_level_shown_and_stops_it`,
`the_announcer_volume_dial_plays_the_voice_over_the_music`,
`a_chooser_plays_the_focused_tiles_sound_and_stops_it`; desktop's
`preview::tests::a_preview_loops_the_music_with_a_line_over_it_and_says_what_is_heard`
(what the mixer was given, the waves of the samples handed over, the
levels followed, the next loop scheduled ahead, all stopped),
`settings_sound_offscreen` (both dials through the real player on a
clock the test moves, at three levels, the waveform drawn and not drawn
muted, the listener let go; the pictures and clips), `volume_art`'s
language glyph; the web walk `target/scratch/mp/px/b/walks/sound.mjs`.

**Nobody has heard it.** The tests run without a sound device and the
browsers muted: what was proven is what the mixer and the Web Audio graph
were given, when, at which gains, and what the pictures read back.

**Choices made where the brief left them.**

- The scene: eight seconds, one line at 1.5 s, for both dials.
- The waveform: the last three seconds, newest at the right; the music's
  RMS (it follows the beat, where peaks of mastered music are flat), on a
  54 dB scale; the voice in gold over the music.
- 語 for the language (文 was the other candidate).
- Four small fields round Battle's (six were too small at a tile's size).

**Questions.**

- Should stepping Announcer volume say a line at once, as before, rather
  than wait for the loop's next one (up to eight seconds)?
- The waveform shows the whole window at the levels heard now, not at the
  levels each part was heard at.
- The phone's home has no pictures at all: give it some?

## 28. Settings: the dancing hand and the backgrounds drawn by the game (round PX-C)

The maintainer, of the pictures of the dancing hand: "for the ones that
depict the dancing hand, I think we can just use a render of the hand";
and the three background rows marked "Use a real render". This round
makes every picture of the hand in Settings the game's own hand, the
three background rows the play's screen over what its backdrop shows,
and readies a skin for Settings' stills over several frames (round
PX-A's long frame). Every row keeps its id, words, values, level and
effect (`options_rows_tests.rs`'s record unchanged); no message is new.

**The hand in a scene.** PX-A's one mechanism grows: a `Scene` says
where the dancing hand plays (`Scene::hand`, `SceneHand::Frame`: in the
frame the settings give it, as a solo play; `SceneHand::BehindField`:
behind the field as a Battle stage shows it), how many opponents'
miniatures a stage shows beside the field (`Scene::opponents`; since
round DP drawn only with `Scene::battle`, Dancing hand in Battle's
picture a stage as every Battle picture's, its opponents on their calmer
play with their names and gauges) and what
its backdrop is (`Scene::backdrop`, `SceneBackdrop`: the mock, a bundled
song's picture, the generated background over it, a movie). The hand is
the play's own: `ddi_shell::hand_scene` prepares it as a play does
(`dance_runtime::RuntimePreview`, its planner and its motion
cooperatively, at most 6 ms of a frame) for the scene's notes, runs it
to the end of the scene's loop on a timeline of its own at sixty frames
a second and keeps its poses over the loop for the session
(`HandLoops`: one loop for every picture of the hand, since they all
play the same phrase on Single); every picture then samples them, a
still at its moment (a jump, both fingers down), a live tile round its
loop. It is drawn by the play's own picture of the hand
(`ddi_shell::hand::Host`) into the field's underlay where the scene's
geometry puts its frame (`ddi_render::field_preview::SceneExtras`), the
miniatures by the play's (`ddi_shell::opponents`). Until the loop is
ready a picture with the hand waits (the tile's usual not-yet state),
never drawn without it nor with a hand of another moment; where the
hand cannot play the scene (a layout it does not place, its preparation
failed) the picture is the screen without it. The one hook the hand
needed is in the shell, not in its crates: `RuntimePreview::for_notes`,
a hand for given notes on a given timing (a play's is made from its
chart and the player's options); `crates/character/`, `hand-plan/`,
`hand-pose/` and `dance-mat/` are unchanged.

**The backdrops.** The scene's backdrop is put on the field preview's
renderer as a play puts its own (`FieldPreview::set_scene_backdrop`,
`scene_background`): the song's picture (the first bundled song's
background, decoded off the frame by each shell, `chooser_music::picture`,
desktop's thread, the web's image decoder) as a background image; the
generated background drawn over that picture by the generative pass with
the play's light and the player's look and colors, at a moment of
`ChooserMusic` (the still at its loudest, a live tile on its loop); a
movie through the backdrop's movie path (`Renderer::add_video`,
`set_video_frame`, I420). **What stands for a movie**: no bundled song
has a movie and the game bundles none, so the movie is ours, made in
code: `field_preview::mock_movie`, the mock background with its lights
drifting and breathing and its hills swaying, 256×144, 24 frames a
second, a six-second loop, converted to I420 as a decoder's frame is
and uploaded as one. It is not a song's picture and it moves; a small
clip of our own bundled with provenance would show a movie more
plainly, at a cost on the web page's size: the maintainer's decision.
**To do once a bundled song has a movie** (the maintainer, 2026-12-03:
"we should mark to update this when (and we eventually should) have a
built-in song that has a background video"): Background videos' and
Random movies' tiles show that song's movie, decoded as a play decodes
it, and the stand-in (`mock_movie`) goes. The same note is in
`docs/plans/video-backgrounds.md`, "Settings' movie tiles", and at
`mock_movie`.

| Row | Its tiles now | Moving | Still's moment |
|---|---|---|---|
| Dancing hand | the whole play screen over the mock, a stream hit on time; On the hand playing it in its frame beside the field, Off the same screen without it | both, one clock | the second copy's jump, both fingers down |
| Field + hand layout (Pictures) | the same screen as each layout draws it: the field where it goes, the hand in its frame | the focused one | the same |
| Hand frame width, Hand frame height (dials) | the same screen with the hand in its frame at the size shown, the frame's edge outlined, following the dial as it is stepped | live | the same |
| Dancing hand in Battle | a stage: the field in the middle, four opponents' miniatures, the hand behind the field where On, seen through the player's own field filter | both | the same |
| Background videos (Explained) | the play's screen over the movie (Automatic, On) or the song's picture (Off) | the focused one | a second into the movie |
| Random movies | the movie where On and movies play, the song's picture else | both | the same |
| Over song backgrounds | the song's picture, with the generated background over it where On | both | the music's loudest moment |

**A skin readied over several frames.** A skin's textures for Settings'
stills are put on the stills' preview a budget a frame
(`ddi_shell::stage::StagedSkin`, `stills::STAGE_PIXELS`, 8 million
pixels a frame; adopted at once where the device holds them already,
`skin_store`; shared once all are in), the still waiting meanwhile; on
desktop each image's pixels' hash is made on the thread that decoded it
(it was made on the window's thread, 40 to 70 ms for Infinito), and the
lyrics' text faces are read on a thread of their own. A play's own skin
loads as before.

**Costs** (2026-12-02, a machine shared with other builds, load average
10 to 37; desktop a test build on Metal, the browsers the release bundle
headless, Chrome on WebGPU and Firefox on WebGL2):

| | Desktop | Chrome | Firefox |
|---|---|---|---|
| Look's cards' pictures all in | 2.1 s | 2.7 s | 4.7 s |
| the hand's loop prepared (its longest slice) | 388 ms (10 ms) | 372 ms (9.5 ms) | 373 ms (9 ms) |
| the first picture of the hand, from opening Look | 2.1 s | 2.6 s | 4.6 s |
| Look's longest frame while its cards fill | 79 ms (the section's first layout, its text; 283 ms before this round's staging) | 150 ms, 4 frames over 50 ms | 180 ms, 8 over 50 ms |
| a chooser of these rows drawn in | 0.01 to 0.05 s | 0.06 to 0.1 s | 0.06 to 0.11 s |
| a frame with its live tiles, mean (p95) | 5.5 to 8.5 ms (7 to 19) | 16.7 ms (vsync) | 8.5 to 16.4 ms (10 to 27) |

What is left: on the web a chooser with two live tiles (Dancing hand,
Random movies, Over song backgrounds, Dancing hand in Battle, and older
ones such as Ghost and Shock arrows alike) takes one or two main-thread
tasks of about 150 ms as it opens (Chrome's long tasks: none at rest on
the home or a section), which looks like the second live tile's own
renderer being made; one live tile, warmed ahead, opens without it.
Desktop's longest frame in a section is its first layout's text, not
the pictures.

Questions for the maintainer: whether a small movie clip of our own
should be bundled for Background videos and Random movies in place of
the mock made in code; whether Over song backgrounds' On tile should
use a stronger look than the player's (the default "field and lines"
over a bright picture is faint at tile size); and whether Dancing hand
in Battle's On tile should be drawn larger, the hand behind the field
being small and dim at that size, as in a stage.

## 29. Settings: sound seen as it is heard (round PX-D)

The maintainer's second pass over the pictures (2026-12-02, the gallery of
`de7eea83`) on Sound: the volumes' waveform "moves in a way that's not
obvious what the audio at the current instant should be … what I had in
mind was to show the frequency waveform at the current instant as
vertical lines centered at the neutral horizontal line … interpolate the
lines of the bgm and the announcer so they never overlap … even show the
maximal outline"; Assist clap and Mine sound "can't be only the context
… a narrow horizontal strip below the rendered gameplay … the Off would
show and sound no clap, and the On would show the clap when it is played
(as well as sound it)"; Calibration a picture of what it puts right; and
a known device's Forget in its own card.

**The spectrum of the instant** (`ddi_ui::screens::options_spectrum`,
`sound_preview::Analysis`). What plays is PX-B's, unchanged. The picture
is now one vertical line a frequency band, 24 bands from 40 Hz to
16 kHz on a logarithmic scale (`sound_preview::BANDS`, `band_edges`),
each centered on the middle line and as tall as its band is loud now on
a 60 dB scale tilted 3 dB an octave about 1 kHz (so that music reads
level across), the music's lines (Accent) and the voice's (Gold)
interleaved, a slot each, so neither hides the other. Each source's
spectrum is the Hann-windowed transform (`ddi_library::fft::RealFft`,
2048 points above 32 kHz, else 1024) of its own samples, which the waves
now keep per track (`Waves::samples`, mono, at the gain each sound was
given), centered on the second heard (the audio clock less the output's
latency) and scaled by the level it is heard at: Volume moves every
line, Announcer volume the voice's alone; muted, or with nothing heard
(the browser refused, still decoding), every line rests flat as a dot.
Nothing travels: a frame draws the instant.

The **peaks' outline**: over the lines, each source's loudest per band
over the last 1.5 s, falling 0.7 of the height a second, drawn as a soft
mirrored body and a curve along each edge (`ddi_actor::curve`), only
where it rises off the middle line. Kept (`options_spectrum::set_outline`
draws without it for the comparison): without it a short sound (a clap
is 120 ms) is gone between two looks, and the music's lines flicker with
the beat; with it each source's shape of the last moment stays readable
while the lines show the instant. It is computed from hops 20 ms apart
over the window, each transform made once and kept (`Hops`), so that a
held second always draws the same picture and nothing depends on the
frames before.

Costs (`spectrum_cost`, release): 0.14 ms a frame for two sources, the
first frame 5.4 ms (every hop of the peaks' window). No allocation a
frame: the transform's buffers, the hops' ring and the bands are kept.
While the pictures come, a dial's or a chooser's opening has one or two
frames of 133–184 ms in headless Chrome and Firefox and 52–115 ms on
desktop offscreen in a test build (the session's first scene still, as
in rounds PX-A and PX-B); then frames at the display's rate (p95
16.7 ms in Chrome, 10.6 ms in Firefox). Not met: no frame over 50 ms.

**The sentence**, both shells: Volume's "Music plays at this volume
while this is open, the announcer speaking over it." and Announcer
volume's sentences are said only while the preview is heard (Volume at
0 still says "No sound at all.") (`sound_preview::heard`), so a refused first press
(a controller's on the web) says nothing false; the dial refreshes its
sentence once the sound comes or goes.

**Assist clap and Mine sound** (`options_sounds.rs`). Each tile is PX-A's
scene with a strip along its bottom (a fifth of its height, opaque, the
field ending at its edge): the same
lines, the music in Accent and the row's sound in the text color. The
focused tile is heard: the sample song (Beatucada, 122 BPM,
`SAMPLE_BPM`; desktop's `the_sample_song_keeps_the_scenes_tempo` holds
its preview to a bar line and that tempo for four bars) from as far
into a bar as the picture's moment is into the scene's
(`Scene::music_from`, new: seconds from the preview's start, which each
shell adds), four of the scene's loops a loop of the sound (a bar each),
and on the On tile the game's own clap (`ddi_session::sounds::clap`) on
every row the scene's play hits, or its mine sound where it steps on
the mine (`ScenePlay::sounds`, `options_scenes::scene_sounds`), at
Volume. The Off tile plays the music alone and its strip shows no
sound, there being none. The live tiles' clock is the second heard
(`options_sounds::clock`, given to the chooser by Settings with the
sound, `chooser::Host::clock`, as its stills' clock), so
the notes and their presses follow the audio clock; nothing heard, the
tiles stand at their moment. The tiles not heard and the card draw a
still strip (a still spectrum of music and, On, the sound's shape,
`options_spectrum::still_bands`). PX-B's rules hold: started in the
press that moved the focus or opened the chooser, stopped however it
closes, never on the start menu, at Volume, silent and resting where a
browser refuses; the card plays nothing.

**Calibration's picture** (`options_calibration.rs`). Three things that
should happen at one instant, on one time axis 250 ms wide, a white
line at the instant the game's clock says (the critical line), each
a little off it with a gold mark from the line to its moment:

- the picture: a note reaching its receptor in the player's skin, a
  scene played by the engine and drawn by the field preview (only its
  lane shown), 35 ms early;
- the sound: calibration's own click (`options_calibration::click`,
  which `ddi_session::calibration` plays) as the chart editor's audio
  view draws a waveform, each column
  its loudest span (`Editor.Audio.Wave`) and its mean (`Editor.Audio.Rms`),
  55 ms late;
- the press: the lane's key (Down) as the footer's caps draw it, down
  as the start prompt's diagram presses it, 20 ms late.

Two forms: the still (`still`, the card's: each one at its moment), and
the animation (`animated`: a beat at a quarter speed, the note coming
up, a cursor sweeping the axis, the waveform drawn as it is reached,
the key going down, each mark lit as it comes and the line as the cursor
crosses it). The card carries the still: a card is a still in Settings,
and the animation reads only large. A moving card on focus is the
maintainer's to decide (it would cost the field preview's live tile on
the section's page).

**Forget in a known device's dial.** A known output's or display's
offset dial (`profile.<kind>.<n>`) has a button of its own under its
number (`DialSpec::action`, `DialAction`, `DialHost::act`: the words
and line Forget had), between the track and Done for keys and a
controller (Up from the track), pressed by touch; it closes the dial
and does what the Forget card did (`forget.<kind>.<n>`'s action,
`options_dials::forget_of`). The separate Forget cards went (the rows'
record loses their eight lines). The Default offsets have nothing to
forget and are as they were.

**Tests.** `ddi-ui`: `the_waves_keep_each_tracks_samples`,
`a_tone_shows_in_its_band`, `a_short_sound_leaves_a_falling_peak`,
`what_is_heard_may_be_held_at_a_second`, `a_still_spectrum_follows_its_gain`,
`a_tiles_sound_falls_where_its_picture_makes_it`,
`the_three_fall_off_the_line_in_order`, `a_known_devices_dial_forgets_it`,
`the_default_offsets_have_no_forget`; `ddi-session`:
`the_settings_picture_draws_this_click`; desktop's
`settings_sound_offscreen`: the volumes' dials (the peaks drawn, none
muted), `the_clap_and_mine_tiles_play_their_scenes` (each cue given to
the mixer at the scene's second, Off without one, the clock the second
heard, the strip's peaks, stopped), `the_sample_song_keeps_the_scenes_tempo`,
`calibration_pictures` (both forms, their frames' times); the web walks
(`target/scratch/mp/px/d/walks/`) in Chrome, Chrome under the
user-activation autoplay policy and Firefox: each cue given to the graph
at its scene's second, Off without one, stopped on close, the sentences,
Forget pressed. The gallery's export holds what is heard at a second
(`sound_preview::hold_at`, TESTS AND TOOLS ONLY), takes in what the
platform's threads found each frame as the window does (the announcers:
the volumes' line, the announcer's rows) and seeds one known output and
one display; `DDI_GALLERY_LANG=ja` draws it in another language.

**Nobody has heard it.** What was proven is what desktop's mixer and the
web's graph were given, when and at which gains, against the scenes'
own seconds, and what the pictures read back.

Not proven: a browser that refuses the first press. Headless Chrome
counted the fake pad's press as a user activation, so its sound played;
the sentence follows what is heard either way.

**Choices made where the brief left them.**

- The outline kept, for the reason above.
- 24 bands from 40 Hz to 16 kHz; a 60 dB scale tilted 3 dB an octave.
- The calibration's offsets: the picture 35 ms early, the sound 55 ms
  late, the press 20 ms late, on 250 ms; the note in the Down lane.
- The strip's sound in the text color (white), so that a clap reads
  over the music's accent.

**Questions.**

- Should the Calibration card move while focused (the animation)? It
  would cost a live field preview on the section's page.
- Should the small offsets be labeled in milliseconds in the picture
  (new messages)?
- The Default offsets' dials have no picture of their own; the
  maintainer liked them as they are, so none was added.

## 30. Settings: the home's tiles, three scenes again, the lanes' cards (round PX-E)

The maintainer's second pass over the pictures (2026-12-02): the home's
Gameplay tile "feels a bit off, kind of like a new noteskin that's not
available … I'm now leaning into rendering it with the game's look";
Look's "could be even better by using 2 or 3 (or even 4?) different
noteskins … stripes or … the lanes"; Controls' controller "the handles
should have a border and connect better … the 4 buttons should be a
little bit less spread apart"; Songs' "could use the same curving on the
items sizes"; General's symbols "as if they were on a 2x3 checkers
board on the same color"; Boos' and Excessive's stray press seen on its
receptor, with no word left from an earlier note, and On never
"Perfect"; Receptor snap "split into a small vertical pane that is
animated and the stills on the side"; and a lane's binding card "the
receptor arrow associated with the action and each key or button as we
would show them in the shortcut indicators". This round does those; the
hand and the backgrounds are round PX-C's, Sound's round PX-D's.

**The home's stills.** Three tiles are now the game's own render, a
still each asked of the shells' stills as a card's is
(`options_home_art::home_still`, routed from `options_choosers::card`
by pseudo ids):

| Tile | Still | What it draws |
|---|---|---|
| Gameplay | `home.Gameplay` | Reverse's scene (`options_scenes::scene_of`) in the player's skin and settings, framed for the upright tile |
| Battle | `home.Multiplayer` | the same scene, narrower lanes, as the middle field of PX-B's composition (one field among four, each with its life above it) |
| Battle | `home.Multiplayer.others` | the four small fields: a calmer play of their own (quarter notes, rests and a jump now and then, taps alone, at a speed of 4, nothing repeating within its loop), one still for the four, a strip of four frames of it 1.3 beats apart (`Framing::Strip`), the 2D pass cutting a frame for each field (a sprite's uv) |
| Look | `home.Look.0` to `.3` | four bundled skins' showcases of the same notes on Single (`options_choosers::showcase_in`): the player's skin, then three of Dake, Peters-DDR, DanOni, Delta, Alpha-Arrows (the first three not the player's); the 2D pass cuts lane *k* from skin *k*'s still (a sprite's uv), so the four arrows read as one field in four skins |

They are asked only once the home has had no input for a second (the
cards' own warm rule), the first of each tile first, Look's other skins
after Battle's opponents' (the player's skin too: asked after another
skin it made the preview ready the player's again, a 90 ms frame), one
at a time; Look's tile shows from its first still (the player's skin
in every lane until the others come), Battle's and Gameplay's once
theirs is in (Battle's opponents the player's field until theirs is:
when the five were one still, every opponent played the same moment,
and the small ones read as noise). The opponents' still costs a frame
a cell, four frames of 2 to 9 ms, and a 400×270 texture at the home's
zoom; on desktop the home's stills all in by 1.4 s, its longest frame
after the first still 35 to 45 ms, as before. Look's first still is the Arrows card's
own where the player plays Single (one still for both). They are kept
for the session as every still is; a visit that leaves first asks for
nothing more. `ThemeState::home_stills` (`[asked, drawn]`, the web's
`__DDI_DEBUG.ui.theme.homeStills`) says how far they are.

Look's variants were drawn as sheets at the tile's size (two, three and
four skins, by lanes and by horizontal stripes): stripes cut each arrow
across, which reads as a broken arrow at 84 px; two skins say little;
three repeat the player's skin in a fourth lane. Four, a lane each, was
kept. Reverse's drawing (`options_cards_art`), which Gameplay's and
Battle's tiles were built on, went.

**The drawings redone** (`options_home_art.rs`):

- *Controls*: the body and both grips one silhouette (each drawn as an
  outline in `Line2` under a fill in `Plate2`, the grips turned 20°
  and overlapping the body, so the outline runs round the whole), the
  face buttons in a tight diamond a third of the body's height apart.
- *Songs*: the rows placed, scaled and faded by the list's own curve
  round the chosen one (`look::wheel` over the theme's `Wheel.*`, the
  function song select's list uses), the chosen row raised and outlined.
- *General*: a board of three rows by two columns, the symbols on the
  squares of one color (語 top right, the cursor middle left, the eye
  struck through bottom right), the others the ground's color. Two rows
  by three were drawn too; the tile is upright, where three columns
  leave bands empty above and below, so three by two was kept (the
  maintainer chooses).

**Boos and Excessive.** Each scene is staged so that no judgment word is
up at the stray press: the notes before it are hit early enough for
their word to go, the press falls in a rest, and the still is taken a
moment after it. The press shows as the key the player plays that lane
with, as the shortcut indicators draw it, pushed down, just above the
lane's receptor (`options_scenes::press_mark`: an over of the scene's picture;
Infinito's own pressed look, a tenth smaller for a 60th of a second,
does not read in a still, and it has no held look to keep). Boos:
Right pressed between notes; Off, the key and nothing else; On, "Boo"
in its color and the life lower. In a moving tile the key shows the
press: it comes up a quarter of a second before it, is pushed down at
the press's second and held a third of a second, lets go for a quarter
of a second and is gone for the rest of the loop
(`StillPicture::over_live`, drawn each frame on the chooser's clock,
the one the scene's frames are drawn on); the still (the cards, reduced
motion) keeps it down.

Excessive: danoniplus writes "Excessive" at an excessive press, in the
label beside the judgment where its Fast/Slow display is on
(`displayDiff`, `mainWindow.js` at v51.2.2 `80c3c47`, the label
`diffJ`, class `common_Excessive`, `#ffff99`). The game now shows it as
it shows a Boo, in the judgment's place, in that yellow
(`danoni::EXCESSIVE_WORD`, `JudgeNames::boo` where Excessive is on,
`JudgeNames::boo_color`, read by the field's judgment drawing): a
presentation of what was already judged; nothing judged, scored, kept or
replayed changes. It shows whatever the Fast/Slow display, unlike
danoniplus. The scene: Up pressed half a beat before its note (outside
every window), the note hit on time after; Off, the key; On, the word
and the life's quarter of a miss.

**Receptor snap.** Each tile is now a pane on its left (a quarter of the
tile), the one live part, stepping a frame of the play every
`STRIP_STEP` (0.4 s) through the frames round the note's arrival, and
beside it three still frames round the arrival, the middle one, where
the snap happens, outlined in the accent (`Framing::Strip::pane`,
`FieldPreview::draw_strip`; `options_scenes::snap_mark`). Under reduced
motion the pane rests on the snap's frame.

**The lanes' binding cards.** Every card that binds one lane: the
keyboard's `keys.lane.<n>` and each controller's `pad.<j>.lane.<n>`
("Any device", `bind.any`, is an action, not a lane's card). Its picture
is its lane's receptor as the play draws it, in the player's skin, for
the style "Bindings for" names: one still of the layout's receptors
(`card-still/lanes.<layout>`, 64 px a lane, no notes), each card cut to
its lane by the 2D pass (`CardPicture::Lane`, its `crop`), so a layout's
cards cost one still. In the note's place, its keys or buttons as the
shortcut indicators draw them (`OptionsModel::lane_binding`: a key's cap,
a controller's button its family's glyph, through `key_hint`), as many
as fit, then "+N" (`options-lane-keys-more`), "Nothing set"
(`options-lane-keys-none`) where none plays the lane. Its words, tiles
and actions are as before.

**Costs** (load average 17–24; `target/scratch/mp/st/NOTE.md`, "Round
PX-E"): on desktop the home's first still came 1.1–3.4 s after the
window (cold), all six 0.3–0.6 s later; the frame that loads the
player's skin into the stills' preview took 252–598 ms, the other five
stills at most 43–57 ms; in Chrome all six in 2.7–3.2 s with two or
three frames of 133 ms; in Playwright's Firefox 8.8–9.7 s with frames
up to 466 ms. Not met: no frame over 50 ms while they come (a skin's
load lands in one frame; round PX-C's staging is the remedy). A lane's
cards cost one still for the layout; the three scenes' choosers open in
0.01–0.03 s with no frame over 11 ms (their skin already held).

**Tests.** `a_stray_press_shows_its_receptor_and_its_word_where_on`
(the word under each side, nothing else up, the press's mark),
`a_lanes_card_has_its_lane_and_what_plays_it`, the home's pins in
`options_tests`, desktop's `settings_home_offscreen` (the home's six
stills come, the player's first; Look's four lanes; the lanes' cards'
receptors and keys; the costs with `DDI_HOME_COSTS=1`; round PX-E's
pages with `DDI_OFFSCREEN_PPM`).

## 31. Settings: the controller, a stray press's ring, sound's outline, the match's rules (round PX-F)

The maintainer's third pass over the pictures (`settings-pictures-f.md`):
the home's controller "one closed shape … shaded as the keycaps are,
nothing glossy"; General's symbols on one ground, no board of squares;
a stray press's key leaving the place between the receptors and the
life gauge; the volumes' and the strips' outline the loudest a sound
ever is, not peaks that fall; Poll every millisecond with the same
controller over a line of time; and the match's Charts, Points and Song
choice drawn with what song select and the room already show. Controls'
touch rows and Songs' are round PX-G's, the rest of Battle's round
PX-H's.

**The controller** (`assets/ui/controller.svg`, made by
`tools/controller-design/body.py`, `--check` to compare): one closed
path, the shoulders' and grips' circles joined by their outer tangents
and the notch between the grips by its inner ones, so no corner shows
where a grip meets the body; a darker wall under the face (5 units deep,
the keycaps' way of showing a key's side), a lighter top face, a soft
rim light along the top; no highlight, no gloss. The D-pad and the face
buttons are still the controller hints' own art over it, at places the
generator names (`options_home_art::controller`, shared by the home's
tile and Poll every millisecond). Three colorings were drawn as sheets:
the keycaps' deep gray (kept: the same plastic as the arrow keys under
it, and the hints' charcoal buttons read on it), the hints' charcoal
(the buttons sink into the body) and the theme's plum (too little
against the tile's ground). Four silhouettes were tried; the second
(shoulders 38, grips 24, the notch 42) kept, the grips splayed enough
to read at 84 px.

**General**: the three symbols keep their places in three rows by two
columns, on the picture's own uniform ground (`Preview`).

**A stray press** (Boos, Excessive, and since this round a match's
Stray presses, `host.boos` and `room.boos`): the keycap between the
receptors and the life gauge went. Three ways were drawn side by side:
(a) the receptor's own pressed look (Infinito's is a 0.9 zoom for a
60th of a second: nothing reads at a tile's size), (b) a ring round the
receptor, drawn by the 2D pass, and (c) a key elsewhere (under the
field, or under the receptor: far from what it presses, floating over
notes). (b) was kept: the press is seen on the receptor itself and
nothing sits between the receptors and the gauge. The ring
(`options_scenes::press_mark`) is gold, round, from the press for a
third of a second at the receptor's size, then grows by a third and
fades over a fifth of a second; still pictures (cards, reduced motion,
the gallery) show it at its press. Every tile that showed the key shows
the ring (`pressed`). Nothing judged changes. `host.boos` and
`room.boos` now play Boos' scene under DDI with the side's Boos, as the
player's own row does (`options_scenes::ROWS`), so a match's rule
and the player's are one picture and one path; their drawing of a gauge
over four squares went.

**The sounds' outline** (Volume, Announcer volume, the strips under
Assist clap and Mine sound): PX-D's falling peaks went. Each sound's
outline is now the loudest each of its bands is over the whole of that
sound (the music's loop, the announcer's line, the clap, the mine
sound), read by the spectrum's own transform from the sound's own
samples every 10 ms, once a session (`sound_preview::outline`, keyed by
`sound_preview::Sound`), and drawn always: before the clap's first press
in the loop, between the announcer's lines, and where the browser
refused the sound (the web decodes on its context without waiting for
it to run). It is shown at the level the picture gives the source (the
dial's value, the game's Volume), so it moves with the dial at once;
the lines play inside it and nothing in it moves. The shells hand over
each preview's waves as they make them (`sound_preview::made`) and the
game's two sounds as Settings opens (`ddi_shell::sound_outlines`, read
whole at once, about a millisecond); a loop's outline is read
`OUTLINE_STEP` (24) hops each time a picture asks, so no frame carries
it. A strip's Off side shows the music's outline alone, its On side the
clap's or the mine sound's too, heard or not. What plays is unchanged.
A card drawn before any preview has played this session has no music
outline (the music is decoded only when a dial or a chooser plays it).

**Poll every millisecond** (`options_switch_art::fast_poll`): the
controller above a line of time; On, the polls even and dense; Off, a
few and uneven; a press under the line (gold) and the poll that catches
it lit, Off with the wait drawn from the press to it. The two sides are
things of their own, so neither is struck through (`sides: true`).

**The match's rules** (`options_explained_art.rs`):

- *Charts*: the four rungs labeled as song select labels a chart (the
  difficulty's color and a number: Easy 4, Medium 7, Hard 10, Challenge
  13), the numbers kept under the rungs' spacing at a card's size; As
  picked one level line, Adaptive one smooth curve (`ddi_actor::curve`,
  smoothstep steps over 14% of the width) up two rungs, to the top and
  back.
- *Points*: the bars in the table's order, best first, each as long as
  its share of the most points to the power 1.6
  (`options_explained_art::points_length`): the middle places, where
  Strong, Medium and Mild differ, differ more to the eye; the first
  place's bar gold and labeled "1st place" (`options-scene-first-place`,
  1位).
- *Song choice*: no stacked transparency. Two designs were drawn: (A)
  the people on the left, each with an opaque arrow to the row they
  choose, Host one person with the host's house picking a row, Group
  three players' arrows and the drawn row outlined gold; (B) the people
  beside the rows, a mark on the edge of each chosen row. (A) was kept:
  it reads "one person picks" and "each chooses" literally at a tile's
  size; (B)'s marks are a few pixels and the people crowd the list. The
  list is the home's Songs tile's (`options_home_art::song_list`,
  `look::wheel`'s curve).

**Records.** `options_rows_before.tsv` is unchanged. In
`options_entries_before.tsv` every block changes: `fast_pad_poll`'s card
says `sides true`, and `host.boos` and `room.boos` open a scene's tiles
(`card tile 0 … #…`) where they had a switch's drawings; the drawings'
blocks lose one line each (Boos' two card drawings are one scene's
still now).

**Costs** (load average 6–24 while measured). The outline: the
spectrum and both outlines 66 µs a frame for two sources (release,
native, `spectrum_cost`); an 8-second loop's outline whole in 27 ms
spread over its asks, at most 1.5 ms an ask at the step of 40 then,
and 24 now; the clap's and the mine sound's read whole as Settings
opens, about a millisecond. Desktop offscreen (Metal, test build):
Boos', Excessive's and a match's Stray presses' choosers drawn in
0.01–0.55 s, longest frame 33 / 6 / 5 ms, a frame with their live tiles
5.5–8.7 ms (p95 8.4–16.0); Assist clap's and Mine sound's 5 and 4 ms;
Battle's cards in 0.09 s with one 76 ms frame (the first scene still
there, `host.boos`'s, where it had a drawing); the home as in round
PX-E (the first skin's frame 634 ms, the others 21 ms). Chrome
(headless, WebGPU), this round's bundle against `00f1953e`'s, the same
walk alternated (Gameplay's cards, Boos' chooser, with and without
Controls' Poll every millisecond first): the same frames, 133–150 ms
three or four times as stills come, in both; Battle's section has one
or two such frames now (the scene still) where it had none; every
chooser of this round (Poll every millisecond, Charts, Points, Song
choice) and the dials 16.8 ms longest once open. Firefox (Playwright's,
WebGL2): the choosers 17–30 ms longest, the home 375 ms as before.
Not met, as before: no frame over 50 ms while a section's stills come.
No new texture but the controller's body (one SVG, 200×141 units), no
new still but `host.boos`'s and `room.boos`'s scene, no new
live tile but theirs (two).

**Tests.** `a_sound_s_outline_is_its_loudest_over_the_whole_of_it`,
`a_part_made_alone_has_its_outline` (in place of
`a_short_sound_leaves_a_falling_peak`), `spectrum_cost` (with the
outline's), `a_stray_press_ring_shows_only_round_its_press`, desktop's
`the_controller_body_is_drawn_in_the_subset` (`volume_art`) and
`settings_sound_offscreen` (the outline drawn, Off's without the
sound's); `settings_scenes_offscreen` opens `host.boos`'s scene too;
`the_rooms_screens_draw_as_pinned`'s "settings", "roster", "add" and
"add-level" pinned again (This room's cards).

## 32. Settings: touch controls, Start countdown and the More charts drawn by the game (round PX-G)

The maintainer's third pass (2026-12-03) tagged eight rows "Use a real
render": the three touch controls rows (Controls), Start countdown
("I think we should crop the pre-start screen which makes it much more
obvious where this start button appears") and the four More charts rows
(Songs). Each picture is now the game's own drawing; the 2D drawings
they replace are gone (`options_choosers::draw_touch`,
`options_switch_art`'s `pump_on_five`, `five_on_pump`, `without_onigiri`,
`options_explained_art::center`, `options_dials`' countdown drawing).

| Row | Its picture now | Drawn by | Moving |
|---|---|---|---|
| Touch controls (Buttons, Pad, Columns) | a play's screen as a phone held upright shows it (390 × 844, drawn at half that): notes across the lanes and a jump, hit on time, over the mock background, the tile's touch controls over the field, each lit while the scene holds its lane; Columns' tile has none (a play draws none for Columns) | the scene (`options_touch::scene`, `Framing::Screen`), the field preview (receptors lifted over the controls as a play lifts them, `FieldPreview::set_scene_floor`), the controls placed by `ddi_ui::touch_controls::plan` and drawn by `ddi_shell::touch_controls::TouchView` with the game's glyph atlas | the focused tile (the scene's clock); the still is the second copy's jump, its two controls lit |
| Extra button (Left, Right) | the same on Dancing☆Onigiri 5 keys where the player's style has an even number of lanes (the extra button is the fifth lane's), else on the player's style; Buttons whatever Touch controls says (the button is theirs) | the same | the same |
| Touch controls size (Smaller, Standard, Larger) | the same screen, the controls at each size | the same | the same |
| Start countdown (dial: Off, 3, 5, 10 s) | the start prompt's card whole (its title, chart, rows of options, Calibrate's link, Back and Start), as large as fits with the song's picture round it, as a play opened from song select shows it before Start: Some Things Must's Hard chart and a new player's options; Start's background filling as the countdown fills it; Off the button with no fill | the prompt's own code: `prompt::screen_card` (the card, `PromptScreen::card`, on the design screen), `prompt::screen_backdrop` (the song's picture as the prompt draws it), `prompt::fill_start` (the countdown's fill, the prompt's `fill_button`) | live: Start fills over the seconds shown, holds full 0.8 s and starts over; the card's still is 60% filled |
| Without onigiri (Off, On) | On: a 7 keys phrase in the player's skin for 7 keys beside the Solo version the game makes of it, the onigiri notes left out outlined on the original, an arrow between, each field named (the version "Solo · Without onigiri", as song select names it); Off: the original alone | each field a still of the field preview (`Subject::Phrase`) of the layout, in the skin the player has for it; the version made by `Song::generated` + `add_chart_versions` (the library's own derivation, `ddi_chart::simplify`); the two stills put side by side by the stills (a pair, `chooser::pair`) | still |
| Without center (Off, Where missing, All) | the same for a pump single phrase and its Single version; under it two songs as song select would list them: the first has Pump single alone, the second Pump single and Single; Where missing adds "Single · Without center" to the first alone, All to both | the same | still |
| Pump on 5 keys (Off, On) | a pump single phrase beside its 5 keys version | the same | still |
| 5 keys on Pump (Off, On) | a 5 keys phrase beside its pump single version | the same | still |

**Touch controls.** A scene may ask for touch controls (`Scene::touch`,
`Framing::Screen` alone). The shells' stills place them for the tile's
size as a play on a phone would (`ddi_shell::touch_controls::
scene_controls`: the phone's insets, `PHONE_INSETS`, its zoom against a
390-wide phone; the field's edges from the scene's geometry), lift the
field's receptors above them (`play_view::receptor_floor`'s rule, through
`FieldPreview::set_scene_floor`), draw the scene, then draw the controls
over the still or the live tile's texture with a 2D painter of their own
(`TouchPass`, the glyph atlas put in it once by
`touch_controls::glyph_texture`, the same `ddi:touch-glyphs` source the
play serves), lit for the lanes the scene's frame holds
(`frame.receptors[..].pressed`). The phone is 390 × 844 CSS pixels: the
screen of many current phones (iPhone 12 to 16, Pixel's similar), so the
controls' sizes read as on a phone; drawn at 195 × 422 in the chooser.

**Start countdown.** The prompt's card could not be built without its
screen: `PromptScreen`'s `card` is private and reads the screen's size
and its state. The seam is three functions in `prompt.rs` and nothing
else changed in the prompt: `screen_card(env, state, screen, cx)`
(builds a `PromptScreen` on `state` with no action, sets its screen,
calls its own `card`, puts back the session's published prompt view,
which the screen's `Drop` clears, and returns the card with Start's
rectangle), `screen_backdrop(env, state, screen, cx)` (the prompt's own
`picture` at rest) and `fill_start(actor, fraction)` (the prompt's
`fill_button` on Start). `options_countdown` builds the card once a
language and level (a thread's cache: building it makes a model of the
play's options), fills Start each frame and shows the card whole, as
large as fits with 16 pixels of the song's picture round it (the
follow-up: a cut through its rows cut words, "×2.5" and "Calibrate", and
in Japanese left Calibrate's link out; a cut may never pass through a
word or a control). Its lower part across its whole width, the top cut
between rows and faded, was compared at the dial's size: the card is no
larger that way (its width decides at the dial's shape) and no longer
reads as the prompt's, so the whole card was kept; on a card's thumbnail
it is small, its Start's fill still showing.

**More charts.** A tile's picture may be two stills side by side
(`chooser::Still::beside`, `StillPicture::beside`, made by
`chooser::pair`; `PAIR_GAP`, 12% of the width between them). The stills
draw each half as a still of its own (its own key, kept for the session,
never given to a tile alone) and then copy the two into one texture, the
pair's (`stills::pair_texture`); a pair is never live. The 2D pass's
overlay (`StillPicture::over`) draws the outlines, the names, the arrow
and Without center's song rows over the pair. Each half is drawn with the
player's settings on its layout (`options_versions::part_settings`: the
style the layout, the skin the one the settings keep for it, notes
alone), loaded by the stills' previews as any chooser's. Off's tile is the original alone
at the same lane size.
Extra button's two tiles differ as the game places the buttons: the
lanes stay in their order and the thumb named gets the odd button (on
Right side the right thumb has three, on Left side the left), so the
difference reads as where the gap between the thumbs falls. The touch
chooser opens with the strip of the row it was opened from first (its
tiles are tall: at 1280×720 one strip is in view, the others below).
A chooser's rows are laid out with their strip's heading (the
follow-up): the room a row is sized for leaves the heading's 30 pixels,
and a row taller than the room shows from its heading, so where the lead
takes two lines the first strip's heading is no longer scrolled half out
over it (every chooser of strips: `chooser::lay_out`, `reveal`).

**Costs** (load average 11–19; `target/scratch/mp/st/NOTE.md`, "Round
PX-G"). Desktop (Metal, test build): Songs' cards (four pairs) in
2.2–2.5 s, longest frame 41–66 ms; Controls' 0.3–0.5 s, 36–82 ms; the
touch chooser's last still 0.7–1.0 s, longest 41–47 ms, its live tile
4.5–5.0 ms a frame; the More charts choosers 0.6–1.1 s, longest
34–54 ms; the countdown's dial 1 ms, 4–5 ms a frame. Chrome (WebGPU):
Songs' cards 2.1–3.1 s with frames up to 167–483 ms; the choosers
0.3–1.3 s with frames up to 150–267 ms (Pump on 5 keys, its stills
already in, 60 ms). Firefox (WebGL2): Songs' cards 3.0–5.3 s, frames up
to 201–406 ms; the choosers 0.5–2.3 s, frames up to 156–413 ms. A visit
to Songs left at once loads nothing in either browser (no skin file
asked, the skins held the same). Not met: no frame over 50 ms while the
pictures come; the frames over it are the stills' preview readied for
another layout (7 keys, Solo, Pump single, 5 keys) and a skin's other
game (pump's), each landing in one frame (round PX-C's staging covers a
skin's textures, not a layout's readying).

**Tests.** `options_touch`'s `the_still_is_a_jump_and_extra_buttons_layout_is_odd`,
`options_countdown`'s `the_fill_counts_then_holds_and_the_still_is_part_way`
and `the_card_shows_whole_across_and_no_row_is_cut` (both sides in the
picture, every part inside it, at the dial's size, a thumbnail, shorter
and wider, English and Japanese), Options'
`a_choosers_strips_start_under_its_lead` (1280×720, 960×600 and
800×720, English and `qps-ploc`, choosers of several strips and one),
`options_versions`' `each_row_has_its_version_made_by_the_game` (the
version is the derivation's layout and leaves out what it should), the
stills' `a_pairs_parts_are_drawn_first_kept_and_never_given`; desktop's
gallery, `choosers_offscreen` (the touch and More charts choosers' costs
and the touch clip), `settings_dials_offscreen` (the countdown's clip).

**For the maintainer.** The phone's size (390 × 844); whether Without
center's two song rows say enough without a sentence; whether Start
countdown's whole card is large enough on a card's thumbnail; the HUD's
judgment and combo over the touch tiles' field (a play draws them so).

## 33. Settings: Battle's pictures drawn by the game (round PX-H)

The maintainer's pass over Battle's pictures (2026-12-03): Opponents'
fields, the match's attack rules and Twitch chat in rooms, "use a real
render"; Room songs ahead, "wrong idea, hard to read". The match's
other rules, the home's tiles, Sound, Controls' and Songs' rows are
other rounds'.

**A stage staged for a picture.** A Settings scene
(`ddi_engine::demo::scene::Scene`) may now be a Battle stage:
`Scene::battle`, a `SceneBattle` (presentation only: nothing judged,
kept or sent beyond the scene's own play):

- `up_to_eight`: the opponents' fields as Settings → Battle's
  "Opponents' fields" draws them (`opponents::arrange_up_to`), so both
  tiles of that row are one stage;
- `others`: the opponents' calmer play (quarter and eighth notes, a
  jump now and then), one play each field shows at a moment of its own,
  so the fields never move together (`ScenePlay::moments`);
- `power`: the attack power bar over the life gauge (`hud::BattleBar`);
- `attacks`: attacks against the player, each a sender's field, the
  song time it is seen and its shocks (`SceneAttack`), put into the
  scene's play as a stage's are (`Player::add_hazards` from
  `HAZARD_INDEX_BASE`), placed by the engine's own placement for the
  rules shown (`Scene::placed`, `battle::schedule_of`, one section after
  another as a recipient's attacks chain);
- `life_out`: what the play does when its life runs out, Play on
  (failed, played on) or Out (its field dimmed with Out,
  `opponents::draw_own_out`);
- `chart`: under Charts: Adaptive the chart line under the gauge
  stepping down (`battle_cue::draw_chart`);
- `easier`: under Adaptive an easier chart of the scene's own, a rung
  of the play's ladder (`Player::add_rung`), so that the play steps
  down at zero life as a stage's does (half the life back, the old
  notes taken away, the easier chart's from its boundary;
  `ScenePlay::steps`), the chart line's step at that boundary.

`Scene::chat` puts a room's Twitch chat behind it. The shell draws the
stage as a play draws one (`ddi_shell::battle_scene`: the miniatures,
their names, stars, scores and life, the ladder's strip, the warning
and the glyphs of the attacks behind it, the links from their senders,
the senders outlined, the status line), into the stills' picture with
the lyrics' 2D pass; a scene with attacks readies the player's skin for
shocks (`SkinWant::shocks`, the skin's `Tap Shock`), one without keeps
the skin every other picture has.

**The rows** (`options_battle.rs`; 150 BPM, Single, the player's skin
and speed, DDI):

| Row | What it shows | Moving |
|---|---|---|
| Opponents' fields (Battle; Look's "From other sections" too) | a stage with 16 opponents, one moment: As many as fit, sixteen small fields; Up to eight, eight larger with the ladder's strip | the focused tile |
| Attacks (`host.attacks`, `room.attacks`) | a small stage (four opponents, 4:3); On: the power bar, an attack of the rules' Shocks per attack on its way (its warning, its link from a sender at the right, the sender outlined), its shocks among the notes; Off: the same stage with none of it | both tiles |
| Shocks per attack (dial) | the same attack as 2, 4, 6 or 8 shocks, the warning's dots saying as many | live |
| Attacks at once (dial) | 1, 2, 3, or five for No limit, attacks of four shocks seen at once, one section after another; the warning's smaller glyphs for those behind the nearest | live |
| When life runs out (`host.easiest`, `room.easiest`) | a small stage; a few beats played well, then misses: Play on, the still after the life ran out (the gauge empty, a Miss, "Failed: playing on", notes still coming, the missed ones gone over the top); Out, FAILED and Out over the field; under Adaptive the still the step down (BEGINNER 1 after EASY 3, the line bright with its chevron), then the easier chart's misses | the focused tile |
| Twitch chat in rooms | a three-opponent stage; Off, no chat; Emotes and Emotes and messages, the room's chat behind it as the device shows it (style, names, opacity) | the focused tile |
| Room songs ahead | the room's song list as the room's song select draws its rows (`look::wheel`), five songs, the picker's mark on the middle one, each row's line in the room's words: Everything, every row "On this device"; Likely next, the picker's song and the newest; Off, none. A row not on the device dimmed whole (its chip, title and line at 40%), each row ending with the players panel's state icon (`select::state_icon`): `StateIcon::Ready`'s filled tick on this device, `NotReady`'s empty ring not loaded | still |

Their drawings went: Attacks' On/Off drawing
(`options_switch_art::attacks`, `shock`), the Shocks per attack and
Attacks at once dials' drawings (`options_dials`' `shocks`, `at_once`),
Opponents' fields' picture (`options_pictures`' `opponents`) and Room
songs ahead's dots (`options_explained_art::ahead`). When life runs out
no longer borrows Fail's diagram (`art::fail`, removed in round DA
once Fail's tiles were plays, round PN), nor
Twitch chat in rooms the chat's drawing (`art::chat`, still This room's
"Show my Twitch chat", `rule.twitch_chat`).

**The stage's size.** Opponents' fields alone keeps sixteen
opponents: it is about them. The attack rules (Attacks, Shocks per
attack, Attacks at once) and When life runs out play on a stage of four
(`options_battle::SMALL`) in a 4:3 tile (`options_scenes::STAGE`,
400×300; the dials' pictures 480×360), so that the player's own field,
gauge, power bar, warning and shocks are as large as the tile allows;
at sixteen they were a sliver and Attacks' On and Off hard to tell
apart. An attack's still is just after its warning is seen, the line
from its sender at its pulse and its shocks in view; Attacks at once's
loop ends before the first attack's last shock passes, so the warning
says the whole count for most of the loop. A still draws with the
settings' reduced motion, not as reduced because it is a still, so the
link's pulse and the chart line's brightness show in it.

**Why Room songs ahead's dots failed.** A row of dots, some lit, said
"some songs downloaded" with nothing a person knows from the room: no
song, no list, no picker, and three rows of dots differing by how many
were lit, at 400 px a tile the dots a few pixels each. The list is the
thing the setting changes, in the words its rows already say.

**The chat's seam.** A picture's chat is a scripted chat
(`ddi_shell::chat_scene::picture_script`, `ddi_chat::script`: seven
emotes, still and animated, every picture made by code, `shape:` and
`anim:`), handed to the chat's own layer (`ChatLayer` with
`ChatSource::Script`) and drawn by the play's view (`ChatView`) into
the layer the backdrop shows under the field. It never sets the testing
switch (`ddi_session::chat::set_scripted`); it works offline and for
someone never signed in; `picture_script` is where real emotes would
come in. A still plays the chat on in tenths of a second to its moment
(six seconds in), drawing only the last (`ChatView::set_drawing`); the
pictures' chats share one 2D pass, each lending it its emotes' atlas
(`ChatView::lend_atlas`). Its words are Latin letters alone so that a
still's first text needs no other face.

**Real emotes, not built** (read from the code and the providers'
public documentation; nothing was asked of Twitch, the providers or our
server):

- A signed-in player's device can already read 7TV's, BTTV's and FFZ's
  global and channel sets directly and, refused there, through our
  server's emote proxy (`GET <api>/emotes/<provider>/<path>`, signed in,
  240 a minute, 2 MiB, kept 24 h); Twitch's own globals only through
  the server's `emotes/twitch-api/chat/emotes/global`, which asks Helix
  with the app's token (marked unverified in the code). The picture
  would need the global-emotes demo's loading (`ddi_chat::global`) given
  to its script in place of `shape:` images.
- An anonymous player: Twitch's globals need a token, so the server's
  one route would have to open to anonymous callers with a limit of its
  own (the proxy refuses them today); the other providers' global lists
  and every image are public, but BTTV's images refuse a browser's
  cross-origin read, so they too need the proxy. The privacy note's
  "The game sends nothing about you or your plays to my server" stays
  true, but its Twitch chat part speaks only of a host's chat shown
  during play: Settings pictures that reach Twitch and three providers
  for a player who never chose to connect would be a new thing to say,
  and the maintainer's decision. Freeplay needs none of it.
- A fixed list of well-known global emotes' ids: Twitch's images by id
  need no token, nor do the others'; the list goes stale as the
  providers change their globals, the images are still fetched at run
  time (the same privacy question), and the pictures and names are the
  providers' (credited, and kept up).

**Costs** (desktop offscreen, Apple GPU; `target/scratch/mp/st/NOTE.md`,
"Round PX-H"): on desktop the Battle section's cards' pictures in
1.3–1.8 s, its longest frame 103–107 ms (the first stills, the stage's
skin readied); a scene's chooser drawn in 0.01–0.11 s, a frame with it
open 3–8 ms (p95 under 13 ms); the longest frame opening a chooser 5–9 ms
(Opponents' fields, Attacks), 49–75 ms (When life runs out), 51–54 ms
(Twitch chat: its first still, the chat played on six seconds; 62 ms
before its words were Latin alone, 199 ms before its steps drew only the
last); the dials drawn in 0.25–0.56 s, a step 0.26–0.68 s, frames up to
65 ms (the skin's shocks variant). Chrome (release bundle): the section
in 2.6 s with five or six frames of 133–150 ms, a chooser drawn in
0.01–0.37 s, one 133–150 ms frame each while open; Firefox (WebGL2): the
section in 3.7–4.1 s (10–13 frames over 50 ms), the dials' first open
1.2–1.5 s with a 331–558 ms frame (the skin's shocks variant), Twitch
chat's first open a frame of 416 ms. Textures: a tile's still at its
size (400×225 logical, 352×198 for the chat's three), a live tile one
more, the chat's emote atlas 2048×2048 a picture's chat while it lives.
Not met: no frame over 50 ms while pictures come (the skin's load and a
chat's first text land in one frame).

**Tests.** `a_stage_scene_plays_its_attack_as_shocks` (engine),
`opponent_fields_tiles_are_one_moment_shown_two_ways`,
`the_attack_rules_scenes_carry_their_attacks`,
`when_life_runs_out_plays_on_or_ends`,
`the_chat_tile_is_a_stage_with_the_chat` (`options_battle`),
`a_pictures_chat_follows_the_settings_and_never_the_switch` (shell);
desktop's `settings_scenes_offscreen` draws the four scene rows,
`settings_dials_offscreen` clips and costs the two dials. The warning's
count of attacks behind (past three) is drawn only once a pixel tall
(`battle_cue::draw`: scaling in from nothing, a text of size zero
stopped desktop's text layout, met by No limit's live dial;
`it_sits_beside_the_receptors_and_follows_reverse`). A real play could
meet the same, so the root is guarded too: a run under
`text_atlas::MIN_RUN_SIZE` (half a pixel), or of a size or scale not
finite, is measured as nothing and placed nowhere (`RunCache::measure`,
`place`), laid out as nothing by desktop's rasterizer before
cosmic-text sees it (`cosmic::layout`; cosmic-text panics on a line
height of 0), and skipped by the HUD's glyphon text (`text::prepare`).
Tests `a_run_too_small_to_lay_out_draws_nothing` (cosmic: sizes 0,
1e-6, 1e-3, 0.2, negative and NaN, scales 0 to infinity) and
`a_run_too_small_to_lay_out_is_nothing` (the atlas). The web's canvas
takes a zero size as a font of 0 px and ignores a font string it
cannot read, so it never panicked; the atlas's guard stands before it
too.

**Round EM (2026-12-04): the chat's emotes.** The chat pictures' emotes
are no longer the scripted shapes: Noto's emoji bundled
(`assets/emotes/`), the maintainer's own samples beside them where their
folder has some, and the providers' real global emotes once a chooser
with a chat picture is opened where the device may show chat
(`ddi_shell::picture_emotes`; `docs/plans/multiplayer-twitch.md`, "Round
EM"). A still is asked again once, by its new key, when they arrive.

## 34. Settings: Boos' trail, Start countdown's corner, three rows played (round PX-I)

The maintainer's pass of 2026-12-03 over five rows: Boos and Excessive,
"show the coral trail"; Start countdown, "crop it to about a quarter of
the area, so the Start button is more in focus but still the rest of the
window is recognizable"; Show my Twitch chat and Play or watch, "use a
real render"; Debug overlay, "wrong idea". A study of the pictures that
stand on a plain ground was asked too, and nothing changed by it.

**A still's HUD as a play's at that moment.** A still's life gauge was
drawn by a HUD made fresh at the draw: whatever the play had just done,
no damage or recovery trail. Its motion now follows the scene's play
over the last second a still is played in from (`step_scene`'s steps,
`Renderer::follow_hud`, `Hud::follow`), as a play's does frame by
frame, so a still shows the trail a play shows at that second; the
gauge's texture (its evolution and phase) is kept as a fresh one's, so
that nothing else of a still moves. Boos' On tile, just after the stray
press counted, shows the coral trail of the life it cost; Off and an
exempt press none; Excessive the same. A Boo costs 2 of 100 life, so the
trail is narrow: about 2 px each side of the gauge on a tile (a
decision for the maintainer: it is what a play shows). Every other still
whose moment follows a change of life changed with it: the blue recovery
trail where life was rising (the touch controls' rows, Opponents' fields,
the attack rules' stages and dials), coral where it fell (Gauge, Mine
sound, When life runs out at zero life). Nothing else changed: compared
by the pictures' hashes with the base, the only other differences are
those that differ between two exports of the same code (the dancing
hand's rows, the volumes' spectrum at its moment, one pixel of Room
songs ahead, Points' card).

**Start countdown's corner.** The picture is the card's lower right
corner, its rectangle chosen from the card's own layout
(`options_countdown::Shape::region`), never by a fixed fraction: round
PX-G's rule stands, no word and no control cut. Its right and bottom
edges are 12 to 64 px past the card's (`PAST`), so the card's edge and
corner show over the song's picture; its left and top edges lie in the
gaps between the card's parts (each part, a line of text, a modifier's
row whole, a button, `CLEAR`, 3 px, from every edge, whole inside or
whole outside: the parts' rects measured as the theme's face draws
them, `Estimate`, before the painter has); Start is whole inside. Of
those rectangles it takes one with Back whole inside, then one with a
modifier's row whole and an area within a fifth to two fifths of the
card's (`AREA_RANGE`), the nearest a quarter (`AREA`), then the least
screen past the card. A dial's picture (21:11, at every screen size)
shows Fewer notes ◂ Off ▸, Back and Start and the card's corner: a
third of the card's area, its left edge in the 8 px between the
modifiers' two columns, its top just above that row, 38 px of the
screen at the right and 12 below. A card's picture (66×84) is too
narrow for Back beside Start without a picture as tall as the card,
which would cut the title: it shows Start alone with the corner, 64 px
of the screen below. The first version moved the picture right until
its edge cut through Back's middle, which round PX-G had already
refused; `start_countdown_s_picture_cuts_no_word_at_any_size` (the
sizes the picture is drawn at, both languages, from the rects) and
desktop's `start_countdown_cuts_no_word` (the theme's look and faces)
fail where an edge passes through a part (`cut_parts`). The cut is the
picture's edge: a fade over the cut edges was compared
(`px/i/start_countdown-fade.png`) and read as a vignette over the card.
Off shows Start with no fill; the Gameplay row's card and dial are the
same picture.

**Show my Twitch chat** (`host.twitch_chat`, This room's row) is
Twitch chat in rooms' stage (`options_battle::chat`) at the room's
level, one tile each for Off, Emotes and Emotes and messages
(`options_battle::host_chat`): the room's ceiling, as its host sets it,
not limited by the device's own Twitch chat in rooms. Its keys are its
own scenes' (the chat's level is in the scene), so no two pictures share
one. Its drawing (`options_explained_art::chat`) went.

**Play or watch** (`room.intent`): one small stage, one moment, played
or watched (`options_battle::intent`, `SceneBattle::watched`). Play: the
player's field with the opponents' miniatures beside it, the power bar
where the room has attacks. Watch: the spectator's grid as a watched
stage draws it (`opponents::arrange_grid`, `RenderOptions::no_field`),
the fields larger, the status line's "Tab or tap a field to follow one
player" (`room::watch_hint`), and the frame a spectator's session gives
(`Frame::watched`, shared with `PlaySession::frame`: no notes, judgment,
combo, score or life of one's own). Both tiles move. Its drawings
(`options_switch_art::intent`) went.

**Debug overlay** (`debug`). Today's picture was a schematic panel of
bars, no play behind it, nothing the overlay says: it read as a chart of
something. Now the row is a play's screen (the mock background, the
field, the HUD) with, on its On side, the overlay as the web draws it
(its box, its type, its five lines; `site/styles.css`'s `.debug-hud`)
in the screen's lower left quarter, which the picture shows
(`Scene::part`, `DEBUG_PART`: a part of the whole screen's still, cut
from it, never live; `ddi_shell::stills`' crop jobs), so that the text
is large enough to read. The lines are the overlay's own formatting
(`ddi_ui::debug_overlay`, which the web's overlay now writes through):
the song's second at the still's moment and the player's volume are
real; the rest are fixed plausible values (WebGPU, 60 fps, a worst
frame of 17.4 ms, 1280×720, the latencies, the timing error's numbers,
the sound's line and the devices' line). Desktop draws no overlay
(the row there offers only the pseudo-languages). Its drawing
(`options_switch_art::debug`) went.

**The plain ground** (a study; nothing changed). Of the pictures the
game draws, those on the tile's plain ground rather than a backdrop are
the field-framed scenes and phrases: Gameplay's Appearance, Limit
jumps, Fewer notes, Excessive, Gauge, Boos, Practice, Lane cover, No
long notes, No stretch, Reverse, Scroll action, Speed, Turn; Look's
Ghost, Arrows, Receptor snap, Timing error, Note colors, Explosions,
Vary bursts, Charge by note timing, Onigiri note, Receptor interior,
Shock arrows; Songs' four More charts rows; Sound's Assist clap and
Mine sound; Boos as a match rule (When you host, This room). The sheet
(`px/i/study-generic-backdrop.png`) shows eight of them as they are and
over the mock with the play's field filter. The cost of the swap: every
field-framed still drawn again (their keys change with the backdrop, so
each is remade once a session, as today); the phrases' stills (Arrows,
Note colors, Appearance, Lane cover, the transforms) are drawn by
`draw_phrase`, which has no backdrop and would need one. Over the mock
the receptors' flashes and the explosions show, which on the
transparent ground do not (Explosions' On tile shows none today).

**Costs** (desktop offscreen, Apple GPU, the machine heavily loaded,
load average about 40): see `target/scratch/mp/st/NOTE.md`, "Round
PX-I".

**Tests.** `a_still_followed_shows_the_trail_a_play_shows_and_keeps_its_texture`
(render), `a_watched_stage_s_frame_is_a_spectator_s` (engine),
`a_watched_stage_is_the_spectator_s_grid` (shell),
`play_or_watch_is_one_stage_played_or_watched`,
`show_my_chat_is_the_chat_tile_at_the_room_s_level` (`options_battle`),
`debug_overlay_s_sides_are_one_screen_with_and_without_it`
(`options_scenes`), `the_picture_is_the_card_s_corner_and_cuts_no_word`
(`options_countdown`), `start_countdown_s_picture_cuts_no_word_at_any_size`
(`options_tests`), `the_lines_are_the_overlay_s`
(`debug_overlay`); desktop's `settings_scenes_offscreen` draws Show my
Twitch chat and Debug overlay too.

## 35. Settings: Forget in the default offsets, the level, the cursor, usage statistics, joining during a match (round PX-J)

The maintainer's pass of 2026-12-03 over five rows: the default
offsets' dials ("put the 'forget' button in this card instead of it
being separate … the visualization is good"), Show advanced settings
and Send usage statistics ("wrong idea"), Joining during a match
("wrong idea, hard to read"); and the cursor, whose tiles should show
their pointer. Everything else in Settings is other rounds'.

**Forget in the default offsets' dials.** No Forget stood apart any
more: round PX-D had put each known device's Forget into its own dial
(`profile.*`), and those dials are marked fine. What the default
offsets' dials lacked was any Forget at all. Each now has one
(`DialSpec::action`, `options_dials::spec_in`), shown only while the
game knows a device of its kind: Default audio offset's forgets every
known sound output (`forget.audio`), Default visual offset's every
known display (`forget.display`), their offsets with them, the other
kind and both defaults kept. Its words are the device's Forget's, its
line says how many and what follows
(`options-offset-forget-audio-description`, `…-display-description`:
"Forgets the 2 sound outputs the game knows and their offsets: next
time, each plays on this default, and the game suggests
calibrating."). It forgets more than one device, so it is listed as a
decision: like a device's own Forget it is not asked first (a dial's
action runs at once, `options_shell::dial_host`), and each device's
dial still forgets that device alone. The rows' record
(`options_rows_tests`) is unchanged: no row came or went.

**Why Show advanced settings' picture failed, and the two ideas.**
Three stacked rectangles, pink at On, faded and struck at Off, said
"more of something" with nothing a person meets in Settings: neither
the cards nor their words. The setting changes two things: how many
rows show, and the words they use. Idea A, built: the same section,
Gameplay, drawn small by Settings' own cards code over the default
settings at each level (`options_level_picture.rs`: an `OptionsScreen`
laid out at 1280×720's cards area and cut, cached a few at a time),
Off its few cards in plain words, On the same among many in the
genre's, Fewer notes, which Advanced calls Notes, outlined in both so
the renamed card is seen at once; nothing of it is hit or measured
(its actors renamed `Level.*`, decorations). Idea B, weighed: a pair
of words, the plain and the genre's ("Fewer notes" / "Notes"), as the
home's level tile flips them; it shows the words and not that rows
appear, and the home's tile already says it. The row's tiles are its
two sides (`sides`), Off no longer struck.

**The cursor's tiles show their pointer.** While the mouse is in a
Cursor chooser's tile, the pointer is that tile's (Infinito cursor,
Infinito arrow, or the system's own over System, which the shell gets
as a native pointer), at the player's size; over Cursor size's dial's
picture, the dial's size. Elsewhere, and once the chooser or the dial
closes by any way (Back, a pick, a screen surfacing), the player's
own. Nothing is stored until a pick. One seam for both shells:
`Screen::pointer_preview(target)` asked of the hovered layer as the UI
works out the pointer (`Ui::refresh_cursor`), its `cursor::Preview`
(`style`, `size`) laid over the player's in `Ui::pointer_look`, which
both drawing the theme's pointer and asking the shell for a native one
read (`Ui::custom_pointer`); a chooser's `Spec::pointer`, a dial's
`DialSpec::pointer`. `Ui::pointer_shown` and `pointer_drawn` say what
shows (the web's `__DDI_DEBUG.ui.pointer`). How it feels (headless
Chrome and Firefox, the page's own pointer moved through the tiles,
`px/j/clip-cursor_*.avif`): the pointer changes with the tile at once,
small over the tile's large art of the same pointer; System shows the
system's hand, as over any button; leaving a tile gives the player's
back with no flicker. The dial's preview follows each step under a
still mouse.

**Why Send usage statistics' picture failed.** A bar chart and an
arrow up read as "numbers going up", a dashboard, not as the small
fixed report the game sends. Built: the report as a slip of its real
fields under the privacy note's own heading ("What the game sends for
the totals", the app's on desktop), one line a field as the note lists
them for that shell (the web's browser, phone or tablet, WebGPU or
WebGL2, touch screen; the app's Metal, Vulkan, DirectX 12 or OpenGL,
hidden window, kept-alive connection), ending in the note's "never a
name, an account, an address, a room or a song", with an arrow up to a
server; Off the same slip faded and struck (nothing leaves). At a
card's size its words are bars as long as they are. Every line is a
message (`options-stats-slip-*`, English and Japanese) taken from the
note's wording and saying nothing it does not; nothing is sent to draw
it. Weighed: two columns, "sent" and a struck "never sent" (names,
accounts, rooms, songs); it puts the things not sent first, and the
note says those in one line.

**Why Joining during a match's picture failed, and what replaced it.**
Abstract squares in rows could be stages, seats or players, and Off
was the same picture struck. Built: the room's players panel as it is
drawn during a running match (`select::panel_rows`, made a free
function of the panel for this), cut to four rows: two players and
"You" playing with their places, and someone who came in during the
match, sat out (`StateIcon::SatOut`), outlined, with the panel's own
pop-over over their row saying when they play: "Next song" On, "Next
match" Off (`room-next-song`, `room-next-match`; `select::panel_popover`).
The names are the CPU roster's (data). No new words. Both sides drawn
as themselves; When you host's row draws the same.

**Records and pins.** `options_entries_before.tsv`: 40 lines changed,
all for these rows (Show advanced settings, Send usage statistics,
`host.mid_match`, `room.mid_match`: their tiles' and cards' drawings,
and "sides" true for all but usage statistics); no other row's
drawings moved. `room_tests`' pins for This room's Settings and the
three dialogs over it moved for Joining during a match's card.

**Costs.** Desktop offscreen (Apple GPU): General's cards at rest 2–10
ms a frame (p95 under 22 ms) at 1280×720, 1688×780 and 780×1688,
within the machine's noise with and without the level picture; Battle
and Sound as before. Chrome (release): each new chooser drawn in 9–57
ms, frames ≤ 33 ms while it opens; the cursor's hover no frame over 17
ms. Firefox (WebGL2): the choosers 49–84 ms, frames ≤ 33 ms; hover ≤ 50
ms. No frame over 50 ms in these.

**Tests.** `a_default_offsets_dial_forgets_the_devices_of_its_kind`,
`the_cursor_chooser_previews_each_tile_under_the_pointer_until_it_goes`
(Back, a pick, a screen surfacing; the next screen's pointer the
player's), `cursor_sizes_dial_shows_the_pointer_at_its_size_over_its_picture`,
`show_advanced_settings_shows_gameplays_cards_at_each_level`,
`usage_statistics_shows_the_slip_of_what_is_sent`,
`joining_during_a_match_shows_the_newcomer_in_the_players_panel`
(`options_tests`); `a_previewed_pointer_shows_over_its_target_alone`
(theme: the art at the preview's size, System's native pointer).

## 36. Settings: the pictures over the play's backdrop (round PX-I)

The maintainer, shown section 34's study of the pictures on a plain
ground: "I like the generic backdrop." The pictures framed round the
field are drawn over Field position's mock background (the one the
whole screen's scenes stand on), the play's band over it keeping the
lanes readable, as a play over its background.

**The scenes** (`Framing::Field` and `Framing::Strip`). A still of a
scene framed round the field is drawn at a backdrop brightness of at
least 0.6 (0.8 since round PN, below) under a band of at least 0.8, the study's values
(`chooser::SCENE_BACKDROP`, set on the still's settings by
`StillPicture::scene` and `heard`, so its key changes with them);
`FieldPreview::render_scene` then draws the scenes' backdrop (the mock,
or what the shell registered for the scene) with the band, the field
filter, rather than the tile's transparent ground. The whole screen's
scenes are as they were (round DP named their floors; since round PN
there is one, `chooser::SCENE_BACKDROP`'s 0.8, for every Settings
scene, framed round the field or the whole screen, Holds' and Fail's
parts too, `chooser::backdrop_floor`: brighter than a play's own
default, 0.4, because a tile is small and its sky must read; each
band's floor as before). The receptors' flashes and the explosions now
show: on the transparent ground they did not (Explosions' and Vary
bursts' On tiles showed none; Reverse's, Ghost's, Timing error's and
Assist clap's receptor flashes were lost). Rows: Gameplay's Reverse,
Turn, Scroll action, Practice, Boos, Gauge, Excessive; Look's Ghost,
Timing error, Receptor snap and Infinito's six parameters (Explosions,
Vary bursts, Charge by note timing, Onigiri note, Receptor interior,
Shock arrows); Sound's Assist clap and Mine sound; Controls' and
Sound's Calibration card; Boos as a match rule (When you host, This
room); the home's Gameplay and Battle tiles.

**The phrases** (`FieldPreview::draw_phrase`: the field alone, its notes
made up). Over the same mock behind the same band, at least the same
values (`StillPicture::field_alone` and `phrase_part`, Speed's and the
cover heights' dials' stills): Gameplay's Appearance, Lane cover, Speed
and the cover heights, Limit jumps, Fewer notes, No long notes, No
stretch; Look's Arrows, Pump single's arrows, Note colors (Infinito's
Colors); Songs' four More charts rows; the home's Look tile; the start
prompt's rows of the same. A phrase is no scene of a song, so it shows
the mock alone, never a song's picture. A lane's binding card keeps the
card's own ground: its receptor is cut out beside its keys' caps, a
mark of the lane rather than a picture of a play (its still drawn at a
brightness of 0, the same picture as before under a new key). Kept in a
commit of its own, so that it can go alone.

**Not swapped.** Pictures whose subject is the background (Background
brightness and Behind the arrows, `StillPicture::field`: the field
preview over the background at each value; Generated background's
looks and palettes; Field position, Background frame and the rest of
the whole screen's scenes, which stand on the mock or the backdrop
their row chooses: Dancing hand, Lyrics, Video, Random movies, Over
song backgrounds, Debug overlay, the touch controls); drawings of the
2D pass (the On/Off rows' drawings, the Explained rows' diagrams, the
home's other tiles, the judgment words); the Battle stages (Opponents'
fields, Attacks, Shocks per attack, Attacks at once, When life runs
out, Twitch chat in rooms, Show my Twitch chat, Play or watch: whole
screens with their own backdrop).

**Records.** `options_entries_before.tsv`: 24 lines changed, all
`entries` (the stills' settings in them), none of `drawings`; 20 with
the scenes, the 4 of the start prompt's rows with the phrases. The rows
whose lines changed: the scenes' (`reverse`, `turn`, `scroll_action`,
`ddi.practice`, `ddi.boos`, `host.boos`, `room.boos`, `danoni.gauge`,
`danoni.excessive`, `ghost`, `show_deltas`, `receptor_snap`,
`skin.Explosions`, `skin.HitVariation`, `skin.NoteTimedCharge`,
`skin.Onigiri`, `skin.ReceptorFill`, `skin.ShockArrows`, `assist_clap`,
`mine_sound`, `calibrate`) and the phrases' (`appearance`, `lane_cover`,
`speed` with `cover_hidden` and `cover_sudden`, `at_once`, `cut`,
`no_holds`, `no_stretch`, `noteskin`, `pump_noteskin`, `skin.Colors`,
`simplify_onigiri`, `simplify_center`, `convert_five_keys`,
`convert_pump_single`, the start prompt's `appearance`, `lane_cover`,
`cut`, `noteskin`, `pump_noteskin`), and the lane binding cards'
(`keys.lane.*`, `pad.0.lane.*`: a new key, the same picture). No other
row's lines moved.

**Costs.** The stills' keys change, so each is drawn once a session
again, as before the swap. Desktop offscreen (Apple GPU, load average
7 to 8), each section's first pictures at Advanced, after the swap and
before it in the same hour: at 1280×720 Gameplay 1.71 s (longest frame
283 ms; 1.98 s and 311 before), Look 1.41 s (78; 1.69 and 90), Songs
1.67 s (35; 1.66 and 34), Battle 0.92 s (56; 0.89 and 53), Controls
0.29 s both; at 1688×780 and 780×1688 every section within 0.05 s of
before, its longest frame 27–34 ms. The whole run (three sizes, both
levels) drew 183 stills, each key once, as before the swap.

## 37. Settings: the room's own screens, Targeting played, Reduced motion's frames, one arrow (round PX-K)

The maintainer's pass of 2026-12-03 over the room rules and two more:
If the host leaves ("wrong idea"), Who can add songs ("hard to read"),
When the list is full ("use a real render", "hard to read, wrong idea",
"the arrow tip looks bad"), Twitch bans ("hard to read", "doesn't look
great"), Reduced motion ("use a real render"); Targeting, whose
diagram of dots and lines said nothing a person meets in a stage; and
every arrow kept in a picture. Each room row is the same under When you
host (`host.*`) and This room (`room.*`); Targeting is This room's alone
(`room.policy`, in You; there is no `host.policy`).

**The room's own screens** (`options_room_art.rs`, new). The four room
rows are drawn from the room's own screen parts, laid out at the
screens' own sizes in a canvas of their own and scaled into the
picture, as Joining during a match's is (round PX-J): the players panel
(`select::panel_rows`, its state icons, its houses, its pop-over), the
room's song list as its song select draws it (its tabs and the terms'
button, its status line, its notice, its rows placed by the wheel,
`options_explained_art::song_row`, now shared with Room songs ahead's
picture, and the footer's key hints), and the notice the room gives
someone it no longer has (`room::EndedDialog`'s parts through
`dialog::shell`, `dialog_body`, `button_rows`). Every word is the room's
own message; names are the CPU roster's invented ones, titles and
artists invented too. Nothing of these is hit or measured: the footer's
hints are given back to the debug state as the screen's own.

| Row | Tiles |
|---|---|
| If the host leaves | Pass it on: the players panel once the host has gone, their row marked Left and faded, the golden house on the next person's row (outlined, the panel's pop-over saying Host), the head counting the three left; Close the room: the room's panel dimmed under the notice every member gets, "This room has closed." with "You'll go back to the Battle home." and OK |
| Who can add songs | the room's My songs tab as someone who isn't a host sees it. Hosts: the status line saying who is choosing, the room's songs' notice, no Enter among the hints; Everyone: "Add songs to the room here. You've added 0 of the 50 songs you can add." (the count the sentence beside it says, half the room's list, else When you host's: `options_room::list_rules`), the upload notice, Enter's "Add to the room" |
| When the list is full | Remove the oldest: Room songs, the oldest song on its way out (faded, moved right), the new one in its place by title, "Added by you · Uploading" with its loading icon; Refuse new songs: My songs saying "The room's song list is full. A song must be removed first." No arrow: the list says it |
| Twitch bans | the host's players panel (Off: everyone in it); Bans: one fewer, and beside it the notice the room gives the one it keeps out, "You can't join this room." with "Other rooms can still be joined by their invite links.", that person's name on a plate over it; Bans and blocks: two fewer, both names over the one notice |

**Why each failed, and the two ideas.** If the host leaves showed
houses and an arrow between figures: a picture of an idea, nothing a
person meets. Idea A, built: what everyone in the room sees afterwards,
the players panel or the notice; the two values look nothing alike at a
card's size (a list against a dialog). Idea B, weighed: the same panel
before and after, side by side; it said the change twice and was too
small to read in one tile. Who can add songs drew people with plus
signs: hard to read and not the room. A, built: the My songs tab as a
plain member sees it, the status line and Enter's hint saying who may
add. B, weighed: the Players pop-up's rows with a mark on those who may
add; there is no such mark in the game. When the list is full drew a
list with an arrow out: A, built, the real list, the oldest leaving and
the new one in, or the refusal in the room's words; B, weighed, the
upload's own refusal dialog; the game says it on the status line, not
in a dialog. Twitch bans drew a crossed figure: A, built, the host's
panel and the notice the kept-out person gets, one notice with the
names of those it is shown to (a first version cascaded one notice per
person, which overlapped and was harder to read, so it went); B,
weighed, the Twitch-side words (a ban list); not a screen of ours.

**Targeting played** (`options_battle::policy`, `Draws::Scene`, the
focused tile live, its three tiles 352×198 on one line as Show my
Twitch chat's). A stage the game plays (`attack_scene`, four
opponents), the player's attack launched a moment before the still,
drawn by the play's own attack links (`attack_links::shown`) from the
real field to the real miniature, each tile's policy word under the
gauge: Spread, three opponents already outlined by the player's attacks
still to come (their lines over) and the new one to the fourth, at the
left; Retaliate, the attack coming at the player from the right (its
warning and its line) and the answer going back to its sender; Top
score, to the opponent whose score is far above the rest (the
miniatures' scores show it). Each policy sends to someone else, so no
two tiles look alike. For this the scene says what the player sent
(`ddi_engine::demo::scene::SceneBattle::sending`, a new field:
`SceneSending { policy, sent, scores }`, `SceneSent { to, at, clear }`,
`SceneTo::{Seat, SenderOf}`; `SceneBattle`'s `Debug` written out so
that its text is unchanged where nothing is sent), and
`ddi_shell::battle_scene::stage` draws those as outgoing links (the
line 1.5 s, then the outline while the attack lasts) and the policy's
word. The play's lines are its own, thin at a tile's size; the
outlines and the warning carry the rest. The start prompt's
`Opt.room.targeting` row has no picture (it steps in place), so it is
unchanged.

**Reduced motion** (`options_explained_art::motion`, three cells a
tile). The start menu's own art, its title (Vivid's paint at a time of
its own) over its rain, as a strip of three moments: Off, the title
sliding in, faded and higher, then at rest with the paint and the rain
moved on; On, the same moment three times; As the system, the moving
strip inside a screen's outline on its stand, since desktop has no
system setting (Auto moves) and the web's follows the browser. Each
tile is a still even in a chooser that moves, so the strip is what says
"this moves".

**One arrow** (`options_cards_art::arrow`, `arrow_profile`). An arrow is
one shape: quads whose curves are its half-width
(`GraphFill::Mirrored`), a round tail, a shaft, a bevel out to a head
1.7 shafts wide each side, its point; each piece's right edge the next
one's left at the same width, so no seam and no overlap at any size or
opacity (the old one, a bar and two bars for a head, overlapped at the
tip and doubled its alpha there). A short arrow shortens its head and
bevel, never drops them. Every picture keeping an arrow draws it: Song
choice (`host.choice`, `room.choice`) and Send usage statistics' card
(in a commit of its own, as round PX-L redraws that picture); the
pictures this round redrew have none. In a gallery drawn before and
after with motion reduced (`DDI_GALLERY_STILLS=1`, 154 entries), the
fine rows whose crops changed are those two, each looked at: the same
picture, the arrow's head now one filled shape where two bars crossed.
Other crops that differed (Show advanced settings' tiles, the dancing
hand's, the volumes' dials) differ run to run or by the text atlas's
packing (see "Noticed" below), not by this round's code. Tests:
`an_arrow_is_one_shape_whose_sides_meet_at_its_point` (the geometry at
six sizes, from 4 px to 500), `a_drawn_arrow_is_its_pieces_alone`.

**Records.** `options_entries_before.tsv`: its 40 lines are the
blocks' hashes, and every block holds a row that changed, so all 40
moved. Row by row (the record's `entries` and `drawings` written before
and after): the lines of If the host leaves, Who can add songs, When the
list is full, Twitch bans (`host.*` in all ten worlds, `room.*` in the
three with a room), Targeting (`room.policy`, the one world that shows
it) and Reduced motion (ten) changed in both; Song choice (`host.choice`,
`room.choice`) and Send usage statistics (`usage_stats`) in `drawings`
alone, their arrows. No other row's lines moved. The rows' record
(`options_rows_tests`) is unchanged: no row came or went.
`room_tests::PINNED`: "settings" and the three drawn over it moved twice
(the arrows; Targeting's card).

**Costs.** Desktop offscreen (Apple GPU, a debug build, the machine shared:
load average 85 to 91). The room rows' and Reduced motion's choosers,
drawings of the 2D pass, are drawn in 1 to 6 ms, no frame over 0 ms
waiting, a frame while open 5 to 13 ms (p95 up to 56). Targeting's,
three stills of a stage the game plays: the first stage chooser opened
in a session pays for the stills' renderer and the skin, whichever it
is (When life runs out first: 2.9 to 3.1 s, longest frame 250 to
369 ms; Targeting first: 3.0 to 8.1 s, 101 to 349 ms); Targeting after
it 1.9 to 7.8 s, longest 107 to 199 ms, where When life runs out after
Targeting is 0.03 to 0.19 s, 17 to 133 ms; opened again, 0.01 to
0.03 s, 3 to 15 ms. So the rule of no frame over 50 ms while pictures
come is not met by Targeting's first opening, as it was not by round
PX-H's stages (49 to 75 ms then, on a quieter machine): its three
stills are three stages of their own, each with the links drawn. An
earlier run of the same build on a quieter machine: 1.0 to 1.9 s,
longest 55 to 191 ms. The web's release build (both shapes, both
languages): in Chrome the room rows' and Reduced motion's choosers drawn
in 16 to 103 ms, frames 16.7 to 33.4 ms; Targeting's first opening 1.4
to 1.6 s with 3 or 4 frames of 150 to 183 ms, then 16.7 ms while its
tile plays. In Firefox the room rows 34 to 805 ms, the first opening of
a session a few frames of 50 to 313 ms; Targeting 3.1 to 4.3 s with 12
to 18 frames over 50 ms (up to 730 ms), then 9 to 21 ms on average
while it plays.

**The dusk sky elsewhere (a study, nothing built).** Where a background
that is not the song's own shows today:

| Where | What shows today |
|---|---|
| A play or its start prompt, song with no background picture (none named, one that never loaded, the time before a first change) | the generated background drawn from the music (Settings → Look → Generated background, the Field look by default), darkened as a picture, behind the band |
| A play under calibration, a Dancing☆Onigiri work, Generated background Off, brightness Off | the plain ground (#05020d), no band |
| Song select's base | the ground with the song's picture blurred at 0.2 over it; nothing more where the song has none |
| Settings' Preview (P) and the Background brightness and Behind the arrows tiles | the field preview's plate (indigo to teal, light bands) |
| Settings' scenes and phrases (rounds PX-A, PX-I) | the dusk sky, Field position's mock background (`ddi_render::field_preview::mock`, 320×180) |
| Settings' movie tiles | the movie made in code (`mock_movie`) |
| The menus | the theme's ground and the start menu's rain (the brand) |
| The web's loader | the brand's art: title, rain, bar |
| The audience's page | the menu's rain, then the last watched stage's picture |

Real renders (desktop offscreen, Beatucada's Challenge chart at 12 s,
its picture taken away for the first two): `px/k/study-sky-play-no-picture.png`
(today's generated stand-in, the dusk sky in its place, the song's own
picture for reference), `px/k/study-sky-plain-ground.png` (the plain
ground, the dusk sky behind the band) and
`px/k/study-sky-settings-preview.png` (Settings' Preview over its plate,
the dusk sky in its place).

Recommendation: keep the plain ground where it is (calibration wants
nothing behind the arrows; a work's own layers and Generated Off are
the player's choice) and keep the generated stand-in in a play (it
follows the music; the dusk sky is a still). The one place the dusk sky
fits is Settings' Preview, whose plate is now the odd one out beside
Settings' own scenes on the dusk sky; there it would say "a background
goes here" as every picture around it does. Before it shows full
screen anywhere the mock wants drawing at the screen's size: at 320×180
its hills step visibly at 1280×720 (the study's renders show it).

**Noticed, not changed.** Text drawn smaller than it was rasterized
shows thin slivers of its atlas neighbors under some words (a line
under "Turn", a dash over "Scroll action" on Show advanced settings'
tiles; under the status line in the room's pictures once): the text
pages have no mipmaps and a cell's padding (`text_atlas::PAD`, 2 px)
is less than what linear filtering reads at that scale, so which words
show it depends on how the atlas was packed. And at 1280×720, Battle's
"From other sections" heading sits under the card row above it (as in
round PX-J's pictures).

**Later.** Settings' movie tiles (Background videos, Random movies) show
a movie made in code until a bundled song has a background video; then
they show that song's movie and the stand-in goes. The note is kept in
`docs/plans/video-backgrounds.md`, "Settings' movie tiles: a stand-in
until a bundled song has a movie" (and section 28 here); no plan for
bundling songs exists yet, so it lives there.

## 38. Settings: languages named, the cursor's button, Twitch's logo weighed, usage statistics in plain words (round PX-L)

The maintainer's pass over four General rows: Language (each language
named in the UI's language too), Cursor (a button in each tile, the
pointer's pressable form over it), Twitch access ("Maybe we should
include a Twitch logo") and Send usage statistics (clearer, shorter
terms, as "Your OS name (Windows, Linux, ...)", "App type (desktop,
web)"; a cloud with the upload's arrow as one clean shape; Off, nothing
leaving).

**Language.** Under each language's own name, quieter, its name in the
UI's language where the two differ: "Japanese" under 日本語 in English,
英語 under English in Japanese; nothing under the UI's own language, the
system's choice or the pseudo-languages. The names are messages, one a
shipped language in every language (`options-language-name-<tag>`,
`options_model::language_name_id`), read by id
(`OptionsModel::language_subtitles`): the Explained chooser's notes
(`options_explained::languages`) and the card's foot line (the row's
`note`). `ddi_l10n`'s test `every_offered_language_is_named_in_every_
offered_language` fails where a language listed in `languages.toml`
lacks a name in any other, so a language added there brings its names.

**Cursor.** Each tile is a small piece of a screen at twice its size: a
button of the theme (`chooser::POINTER_BUTTON`, the look's
`Button`, lit as one under the mouse) and the pointer drawn twice
(`DRAWN_POINTER0`, `…1`): its plain form on the ground, its pressable
one, charging as anywhere, on the button; the card shows the chosen
tile's. The system's tile says "Your system's pointer" in the plain
one's place over the same button: the game cannot draw the system's
arrow or hand, and with the mouse in the tile the real ones show over
the words, which stay (`SYSTEM_WORDS`). While
the mouse is in a tile the chooser hides its drawn pointers and the
pointer itself is the tile's style (round PX-J's preview): over the
button its pressable form (`ChooserDialog::cursor`, `Cursor::Pointer`;
the system's hand, the theme's charge), beside it its plain one, the
button lit only under it (`pointed_at`, the tiles redrawn as the mouse
comes and goes, `Input::Hover`). A press anywhere in the tile picks it,
on the button as beside it: the button is a picture of one, the tile
the thing pressed. Nothing is stored by looking; however the chooser
goes the next screen has the player's pointer
(`the_cursor_choosers_button_shows_the_pressable_form_under_the_pointer`).
`Ui::pointer_pressable` says which form shows, and the web's
`__DDI_DEBUG.ui.pointer.pressable`. Cursor size's dial is unchanged: it
shows the pointer alone at the size it will be, and a button there would
need the dial's own hover and pointer handling. The home's General tile keeps
its own drawing of the cursor chosen, at its size (`options_home_art`,
`draw_cursor_at` with its magnifier), never the Cursor card's scene: a
button there would say nothing of the section.

**Twitch's logo, weighed and not built.** The repository bundles art
only under a licence declared in its upstream files ("Licensing and
attribution"). Simple Icons' Twitch entry names its source and
guidelines (`https://brand.twitch.tv`) and no licence; its disclaimer
says its CC0 does not cover the icons' marks and asks users to seek
permission; and CC0 itself waives no trademark. Twitch's own brand
guidelines are a page drawn by script that could not be read here, and
its developer agreement allows its marks only as the guidelines say.
So no logo is bundled: a sketch of the card with the logo's place
marked, and nothing of Twitch's drawn, is in the round's notes for the
maintainer to decide (to read the guidelines, or to ask Twitch, before
any mark is drawn).

**Send usage statistics.** The slip lists each thing sent with the
values it can take, the shell's own (`ddi_room::client_stats`; the
web's and the app's differ as the privacy note's lists do): "App type
(desktop, web)", "Your OS name (Windows, macOS, Linux)" (the web's
"(Windows, Android, iOS, …)"), "Device type", "Graphics", the web's
"Touch screen (yes, no)", "Game version (0.1.0)" (the build's own),
"Connections and tries (1, 2, 3–4, …)", then under "On a reconnect,
about the last one:" how it ended, how long it lasted, the time hidden
or in the background, keep-alive and the round trip: those are sent
only from a second connection on, about the one before. The note's
"never a name…" stays under it. On, the slip goes up into a cloud,
`assets/ui/cloud-upload.svg`: one path, three circles on a flat base
with the arrow cut out of it, its tip one point, nothing over anything
(`volume_art.rs`, `the_upload_cloud_is_one_shape_with_its_arrow_cut_out`);
Off, the slip alone and faded where it stood, no cloud and no arrow:
nothing leaves. The row's tiles are its two sides (`sides`), Off no
longer struck. The privacy note and the terms are unchanged.

**Records and costs.** The rows' record (`options_entries_before.tsv`)
moved in 40 lines, for these rows alone and no row's own digest:
Language's tiles (its notes), Send usage statistics' `sides`, and the
drawings of Cursor (its card and tiles, in Settings and the prompt's
list) and of Send usage statistics. Desktop General at rest 3–8 ms (p95
≤ 20 ms), its one still in 0.03 s; the choosers in headless Chrome 10–121
ms to drawn (Language's first, its faces), Firefox 45–200 ms on a machine
at a load of 40–90; hovering the Cursor tiles, Chrome's frames ≤ 33 ms,
Firefox's up to 117 ms at that load (10 of 463 frames over 50 ms on a
second run).

## 39. Settings: Twitch's logo on Twitch access (round TL)

Section 38 left Twitch's mark unbuilt until Twitch's own guidelines were
read. The maintainer read them and decided (2026-12-05): "For the Twitch
logo I've read the guidelines and it seems good and we should be fully
compliant already." This round read them again before building.

**What Twitch's documents say that bears on us**, read 2026-12-05:

- The Trademark Guidelines (`legal.twitch.com/legal/trademark/`, last
  modified 2018-07-11): "Do use Twitch Brand Assets to refer to Twitch,
  our services and websites, our apps and anything else we offer"; "Do
  provide a reference to Twitch as the source whenever and wherever
  possible"; "Don't modify or alter Twitch Brand Assets in any way, such
  as changing the color or design of our logos"; "Don't use Twitch Brand
  Assets in a way that suggests an affiliation, partnership, sponsorship
  or endorsement"; logos are "generally" not approved in third-party
  marketing materials (ads, product demos, websites as advertising); "In-
  Game Items" need a separate agreement; their legal line "TWITCH, the
  TWITCH Logo, the Glitch Logo, and/or TWITCHTV are trademarks of Twitch
  Interactive, Inc. or its affiliates." They ask for no trademark line
  where the mark shows.
- The Developer Services Agreement (last modified 2024-12-04), which the
  game's Twitch sign-in and chat come under: II.B.2.ii licenses a
  developer to "Use and display Twitch Marks in accordance with the
  Twitch Trademark Guidelines solely to attribute Twitch's offerings as
  the source of the Program Materials"; Schedule 1: "be honest about
  your relationship with Twitch".
- The Logo Usage Guidelines (Speedrun Edition) v3.0 (12.14.23), the PDF
  in the brand package at `brand.twitch.com` (the site is now only the
  package's download): the Glitch "The quickest way of saying 'Twitch'";
  its clear space `x`, a third of its width, above and beside it, `1.5x`
  below the bubble's body; its colors Twitch Purple (#9146FF), Black Ops
  (#000000), Ice (#F0F0FF) and white, its purple Glitch (white inside)
  shown on Black Ops; never stretched, masked with imagery, given colors
  of insufficient contrast, given effects, turned to another angle or
  shown low-resolution. No least size is named.

**Built.** The Glitch beside General's Twitch access (the row that
connects the player's Twitch account, a Twitch service it refers to) and
on its second place in Battle, in every state: signed out, signed in with
nothing connected, connected. Twitch's own file
(`assets/ui/twitch-glitch.svg`, the package's purple Glitch, Twitch
Purple with its white inside), only its style classes written as fill
attributes and a size given for our SVG reader, drawn pixel for pixel the
same (`REUSE.toml` has the command). On the picture's near-black ground
(the look's `Preview`, #0f0d14), as the guidelines show it on Black Ops;
as large as fits with its clear space inside the picture, its proportions
kept, at least 24 px wide (`options_cards_art::GLITCH_LEAST`, ours: the
guidelines name none), drawn from the vector at the screen's resolution.
The card's states are said by its words and its button: a card with
nothing to press fades (nothing connected), and the mark is drawn outside what
fades (`CardPicture::Mark`, `Art::Mark`), never faded, struck, tinted or
outlined (`twitch_access_shows_the_glitch_whole_in_every_state`). The row
has no chooser and no panel; its Disconnect's confirmation is unchanged.
No message changed. The mark is credited as a trademark under a licence
reference of its own (`LicenseRef-Twitch-Brand`), never as free art.

**Left for the maintainer.** The "Sign in with Twitch" buttons (the
multiplayer home's account, the sign-in dialog, an invite's page) carry
no Glitch; the guidelines say nothing of buttons, so a Glitch there would
stand on the same lines as the card's (referring to Twitch's service,
unaltered, its clear space kept, no endorsement implied). Screenshots or
store pages showing the card are marketing material, which the Trademark
Guidelines generally do not approve for logos.

## 40. The dusk sky, the game's own background (round SK)

The maintainer, of the Settings pictures' mock background (fifth pass of
the picture review): "I actually like this background more than the
other generic backgrounds we use. Maybe we should use it in other
places as well." Offered the three places of section 37's study, all
three ("for the dusk sky I meant nowhere else besides the places where
it was offered"): Settings' Preview (P), plays on the plain ground, and
songs with no picture. A mock is inspiration: the sky is drawn by the
game for real.

**The sky drawn for real** (`ddi_library::generative::Look::Sky`,
`generative.wgsl`'s `sky`): one more look of the generated backgrounds'
pass, drawn into its texture at the frame's size, so it is sharp at any
size and costs no picture; WebGL2 too (the shader checked with naga and
written as GLSL ES 3.00, as the other looks).
- **What it is.** A dusk gradient (deep indigo above, violet, mauve,
  rose, an amber horizon) with the warmth of a sun just set a little
  right of the middle; faint stars above, fewer toward the horizon; the
  mock's seven soft lights where it had them; three ridges of hills as
  smooth curves (each the sum of three waves, the farther lighter and
  hazed at its crest, each darker further down), the amber showing
  between them. Lengths are of the largest 16:9 box the frame holds, so
  a phone held upright shows a slice of the same sky, not a squashed
  one. A dither under a code value keeps the long gradients from
  banding once darkened.
- **How it differs from the mock.** The mock was 320×180, its hills
  one step a pixel (visible at 1280×720 in section 37's renders), two
  ridges of one shape, no stars, no horizon glow, a flatter gradient.
  The sky keeps its colors' range and lights, adds a third ridge, the
  haze, the stars and the glow, and is sharp at 4K.
- **Living or still** (`SKY`: `SKY_LIVING`, `SKY_STILL`, a parameter
  away): while it lives, the lights breathe (a tenth of their size and
  light, each on a period of 11 to 33 s) and drift a little, the stars
  twinkle; every motion is 0 at second 0, so the living sky starts as
  the still one, and a frame is a function of the song second alone.
  The music may lift the lights (`Sky::music`, 0 as built: the sky then
  needs no analysis of the music). Still under reduced motion.
- **Darkened as a picture.** Its texture is registered with the
  backdrop as a picture is darkened (`Renderer::add_generated_picture`):
  drawn at full light, then dimmed by the player's brightness, the
  field filter's band and the entrance exactly as a song's picture,
  where the four music looks dim themselves.
- **Settings' pictures** draw it too (`FieldPreview::sky`: the still
  sky at the frame's size, drawn when first asked at that size), in
  place of the mock: the scenes framed as a screen and round the field,
  and the phrases over a background. The mock's picture is gone; the
  movie made in code (`mock_movie`) keeps its own small dusk.

**The default, and Off gone** (`Settings::generated_background`,
`GeneratedBackground::Sky`): the sky is Generated background's first
choice and its default; the four looks drawn from the music stay after
it; Off, the plain ground, went (a song with no picture of its own
always has something behind it now, but in calibration, with the
backgrounds' brightness at 0 and for a Dancing☆Onigiri work). Settings
stored before it move once, marked (`Settings::sky_moved`, as
`rules_moved` and `ratings_moved`): a stored Off reads as the sky (the
name kept as an alias of it, so a stored Off after the mark is the sky
too: nothing can store it any more), and so does the old default, the
field and lines (a default and a choice cannot be told apart in what is
stored, so a field and lines chosen moved too: the one choice that
changes without the player's asking); Spectrum bars, Kaleidoscope and
Outline rain stay; the field and lines chosen after the mark stays.
- **Over song backgrounds** is for the four looks: the sky never covers
  a song's own picture (it is a picture itself), so with the sky the
  row changes nothing; Generated colors likewise colors the four looks,
  the sky keeping its own (its chooser shows the palettes on the field
  and lines while the sky is chosen). Both rows stay shown: Settings
  hides no row by another's value, both are Advanced, and their
  sentences say so ("The dusk sky never covers a song's picture", "the
  dusk sky keeps its own").
- **The start prompt** shows the sky's first frame held still in the
  picture's place, darkened by the brightness as it darkens a song's
  picture (`ddi_shell::generative::still_light`), so the play's entrance
  carries on from it.
- **Words.** "Dusk sky" (ja 夕暮れの空); the row's sentence says what
  stands in ("a calm dusk sky, or a picture drawn from the music"),
  Off's "Off shows the plain ground." gone.
- **Records.** Settings' rows record (`options_rows_before.tsv`):
  Generated background's six lines (its choices, value and default),
  and every row's effect digest, the stored settings having a new field;
  each line's section kept. The entries' record
  (`options_entries_before.tsv`): 34 of its block digests, every still's
  settings now naming the sky; with the old default held and the mark
  left out of the digest, only Generated background, Over song
  backgrounds and Generated colors changed, in every world.

**Settings' Preview** (P, both shells; `FieldPreviewOptions::backdrop`,
`PreviewLook`, made by `ddi_shell::preview_look`): behind the field the
generated background the player's song without a picture would get,
the sky by default or the look chosen, drawn as a play draws it (the
sky at full light and darkened by the brightness as a picture, a look
by the brightness), fitted to the background frame chosen and under the
field filter's band. The demo has no music: a look's own clocks run on
the music's analysis, so behind the preview the four looks stand nearly
still (the kaleidoscope turns on the demo's beat); the sky breathes
while it lives; still under reduced motion (the web's system preference
too). The plate the preview had (indigo to teal, light bands) is gone,
and with it the odd one out of section 37's study: the Background
brightness and Behind the arrows tiles, which are the preview's stills,
show the same background.

## 41. Settings: the rows the review never saw, the chat drawn by the game, Reduced motion again (round PX-M)

The seventh pass of the picture review (2026-12-05) found Battle's chat
rows drawn as sketches and asked what else the review page had never
shown: it is made from the gallery export, which walked Settings in one
state, so a row that shows only in another state never reached it.

**The gallery in every state** (`crates/desktop/tests/settings_gallery.rs`,
`Profile`). After the default state (the home, each section, This room
as practice's and an online room's host), Settings is walked again in
each state that shows rows the default does not, exporting only those
rows (and, for the states that change them, a skin's parameters, a
layout's lanes, Twitch's rows, Reduced motion); each entry's `profile`
names its state, the default's files keep their names and another
state's are `…--<state>` in atlases of their own. The states: Twitch
chat in rooms on (the four chat rows); a lane cover on (its two
dials); StepMania's rules (`holds`, `fail`, `life`, `judge`,
`life_type`, `lives`, `ddr_gauge`); one controller and two (`pad.N`,
`pad_style.N`, its lanes, Start and Back); every other built-in layout
chosen with a controller (Bindings for: each lane's keyboard and
controller card); two known sound outputs and displays; an announcer of
the player's own with a tag and a parameter (`announcer.tag.*`,
`announcer.param.*`, `announcer.remove`); the web's rows (an imported
skin's Remove, Pump arrows, the sample, error reports: the model asked
as the web asks it, the skins pretend keys the stand-in skin draws);
Peters-DDR chosen (its two parameters); sharing on and the experimental
settings opened once (`share.*`, `experimental`); signed in with
Twitch; reduced motion On; This room as a co-host and as a plain player
of the online room (the rows they may not change read, never opened).
`DDI_GALLERY_STATES=chat,web` walks those alone.

**Battle's chat rows drawn by the game.** Chat style, Chatter names,
Emotes from and Chat opacity show Twitch chat in rooms' own stage
(`options_battle::chat_row`: three opponents beside the player's field)
with the room's chat behind it, the game's own chat layer
(`ddi_shell::chat_scene`), never a drawing; the sketches are gone.
Chat style's two tiles are the chat across and falling; Chatter names'
the chat without and with its names (at "Emotes" alone the messages
shown, a name being a message's); Emotes from's two the same chat as a
device that shows Twitch's emotes alone has it (`Script::twitch_only`:
the other providers' words stay words, their floods text) and with the
others' too; Chat opacity a dial over one large picture of it at the
opacity shown, live, the chat played on as the dial moves
(`SceneChat::set_opacity`: no replay for a step). A chooser's chats
begun within a second of its first play on one clock
(`ddi_shell::stills`), so that the two sides of a row move together;
the overlay places each item by those already shown, so where names
make messages wider later items take other places, and the two sides
differ there too. Offline (every test and the gallery) the pictures'
emotes are the bundled emoji, which belong to no provider: under
Twitch the script's two Twitch places take the first two of them and
its five others' places stay words, under Twitch and others all seven
places take emoji. Where the real global sets are in (the player's own
run, chat on): a signed-in device's Twitch tile shows Twitch's global
emotes; a signed-out device reads no Twitch set, so its Twitch tile
shows two emoji while its other tile shows the third-party globals;
and a device whose own choice is "Twitch" reads Twitch's set alone, so
its "Twitch and others" tile puts Twitch's emotes in the others'
places too. Each card shows its choice's still; on opening, no frame
of the five chat choosers took over 50 ms offscreen (the longest 23 ms,
Twitch chat in rooms' own 8 ms).

**Reduced motion again.** "As the system" says what the system says now
where the shell knows it (`World::system_motion`, `SystemMotion`): the
web reads `prefers-reduced-motion` and follows its change while Settings
is open ("As the system (now On)", "… (now Off)"); desktop asks the
system too since round PX-M's follow-up (`crate::shell::
read_system_motion`, `crate::os::system_reduces_motion`: macOS's Reduce
motion, `NSWorkspace`'s `accessibilityDisplayShouldReduceMotion`;
Windows' Animation effects, `SPI_GETCLIENTAREAANIMATION`, off meaning
reduced; Linux none, its desktops' settings being behind D-Bus, which
the game does not speak), at the start, as Settings opens and each time
the window gets the focus back (the setting is changed in the system's
settings, away from the window), so it says "(now On)" or "(now Off)"
there too, and "As the system (unknown here, so Off)" with its sentence
that the app cannot ask the system where it cannot (Linux). What it
read is told to the screens' and plays' shared code
(`ddi_ui::state::settings::set_system_motion`,
`ReducedMotion::in_effect`): a player whose system reduces motion and
whose setting is As the system (the default) now has every screen,
every play's effects and Settings' pictures held still on desktop, as
the web always had; before, desktop took the system as asking for
nothing. A run that is not the player's own (a test, an example, a
tool) asks no system, so that none depends on the machine's setting;
TESTING: `DDI_SYSTEM_REDUCED_MOTION=on|off|unknown` stands for it in
any run. An open chooser follows the rows sent again
(`OPTIONS_CHANGED`): its words made again where a tile's name, note or
the lead says something else, so that As the system's "(now …)" changes
with the chooser open, on both shells. The
pictures are the start menu's title, its first choice focused and the
rain round them, three frames one above the other (round PX-K's, the
choice and its outline added): Off moves, the title and the choice
coming in again every 4.5 s, the paint, the rain and the focus outline
moving on, each frame at its own moment; On holds the three frames
alike and still; As the system draws whichever the system gives now in
a screen's outline. While the player's own reduced motion is in effect
no tile moves (the coordinator's call, the maintainer's to overrule):
Off then stands as its frames, which differ, and a line under them
says "Shown still for you; this moves." A card is its choice's picture
at its second 0: the frames, differing where the choice moves the
menus.

## 42. Settings: Start and Back, the gauges over a run, an announcer's own choices heard (round LR)

The rows the earlier rounds left as words alone that a picture could
say more of (2026-12-07). Nothing a row does, its id, its values or its
words changed; no message was added.

**A controller's Start and Back** (`pad.<n>.start`, `pad.<n>.back`,
Controls). Each card shows the control bound as a lane's card shows its
own (`OptionsModel::menu_binding`, `CardPicture::Control`: the
controller atlas's family art, "Nothing set" where none is) beside a
drawing of what the control does (`options_cards_art::menu_control`).
Start's is the start prompt's corner built by the prompt's own code, as
Start countdown's picture is, with its Start full as at the moment it
starts (`options_countdown::started`): what Start presses before a
play, and the confirm it is in the menus. Back's is the screens' Back
button (the header's) over the play's quit button as the renderer draws
it (a light rim, a dark disc, a cross), which holding Back presses. The
card has nothing to press, so its words stay faded as before; the
drawing and the control are drawn whole, as Twitch access's mark is.
There are no keyboard Start and Back cards in Settings (the menus' keys
are fixed), so there was nothing to match on the keyboard's side.

**Life difficulty and DDR gauge** (Gameplay, Advanced, under
StepMania's rules) are Explained choosers with diagrams now
(`options_gauges.rs`). A tile is the life the engine's own gauge gives
over one made-up run of 56 judgments (`RUN`: steady, a run of misses
early, a stumble later, recovering after each), worked out by the
engine's `GaugeRules` under the ruleset the value makes
(`Course::of`): Life difficulty's under the player's ruleset with that
level (`life_rules`, `with_stepmania`; where the ruleset's gauge takes
no difficulty, a battery, the tiles are alike, which is true), DDR
gauge's under DDR A with a bar, the one place it plays (`ddr_rules`). On
one scale for every tile: full and empty lines, the danger line where
the gauge has one, the life as one smooth curve with a soft fill under
it, ended where the gauge empties (a red dot; the run's later judgments
faint, not played); a battery (LIFE4, RISKY) its lives as cells, the
lost outlined red; Floating Flare's drops a dot each; under the curve
the run's judgments as dots in the ruleset's colors, a lost life ringed.
Behind every tile but the reference, the reference's curve faint (the
ruleset's own level, 4; Normal), so a tile reads as harder or easier
than the usual. A card is its value's tile. The tiles follow the
engine: a test works each tile's course out again from the engine and
compares the drawing (`life_difficulty_and_ddr_gauge_draw_their_gauges`),
and the module's own tests hold the courses to the rules (the hardest
level empties on the run, LIFE4 ends with four less three, RISKY fails
at the first miss, Flare never refills, Floating Flare drops and
survives).

**An announcer's own parameter** (a pack's `[Parameter …]` of choices
or a switch; the record's pack's Mood). Its chooser keeps its words, each
tile now with a spectrum over them (`options_spectrum::voice`): the
music's and the voice's lines interleaved as the volumes' dials draw
them, live on the focused tile while its own sound is heard, else a
still of a voice over the music at the player's levels. The focused tile
plays the volumes' mix with a line of the announcer said over it,
picked as the pack's script resolves it with that tile's value set and
the player's other choices as stored (`options_sounds::param_scene`,
`OptionsModel::announcer_values_with`, `Scene::voice`; desktop's
`line_with`, the web's `announcers::open_with`); nothing is stored
until a tile is picked. A number's steps play nothing (their tiles stay
words). The card shows its value's spectrum, still. The built-in
announcer declares only Language, which has its own chooser; Mood is
the player's own pack's, so this shows only for packs that declare
parameters.

**Still words, and why** (round PX-M's gallery, `card[].art ==
"words"`): actions and lists whose card is what they do (Kept plays,
Your own announcer, Any device, Keyboard and each controller's card,
the song folders and Add, the plugins' folder, none and This computer,
CPU opponents and Keep as my defaults, Play history, the three resets,
Privacy and Terms, Autoplay demo, Sample, the Removes, the sharing rows,
Experimental settings, Controllers where none can be): a picture would
only repeat their buttons. The default offsets and the known devices'
offsets: dials, their card the number, which is the thing. Explained
rows whose tiles are words alone for their reason (section 25): Charts
with their own speed, Rules for each chart, the announcer, Language,
Graphics. Show advanced settings' home tile (the level's own). The
announcer's Language (words: each its own language's name) might play
its voice's line heard as Mood now does, a later round's; Peters-DDR's
Note colors is a skin's parameter, words until its skin asks for tiles
(`Preview=Tiles`).

## 43. Settings: six pictures redone (round PN, 2026-12-09)

The maintainer's review pass 10 asked for six pictures again.

**Holds** (`holds`, Advanced, under a StepMania ruleset):
`options_judged.rs`. Each tile is the game's play judged under ITG (the
player's ruleset where it is a StepMania one) with that choice: four
taps and two long notes side by side, the second starting while the
first is held, in Single beside Pump single (`chooser::pair_above`,
the layouts' names in a row of their own under the two fields, clear of
their notes, round PN's follow-up), still just after the first long note's
end. Dance gives the long note one result at its end (OK under
Single's; StepMania's pump game draws none, so Pump's combo counts it
once, 6 in both), Ticked counts the combo at each tick (13 or more in
both), By game Single's OK beside Pump's ticks. Stills only (a pair
never moves).

**Fail** (`fail`, the same): one play at two moments side by side,
"After the life runs out" and "At the song's end", the names in a row
under the fields as Holds' are: eighths, the first seven missed (the
life empty a beat into the loop), the next ninety-one hit, the last
twelve missed again; the first moment 42 beats after the life ran out.
No score in the HUD (it says nothing of the rule; `Scene::score`), the
life gauge the subject. Immediate: FAILED and the field cleared in both;
Delayed: the gauge empty and the notes still judged, then FAILED;
Fail at end: the gauge filled again, over a third of its width as drawn
(life 0.61), then FAILED as it ends empty; Off: the same, and no FAILED
at the end (round PN's follow-up: a sliver of refilling life did not
tell Fail at end from Delayed).

**Sharing's Server** (`share.server`, Advanced with sharing by link on):
its card's quiet word at its foot under the address, as a choice's card
has its note: Default where the address is the game's own, Custom where
it was given where the game starts (desktop's `DDI_API_URL`, the web
page's `__DDI_API_URL`; `World::share_url_custom`). The row's note
carries both, the word on a line of its own; a card of buttons draws a
note's second line at its foot.

**Twitch chat in rooms** (`twitch_chat`, and every row drawn with the
pictures' chat: Chat style, Chatter names, Emotes from, Chat opacity,
When you host's and This room's Show my Twitch chat):
`ddi_shell::chat_scene::PICTURE` says a message of several words every
0.6 s, each chatter once a loop, with fewer emote bursts (one burst of
three, a hype of four), so that "Emotes and messages" reads as
messages: eight or more of sixteen characters and more on screen at its
still, six or more at every second of its loop
(`the_pictures_chat_shows_messages_through_its_loop`), under
`chat-overlay-v2`'s budgets and the play's text size; "Emotes" shows
none of them. The scene the rows give is unchanged (the pinned record
holds).

**An announcer's tag** (`announcer.tag.<name>`, Profanity in the
record's own pack): its On/Off tiles are the chosen pack's own takes
(`options_takes.rs`). Of the lines a take carrying the tag is said for
in the language spoken (the languages the pack's pool speaks for the
choice, `Pool::languages_for`, as it resolves them: round DW), the one
with the most takes
(`ddi_library::announcer::pool::TagLine`, `Offered::tagged`), headed by
its name as the announcer studio names it, its takes listed with their
words (the files' names read as words, `pool::take_words`: a pack keeps
no text of its takes), at most six, every one carrying the tag among
them, those marked with the tag's own name. On, every take listed; Off,
those carrying the tag struck out and faded, their place kept. The
focused tile says one of its own takes, Off one the tag leaves, On one
carrying it (`options_sounds::take_scene`, `Scene::take`: desktop's
`LineAsk::Sound`, the web's `announcers::take_sound`). A tag no take of
the language spoken carries has no picture: its chooser and its card
are its words. The settings gallery's own pack has a failed play's line
of four plain takes and one marked Profanity, made-up words.

**Pump arrows** (`pump_noteskin`): "As above" says which skin draws
the pump charts, "Pump charts use <the Arrows skin>, turned for each
panel", and shows it with the game's renders: that skin's own
four-panel field playing the showcase's phrase beside the five-panel
field it draws turned for each panel playing the same one, their lanes
one width so the notes stand level row for row (the split 4/9 of what
the gap leaves, `BORROWED_SHARE`; until PN's follow-up its four
receptors alone, small), a chevron across the gap at the picture's
middle (`options_choosers::borrowed`, a pair of unequal parts,
`StillPicture::pair_sharing`: the beside part asked at its own width,
which the shell composes, `ddi_shell::stills::job_of`). A pump skin's
tile says it has its own art for each panel and where it came from
(imported on the web, in the song folders on desktop; none comes with
the game). The settings gallery's pump skin `pump/cmd` is a real one
made in the run's home: Delta's taps turned for each panel, pump's
default for the rest. Desktop's row is the same chooser.

## 44. Settings: three small items (round BP, 2026-12-09)

**Stages** (`host.stages`, Battle → When you host; `room.stages`, This
room): the dial's picture and its card say what the number means in the
room's own parts (`options_room_art::stages`): the stage's Standings
heading, "Stage 2 of N", large enough to read on the card, over the
Picks panel as the Players pop-up shows it (`room::panel`): "2 of N"
picked, Stage 1 played (its song, its chart, the player's place and
points), Stage 2 played now in the accent, the rest "No song yet", and
past four the panel's own "▼ N more". Open: "Stage 2", the count with
no total, and the stages to come fainter and fainter with no end. Both
rows share it; a still (nothing in it moves), so reduced motion changes
nothing. The pinned records moved for these two rows alone (the entries'
`host.stages` and `room.stages`; the room's screens' "settings" and
the three dialogs drawn over it).

**An announcer's Language** (`announcer.language`, Sound): its tiles are
round LR's parameters' (section 42): each the spectrum of a line of the
pack, the focused one heard and live, the line said with that tile's
choice in place of the stored one (`announcer_values_with`), Same as
game language and Mixed as the pool resolves them (the game's language;
either voice), nothing stored; the card its choice's still. The line is
song select's intro, the one Settings says a pack's choices with
(`Kept::sample`), so the tiles speak only where the pack says it in each
of its languages, each alone (`pool::Offered::said_in_each`,
`sample_in_each_language`); elsewhere they stay words. The built-in
announcer says it in both its voices. A pack of one language has no
Language row, as before. Neither shell's preview changed: desktop's
`preview::resolve_line` and the web's `announcers::sample_line` resolve
the scene's values for the game's language as for a parameter's.

**Chat style** (`chat_style`, Battle): two styles more, Across from the
left and Rising, Across's and Falling's exact mirrors in the chat layer
(`ddi_chat::Style::AcrossFromLeft`, `Rising`; `overlay.rs`: each item
placed as its motion places it, then reflected over the middle of the
screen, every budget, filter and clock shared; reduced motion as
before). The chooser's four tiles move on one clock, each motion beside
its mirror: Across and Across from the left, then Falling and Rising.
Stored by name; a build from before reads an unknown name as Across and
keeps the rest of the settings (`the_chat_style_reads_leniently`). The
pinned records moved for this row alone.

## 45. Settings' pictures ready before they are looked at (round PL, 2026-12-09)

Phase 1 measured what Settings asks the shells to draw (a full walk of
the default player's Settings at Advanced: 210 stills, 89 Mpx, 354 MB
at 4 bytes a pixel at a scale of 2; at Basic 109, 43 Mpx, 173 MB) and
what it costs: a still 3 to 20 ms to draw, but its skin readied first,
100 to 630 ms of frames for each variant of Infinito (a layout, Reverse,
a palette, a parameter flipped), which took about four fifths of the
frames of the walk.

**What a still is kept by.** A still's key named what it draws but three
things it draws by (`stills::job_of`, `words_key`, `skin_change`):

- the words the player chose for the judgments (the field's renderer
  shows them through `JudgeNames::shown` as the play's HUD does, from
  `ddi_l10n::judgments`): every field's still now names them;
- the language and level of the game's own words a picture draws (a
  Battle stage's Out, names, lines and attack policy, a lyric, a room's
  chat and the faces its text takes): named by every still that draws
  words;
- a skin replaced under the same key (the web's import of a skin of the
  same name, its removal: `stills::skin_changed`): its stills' keys name
  the skin's replacements, every preview reads the skin again and the
  stills asked for are asked again. Desktop reads skins in place from
  their folders and has no such signal: a skin's files changed under a
  running game show in a play as before, and in Settings' pictures only
  from the next run.

A dancing hand whose preparation fails (its motion's buffer starved by a
frame slower than its share, a loaded machine's) was given up for the
session and the picture without it kept under the key that says it has
one. Now that failure is the picture's alone (`Prepared::Lost`): the
picture drawn without the hand is not kept, and asked for again, the
hand is prepared again; after `hand_scene::RETRIES` failures it is given
up and the picture without it kept, as before.

**What the stills hold.** A still was kept for the session up to 64 of
them, but the painter held each source's last picture for the session
whatever the stills let go, so nothing bounded their memory: a walk of
every row held 211 sources, 354 MB at a scale of 2. Now the stills are
kept to a budget in bytes (`stills::kept_bytes`): 128 MB at a device
scale of 1 (the whole of Advanced's 89 MB there, with room for a
chooser's tiles at other sizes), `s²` times that at a scale `s` (each
picture has `s²` times the pixels), at most 256 MB (a scale of 2 keeps
all of Basic's 173 MB and about two thirds of Advanced's), 48 MB where
memory is tight (a phone's browser); 256 stills at most beside it.
Past it, the still shown longest ago goes, never one asked for on
screen (a card's, a chooser's tile, a dial's), and the painter lets go
of every source that showed it but one asked for now (its picture
shows until its new one comes): `Stills::frame` gives the shell `None`
for it, and the screen that asked for it is told it is not drawn any
more, so it waits for it again rather than show nothing. The numbers:
`Stills::held` (kept, bytes, sources the painter holds), the web's
`__DDI_DEBUG.ui.stills` and the painter's `externals`.

**Drawing ahead.** While the game waits on the player, the stills
Settings will ask for are drawn before they are asked for, so that its
home, a section and a chooser show their pictures as they open.

- *The list* (`ddi_ui::screens::options::ahead::plan`): made from the
  options' tree and model as the shell has them, an `OptionsScreen`
  built for the viewport but never laid out nor pushed (round S6A: the
  home's art alone made, a chooser's area from the same metrics as
  Settings' own), each row's
  chooser or dial built the same way (`ChooserDialog::planned`,
  `DialDialog::planned`), in order: the home's stills; the cards of the
  section last visited (`options::last_section`, Gameplay before one
  is); its focused card's chooser or dial; the rest of that section's
  choosers and dials; the other sections' cards, choosers and dials,
  the rows Basic shows; then, at Advanced, the rows Advanced alone
  shows. Within a part, grouped by skin and layout, so each variant of
  a skin is readied once. A shell makes it a part a frame (round S6A,
  `ahead::Planner`, `ddi_shell::stills::AheadFollow`: the whole in one
  frame took 40 to 70 ms optimized; its skin is kept and frames wanted
  until the last part, `Stills::extend_ahead`). Made again where what
  it is made from changed (`ahead::key`: the settings, but for what
  changes outside Settings and no still reads, the volumes, the songs'
  offsets, the sound outputs' and displays' last seen and the like,
  since round S6A; the language, the level, the
  judgment words, the last section, the viewport, the skins; and since
  code review 4, `stills::ahead_inputs`: a skin replaced, the emotes
  there and the system's reduced motion, which the stills' keys or
  Reduced motion's tiles say, so no still is drawn under a key nothing
  asks for any more), checked
  as drawing ahead opens and, while it is open, as the screen's size or
  scale changes (code review 4 of 2026-12-10: a resize comes with no
  input to close and open it, so the list stayed at the old size until
  the next key). A picture whose settings changed is another
  key, so it is drawn again in its turn; one kept that nothing asks
  for goes first past the budget.
- *Kept apart* (`Stills::set_ahead`): a still of the list is moved into
  the stills' own work only while nothing asked for on screen waits,
  and back to the list as soon as a screen asks for something or the
  gates close; what it drew is kept and given to nobody until asked,
  then at once: in the frame that asks, before the screen's first
  frame is laid out (`Stills::give_kept`, each shell after the requests
  are run, the screen updated once more), so that the home, a section's
  cards and a chooser's tiles kept show on the first frame a person
  sees of them. Past the budget (above), the drawn ahead not shown go
  first, the last drawn first, and drawing ahead stops there rather
  than draw what it would let go.
- *A share of the frame* (`stills::AHEAD_SHARE`, 4 ms): a credit each
  frame adds, a quarter of the frame's length on the host's clock, at
  most 4 ms a frame (code review 4 of 2026-12-10: it was 4 ms a frame
  whatever its length, half the time at 120 Hz), never more than one
  frame's worth; a step drawing ahead
  (a still, or a skin's textures put on, `STAGE_PIXELS` a frame) takes
  what the host clock says it cost, so a 20 ms still is followed by
  four frames with none. Where the clock's smallest step is over 0.25
  ms (`COARSE_CLOCK`, Firefox's millisecond) each step is counted at
  least at its kind's measured cost (`stills::counted`: 3 to 31 ms),
  and a skin's textures are put on a quarter of `STAGE_PIXELS` a frame
  (`AHEAD_STAGE_COARSE`); the frame's length is read from that clock
  all the same, a millisecond either way on frames of 8 to 17 ms,
  which averages out over the frames. On the web each frame's whole work is told
  the stills too (`Stills::frame_took`): a frame with a step is charged
  what it took past the running mean of the frames without one, less
  what the step was charged, since WebGL runs what a step recorded at
  the frame's submit (in Firefox a step measured at 5 ms made a frame
  of 30; follow-up below). While a chooser's live tiles show, their
  frames go on and a still drawn ahead still waits for credit (code
  review 4 of 2026-12-10: it was drawn every frame then, the live
  tiles' frames charged to it too); only the still's own drawing is
  charged (`Stills::ahead_turn`).
- *What the stills make of their own, a step each* (round FU, finding
  3 of the second walk): the stills' field preview, made at once, held
  a frame of Firefox's 80 to 90 ms over WebGL2 (its renderer's
  pipelines: the background's and the sprites' about 25 ms each), the
  dancing hand's first drawing 40 to 50 ms more (its scene's pipeline)
  and the touch controls' 2D pass 15 to 20. Drawing ahead makes them in
  steps of their own: the preview in four parts, a step each
  (`FieldPreview::building`, `FieldPreviewBuild::step`, over
  `ddi_render::renderer::RendererBuild`, the same pipelines in the same
  order as `Renderer::new`), the hand's model then its scene's pipeline
  (`HandDraw::ready`), the touch controls' pass, each before the still
  that wants it; a still asked for now makes what is left at once, as
  before. A play's, the loader's and a chooser's own previews are made
  as before. Measured on the web as round VF did (three passes,
  headless, the load average 8 to 13): Firefox's longest frame of
  drawing ahead went from 96 to 126 ms to 41 to 43, its frames over
  50 ms of lag from 8 to 10 to 2 to 7; Chrome's longest stayed 23 to 29,
  with no task over 50 ms.
- *One skin at a time*: a still of the list wanting another skin than
  the one the stills' preview holds lets that one go first; never two
  extra copies. Where drawing ahead closes mid-load, the skin not yet
  ready is given up (and the scenes' hands not yet ready). A scene's
  hand being prepared is let go too once nothing asks for it (code
  review 4 of 2026-12-10: a still being drawn, the list, a live tile;
  `Stills::keep_asked_hands`, whenever what is asked changes), and keeps
  frames coming only while a still being drawn or a live tile asks for
  it: a chooser closed before its hand was ready, or a list made again
  without it, kept both shells drawing at the display's rate before.
- *Gates* (round PA2, the maintainer's decision of 2026-12-10: "both
  shells should start drawing Settings' pictures ahead on the start
  menu (and on song select and battle screens too, it doesn't have to
  be screen specific, at most avoid doing it during gameplay"; before,
  a list of screens, `ui::AHEAD_SCREENS`). One rule both shells read,
  `Ui::ahead`: the screens shown (the top one, and the dialogs and
  popups over a screen down to it) each say what they are to it,
  `Screen::waiting`: waiting on the player (every screen by default),
  not yet (the results until their grade has landed and their
  standings rest; the chart editor while its field follows the music
  or glides), or gameplay (a play's prompt, its loading and its
  countdown; desktop's play screen, so a play, a watched stage, a
  replay, a calibration's test, a playtest, a scene's play; the
  editor's recording). Gameplay is `Ahead::Play`: shut, and the skin
  drawing ahead readied let go (below). Open, `Ahead::Open`, where
  every screen shown waits on the player, they were revealed and rest
  (nothing held for the loader, no transition), and `ui::AHEAD_IDLE`
  (1 s) has passed since the last input of any kind but a focus or a
  resize and since a screen last came, went or moved (a dialog opened
  by no press, a room's notice, a screen whose entrance is instant
  under reduced motion, gets its second too). A dialog waits on the
  player like the screen under it: drawing ahead goes on under it at
  rest. So the start menu, song select, Settings, the pages, the
  multiplayer home, Join room, an invite's page, the sign-in dialog,
  CPU practice's and an online room's song select, the audience's page,
  the results once landed and the chart editor at rest all draw ahead,
  none named. The shells' own gates: the loader gone, no room's stage
  due for the player, the window not occluded (desktop) or the page not
  hidden (the web), the switch on; gameplay too where the shell knows
  it (desktop's play host's prompt or play, `Host::gameplay`; on the
  web's play route only its own screens, the prompt and the results,
  and never the announcer studio's scene). It closes within the frame
  any of them fails, a key's frame included. Both shells ask for
  frames only while it has work and is open
  (`Stills::ahead_wants_frames`; desktop's wake after the idle second,
  `Ui::wake_in`), never for ever. A new device (the web's
  lost one, desktop's) starts the stills afresh, the list with them.
- *A play holds no skin drawn ahead* (round PA2, `Stills::set_play`):
  as gameplay begins, drawing ahead is shut and the stills' preview
  lets go of the skin it holds or reads, ready or not, unless a
  screen's own stills or live tiles are drawn with it (the prompt's
  choosers, which ask theirs as shown); the stills drawn stay. Before,
  only a skin not yet ready was given up, so a play after the list was
  drawn held a second copy (desktop: Infinito readied for danoni-5/9A,
  163.6 MB, beside the play's; the web: 78 MB). After the play,
  drawing ahead goes on where it stopped, reading that skin again.
  Settings' first visit after a play comes about 0.45 s later for it
  (the home whole at about frame 112 rather than 85 in
  `first_visits_walk`): accepted, the skin not read again early (the
  maintainer's answer of 2026-12-10).
- *The skin let go once the list is drawn* (round PA3, the maintainer's
  decision of 2026-12-10, `Stills::let_go_once_listed`): once drawing
  ahead has nothing left on its list, the stills' preview lets go of
  the skin it readied for it, so that a screen at rest holds one copy
  (desktop's idle start menu: 1 copy, 163.3 MB, where it held 2,
  326.9 MB; the web's none, where it held one of 78.2 MB, its menu's
  field preview holding none there); the stills drawn are
  kept. Never a skin a screen uses: a still a screen asked for waiting
  to be drawn (a chooser's tiles, the prompt's choosers), a chooser's
  live tiles, or the stills the screens ask for now drawn with it
  (Settings' cards keep theirs for their next change). A list made
  again later (a setting, the language, the level, a skin replaced)
  reads the skin it needs again: on desktop's start menu, the level
  raised to Advanced redrew its 76 stills in 9.7 s, 9.8 s when the skin
  was kept.
- *Decided 2026-12-10, not built*: desktop draws ahead with the bundled
  skins alone, as before (a folder's skin would run its Lua while the
  player idles); the chart editor at rest draws ahead (about 30 frames
  over 20 ms in its first 10 s at rest, as on the other screens). The
  web likewise, since code review 4 of the same day: the bundled skins
  and the player's chosen one, never another skin they imported
  (`options::ahead::skins`; it listed every skin read before).
- *What it never does*: fetch (emotes are fetched only when a chooser
  with a chat picture opens; a chat still drawn ahead shows those
  already there), analyze a song's music or read its picture for the
  Generated background's tiles and the scenes over a song's picture
  (`Sources`: such a still is passed over until a chooser has made
  them), start before the reveal, or lengthen the opening.
- *Where memory is tight* (the web: the browser asks to save data, the
  screen's short side under 600 CSS pixels, or `navigator.deviceMemory`
  at 2 GB or less, `chooser_stills::small`): the list is the home's,
  the last section's and its choosers' alone, drawn only while Settings
  shows, within the 48 MB budget.
- *The switch*: the experimental settings' **Ready Settings' pictures
  ahead** (`stills.ahead`, group SETTINGS, On by default, both shells;
  `Settings::stills_ahead_off`, stored only when Off): Off, no list is
  made and nothing is drawn ahead, the game as before this round.

The numbers: `stills::drawn_ahead` (a count the tests hold to 0 through
a play), `Stills::ahead_left`, `Stills::ahead_state`; the web's
`__DDI_DEBUG.ui.stills` (`drawnAhead`, `aheadLeft`, `aheadOpen`, and
why it is closed: `aheadGates`, the shell's; `aheadScreens`,
`Ui::ahead` open; `aheadOff`, the switch; `small`; the frames over 20 ms,
`over20`, the frames that took a step drawing ahead and those of them
over 20 ms, `aheadFrames` and `aheadOver20`, and those frames by what
their step did, `took`: `{kind: [frames, over 20 ms, longest ms]}`,
the kinds a still's, `skin` or `ready`, and since round FU `preview`,
`hand` and `touch`, `stills::take_ahead_step`), and in `ui.theme` what the
home and a section show of what they asked for (`homeShown`,
`cards.shown`). Tests: `stills::tests` (given at once when
asked; past the budget the drawn ahead go first and drawing ahead
stops; a still it may not draw passed over),
`options_tests::every_still_settings_asks_for_is_in_the_list_drawn_ahead`
(the list holds every still the home and four sections ask for),
`drawing_ahead_waits_a_second_after_any_input`, `ahead_tests` (round
PA2: every screen that waits on the player, the battle screens over
the fake room among them, open at rest; a play's prompt gameplay; a
screen or a dialog that comes without an input waits its second, under
reduced motion too), `stills::tests::gameplay_lets_go_of_the_skin_drawn_ahead_with`,
`the_skin_drawn_ahead_with_is_let_go_once_the_list_is_done` and
`a_skin_a_screen_uses_is_never_let_go_once_listed` (round PA3),
desktop's `stills_ahead_offscreen` (through the real shell: nothing
under the loader; after the start menu idles, the home's stills, the
section's cards and the focused card's chooser shown on the first frame
each is drawn; nothing during a play's prompt and play, nor on its
results before their grade landed, then going on where it stopped;
nothing for a second after a key; nothing with the switch Off; one
skin held at a time; a play after the list was drawn holding its skin
once; an idle start menu holding one copy once the list is drawn,
round PA3; `DDI_AHEAD_TABLE=1` prints the idle seconds; and
`prompt_choosers_offscreen`, the prompt's choosers drawn while the
prompt is gameplay).

*Follow-up: Firefox* (2026-12-09; headless Firefox through the verify
skill's `firefox.mjs`, 1280×720, the Mac at a load of 4 to 10). Its
millisecond clock had each step counted at its kind's cost, but the
frames said otherwise: on the start menu at Advanced 48 of the 523
frames that took a step went over 20 ms (none of them, with the switch
Off, but 2 in 20 s), the skins' textures (a frame putting on the whole
`STAGE_PIXELS` took 25 to 200 ms) and stills whose step measured 5 ms
in frames of 30, WebGL running what they recorded at the submit. With
a quarter of the textures a frame there and each frame's whole work
charged (`AHEAD_STAGE_COARSE`, `Stills::frame_took`; charging also how
late the next frame came did no better), 13 of 638 (Basic 11 of 308,
song select 9 of 312), the list drawn in 38 s at Advanced (33 before)
and 23 s at Basic (20). What is left over 20 ms is a step that cannot
be cut: a skin read and put together (one frame each, up to 200 ms,
three a list), a scene's hand (up to 92 ms) and a few scenes with
words or touch controls (40 to 64 ms). A play started while it drew
had 3, 1 and 0 late frames of about 1,880 (Off: 2, 1, 1), nothing
drawn during it. Settings opened after it: the home 7 of 7, a section
6 of 6 (Basic) or 14 of 14 (Advanced), the focused card's chooser 1 of
1, each on its first frame.
