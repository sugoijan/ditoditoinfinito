# Announcer revamp

Design in progress (round AV, 2026-12-13). The maintainer asked for a map
of the announcer as it is before he designs its revamp, with six
characteristics in mind (C1 to C6, listed in the last section of part 1).
Part 1 is that map: facts only, each with where it is in the code. Where
a document and the code disagree, the code is what the game does, and
part 1 says so (section 1.9). Part 2 is the design's first draft:
proposals, open choices with a recommendation each, and questions for
the maintainer; nothing here is decided.

Round AV2 (2026-12-13 and 2026-12-14) built the director's core as a
crate nobody calls yet, `crates/voice-director/`, and a study page that
runs it (section 2.18). On 2026-12-13 the maintainer answered the draft
with "That seems good" and asked for the visualizer; that answer decided
none of the open choices O1 to O16 (section 2.13), and every value the
core holds is the draft's recommendation, provisional.

References are `file:function` (a line number where it helps), from the
`dev` branch at `b1fb91614`. The shorter names:

- *library*: `crates/library/src/announcer.rs` and its folder
  `crates/library/src/announcer/`.
- *session*: `crates/session/src/announcer.rs` and its folder
  `crates/session/src/announcer/`.
- *play*: `crates/session/src/play.rs`.

## 1. The announcer as it is

### 1.1 Words used here

- **Line**: a moment the game may speak about, named by a folder
  (`gameplay 100 combo`). `library:Line`, 18 battle events in
  `library:Battle`.
- **Take**: one sound file and the lines it may be said for, its
  language, tags and weight (`pool.rs:Take`).
- **Sound**: a decoded take, ready to play.
- **Voice**: the sounds a play, a stage or song select has decoded,
  by line (`session:Voice`).
- **Gated**: a line kept to a gap since the last gated line; a line that
  comes sooner is dropped, never delayed (`session:Announcer::gated`).
- **Busy**: in a battle stage only, the line being said, until when and
  at what priority (`battle.rs:StageVoice::busy`).
- **Voiced length**: a sound's length less its tail (section 1.3.6).

### 1.2 The data path: from a pack to the voice

```mermaid
flowchart TD
  subgraph Sources
    B["Bundled: assets/announcers/Clank<br/>key bundled:clank (BUILT_IN)"]
    I["Imported (web: IndexedDB announcers + files)<br/>or found in place (desktop: song folders, zips)"]
    S["Studio's 'Use in the game'<br/>(desktop: data folder announcers/)"]
  end
  B & I & S --> SCAN["Scan: library find / is_announcer<br/>line folders by name, aliases,<br/>Etterna's two names, ours<br/>MIN_LINES 3, MAX_FILES 2000, MAX_BYTES 128 MiB"]
  SCAN --> KEPT["Kept: name, lines (folder to files),<br/>voices (language to lines), ini, script, others"]
  KEPT --> INI["announcer.ini (pool.rs Declaration)<br/>names by UI language, Language parameter,<br/>Mixed, other parameters"]
  KEPT --> LUA["announcer.lua (script.rs)<br/>run once a resolution, sandboxed,<br/>1,000,000 fuel, 4 MiB"]
  INI --> POOL
  LUA -->|"returns the pack"| POOL["Pool: takes, tags, languages, mixed<br/>(Pool::scripted)"]
  KEPT -->|"no script, or the script refused"| PLAIN["Pool::plain from the folders"]
  PLAIN --> POOL
  POOL --> RES["Pool::resolve(values, game language)<br/>languages chosen, tags on, weights"]
  CHOICES["Player's choices:<br/>Settings::announcer, announcer_params<br/>(Language, tag.*), game language"] --> RES
  RES --> KEPT2["A resolved Kept: line to sounds"]
  KEPT2 --> WANT["What to decode:<br/>wanted (a play), battle::wanted (a stage),<br/>menu (song select); variants per line;<br/>Bags shuffle for the run"]
  WANT --> DEC["Decoded behind the prompt<br/>(web: announcers.rs load_voice;<br/>desktop: play/voice.rs VoiceLoad on a thread)<br/>tail measured per sound (voice-tail-v0)"]
  DEC --> VOICE["Voice (SharedVoice): line to sounds with tails<br/>never the same file twice in a row"]
  VOICE --> DECIDE["Decisions (section 1.3)"]
  DECIDE -->|"play_voice(sound, at, volume)<br/>SoundId thrown away"| BUS["Voice bus: after the master,<br/>the fail's and a work's fades leave it alone;<br/>every line its own sound, mixed"]
```

**Finding packs** (`library:find`, `is_announcer`). A folder is an
announcer when it holds three known line folders with sound
(`MIN_LINES = 3`), or sits under a folder named `Announcers`, or holds an
`announcer.ini` or an `announcer.lua`. Never under `Themes`, never a
folder named `Empty`. At most `MAX_FILES = 2000` files and
`MAX_BYTES = 128 MiB` a pack, `MAX_ANNOUNCERS = 50`. A folder's name is
read by `library:Line::parse`: StepMania's names in any case, the alias
`gameplay combo N` for any count, Etterna's `evaluation aaaaa` and
`evaluation f`, and ours. Known names the game does not speak are listed
by `library:unused` (StepMania 3.9's `stage …`, `gameplay battle
trick/damage`, the screen names). Sounds outside line folders are kept
for a script (`Kept::others`).

**`announcer.ini`** (`pool.rs:Declaration`, read as skins' `metrics.ini`
is): `[Announcer] Name=` and `Name.<tag>=`, `[Parameters] List=`, a
`Type=Language` parameter with `Languages=`, `Labels=`, `Mixed=1`, and
skins' parameter types (Choice, Toggle, Number, Color). A folder holding
it is one announcer whatever its folders; its language folders (`en/`,
`ja/`, `pool.rs:is_language`) are its voices.

**`announcer.lua`** (`script.rs`). Run once a resolution (a play's
voice, a stage's, song select's, Settings' sample and rows), never
during a play. Limits: `FUEL = 1_000_000`, `MEMORY = 4 MiB`, strings of
64 KiB, `MAX_SOURCE = 64 KB`, `MAX_TAKES = 8000`, `MAX_EVENTS = 64` a
take, `MAX_TAGS = 16`, `MAX_TAG_NAME = 24`, `MAX_WEIGHT = 100`. Where a
shell gives a clock, `BACKSTOP = 60 s` behind the fuel; a stop by the
clock alone (`Cause::Clock`) is not held against the script. Any other
stop refuses the script whole and its folders speak (`Pool::plain`).
`math.random` has a fixed seed.

What its Lua can say today, exactly:

| Call | What it does |
|---|---|
| `Announcer.pack()` | The one pack the script returns |
| `Announcer.files(prefix?)` | The pack's sound files, sorted (under a folder) |
| `Announcer.param(name)` | A parameter's value as `announcer.ini` declares it; Language is a tag or `mixed` |
| `Announcer.language()` | The game's language |
| `pack:take(file, {events, lang, tags, weight})` | A take: its lines (folder names, StepMania's aliases; none: its folder's line), its language, its tags, its weight when languages are mixed |
| `pack:tag(name, {label, default})` | A tag the player may switch off, a row under the announcer |
| `pack:languages(list, {mixed})` | The languages offered and whether Mixed is |

What it cannot say: anything about when or whether a line is said, a
line the game does not know (an event must be one of `Line`), the
player, the play, the history, the clock, the room, or anything outside
the pack. It is not told the game's moments. The proposal's later stage
("scripts told the game's moments during a play") is listed as not built
in `docs/plans/announcers.md`, "A pack's script".

**The pool** (`pool.rs:Pool::resolve`). It keeps the takes of the chosen
languages and those of no language; drops the takes whose tags are
switched off; when mixed, makes a weight `round(weight)` copies, at most
four (in one language a weight above 0 is one copy, so a weight does
nothing there); a take of several events becomes a sound of each line.
The game's language picks a voice by the same tag, then the primary
subtag, then English, then the pack's first (`pool.rs:pick_language`,
`FALLBACK_LANGUAGE = "en"`). The built-in announcer's script
(`assets/announcers/Clank/announcer.lua`) makes every sound a take of its
folder's line in its folder's language and offers `en` and `ja`, alone or
mixed. Both of its voices have every line folder; the counts of sounds a
line run from 2 (each combo count) to 8 (`comment hot`, `comment good`).

**Decoding** (`session:wanted`, `battle.rs:wanted`, `session:menu`).

- A play decodes only lines `session:speaks` allows (play and results
  lines) and combo counts up to the chart's note count
  (`combo overflow` only above 1000 notes); a stage decodes the lines it
  speaks (`battle.rs:stage_speaks`), its opening first; song select
  decodes up to `MENU_VARIANTS = 8` sounds of its lines, the first time
  each is asked for.
- How many sounds of a line a play decodes (`session:variants`): four of
  each comment, of `combo overflow` and of the two attack lines; two of
  `combo stopped` and the two step lines; one of every other line, so
  each combo count and each end line has one sound a play.
- Which sounds: a shuffle kept for the game's run, by announcer and
  choice (`session:Bags`, StepMania 5.1's `g_DirSoundOrder`;
  `Kept::bag_key`).
- When: behind the start prompt, after the music. The web in
  `crates/web/src/announcers.rs:load_voice` (resolution in turns,
  `resolved`), desktop on a thread (`crates/desktop/src/play/voice.rs:
  VoiceLoad::start`). Start never waits: a line due before its sound is
  decoded is not said (`Report::missing`); one the pack lacks is
  `Report::absent`.
- Where it is kept: `SharedVoice`, a line's sounds with each one's tail
  (`Voice::add_from`). `Voice::pick` never gives the same file twice in a
  row, even through two lines.

**The voice bus.** Each line is its own sound on the voice's bus, after
the master; the fail's fade and a work's fades leave it alone
(`AudioBackend::master_ramp`). Both shells mix whatever is playing on it:
desktop's mixer adds every voice (`crates/desktop/src/audio/mixer.rs`),
the web's bus is a gain node that every line's source joins, each line
with a gain node of its own (`crates/web/src/web/audio.rs`).

What can stop or fade a line once it is started:

- The `AudioBackend` trait (`crates/platform/src/lib.rs`) has
  `play_voice`, which returns a `SoundId`; `set_volume(id, volume,
  seconds)`, a ramp of one sound's gain; `stop_all`, which stops the
  voice too; `stop_music`, which spares it. The trait has no per-sound
  stop.
- Desktop has one outside the trait: `Audio::stop_at(id, at)`, the
  mixer's `Command::Stop` with a `STOP_FADE = 5 ms` fade, and per-sound
  gain events (`Command::Gain`, `CancelGain`).
- The announcer drops the `SoundId` (`session:Announcer::say_found`
  keeps only `is_ok()`). **So nothing cuts or fades a line once it has
  started**, but `stop_all` on a quit, a restart or leaving.

### 1.3 The decision path: when a line is said

#### 1.3.1 Every constant

| Constant | Value | Where | What it does |
|---|---|---|---|
| `COMMENT_GAP` | 10.0 s | library | A comment waits this long since the last gated line |
| `COMBO_GAP` | 2.0 s | library | Combo lines, `combo stopped` and `life lost` wait this long since the last gated line, else dropped |
| `CHEER_DELAY` | 2.5 s | library | `evaluation cheer` after the results' line |
| `GO_BEFORE` | 0.5 s | library | `here we go` ends this long before the first note |
| `COMBO_STOPPED_AT` | 50 | session | `combo stopped` when the combo goes from above 50 to below 50 |
| `LEAD` | 0.03 s | session | Every line is scheduled this far after the frame that decides it |
| `MENU_WAIT` | 1.5 s | session | Song select's line waits this long for its sound to be decoded |
| `MENU_VARIANTS` | 8 | session | Song select's sounds decoded a line |
| `HARD_COMMENT_METER` | 10 | `crates/ui/src/screens/select.rs` | `select music comment hard` from this meter |
| `SURVIVOR_MILESTONES` | 4, 2 | library | `battle survivors N` counts |
| `COMBO_PRIORITY` | 0 | `battle.rs` | A combo line or an end line speaking, among the battle's priorities |
| `BATTLE_VOICE_V3.cue_seconds` | 2.5 s | `battle.rs` | A moment no line said shows this long on the status line |
| `.cue_fade` | 0.25 s | `battle.rs` | The cue's fade (none under reduced motion) |
| `.incoming_again` | 6.0 s | `battle.rs` | A second attack against the player within this is not told again |
| `.step_window` | 1.0 s | `battle.rs` | A step line may wait this long for a busy line, else dropped |
| `.combo_window` | 1.0 s | `battle.rs` | A combo line in a stage may wait this long, else dropped |
| `.end_window` | 1.0 s | `battle.rs` | The play's end lines in a stage may wait this long, else dropped |
| `TAIL_DB` | 20 dB | `tail.rs` | A voice ends at the last 10 ms frame within this of the voiced level |
| `MIN_TAIL` | 0.25 s | `tail.rs` | What follows the voice is a tail only if this long |
| Results grade wait | the grade's landing | play `HeldLine` | The results' line waits for the grade to land where `results_line_waits` |

The battle priorities (`battle.rs:VoicePolicy::priority`):

| Events | Priority |
|---|---|
| `eliminated`, `stage won`, `stage not won`, `stage drawn`, `match won`, `match not won`, `match drawn` | 40 |
| `attack incoming` | 30 |
| `life critical` | 20 |
| `step up`, `step down` | 12 |
| `survivors 4`, `survivors 2` | 10 |
| `attack launched` | 8 |
| `match begin`, `stage begin`, `final stage`, `song finished` | 5 |
| combo lines, full combo, cleared, failed (`COMBO_PRIORITY`) | 0 |

#### 1.3.2 A play of one's own

The session builds a `Moment` each frame (`play:PlaySession::moment`,
around line 2399): `now`, `dt`, `song_time`, `combo`, `life` (0 to 1),
`danger` (the gauge's danger and failing not off), `lives` (a gauge of
lives), `failed`, `ended`, `full_combo` (worked out once as the end
comes). That is everything the announcer is told during a play: no
judgment, accuracy, score, early or late, ghost or note position.
`session:Announcer::tick` runs once a frame, before the battle's moments
(`play.rs` around line 1715).

```mermaid
flowchart TD
  F["Frame: Moment from PlaySession::moment"] --> O{"opened?"}
  O -- no --> OPEN["open(): ready (or restart) at now + LEAD;<br/>here we go placed to end GO_BEFORE before the first note<br/>both if both fit, here we go alone if only it fits,<br/>neither if none; without a here we go sound: ready,<br/>then go_after places it if decoded in time"]
  O -- yes --> SINCE
  OPEN --> SINCE["since += dt clamped to 0.25 (until the play ends)"]
  SINCE --> D{"dancing? song_time >= first note and not ended"}
  D -- no --> END
  D -- yes --> L{"lives dropped and > 0? (battery)"}
  L -- "to 1" --> LL["last life: said ungated, since = 0"]
  L -- "to more than 1" --> LO["life lost: gated by COMBO_GAP"]
  L -- no --> C{"combo_due(old, new)?<br/>highest count the voice has between them,<br/>else the hundred crossed (new >= 100)"}
  C -- yes --> CL["that combo line: gated by COMBO_GAP"]
  C -- no --> CS{"old > 50 and new < 50?"}
  CS -- yes --> CSL["combo stopped: gated by COMBO_GAP"]
  CS -- no --> CM
  LL & LO & CL & CSL --> CM{"since >= COMMENT_GAP and not ended?"}
  CM -- yes --> COM["comment: hot if life >= 1.0, danger if in danger,<br/>else good; on a gauge of lives oni first, the life's<br/>comment as fallback; since = 0 if said;<br/>unsaid memo: not retried each frame if the pack lacks it"]
  CM -- no --> END
  COM --> END{"ended this frame?"}
  END -- "failed" --> FAIL["failed at now + LEAD"]
  END -- "cleared" --> FC["full combo line (W1, W2, W3 or plain) at now + LEAD,<br/>then cleared at its start + its voiced length"]
```

Notes on it:

- **Gated** (`session:Announcer::gated`): if `since < gap` the line is
  dropped and `report.dropped` counts it; if it is said, `since = 0`.
  The gap is one clock for the comments, the combo lines, `combo
  stopped`, `life lost` and `last life` (which ignores it but resets it).
  So a comment said 1 s before the combo reaches 100 drops the 100 combo
  line, and a combo line resets the comment's 10 s.
- `since` counts from the play's start, before the first note (5.1's
  `m_fTimeSinceLastDancingComment`), so with a lead-in of 10 s or more
  the first comment is due at the first note. Ready and here we go do
  not reset it.
- One combo line a frame at most; a lost life takes the frame from the
  combo lines.
- **In a play of one's own nothing tracks whether a line is speaking.**
  Lines are scheduled at `now + LEAD` and play over each other; the only
  thing between them is the shared gap.
- Calibration speaks nothing (`Announcer::on` false).

#### 1.3.3 A battle stage

The same `tick` runs, with a `StageVoice` (`session:Announcer::in_stage`,
`battle.rs`). In a stage the routine lines are left out
(`battle.rs:routine`: the comments, `life lost`, `last life`, `restart`,
the results' grades, records and cheer); a stage speaks the battle lines
and their fallbacks, `here we go`, the combo lines, the end lines and
`evaluation quit` (`battle.rs:stage_speaks`). Its opening is a battle
line (`match begin`, `stage begin`, `final stage`) in ready's place.

Frame order (`play.rs` around lines 1711 to 1729): `announcer.tick`
(the combo lines, `stage_combo`), then `PlaySession::tell` (the battle's
moments, sorted by priority, highest first) and `tell_steps`, then
`Announcer::stage_play_end`. So a combo line decided in a frame is
scheduled before a battle moment of the same frame.

Which fact raises which battle moment:

- `crates/session/src/battle.rs:Battle::tell` (around line 2233):
  `eliminated` once, when the player's gauge fails; `life critical` once
  a stage, when the player enters danger from not in danger, failing on,
  the stage not decided (a gauge in danger from the start never
  crosses); `survivors 4` and `survivors 2` when the count still in
  reaches that count (never one passed over, not at one).
- `Battle::conclude` (around line 1387) and `Battle::end_event` (around
  line 2939): `stage won`, `stage drawn`, `stage not won`, `song
  finished`; on the last stage the match's `won`, `drawn`, `not won`
  (`battle.rs:match_event`).
- The attack ledger's commitments (`battle.rs` around lines 1338 and
  1912): `attack incoming` (an attack against the player, with its first
  shock's song second) and `attack launched` (one of their own).
- The ladder (`play:PlaySession::follow_steps`, `tell_steps`): `step up`
  and `step down` at the step's boundary, registered ahead as due
  (`Announcer::battle_due`).

```mermaid
flowchart TD
  T["tick: combo line due?<br/>(combo_due, or old > 50 and new < 50)"] -->|yes| SC["stage_combo:<br/>since < COMBO_GAP: dropped<br/>start = end of the busy line (any priority)<br/>start > at + combo_window (1 s): dropped<br/>a step line due before it would end: dropped<br/>else said, busy = (end of voice, 0), since = 0"]
  T --> TELL["tell: the frame's moments, highest priority first"]
  TELL --> AI{"attack incoming within<br/>incoming_again (6 s) of the last?"}
  AI -- yes --> SKIP["not told at all"]
  AI -- no --> BY["battle_by with a deadline:<br/>the first shock's time less the reading horizon"]
  TELL --> B["battle (no deadline)"]
  BY & B --> START{"StageVoice::start"}
  START -- "nothing speaking" --> NOW["at once"]
  START -- "a combo or end line speaking (priority 0)" --> AFTER["at that line's voiced end<br/>(no window; only a deadline drops it)"]
  START -- "a battle line speaking" --> CMP{"strictly higher priority?"}
  CMP -- yes --> OVER["at once, over it: both play"]
  CMP -- no --> DROP["dropped, never queued<br/>(shown on the status line if policy.shows)"]
  NOW & AFTER & OVER --> BUSY["busy = (start + voiced length, priority)<br/>priority >= 40: outcome_said"]
  TELL --> STEPS["tell_steps: step line at its boundary,<br/>battle_patient: after the busy line within step_window (1 s),<br/>else dropped; no fallback"]
  STEPS --> END["stage_play_end: failed, or full combo line then cleared;<br/>after the busy line within end_window (1 s), else dropped;<br/>dropped if a step line is due over it;<br/>cleared and failed skipped where outcome_said, or where the<br/>pack has all three lines the results will say (outcome_follows)"]
```

The results of a stage: `evaluation quit` alone for a quit
(`Announcer::results`); otherwise, once the room confirms the stage,
`Announcer::stage_results` says the match's ending (on the last stage)
then the stage's end kept by `stage_end`, the first the pack has, never
over a priority-0 line still speaking (at its end).

The status line shows a moment no line said: `PlaySession::stage_cue`,
`battle_cue`, for 2.5 s.

#### 1.3.4 The results

```mermaid
flowchart TD
  R["Play ended: results built"] --> W{"results_line_waits?<br/>(web: purpose.reveals_grade)"}
  W -- yes --> HOLD["HeldLine: kept until the grade lands<br/>(ResultsLine::say, play.rs around 480 to 553, 2427 to 2471)"]
  W -- no --> SAY
  HOLD --> SAY["Announcer::results at now + LEAD"]
  SAY --> Q{"quit?"}
  Q -- yes --> QL["evaluation quit, alone"]
  Q -- no --> LIST["results_lines, first one the voice has:<br/>1 first clear (a Prior, not failed, never cleared)<br/>2 new record (a Prior with plays, score > best)<br/>3 evaluation full combo W1..W3, W4 where combo_w4 (not failed)<br/>4 the grade (old_grade)<br/>5 new record (a Prior with no plays)"]
  LIST --> CH{"one said and old grade AA or better?"}
  CH -- yes --> CHEER["evaluation cheer at + CHEER_DELAY (2.5 s)"]
```

`session:old_grade` maps a play's grade to StepMania's old seven: failed
is `E`; under DDI, Absolute Dito and Absolute Bot are `aaaa`, then SSS
`aaa`, SS `aa`, S `a`, A `b`, B `c`, C and D `d` (so the cheer under DDI
needs SS or better); tables of letters by letter (`+` and `-` dropped);
any other table by place, `round(i × 6 / (n − 1))`; FFR's has none.
`evaluation aaaaa` is never raised (no rule maps to it; it is only its
own chain's head), and `evaluation f` is reached only as `e`'s fallback.

`Prior` is `None` (so no first clear and no new record) for a replay,
autoplay, calibration, a playtest, a studio scene, the solo CPU and a
stage (section 1.5).

#### 1.3.5 Song select

```mermaid
flowchart TD
  SH["Song select shows (every showing)<br/>select.rs around line 3342"] --> INTRO["UiRequest::Announce(select music intro)"]
  EN["Enter or Start on a chart, not in a room<br/>select.rs around line 3791"] --> CMT["comment(chart, started):<br/>repeat: its best's last play is since the app started<br/>new: no best under these rules<br/>hard: chart.meter >= 10 (the song's own meter)<br/>general: otherwise"]
  CMT --> REQ["UiRequest::Announce(select music comment ...)"]
  INTRO & REQ --> SHELL["Shell: MenuVoice::ask; if not decoded, poll<br/>for up to MENU_WAIT (1.5 s), then dropped"]
  SHELL --> PLAY["web: select_preview::speak at now + 0.02 on song select's context<br/>(else the context kept for the play)<br/>desktop: preview.rs announce_menu, play_voice at now + LEAD"]
```

Nothing gates the intro against the comment: started within the intro,
the comment plays over it (desktop). On the web,
`crates/web/src/select_preview.rs:hand_over` calls `stop_all` as the
play takes song select's context ("the intro still speaking stops (the
chosen song's comment comes)"). The best read here is
`select_view::best_of` (chart digest, ruleset, the derivation's assisted
mark); the results' `Prior` comes from `history::best_of_play`, which
also keys on the transform's assist (`settings.transform.is_assist()`),
so the two can disagree about the same chart for a player who plays with
an assist on.

#### 1.3.6 `voiced_length` and the tail

`session:voiced_length(length, tail) = max(0, length − tail)`. The tail
(`tail.rs`, `voice-tail-v0`): over 10 ms frames, the voiced level is the
RMS of the frames within 30 dB of the loudest; the voice ends at the
last frame no more than 20 dB under it (`TAIL_DB`); what follows is a
tail only if it lasts 0.25 s or more (`MIN_TAIL`). Both shells measure it
as they decode (desktop `play/voice.rs:tail`, web `announcers.rs:tail`).
In the built-in pack 205 of 217 English and 204 of 216 Japanese sounds
have one, median 0.69 s and 0.62 s; ready, restart and here we go have
none (`docs/plans/announcers.md`, "A line ends where its voice ends").

Where it is read: `open` (here we go and ready placed by their voiced
lengths), the end (cleared after the full combo line's voice), and every
stage decision through `busy` (until the voice ends, the tail playing on
under the next line). Song select, the results (the cheer is 2.5 s after
the line's start whatever its length) and the studio's scene lengths do
not read it.

#### 1.3.7 A line due while another is being said

| Where | The line due | What happens |
|---|---|---|
| Own play | Any gated line (combo, combo stopped, life lost, comment) within 2 s (10 s for a comment) of the last gated line's start | Dropped (`report.dropped`), whatever is or is not speaking |
| Own play | Any line otherwise | Said at once, over whatever is speaking; both play |
| Own play | Cleared after a full combo line | Scheduled at the full combo line's voiced end |
| Own play | Last life | Said at once, ungated, over anything |
| Stage | A battle line, a battle line speaking | Strictly higher priority: at once, over it (both play); otherwise dropped, never queued |
| Stage | A battle line, a combo or end line speaking | Waits for its voiced end, no window; an `attack incoming` past its deadline is dropped |
| Stage | A step line | Waits for the busy line's end within 1 s, else dropped |
| Stage | A combo line | Gated by 2 s; waits within 1 s, else dropped; dropped if a step line is due before it would end |
| Stage | Full combo, cleared, failed | Wait within 1 s, else dropped; dropped if a step line is due over them |
| Stage results | The outcome line | At the end of a priority-0 line still speaking |
| Results | Cheer | 2.5 s after the line's start; no check |
| Song select | Intro, comment | Said at once; may overlap; the web's hand-over stops the intro |
| Any | A quit, a restart, leaving | `stop_all`: everything stops |

Nothing is ever cut: a line that wins starts over the other, which plays
on under it.

### 1.4 Every line

"Gap" is the gated clock of section 1.3.2. Origin is
`library:Line::origin`. In a stage, every play line not listed as spoken
there is left out.

| Line (folder) | Where | Raised by | Reads | Gate or cooldown | Priority | Falls back to | Origin |
|---|---|---|---|---|---|---|---|
| `gameplay ready` | Play | First frame, `open` | First note time, voiced lengths | Once, only if it fits before here we go | none | nothing | StepMania |
| `gameplay restart` | Play | First frame after a quick restart (`Announcer::restarted`) | as ready | Once | none | ready | ours |
| `gameplay here we go normal` | Play, stage | Placed to end 0.5 s before the first note | First note time, voiced length | Once, only if it fits | none | nothing | StepMania |
| `gameplay comment hot` | Play | `since >= 10 s` while dancing | `life >= 1.0` | 10 s since the last gated line | none | nothing | StepMania |
| `gameplay comment good` | Play | same | not full, not danger | same | none | nothing | StepMania |
| `gameplay comment danger` | Play | same | `danger` (failing not off) | same | none | nothing | StepMania |
| `gameplay comment oni` | Play | same, on a gauge of lives | `lives` present | same | none | the life's comment | StepMania |
| `gameplay N combo` (100 to 1000 by 100) | Play, stage | Combo crosses N (`combo_due`) | combo | Gap 2 s; stage: 1 s window | 0 in a stage | nothing | StepMania |
| `gameplay N combo` (other counts, any) | Play, stage | Combo reaches a count the pack has, up to the chart's notes | combo | as above | 0 | past 1000 by 100: combo overflow | ours |
| `gameplay combo overflow` | Play, stage | Each hundred past 1000 without its own | combo | as above | 0 | nothing | StepMania |
| `gameplay combo stopped` | Play, stage | Combo from above 50 to below 50 | combo | as above | 0 | nothing | StepMania |
| `gameplay life lost` | Play | A gauge of lives loses one, more than one left | lives | Gap 2 s | none | nothing | ours |
| `gameplay last life` | Play | One life left | lives | None; resets the gap | none | nothing | ours |
| `gameplay full combo w1`, `w2`, `w3` | Play, stage | Play ends with that full combo | full combo kind | Once; stage: 1 s window | 0 | full combo | ours |
| `gameplay full combo` | Play, stage | Play ends with a plain full combo | full combo kind | as above | 0 | nothing | ours |
| `gameplay cleared` | Play, stage | Play ends not failed, after the full combo line's voice | ended, failed | Once; stage: skipped where the outcome was or will be said | 0 | nothing | StepMania |
| `gameplay failed` | Play, stage | The fail | failed | Once; as cleared in a stage | 0 | nothing | StepMania |
| `evaluation quit` | Results, stage results | A quit | quit | Once, alone | none | nothing | ours |
| `evaluation first clear` | Results | Not failed, chart never cleared | `Prior.cleared` | First of the list | none | nothing | ours |
| `evaluation new record` | Results | Score above the best after a play; or a first play where nothing else speaks | `Prior.played`, `Prior.best`, score | First of the list | none | nothing | StepMania |
| `evaluation full combo w1` to `w4` | Results | Full combo of that kind (W4 where the ruleset continues the combo on W4) | full combo, ruleset | First of the list | none | nothing | StepMania |
| `evaluation aaaa` to `d`, `e` | Results | The grade as one of the old seven; failed is `e` | grade, grade table | First of the list | none | `e` to `f` | StepMania |
| `evaluation aaaaa` | Results | Never raised | none | none | none | `aaaa` | Etterna |
| `evaluation f` | Results | Only as `e`'s fallback | none | none | none | `e` | Etterna |
| `evaluation cheer` | Results | After the line, AA or better | old grade | 2.5 s after | none | nothing | StepMania |
| `select music intro` | Song select | Every showing | none | none (`MENU_WAIT` for its sound) | none | nothing | StepMania |
| `select music comment repeat` | Song select | Chart started, played since the app started | `Best.last_played` | none | none | nothing | StepMania |
| `select music comment new` | Song select | Chart started, no best | `ChartEntry::best` | none | none | nothing | StepMania |
| `select music comment hard` | Song select | Chart started, meter 10 or more | `ChartEntry::meter` | none | none | nothing | StepMania |
| `select music comment general` | Song select | Chart started, otherwise | none | none | none | nothing | StepMania |
| `battle match begin` | Stage | The stage opens (first of a match) | stage | Once, in ready's place | 5 | stage begin, ready | ours |
| `battle final stage` | Stage | The stage opens (the last) | stage | Once | 5 | stage begin, ready | ours |
| `battle stage begin` | Stage | The stage opens | stage | Once | 5 | ready | ours |
| `battle song finished` | Stage | The winner's song ends | outcome | Once | 5 | cleared | ours |
| `battle attack launched` | Stage | An attack of the player's own committed | ledger | none | 8 | nothing | ours |
| `battle survivors 4`, `2` | Stage | Players still in reach the count | others' gauges | Once each | 10 | nothing | ours |
| `battle step up`, `step down` | Stage | A step's boundary (Charts: Adaptive) | ladder | Waits 1 s, else dropped | 12 | nothing | ours |
| `battle life critical` | Stage | Entering danger, once a stage | danger | Once a stage | 20 | comment danger | ours |
| `battle attack incoming` | Stage | An attack against the player committed | ledger, reading horizon | 6 s since the last told; deadline: before its first shock shows | 30 | nothing | ours |
| `battle eliminated` | Stage | The player's gauge fails | failed | Once | 40 | failed | ours |
| `battle stage won`, `stage not won`, `stage drawn` | Stage, stage results | The stage decided, or the room confirms it | outcome | Once | 40 | nothing | ours |
| `battle match won`, `match not won`, `match drawn` | Stage results | The room confirms the last stage | match | Once | 40 | nothing | ours |

### 1.5 What the announcer knows of the player

**`Prior`** (`session:Prior`, around line 540): `played` (a counted play
of the chart: not autoplayed, not quit), `cleared` (one of them
cleared), `best` (the best score). Filled by `Prior::before` from
`history.best_of_play(song, chart, settings)`: the best by chart digest,
the ruleset's best key and the assist. The web fills it in
`crates/web/src/components/game_canvas.rs` (around line 2620), desktop in
`crates/desktop/src/play/host.rs` (around line 2119), only when
`purpose.has_prior()`, which is the same as `keeps()`: an ordinary kept
play (`crates/session/src/play/purpose.rs`). `play:announcer_for` (around
line 2863) leaves it out for a replay or autoplay. It is read only by the
results (`results_lines`).

**During a play**: the `Moment` of section 1.3.2, nothing else.

**On song select**: the chart's `Best` (`score`, `grade`, `lamp`,
`plays`, `last_played`) and `meter`. `comment` reads only whether a best
exists, its `last_played` and the meter; `plays`, the grade and the
score are not read.

**Not read by any line**: favorites (`crates/ui/src/state/favorites.rs`),
play counts, chart ratings (MSD, the DDI estimate), the kept plays' logs,
the ghost's lead, the score as it builds (`Player::score_at`), accuracy
(`DdiScoreView::accuracy`), early or late, and the next-grade hint
(`rules/ddi_hint.rs`).

**Every line that looks at life:**

- `gameplay comment hot` (`life >= 1.0`), `comment danger` (`danger`),
  `comment good` (neither), `comment oni` (a gauge of lives).
- `gameplay life lost`, `last life` (lives on a battery gauge).
- `gameplay failed`, `battle eliminated` (the gauge failed).
- `battle life critical` (entering danger, once a stage).
- `battle survivors` (others' gauges, through who is still in).

Under DDI (`crates/engine/src/rules/ddi.rs`): life starts at 50 of 100
(`LIFE_START`); the best three tiers add 2, W3 adds 1, W4 nothing
(`LIFE_GAINS`, never scaled); a W5 costs 5, a miss 10, a Boo 2, a mine
5, a hold let go 5, each times the difficulty's factor; danger is
`0 < life < 20` (`LIFE_DANGER`). So `comment hot` needs a full gauge: at
least 25 top-tier hits from the start with no loss, and a play judged W4
throughout stays at 50 and only ever hears `comment good`.

### 1.6 How the combo's end is told today

- **The line**: `gameplay combo stopped`, raised when the combo goes
  from above 50 to below 50 (`COMBO_STOPPED_AT`; `tick`, and in a stage
  the same test before `stage_combo`). A break of a combo of 50 or less
  is never told.
- **How late**: in a play of one's own, the frame plus `LEAD` (0.03 s).
  In a stage, up to `combo_window` (1 s) after it, waiting for a busy
  line's voiced end.
- **What keeps it from being said**:
  - the shared gap: any gated line started under 2 s before (a combo
    line, a comment, `life lost`, `last life`) drops it;
  - a lost life on a gauge of lives in the same frame takes the frame;
  - the play ending in that frame (no longer "dancing");
  - the pack lacking it (no fallback), or its sound not decoded yet;
  - in a stage: a busy line ending more than 1 s later, or a step line
    due before it would end.
- Two sounds of it are decoded a play (`variants`), our pack has four.

### 1.7 While a line is being said (C6)

What today's system knows while a line is being said:

- **A play of one's own**: nothing that a decision reads. `since` is the
  time since the last gated line was started, not whether one is
  speaking. `Report::spoken` (the line's folder and start) and
  `Report::ends` (its voiced end and its sound's end) are written for
  the record (the debug state, the studio's scene director,
  `director.rs:SaidWords::next`), never read by a decision.
- **A stage**: `StageVoice::busy` holds when the line's voice ends and
  its priority, not which line it is.
- **Whether a line is praise, bad news or neutral**: nothing marks it,
  anywhere. A line's attributes are its folder, where it is spoken
  (`Line::spoken`), its origin, its fallback chain, whether it is a
  combo line (`Line::is_combo`) or an end line (`battle.rs:end_line`),
  and its battle priority.
- **Since when, until when**: the start is `now + LEAD`; the voiced end
  is start plus `voiced_length`; the sound plays on through its tail.
  Only a stage keeps the voiced end where a decision reads it.

What a mistake during a line does today: it changes the combo (and the
life). If the combo was above 50, `combo stopped` is due, and:

- in a play of one's own, if the line being said was gated and started
  under 2 s before, the break is **dropped**; otherwise it is said over
  whatever plays. In the built-in pack a comment's sound is 1.3 to 2.4 s
  long and a combo line's 1.9 to 2.3 s (English, 100 and 200), each less
  a tail of about 0.6 s, so a break inside a comment's or a combo line's
  voice falls inside the 2 s in nearly every case (the longest combo
  line's voice is 2.5 s, `docs/plans/announcers.md`);
- in a stage, it waits for the busy line's voiced end within 1 s, or is
  dropped, and is gated by the same 2 s;
- nothing ties the break to the line being said, and nothing can stop
  or soften that line.

The life lost changes which comment comes next, 10 s after the last
gated line.

### 1.8 The studio's part

A line is heard in the announcer studio in a scene of the game
(`docs/plans/announcer-studio.md`, steps 3 to 5):

- **Song select** (`scene.rs:menu`): song select's data shaped so the
  comment asked has a chart that gets it: `new` on Sweeteners Medium,
  `hard` on Into My Dream Hard, `repeat` on Some Things Must Medium,
  `general` on Beatucada Medium.
- **Results** (`scene.rs:results`): a play staged on a chart made for
  the line, judged by the engine under the player's ruleset where it
  gives the line.
- **In play** (`scene/in_play.rs`): every line on Beatucada Medium
  (`pick`): a battery of four lives for `comment oni`, `life lost`,
  `last life`; failing at once for `comment danger` and `failed`; DDR A's
  rules for the plain `full combo`. `Pick::settings` moves a ruleset that
  is not StepMania's (DDI, the default) to ITG. The play is staged from
  part-way (`play/staging.rs:Staging`, `Player::start_staged`), what came
  before judged at once, chosen notes missed or pressed off, a combo
  given; the announcer is told what came before
  (`Announcer::staged(danced, combo, since)`) and that it speaks for an
  example (`for_example`: other lines at `AROUND_EXAMPLE = 0.35` of the
  volume). Scene constants: `LEAD 4.0`, `TAIL 1.5`, `UNKNOWN 1.5`,
  `GO_SPARE 0.4`; the ring on screen `in_play.rs:mark` (receptors, life
  or combo); the director `SCENE_SECONDS 3.5`, `SCENE_TAIL 1.5`,
  `START_SECONDS 1.8`, `MARK_LEAD 1.2`, `ENTRANCE 0.4`.
- **No scene**: the battle lines and `evaluation aaaaa`
  (`crates/ui/src/screens/studio.rs:hearable`).

What a new line owes the studio today, so that it is listed, heard and
exported:

- a `Line` variant with its folder, parse, `spoken`, `origin` and chain
  (`library`), and its decoding (`variants`, `wanted`);
- a name and a "when" (`studio.rs:name`, `when`, messages in every
  language; `every_line_has_a_name_and_a_moment`);
- its place in the draft's list (`draft.rs:listed`) and its examples in
  `examples.toml` for each set (`the_examples_file_names_sets_and_lines`);
- a scene: a `pick` and a `stage` that make the moment happen with the
  engine's real rules, a `mark`, a caption; or `hearable` false;
- an entry in `docs/announcer-lines.md` for pack authors.

### 1.9 Where the documents and the code disagree

In each case the code is what the game does.

1. `docs/announcer-lines.md` says the song select comments are said for
   "a chart chosen". The code says them when a chart is started (Enter
   or Start), not while browsing (`select.rs` around line 3791).
2. `docs/announcer-lines.md` says `gameplay last life` "speaks whatever
   the gap". It does, and it also resets the gap (`since = 0`), which
   the document does not say, so it drops a combo line or `combo
   stopped` within the next 2 s.
3. The doc comment of `session:Announcer::battle` says a battle line is
   "passed over, never delayed", and a test is named
   `a_battle_line_speaks_over_less_and_never_waits`. The code
   (`StageVoice::start`) delays a battle line behind a combo or end line
   being said, with no window; only `attack incoming`'s deadline drops
   it. `docs/announcer-lines.md` ("a battle line due while one speaks
   starts at its end") agrees with the code.
4. `docs/announcer-lines.md` says "Autoplay, replays and playtests say
   neither `first clear` nor `new record`". True, and incomplete: nor do
   calibration, the studio's scenes, the solo CPU or a stage (`Prior` is
   `None` there).
5. `docs/plans/announcers.md` ("A line ends where its voice ends") says
   song select's lines and the results' "never asked" for a line's
   length; the code agrees. No disagreement, but worth noting: nothing
   there stops two menu lines overlapping.

Items 1, 2 and 4 are corrected in `docs/announcer-lines.md` with part
2. Item 3 is a code comment and a test name, left for the maintainer
(section 2.14).

### 1.10 Against the characteristics

The maintainer's six characteristics, each with what serves it today and
what is missing. Facts only.

**C1: a priority system, so a line can cut in front of another ("combo
broken" in front of most gameplay lines).**

- Exists: in a stage, `BATTLE_VOICE_V3`'s priorities, `StageVoice::busy`
  and its rules (higher starts over lower, lower dropped, priority 0
  waits). A per-sound gain ramp on the trait (`set_volume`), a per-sound
  stop with a 5 ms fade on desktop (`Audio::stop_at`), a gain node per
  sound on the web.
- Missing: any priority or busy state in a play of one's own; a cut
  (every winner starts over the loser, which plays on); the `SoundId`
  kept by the announcer; a per-sound stop on the `AudioBackend` trait;
  `combo stopped` sits at priority 0 in a stage, below every battle
  line, and in a play of one's own is dropped by the shared 2 s gap
  rather than put in front.

**C2: whether a song is hard or easy for this player, on a system stats
can use later.**

- Exists: per chart, `Best` (score, grade, lamp, plays, last played) and
  `Prior`; chart ratings (MSD, the DDI estimate and its skill profile,
  `ChartInfo::msd`, `ChartInfo::estimate`); the kept plays with their
  logs, judged again on demand.
- Missing: any reading of difficulty for this player; the only
  difficulty a line reads is the song's own meter against a fixed 10
  (`HARD_COMMENT_METER`).

**C3: a player's trouble spots in a song, with lines for getting through
them clean.**

- Exists: every kept play's input log, from which any part of a play can
  be judged again; the results' combo course (`Results::course`); the
  studio's staging, which starts a play part-way with chosen notes
  missed.
- Missing: any place where trouble spots are found or kept; any moment
  during a play that knows where in the song the player is relative to
  past plays; the announcer is told song time and combo only.

**C4: song select: a favorite song, a song the player is chasing a
better score on.**

- Exists: favorites (`ddi.favorites.v1`), `Best.plays`,
  `Best.last_played`, the grade and score, chart ratings; the comment
  chosen as a chart starts.
- Missing: the comment reads none of favorites, plays or score; it is
  four fixed cases in StepMania's order, said only when a chart is
  started; there is no line for a favorite or for a chase.

**C5: a hidden evaluation (a partial score, relative accuracy) in place
of lines that only look at life.**

- Exists: the score so far (`Player::score_at`), DDI's accuracy and
  percent views, the judgments as they come (the session sees them each
  frame), the next-grade hint at the results.
- Missing: the `Moment` carries life, danger, lives and combo only, so
  every in-play comment reads life. Under DDI, life reads recent losses
  with a short memory (a miss costs 10, a top hit gives back 2), so
  `comment hot` means "no loss in the last few dozen notes", and a play
  of steady W4s never leaves `comment good`.

**C6: irony: a mistake while a "positive" line is being said, and a
retort that takes it back.**

- Exists: in a stage, the busy line's voiced end and priority; the
  record of what was said and until when (`Report::spoken`, `ends`);
  the shells' per-sound gain and desktop's per-sound stop.
- Missing: any sense on a line (praise, bad news, neutral); any memory,
  in a play of one's own, of which line is speaking; any moment for "a
  mistake inside a line"; today the break during a gated praise line is
  dropped by the 2 s gap in a play of one's own when it lands within 2 s
  of the line's start (section 1.7), and in a stage it is gated the same
  way and waits at most 1 s for the busy line.

## 2. The design (a first draft)

A first draft for the maintainer to study and change. Nothing in it is
decided: each part is a proposal, each open choice is listed with a
recommendation (section 2.13), and the questions about his ratings crates
are his to answer (section 2.14). Names in `code` are proposed names, not
code that exists, unless the text says it exists.

Where the directions given for this draft were wrong or need care, the
text says so where it meets them; section 2.15 gathers them.

### 2.1 What it aims at

- **C1 to C6**, as the maintainer put them (section 1.10).
- **One rule for every place a voice speaks**: a play of one's own, a
  battle stage, the results and song select. Today a play of one's own
  follows StepMania 5.1's shared gap, a stage follows `BATTLE_VOICE_V3`,
  and the results and song select follow neither.
- **Packs of the StepMania family keep working**: a pack's folders still
  give its lines; a new moment a pack has no line for is either said with
  an older line that means the same, or not said at all. Never a wrong
  line.
- **Tuned by testing**: every decision recorded with its reason
  (section 2.11), every number named and versioned in one place.
- **The limits of part 1 and of the survey of what the game knows of a
  player** (`target/scratch/av/player-knowledge.md`, section 9): nothing
  the announcer reads feeds judging; nothing from the history is read
  during a play; Lua runs at load only; nothing leaves the device.

### 2.2 The layers

```mermaid
flowchart LR
  subgraph F["1. Facts"]
    P["The play: Player's tally,<br/>combo, life, judgments"]
    B["The battle: events, steps"]
    R["The results: Ending, Prior"]
    S["Song select: the chart<br/>started, favorites"]
    O["Outlook: the player model's<br/>snapshot for this chart"]
  end
  subgraph M["2. Moments"]
    MK["named, with data, a class,<br/>a sense and a 'worth saying until'"]
  end
  subgraph D["3. Director"]
    DS["now speaking, waiting moments,<br/>cooldowns, the trace"]
  end
  subgraph L["4. Lines"]
    PL["the pool: moment to line,<br/>fallbacks, takes"]
  end
  subgraph V["5. Voice"]
    VB["decoded sounds, the voice bus,<br/>start, cut with a fade"]
  end
  F --> M --> D --> L --> V
  V -. "said, voiced end, cut" .-> D
  PM[("Player model<br/>(kept plays, ratings)")] -->|"once, before the play"| O
```

| Layer | What it is | What it may read | Where it lives |
|---|---|---|---|
| Facts | what happened: the engine's and the session's state as they are today, and the outlook | anything of the play, the battle, the results, song select; the outlook, a value handed in before the play | as today: `ddi-engine`, `ddi-session`, `ddi-ui`'s state |
| Moments | the things worth telling, named, with their data (the combo broke at 214; a trouble spot ended clean; the evaluation went up) | the facts of this frame and the last; nothing of lines or sounds | `ddi-session`, `announcer/moments.rs` (play, stage, results); song select's in `ddi-ui`'s state, beside `comment()` |
| Director | what is said now, what waits, what is cut, what is dropped and why | moments, its own state (now speaking, waiting, cooldowns), the lines' voiced lengths, the clock | `ddi-session`, `announcer/director.rs`: pure, no audio; one type for all four places |
| Lines | which line (folder) and which take says a moment | the pool built at load, the moment's data for a pack's conditions | `ddi-library` (`Line`, the pool, the script) as today |
| Voice | the sounds and the bus | the decoded sounds | the shells' `AudioBackend` as today, plus one method (section 2.3) |

What changes in each:

- **Facts**: nothing new is computed in the engine. The session reads a
  few more things the Player already has (the tally, the judgments of the
  frame), and is handed one more value before a play, the outlook
  (section 2.5).
- **Moments**: new. Today `Moment` is a bag of numbers and `tick` both
  reads it and decides; the proposal splits those. A moment is a value:
  its kind, its data, the time it was raised, its class (section 2.3),
  its sense (section 2.9), how long it stays worth saying, and, for a
  mistake, which judgment it is about (so that one mistake is told once).
- **Director**: new, and it replaces both the shared gap (`since`,
  `gated`) and `StageVoice`. It is a pure state machine over the
  moments of a frame and the clock; it returns what to start and what to
  cut, and a trace entry for every moment it saw.
- **Lines**: `Line` grows by the new moments' folders; the fallback
  chains carry compatibility (section 2.10).
- **Voice**: the announcer keeps the `SoundId` it is given, and can cut
  a sound.

### 2.3 C1: classes, and what cuts what

**The classes.** Four, from most to least urgent. A moment's class is the
game's; a pack may lower it for its own lines but never raise it
(section 2.10).

| Class | What it is for | Moments (today's lines where they exist) |
|---|---|---|
| Urgent | what the player should hear now, because it changes how they play | combo broken (`gameplay combo stopped`), last life, life critical, attack incoming, eliminated |
| Outcome | how something ended | failed, cleared, full combo, stage won, not won, drawn, match won, not won, drawn, song finished; every results line |
| Event | something happened worth telling, not urgent | life lost, attack launched, steps up and down, survivors, a trouble spot ended clean (C3), the retort (C6), match begin, stage begin, final stage |
| Remark | praise and commentary | combo milestones, the evaluation's remarks (C5, in place of `comment hot`, `good`), danger, oni |

Opening lines (ready, here we go, restart) stand outside the classes:
they are placed by the play's start as today and never cut.

**What a new moment does to the line being said.** The rule reads the
new moment's class against the class of the line speaking:

| New \ Speaking | Remark | Event | Outcome | Urgent |
|---|---|---|---|---|
| Urgent | cut | cut | wait | wait (cut by a higher order) |
| Outcome | cut | wait | wait | wait |
| Event | wait | wait | wait | wait |
| Remark | wait | wait | dropped | dropped |

- **Cut**: the line speaking fades out and the new one starts at once
  (below).
- **Wait**: the new moment waits for the voiced end of the line
  speaking, and is said then if it is still worth saying; else it is
  dropped, and the trace says why.
- **Dropped**: a Remark waits only within its short window (a
  milestone 1 s, a remark 2 s) and never behind an Outcome or an Urgent
  line. Praise said late is worse than none.
- **Within a class**, the battle's numbers (`VoicePolicy::priority`) are
  kept as an order: a higher one waiting goes before a lower one waiting;
  a strictly higher one of the same class may cut a lower one only in the
  Urgent class (attack incoming cutting life critical, for example). This
  is where `BATTLE_VOICE_V3` folds in: its priorities become class plus
  order, its windows become "worth saying until" (below), and
  `incoming_again` stays as a cooldown.
- **Moments of one frame** are taken by class, then order, then the
  time they were raised. Today a combo line decided in a frame always
  goes before the battle's lines of that frame (`tick` runs first); that
  ends.

**"Worth saying until".** Every moment carries the latest time it may
start. Proposed values (named in one policy, `voice-director-v0`):

| Moment | Worth saying until |
|---|---|
| combo broken | 0.6 s after the break |
| a combo milestone | 1.0 s after it (today's `combo_window`) |
| an evaluation remark | 2.0 s |
| a trouble spot clean | 1.5 s after the spot's end |
| the retort | 0.4 s after the praise's voiced end (section 2.9) |
| attack incoming | before its first shock comes into view (today's `battle_by`) |
| steps up and down | their boundary (today's `battle_patient`) |
| other battle lines | 1.0 s (today: no limit behind a combo line) |
| outcome lines | until the results (they are said; nothing outranks them but Urgent) |
| results lines | a queue, said in order, no limit |

The directions asked for exactly this: in a stage today a battle line
waits behind a combo or end line without limit (section 1.9, item 3).
With these values none waits without limit.

**Cooldowns**, in place of the shared gap. The shared 2 s gap mixes two
jobs: not talking over oneself, and not talking too often. The director's
"now speaking" does the first; the second becomes a cooldown per family:

| Family | Cooldown | Today |
|---|---|---|
| combo milestones | none of their own (a milestone does not come twice in 2 s) | shared 2 s gap |
| combo broken | 2.0 s, and only once the combo was at least 50 | shared 2 s gap |
| life lost | 2.0 s | shared 2 s gap |
| remarks (the evaluation, danger, oni) | 10 s since the last remark was said | `COMMENT_GAP` 10 s since any gated line |
| attack incoming | 6 s | `incoming_again` 6 s |
| the retort | 60 s and at most two a play (section 2.9) | none |

**How a cut sounds.** A fade of 60 ms (`CUT_FADE`, tuned by ear), the
new line starting at the cut's start, over the fade. Desktop's `stop_at`
fades in 5 ms, which is click-free but sounds like a tape stopped; a few
tens of milliseconds sounds like someone interrupted. The cut line's tail
goes with it: a cut is the end of that sound.

**What the voice needs.** Today the announcer drops the `SoundId`
`play_voice` returns (`say_found`). It keeps it as part of "now
speaking". Then:

- **Fading to zero with `set_volume` is enough to be heard right on both
  shells today**: desktop ramps the voice's gain in the mixer, the web
  ramps the sound's own `GainNode`.
- **A faded sound keeps costing a voice until its buffer ends.** On
  desktop it stays in the mixer's voices (`MAX_VOICES`, 64) and is mixed
  at zero; on the web its source node plays on, silent, until `onended`
  frees it. The announcer's sounds are at most a few seconds and a cut
  comes at most every few seconds, so the cost is a voice or two for a
  second or two: harmless, but untidy.
- **The smallest change** is one method on the trait with a default
  body, so that no shell or test backend has to change to build:

  ```rust
  /// Ends playing sound `id` with a linear fade of `seconds`; nothing
  /// for a sound that ended. By default a fade to silence that plays on.
  fn stop(&mut self, id: SoundId, seconds: f64) {
      self.set_volume(id, 0.0, seconds);
  }
  ```

  Desktop overrides it with its gain ramp and `stop_at` the fade's end;
  the web with its ramp and its source's `stop(now + seconds)`. Step 2
  of the build order (section 2.16) may ship with the default alone.

**Does a cut line count as said?** Proposed: yes, for its shuffle (the
bag drew it; the same take should not come straight back) and for its
family's cooldown; and the trace marks it cut, with when and by what. A
cut milestone is not raised again.

**A short urgent line against a long one.** The director does not know a
line's words but it knows its voiced length. An Urgent line is cut by
nothing but a strictly higher Urgent one, so a long one holds the voice
long. Proposed: the game measures it and the trace warns of an Urgent
take whose voiced length is over 1.5 s; the studio says so to an author
(section 2.12); nothing is refused.

**What a pack may say of its own lines** (bounded by the game, section
2.10): lower a line's class (a pack whose "combo broken" is a long
speech may make it an Event, so it never cuts); mark a take as not
praise (so it never draws a retort). Nothing else: the game keeps the
classes, the cuts, the windows and the cooldowns.

**The director's states**, for one voice:

```mermaid
stateDiagram-v2
  [*] --> Quiet
  Quiet --> Speaking: a moment is said
  Speaking --> Speaking: a moment waits (queued with its 'until')
  Speaking --> Cutting: an Urgent or Outcome moment outranks it
  Cutting --> Speaking: the fade has started, the new line starts
  Speaking --> Tail: voiced end
  Tail --> Speaking: a waiting moment still worth saying, or a new one
  Tail --> Quiet: the sound ends
  Quiet --> Quiet: a moment dropped (cooldown, no line, not worth it)
```

The next line may start over a tail as today (`voice-tail-v0`): Tail is
"not speaking" for every rule but the retort's window.

### 2.4 The combo's end, as an example of C1

The case the maintainer named. A play of one's own, combo 100 said at
0.0 s (voiced to about 1.5 s), a miss at 1.2 s, the combo was 128.

- **Today**: the break is due at 1.2 s; the shared gap was set at 0.0 s,
  so the break is dropped (`gated`, counted in `Report::dropped`). The
  player hears "100 combo" to its end and nothing of the break.
- **Proposed**: the break is an Urgent moment worth saying until 1.8 s;
  the milestone speaking is a Remark; the break cuts it (60 ms fade) and
  is said at 1.2 s. Because the milestone is praise and the break lands
  inside its voice, it is also the retort's case (section 2.9): one
  mistake, one line, the retort where the pack has one, else "combo
  broken".

### 2.5 C2, C3, C4: one player model

**What it is.** A value worked out from the kept plays (and the chart
ratings at hand), never stored as truth, always possible to make again.
It lives in `ddi-ui`'s state beside the history (proposed
`crates/ui/src/state/history/model.rs`), because the history, the
favorites and the ratings' caches are there. Versioned by name
(`player-model-v0`); a change to how it is made raises the name, and
anything kept of it is made again.

```mermaid
flowchart TB
  SU["Summaries<br/>(in memory from the start)"] --> PM
  RE["Records' timelines<br/>(read lazily, off the frame)"] --> SP
  RA["Chart ratings at hand<br/>(meter; MSD; the estimate)"] --> PM
  FA["Favorites"] --> PM
  PM["Player model<br/>per comparable key: plays, recency, trend,<br/>best, the next letter's gap;<br/>the player's level on each scale"]
  SP["Trouble spots<br/>per chart (C3)"]
  PM --> OU
  SP --> OU
  OU["Outlook: one chart, one ruleset,<br/>made before the play"] --> SE["Session: moments"]
  PM --> SS["Song select: its comment (C4)"]
  PM -.-> ST["A stats screen, later"]
```

**Comparable plays.** As the history already means it (survey, section
3): the same digest, the same `RulesetKey::best_key()`, the same assist,
counting (not autoplayed, not quit). Turn and shuffle are not in the key,
and the model does not need them: everything it reads is by time, not by
lane. Two additions: a quit's timeline counts for trouble spots up to the
quit (the player met those parts; open choice O8), and a failed play's
accuracy is not averaged with finished ones (it stops early and its
remaining notes are unjudged): a fail counts as a fail.

**What it holds.**

| For | It holds | Made from |
|---|---|---|
| a chart (comparable key) | plays, the last played, plays since the best last improved, the recent accuracies (the last five), the best, its gap to the next letter | summaries |
| the player, on each scale | the level they play comfortably at: on the song's meter, on MSD's overall where it is rated, on the estimate's level where it is rated (and, if the maintainer agrees, on the estimate's CPU levels) | summaries and the ratings at hand |
| a chart | its trouble spots | records' timelines |
| a song | favorite or not; plays over all its charts | favorites, summaries |

**The next letter's gap.** The directions point to `next-hint-v1`, but
`next_hint` needs the combo's course (`Results::course`), which no play
keeps (survey, section 1). It can be had for the best play by judging its
log again off the frame (the reworker's way, a fraction of a millisecond
for a chart), or the model can use the plain gap between the best's
percent and the next letter's floor. Proposed for v0: the plain gap,
which is enough to say "close"; `next_hint` from the best's log later,
for words like "a full combo gets you there" (open choice O10).

**Where and when it is computed.** Never in a play, never on the start's
path. From the summaries, on the thread or the turns the history already
uses, after the history is loaded, and again after each kept play (it is
small: a pass over summaries in memory). Trouble spots need records, read
lazily: they are worked out for a chart when it is chosen on song select,
off the frame (desktop's history thread; the web's IndexedDB reads are
already asynchronous), kept in memory for the session by digest. If they
are not ready when the play starts, the play has none and says nothing of
them.

**The outlook.** What a play is handed, once, before it starts (as
`Prior` is today; it may replace `Prior`, which it contains): the
chart's plays and best, the expected accuracy (C2, or none), the stretch
(below), the trouble spots as song-time spans (C3), the best's pace at
each part (C5, section 2.6), and whether the song is a favorite. It never
changes during the play. A play with no outlook (a replay, calibration, a
stage, the studio, the CPU) has none of the moments that need one.

#### C2: how much of a stretch a chart is for this player

The proposal has two scales: one needs nothing from the maintainer's
crates, the other waits for his answer.

**Without his crates (v0).** The player's level on a scale is where
their results on that scale's charts fall from comfortable to hard:

1. For each scale a chart has (the song's meter always; MSD's overall
   where the chart is rated under MSD; the estimate's level where rated
   under the estimate), take the player's recent counting, finished,
   unassisted plays under the same ruleset basis (DDI and its Timing
   difficulty; others by their own key), their best accuracy per chart.
2. Fit, per scale, the level at which their accuracy crosses a
   comfortable line (90% under DDI, about an S) and a hard line (75%,
   an A's floor), a robust fit over the last 50 charts (a median per
   level, then interpolated; the details for the build).
3. For a chart: if it has comparable plays, its own recent accuracy and
   fails decide; else its rating on the best scale it has, against the
   player's levels on that scale.
4. **Stretch**, a few states: Unknown (fewer than five charts played on
   that scale and none of this one), Comfortable, Fair, A stretch, Out of
   reach (they failed it, or the chart is two levels past their hard
   line).

MSD's `ssr` is not used: it rates a score by Etterna's Wife accuracy,
which the game does not compute (survey, section 8); MSD's overall is
used as a level number like the meter, nothing more.

**With his crates (if he agrees).** `ddi_rating::estimate`'s `means` (for
each CPU level 1 to 10, the expected Accuracy and eight skill costs) is
computed and then dropped by `ChartEstimate::from_rating_json` (the
profile is made from it, `manifest.rs:matched_profile`). Kept, it would
place a player: on each rated chart, the CPU level whose expected
Accuracy matches theirs; across charts, a robust median of those; for a
new chart, its expected Accuracy at the player's level. Its limits, which
the model would respect: original dance-single charts in its domains;
its basis is DDI Normal Practice at 1x, so only plays under DDI Normal
(Practice on or off, they share bests), unassisted, place a player
directly; the CPU scale was fitted to targets, not to people. Whether to
keep `means`, and where, is his question (section 2.14), never a step of
this plan.

**Moments it gives** (song select, C4): a stretch, comfortable, in
place of `select music comment hard`, which reads the meter
against a fixed 10. With the stretch Unknown, today's rule stays.

#### C3: trouble spots

**Parts.** A solo play has no battle plan, but the plan's checkpoints are
a function of the chart alone: `ddi_battle_plan::checkpoints(song, chart,
rules)` every `checkpoint_beats` (4) beats. `ddi-ui` and `ddi-session`
already depend on `ddi-battle-plan`, so a solo chart is cut into
four-beat parts by the same code, read-only. Four beats is too short a
span to tell (two seconds at 120 BPM), so a spot is a run of parts:

- **A part's errors**, per play: the misses, W5s, holds let go and mines
  in it (a judgment placed by its note's time, the event's time less its
  offset, in the song's seconds less the play's `song_offset`, so plays
  under different song offsets agree). W4s are not errors (open choice
  O9). A part's rate is its errors over its notes.
- **A trouble part**: one reached by at least three comparable plays,
  with an error in at least two of the last three that reached it, and a
  rate at least twice the player's own mean part rate on this chart (so a
  hard chart does not make every part a spot).
- **A spot**: two or more trouble parts in a row, joined across one
  clean part, at most 16 beats; at most three spots a chart, the worst
  first.

**Invalidation.** Nothing is kept that cannot be made again: spots are
worked out per digest per session, again after a new play of that chart
is kept, and again when `player-model-v0` changes. A changed chart has a
new digest and no spots. A re-judged play's timeline is as it was played;
that is right for spots, which are about what the player met.

**Moments.** Raised at a spot's end: **spot clean** (no error inside it),
an Event of praise; a stronger **spot clean, first time** when no kept
play ever went through it clean. Before a spot: nothing (open choice O7:
a warning before it is the most useful and the most distracting line of
all; recommended not in v0). A spot failed: nothing (no line rubs a
known weakness in).

#### C4: song select

**Moments** when a chart is started, each a candidate; the director says
one, the first that applies in this order:

1. **Chasing**: the chart's comparable plays are at least three in the
   last 30 days, the best has not improved in the last three, and the
   next letter is close (its gap at most 3 points of percent) or the
   stretch is Fair or A stretch.
2. **Favorite**: the song is a favorite (any of its charts; favorites are
   by song, bests by chart).
3. **A stretch** / **comfortable** (C2), where the
   stretch is known.
4. Today's four in their order: repeat, new, hard (meter 10 or more,
   only where the stretch is Unknown), general.

**When.** Today `comment()` decides only when a chart is started (Enter
or Start). Proposed: keep it there in v0. Said on resting on a song, the
lines would compete with the preview's music, the intro and the
browsing: a list scrolled through changes song several times a second,
so a rest line needs a dwell (at least `MENU_WAIT`, 1.5 s), once per song
a session, and a cooldown (20 s) to stay tolerable, and even then it is
the chattiest place in the game. That is open choice O6.

**Chatter.** At a start there is one line already, and the new ones only
choose which. Nothing is added.

### 2.6 C5: a hidden evaluation

**What it measures.** Three numbers, all from what the Player has, each a
few operations a frame:

- **Accuracy so far**: points over the most of the notes judged so far.
  DDI's `DdiScoreView::accuracy` divides by the whole chart's most, so it
  climbs from zero; the tally and the public constants (`TAP_POINTS`,
  `MOST_TAP_POINTS`, `UNIT_POINTS`) give the judged-so-far one cheaply.
- **The recent trend**: the same over the last eight bars, kept as the
  ladder keeps its share of taps in the three best tiers
  (`Player::best_taps`, by bars), but for points. Measured, never
  stored.
- **Against what**: the outlook's expectation (C2, or the chart's own
  recent accuracy), else the best's pace (below), else nothing, and then
  fixed bands only.

**The best's pace without the ghost.** The ghost's lead exists only when
the ghost is on (it judges a second Player). The best play's timeline is
kept, so the outlook can carry the best's points at each four-beat part,
made before the play; the evaluation compares the play's points at each
part boundary with it. Nothing runs beside the play.

**States**, a few, with hysteresis so they do not flap:

| State | Means | Entered when |
|---|---|---|
| Rough | well below what is expected (or under 60% with no expectation) | the trend has been below for two bars, by at least 3 points |
| Even | about as expected | otherwise |
| Strong | above it | the trend above for two bars, by at least 2 points |
| On fire | far above it, or 98% and up | the same, by at least 5, or absolute |

A state is left only after two bars the other way, and the director
keeps the Remark cooldown (10 s), so a play hears at most one remark in
ten seconds and only when something changed, or every 20 s of no change
(today's heartbeat, `COMMENT_GAP`, made slower).

**Which lines it takes over.** Under DDI: `gameplay comment hot` and
`gameplay comment good`, which today read life (`comment hot` is "no loss
lately", survey section 6). They become the evaluation's remarks: Strong
and On fire say `comment hot` (and new folders, where a pack has them),
Even says `comment good`, Rough says a new folder, or nothing (never
`comment danger`, which is about failing). **What stays**: `comment
danger` (life under 20%), `life lost`, `last life`, `comment oni`, and in
a stage `life critical`: the real danger of failing is the life's to
tell. Other rulesets keep today's comments in v0.

**In a battle stage**: off in v0. A stage's rules are the room's, its
chart may be another rung of a ladder, and its voice is the battle's. A
stage's own lines already tell what matters there.

### 2.7 Determinism, replays, rooms, privacy

- **The same play told the same.** The outlook is fixed before the play;
  moments are functions of the judged state; the director is a pure
  function of moments and the clock; the takes are drawn from seeded
  bags (`Bags::new(seed)`, as today). Given the same log, outlook and
  seed, the same moments, decisions and takes. The clock is the host's
  `now`, as today, so a frame's timing may move a decision by a frame;
  the director's tests run it on a fake clock.
- **Nothing feeds judging.** The announcer is never in the log.
- **Replays**: no outlook (the history as it was when the play was played
  is not kept). A replay speaks as today plus the evaluation against
  fixed bands and the retort. Open choice O11: rebuild the outlook from
  plays before the replay's time.
- **A watched stage**: the battle's lines only, as today.
- **Rooms**: nothing of the model or the trace goes to a room; the room's
  protocol and its model revision do not change.
- **Privacy**: the model is local, made from local plays; the trace
  names songs by library id and lines by folder, as the logging's rule
  asks (`docs/plans/logging.md`, "What a record carries").

### 2.8 One director for every place

| Place | Moments | Today | Proposed |
|---|---|---|---|
| a play of one's own | combo, break, life, evaluation, spots, retort, ending | 5.1's gap | the director |
| a battle stage | the battle's, steps, combo, break, ending, retort | `BATTLE_VOICE_V3` | the director, `BATTLE_VOICE_V3`'s numbers as class, order and windows |
| the results | the results' lines in order, the cheer | a sequence | the director's queue: nothing cuts, nothing is dropped |
| song select | intro, the comment | `MenuVoice`, waits for the sound | the director, with one rule added: the start's comment cuts the intro |

### 2.9 C6: senses, now speaking, the retort

**A sense on each moment.** Praise, bad news or neutral; the line
inherits its moment's sense, and the take its line's.

| Sense | Moments |
|---|---|
| Praise | combo milestones, the evaluation's Strong and On fire, spot clean, full combo, cleared, stage won, match won, new record, first clear, the high grades |
| Bad news | combo broken, life lost, last life, danger, life critical, eliminated, failed, the evaluation's Rough, attack incoming, stage and match not won |
| Neutral | everything else: ready, here we go, the evaluation's Even, song finished, steps, match and stage begin, the song select comments but chasing (praise) |

A pack's script may mark a take as neutral when its words are not praise
(a sarcastic take of a milestone), so that it draws no retort; nothing
else (open choice O3).

**Now speaking** is the director's state: the moment, the line, its
sense and class, when it started, its voiced end and its sound's end (as
`voiced_length` gives them today), the `SoundId`.

**The retort.** A moment raised when a mistake lands while a praise line
is voiced (between its start and its voiced end) or within 0.4 s after
(`RETORT_AFTER`, open choice O5).

- **A mistake** is what makes combo broken (a miss, a hold let go, a mine
  under a ruleset that breaks the combo), and under DDI also a life lost
  of 10 or more, whatever the combo was.
- **One mistake, one line.** The mistake's judgment is the moment's
  subject. When a mistake raises both combo broken and the retort, the
  director keeps one: the retort where the pack has it and it is not in
  its cooldown, else combo broken. The trace says the other was "told by"
  the one kept.
- **It cuts.** The retort is an Event, but it is the one Event that cuts
  a line: the line it answers. Its timing is the joke; a retort after the
  praise's end lands half a second after the player knew. Open choice O4
  is to let the praise finish and follow it.
- **How often.** At most once in 60 s and twice a play; never in the
  first 10 s of a play; in a stage only against the player's own praise
  (a combo line), never a battle line.
- **A pack without the line**: combo broken where it is due, else
  nothing. Never a fallback to another line of bad news.

```mermaid
sequenceDiagram
  participant P as Play (facts)
  participant M as Moments
  participant D as Director
  participant V as Voice
  P->>M: combo 100
  M->>D: milestone (Remark, praise)
  D->>V: say "100 combo" (until voiced end 1.5 s)
  P->>M: miss at 1.2 s (combo was 128)
  M->>D: combo broken (Urgent) and retort (subject: the same miss)
  D->>D: one mistake: keep the retort, mark combo broken "told by"
  D->>V: cut "100 combo" (60 ms fade)
  D->>V: say the retort
```

**The mirror** (bad news said as the player recovers). Within the two
seconds of a bad news line, a recovery cannot be known: one good
judgment is not a recovery. It is a different moment, a comeback: after
a bad news line, the evaluation climbing back to Even or better within
20 s. Recommended: not in v0, then as an Event of praise if testing
wants it (open choice O12).

### 2.10 The script and compatibility

**The rule stays**: Lua runs once, at load, and leaves plain tables;
nothing of Lua runs in a play (`script.rs`, its limits as today).

**StepMania-family packs.** A new moment a pack lacks falls back through
`Line`'s chains in Rust, as fallbacks work today, to an older line that
means the same, or to nothing:

| New moment | Falls back to |
|---|---|
| combo broken | `gameplay combo stopped` (it is today's folder; no new folder needed) |
| the evaluation's Strong, On fire | `gameplay comment hot` |
| the evaluation's Even | `gameplay comment good` |
| the evaluation's Rough | nothing |
| spot clean, spot clean first time | nothing |
| the retort | nothing (combo broken where it is due) |
| chasing, favorite, stretch, comfortable | `select music comment general` (chasing: `repeat` when it applies) |

The directions suggest carrying compatibility in a script the game ships
rather than in fallbacks. Examined: the chains already exist, are tested,
and cost nothing at load; a shipped script would run Lua for every pack,
and the studio's export would have to reproduce it. Recommended: chains
for compatibility, the script surface for a pack that opts in (open
choice O2).

**What a pack's script may add** (a sketch, in the same surface):

```lua
local pack = Announcer.pack()
-- A take for a new moment, with a condition from a fixed vocabulary.
pack:take("en/combo broken/big.ogg", {
  events = { "gameplay combo broken" },
  when = { combo_at_least = 200 },
})
-- A take that is not praise, so a mistake under it draws no retort.
pack:take("en/gameplay 100 combo/sure.ogg", { sense = "neutral" })
-- A line made less urgent: it never cuts.
pack:line("gameplay combo broken", { class = "event" })
return pack
```

- `when`: conditions over the moment's data, from a fixed vocabulary the
  game documents (combo, the combo it broke at, life band, the
  evaluation's state, stretch, plays, favorite), evaluated by Rust when
  the moment is told. A take whose condition fails is not drawn; a line
  left with none falls back.
- `sense`: only `neutral`, on a take of a praise line.
- `class`: only lower than the moment's.
- **Today's scripts keep working**: `pack:take`, `tag`, `languages` and
  `Announcer.*` are unchanged; a script that says nothing of the new
  keys gets the defaults.
- **The studio's export** writes the plain layout where it says it all,
  else the script with the new keys where the author set them, read back
  through the pool before it is offered (`Draft::check`), as today.

### 2.11 Seeing it: the trace

Every moment the director sees leaves an entry: raised at, kind, class,
sense, worth-until, subject, and its outcome:

- said (at, take, voiced end), waited (until), cut (at, by what);
- dropped, with why: its cooldown (which, until when), outranked (by
  what speaking), no longer worth saying, the pack has no line, its sound
  not decoded yet, not for this purpose (a replay's, a stage's), told by
  another moment (the same mistake).

The trace replaces `Report` (its `spoken`, `ends`, `dropped`, `missing`
are views of it), so there is one record and not two. It is a ring of the
last 256 entries a voice. It is read by:

- tests: golden traces of the worked timelines of part 1 and section 2.4;
- the web's `__DDI_DEBUG.announcer.trace`; desktop's log at `debug`
  under `ddi::announcer` (`DDI_LOG=ddi::announcer=debug`);
- the debug overlay, one line: now speaking, the last decision and why;
- the studio's scene director (`SaidWords::next`), which reads `Report`
  today.

### 2.12 What each new moment owes the studio

As every line does today (section 1.8), plus what the new layers need:

| Moment | Its scene | Placeholder example |
|---|---|---|
| combo broken | today's `combo stopped` scene | today's |
| the retort | a staged play: a milestone said, a miss placed inside its voice (the scene needs the director, so the studio runs it) | synthetic, plainly a placeholder |
| the evaluation's states | a staged play judged to the state's accuracy, its outlook given an expectation | synthetic |
| spot clean, first time | a staged play with an outlook made for the scene: one spot on Beatucada Medium, its notes judged clean | synthetic |
| chasing, favorite, stretch, comfortable | song select's data shaped as today's comments are (`scene.rs:menu`): a favorite song, made-up bests with plays, a rating against made-up levels | synthetic |

Each also owes its `Line` variant, name and "when" in every language,
its place in the draft's list, its entry in `examples.toml` (synthetic,
never a line to ship) and in `docs/announcer-lines.md`. The studio also
shows, per line, its class and sense, and warns of an Urgent take whose
voiced length is over 1.5 s.

### 2.13 Open choices

Each with a recommendation and what it costs. None is decided.

| # | Choice | Recommendation | Cost |
|---|---|---|---|
| O1 | Four classes as in 2.3, or numeric priorities everywhere as `BATTLE_VOICE_V3` has | classes, with the battle's numbers as an order inside them | the battle's numbers keep a second meaning |
| O2 | Compatibility by `Line`'s chains in Rust, or by a script the game ships | chains | a pack wanting other fallbacks must script them |
| O3 | Whether a pack may set a take's sense | only to neutral, on a praise take | a pack cannot invent new ironies |
| O4 | The retort cuts the praise, or follows its voiced end | cuts | a cut sounds abrupt in some packs; tuned by `CUT_FADE` |
| O5 | The retort's window after the praise's voiced end | 0.4 s | a miss in the tail draws a retort only just after |
| O6 | Song select's lines on a start only, or on resting on a song too | start only | C4's lines heard less often |
| O7 | A line before a trouble spot | none in v0 | the most useful line is left out at first |
| O8 | A quit's timeline in trouble spots | yes, up to the quit | a quit for another reason (a call) counts its last part |
| O9 | W4s as errors for spots | no | a player whose trouble is W4s has no spots |
| O10 | The next letter's gap: plain, or `next_hint` from the best's log | plain in v0 | "close" without saying how |
| O11 | A replay's outlook rebuilt from earlier plays | no | replays say less than the play did |
| O12 | The mirror (a comeback after bad news) | later, as its own moment | none now |
| O13 | Battle lines may cut milestones in a stage (Event over Remark is "wait" in 2.3) | no: wait, within 1 s | a battle line may be dropped for a milestone, as today |
| O14 | Under DDI, `comment hot` and `good` move to the evaluation at once, or as an option | at once, in its step | a pack's hot line now means "playing above yourself" |
| O15 | The evaluation in a battle stage | off | a stage has no remarks of the play's accuracy |
| O16 | A pack lowering a line's class | yes | a pack can make combo broken quiet |
| O17 | D2's way (round AV5): a results line past the bound (3 s) over the play's end line cuts it, waits, or is dropped | cut | a long end line faded mid-word |
| O18 | After a skip (D3): the landing's lines all, the first, or none | the first | a record or a full combo unsaid after an impatient press |
| O19 | Results lines a landing says, the cheer apart (part of 2.21's proposal) | every one: under the lamp then the grade the results talk at most about 7.5 s after the landing (round AV6); two would keep the lamp's and the grade's | at most four lines after a wheel of up to 5 s |
| O20 | Under the lamp then the grade (round AV6): the play's end line and the lamp's line would both say a full combo; the end says only cleared and the full combo waits for the lamp's line, both say it, or the results leave the lamp's line out | the lamp waits | a full combo unsaid for 3 to 6 s after the last note |
| O21 | Under DDI, the results' order (round AV6): the lamp's line then the grade's (the maintainer's proposal), or the grade's first with the full combo left to the end line (round AV5's) | the lamp then the grade | one line more on the results |

### 2.14 Questions for the maintainer

About his ratings crates (asked, never planned as steps):

1. May `ChartEstimate` keep `means` (or its Accuracy column alone, 10
   numbers a chart) where the estimate is cached (`ddi.estimate.v1`),
   so the player model can place a player on the CPU scale? Or would he
   rather the crate offered a "level for this Accuracy on this chart"
   itself?
2. Its basis is DDI Normal Practice at 1x: is there a conversion he
   trusts for plays on Easy or Hard timing, or should the model place
   only Normal plays?
3. The CPU scale was fitted to targets, not to people. Is it right to
   read a person's level on it at all, or should the model stay on the
   meter and the estimate's 1 to 19 level until it is measured against
   people?
4. The model would want the estimate for charts the player plays even
   while Chart ratings shows MSD or the song's own. Should the estimate
   be made in the background whatever source is shown (it is about
   2.7 ms a chart in a worker)?
5. For C3, a chart's own hard places (where the estimate or MSD find the
   most demand) could stand in for a player's spots before they have
   plays. Does he want either crate to return a per-part difficulty
   later?

Found while mapping (section 1), for him to decide:

6. `evaluation aaaaa` is never raised (no DDI grade maps to it), and
   `evaluation f` is heard only as `e`'s fallback. Should either map to
   something, or leave the list?
7. Song select's comment and the results' `Prior` read different bests
   under an assist (`best_of` and `best_of_play` differ in the assist
   key), so a chart may be "new" on song select and a "new record" on
   the results, or not. Which is meant?
8. The doc comment of `Announcer::battle` ("never delayed") and the test
   name `a_battle_line_speaks_over_less_and_never_waits` say what the
   code does not (section 1.9, item 3). Left as they are, for him.

### 2.15 Where the directions needed care

- **"A fast fade to zero by gain ramp may be enough"**: it is enough to
  be heard right; it keeps a voice alive until the buffer ends on both
  shells (section 2.3). The default-bodied `stop` covers both.
- **"Replace the shared gap with something that says why"**: yes, but
  the gap did two jobs; the 10 s comment cadence is a cooldown of its
  own, kept (section 2.3).
- **"`next-hint` gives the smallest step to the next letter"**: only at
  the results, with the play's course, which no kept play has (section
  2.5).
- **"Four-beat checkpoints as parts"**: the right unit, too short a span
  to tell; spots join them (section 2.5).
- **"Pace against the best is the ghost's"**: only with the ghost on;
  the best's timeline gives a pace at each part without it (section
  2.6).
- **"A shipped script for compatibility"**: weighed against the chains
  in section 2.10.

### 2.16 The build order

Each step ships alone and can be heard and tested by the maintainer.

0. **The core and its study, unwired** (round AV2, built): the
   director as `ddi-voice-director` (`voice-director-v0`, provisional),
   its trace, golden traces of the worked timelines, and the study page
   of section 2.18, which the maintainer iterates on before anything in
   the game calls the core. Today's announcer is unchanged.
1. **The trace and "now speaking"**, no change to what is said: the
   `SoundId` kept, the trace in place of `Report`, golden traces of part
   1's timelines, `__DDI_DEBUG.announcer.trace`, the overlay's line.
2. **The director and C1**: classes, cuts, "worth saying until",
   cooldowns; `voice-director-v0` in place of the shared gap and of
   `StageVoice`; combo broken cuts praise; the trait's `stop` with its
   default body, then the shells' own. Heard: breaks said, battle lines
   that waited without limit now dropped after 1 s.
3. **Senses and the retort (C6)**: the senses table, the new folder, its
   scene and placeholder example; silent in packs without it.
4. **The evaluation against fixed bands (C5)**: accuracy so far and the
   trend; under DDI, `comment hot` and `good` move to it. Needs no model.
5. **The player model v0 and song select (C2, C4)**: from summaries
   alone: plays, recency, the chase, the stretch on the meter (and MSD
   and the estimate's level where rated); song select's new comments; the
   outlook replaces `Prior`; the evaluation compares with the
   expectation and the best's pace.
6. **Trouble spots (C3)**: records read off the frame when a chart is
   chosen; four-beat parts; spot clean.
7. **The script's new keys**: `when`, `sense`, `class`, the studio's
   export and checks.
8. **If the maintainer agrees**: the estimate's `means` for a level on
   the CPU scale (section 2.14).

### 2.17 The riskiest part

The player model's judgments in C2 and C5: they say something about the
player, and a wrong one (calling a chart comfortable when they fail it, or
"rough" on a good play by a new player) is worse than silence. With few
plays every estimate is noise, and the absolute scales were never
measured against people. That is why the proposal keeps Unknown as a
state that says nothing, ships the evaluation against fixed bands before
it compares with anything (step 4 before step 5), and makes every number
a named, versioned value with a trace to tune it by.

### 2.18 The visualizer (round AV2)

The maintainer, 2026-12-13: "That seems good, but this model can easily
get complex to predict, so it would be ideal if we can build a
visualizer that encompasses the state-changes, priority, etc, and makes
it possible to see how and when each announcer line can be played. Such
a visualizer could also help announcer-pack authors if we bundle it in
the announcer studio, although I want to iterate and review it before we
make it available. Does that make sense?"

And on 2026-12-14, having seen the map page: "Oh, I hadn't seen the
annoucer-map page. It's a great start. Some details: it would be great
to see how a given pack is expected to play out, the cut-offs should
also have some sort of quick transition that avoids a hard cutoff of the
audio, and visualization-wise ideally we'd have some sort of branching
and state-machine, so that it's possible to see which line even (and the
pool of lines it picks from) would play at each step during every type
of play."

#### It runs the real core

The rules are subtle enough that a second copy would drift from the
first, so the page restates none of them. The director is
`crates/voice-director/` (`ddi-voice-director`, serde only, pure, no
clock and no I/O): moments in, at their times, a pack's lines and their
takes' lengths, and rules; out come the commands a voice would get
(`Start`, `Fade`), one trace entry for each moment with its steps and
English words for each, and the director's state after every change.
Every number and every open choice that is the director's is rules data
with the draft's recommendation (`Rules::default()`). The study crate,
`tools/announcer-design/director/study/` (`ddi-director-study`, never
packaged), compiles that core to wasm with the library's own pack
reading (its scan, its `announcer.ini`, its `announcer.lua` run on the
sandboxed Lua, its pool resolved per language, `voice-tail-v0` for a
sound's voiced end), so a pack picked in the page is read exactly as the
game reads it. Native tests and the page run the same twelve scenarios
and must give the same trace, byte for byte.

A thin piece of the study (`study.rs`) turns written happenings (a hit,
a miss, a life lost, a battle event…) into moments. Its scenarios are
scripted: nothing in the page is a real play, and the moments the draft
proposes (the evaluation's remarks, spot clean, the retort's mistake
marker) have no maker in the game yet; the page marks them `draft`.

#### What it shows

- A timeline: the happenings (dragged, added and removed, the trace
  remade at once), the phases (a play's course and the evaluation's
  band), the moments in a row a class, each marked by its fate (said,
  waited then said, said then cut, dropped, told by another, noted), the
  voice (each sound's voiced part, its tail fainter, a cut drawn as its
  fade's slope), what waits and until when, and the cooldowns.
- Under the cursor: what is speaking (its sense and voiced end), what is
  fading, what waits with its deadline, each cooldown's remainder, the
  retort's budget, the director's own states (quiet, speaking, tail,
  fading, with the count waiting) lit as they are, and the selected
  moment's steps in the core's words.
- The rules: the class table, the cuts' fades, the cooldowns, the
  retort, the open choices that are the director's (O3, O4, O5, O13,
  O15, O16 and section 2.8's comment over the intro), each kind's class,
  order and worth; a changed value marked with its reset; two sets side
  by side.
- A graph for each type of play (an own play, a battle stage, the
  results, song select, a replay, a watched stage, calibration, a
  playtest): its phases, the moments raised in each with their
  conditions, class, sense and line, that line's pool in the chosen pack
  (or its fallback, or silence), and what the director may do with it.
  It is laid out from data the core exposes (`ddi_voice_director::plays`,
  the rules' table and places), so a changed rule changes the graph;
  proposed branches are dashed. A selected moment lights its phase, its
  branch and the take drawn; a branch lists every scenario's moments
  that took it.
- The lines: for each kind, whether it can ever be said here and when,
  and how often it was raised, said, cut, late or dropped in the
  scenario, and why.
- The pack: the built-in pack in each language and mixed, a plain
  StepMania-layout pack, a folder picked in the page (read in the page
  only, nothing uploaded; lengths decoded there, else assumed and said
  so), and an editable copy (lines removed or added, lengths, a line's
  class under O16, a take neutral under O3).
- Play: the scenario through the pack's own sounds with the commands'
  fades, the context made in the press, the volume low; a short tone
  where a line has no sound.

#### A cut is never a hard cut

The draft's `CUT_FADE` (section 2.9) said a cut fades, but not how the
next line is timed against the fade, nor that a quit or a restart fades
too. In the core every stop is a `Fade` of at least `MIN_FADE` (5 ms):
`Rules::cut` (fade 60 ms, linear, the next line at the fade's start) for
a cut, `Rules::stop` (the same) for a quit or a restart, the fade's
length, shape (linear, equal power, exponential) and the next line's
start (`next_after`: 0 over the fade, the fade's length as it ends, more
a gap) all rules, provisional, for the maintainer to hear. Today, a
quit, a restart, an interruption or a watched stage left calls
`stop_all`: desktop's mixer fades every sound, the voice bus too, over
5 ms; the web's `stop_all` stops each source at once, with no fade.

#### Bundling it into the studio, later

Not done, and not to be done before the maintainer has iterated on the
page. What it would take: the director wired into the game first (step
2), so the studio shows what the game would do; the page's views made
as the studio's screens (canvas, the UI core, every word a message in
every language) rather than an HTML page; the studio's draft as the
pack (its takes, its tags and the script it exports); and the
scenarios drawn from the studio's own scenes rather than written ones.
What his iteration should settle first: the views worth keeping, the
words a pack author reads (the trace's are a developer's), which rules
an author may see or change (none of the director's are a pack's but
O3 and O16), and O1 to O16 themselves.

#### Found while building it

- Openings (ready, here we go, restart) needed a class above the four
  of section 2.3, which nothing cuts and everything waits behind.
- Places beyond the four of section 2.8 (a replay, a watched stage,
  calibration, a playtest) needed rules of their own: what each tells.
- Within one frame, moments are taken by class, then order; the draft
  left that and ties unsaid. A window's end at the same instant as the
  voice freeing is decided for the waiting moment's expiry first.
- The retort's draft says one mistake draws one retort, not how many in
  one frame: the core takes at most one a frame.


### 2.19 The new lines' sheets, and provisional texts (round AV3)

The maintainer, 2026-12-14: "I think it's taking a good shape. The graph
seems pretty good. I don't understand the rules tab very well yet, it's
a lot of info to take in and reason about. Now, I think we could add
provisional lines to the built-in Mr. Clank pack and generate the new
lines, just to have some examples, I'll eventually re-write all the
lines myself but it's going to be really important that I understand
exactly the situation that triggers each line so the text can be
right."

**A sheet for every line.** The study's Lines tab lists every line,
today's and the draft's, grouped by where it is said, and shows its
sheet: when it is said (today's condition read again from the code,
with its numbers; the draft's marked proposed, its open parameters
named), what the player just did or saw and what its text may not
assume, how late it can be heard, what may be heard just before it,
what it cuts and what cuts it, how often, where, its fallback, and a
scenario that shows it (Show me). The hand-written part of each is
`tools/announcer-design/director/study/src/sheets.rs`; the rest is made
from the rules and the lines' catalog, so a changed rule changes the
sheet. The new lines' sheets follow, made by `cargo run -p
ddi-director-study --bin sheets -- --write`, which also writes them as
the comments above the lines in `tools/announcer-design/pack.toml`; the
study's tests fail where either is not what the sheets say now.

**Provisional texts.** For the draft's eleven new lines, two or three
English texts each for the built-in voice (Mr. Clank), in
`pack.toml`'s `[[provisional]]` entries: placeholders, to be rewritten.
The Japanese voice has none. They are not bundled: the game's scan
reads a folder it does not know as no line, and the built-in pack's
script then fails and is refused whole, so a bundled sound of a new
line would change what every player hears (the script's tags and
weights lost). `kokoro.py pack` skips them; `uv run
tools/announcer-design/kokoro.py --out target/announcer-director/kokoro
pack --provisional` makes them under `target/`, as a pack of their own
named "Mr. Clank provisional", and `cargo run -p ddi-director-study
--bin pack` then hands them to the study, which plays them as the
built-in pack's lines for the new moments (their texts alone, with
assumed lengths, where they are not made yet).

<!-- sheets:begin (made by the study's `sheets --write`; edit the sheets, not this) -->

#### The retort (proposed)

Line: `gameplay retort`.

**Said when**: Proposed, not in the game yet: Raised by the director
when a mistake (what breaks the combo; under DDI also a life loss of 10
or more) lands while a praise line is being said, or up to 0.4 s after
its voice ends (O5). Where it is due and the pack has it, it is said
instead of combo stopped (one mistake, one line). It cuts the praise
line (O4: recommended), with the cut's fade.

**What the player just did or saw**: They made a mistake just as the
announcer was praising them; that praise line has just been cut short,
maybe mid-word.

**It may not assume**:

- Which praise it answers: a milestone, a strong remark, a spot clean, a
  full combo line.
- What the mistake was (a miss, a hold let go, a mine).
- That the combo was long, or broken at all (a life lost under DDI draws
  it too).
- That the praise line was heard to its end: it was cut, or had just
  ended.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, as long as it takes.

**What may be heard just before it**: Always a praise line, cut short or
just ended.

**What it cuts, and what cuts it**:

- It cuts the praise line it answers (a 60 ms straight fade, the new
  line starting as the fade starts; O4).
- Under the draft's director it may be cut by urgent lines (a 60 ms
  straight fade, the new line starting as the fade starts), and by a
  quit or a restart (a 60 ms straight fade). Its text should make sense
  cut short.

**How often**: At most 2 a play, at least 60 s apart, never in a play's
first 10 s.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Event, neutral.

**If a pack lacks it**: gameplay retort: nothing in its place; silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Spoke too soon!"
- "Ah, I jinxed it!"
- "Well, it was nice while it lasted."

**Show me**: the study's scenario `draft-retort`.

#### Trouble spot ended clean (proposed)

Line: `gameplay spot clean`.

**Said when**: Proposed, not in the game yet: At the end of a trouble
spot of this chart with no error inside it (a miss, a W5, a hold let go,
a mine). A four-beat part is a trouble part where at least three kept
plays reached it, two of the last three that did had an error in it, and
its error rate is at least twice the player's mean part rate on this
chart. A spot is two or more trouble parts in a row (joined across one
clean part), at most 16 beats; at most three spots a chart. Nothing is
said before a spot (O7) nor for a spot failed. Open: O7, O8 (a quit's
plays counted), O9 (W4s not errors), and every number here.

**What the player just did or saw**: They have just played cleanly
through a part of this chart where they usually make mistakes. The
screen does not mark the part.

**It may not assume**:

- Which part it was, or that the player knows it was a known trouble
  spot: never name it.
- That it was the hardest part of the chart.
- A full combo, or that the rest of the play went well.
- That it is the first time (that is spot clean first's).

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, up to 1.5 s after it is raised, then it is dropped.

**What may be heard just before it**: The end of any line it waited
behind.

**What it cuts, and what cuts it**: Under the draft's director it may be
cut by urgent lines and the retort, where a mistake lands while it is
said (a 60 ms straight fade, the new line starting as the fade starts),
and by a quit or a restart (a 60 ms straight fade). Its text should make
sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Event, praise.

**If a pack lacks it**: gameplay spot clean: nothing in its place;
silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Through that tricky part, clean!"
- "Smooth through the hard bit!"
- "That part went right!"

**Show me**: the study's scenario `show-spots`.

#### Trouble spot clean for the first time (proposed)

Line: `gameplay spot clean first`.

**Said when**: Proposed, not in the game yet: As spot clean, when no
kept play ever went through this spot clean. Open: as spot clean's.

**What the player just did or saw**: For the first time in their kept
plays, they got through a part of this chart that always tripped them.

**It may not assume**:

- Which part it was: never name it.
- That they cleared the chart, or will.
- How many tries it took.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, up to 1.5 s after it is raised, then it is dropped.

**What may be heard just before it**: The end of any line it waited
behind.

**What it cuts, and what cuts it**: Under the draft's director it may be
cut by urgent lines and the retort, where a mistake lands while it is
said (a 60 ms straight fade, the new line starting as the fade starts),
and by a quit or a restart (a 60 ms straight fade). Its text should make
sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Event, praise.

**If a pack lacks it**: gameplay spot clean first: gameplay spot clean,
then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "First time clean through there!"
- "You finally got that part!"
- "That part's never gone that well!"

**Show me**: the study's scenario `show-spots`.

#### The evaluation: rough (proposed)

Line: `gameplay remark rough`.

**Said when**: Proposed, not in the game yet: When the hidden evaluation
enters Rough: the play's accuracy trend over the last bars has been
below what is expected for two bars by at least 3 points (no expectation
known: under 60%). States change only after two bars the other way.
Open: O14 (whether DDI's hot and good move to the evaluation at once),
O15 (none in a stage), and every number here.

**What the player just did or saw**: For a little while they have been
playing below their usual for this chart, or plainly inaccurately.
Nothing on the screen says so.

**It may not assume**:

- That their life is low or that they may fail (that is danger's).
- A single mistake: it is a trend over bars.
- That they know they are playing badly.
- What they usually score (there may be no expectation at all).

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, event lines, and remarks it
waits for that line's voice to end, up to 2 s after it is raised, then
it is dropped; behind urgent lines and outcome lines it is dropped.

**What may be heard just before it**:

- Never right after another remark: the remarks share a 10 s cooldown.
- The end of one of the opening lines, event lines, and remarks it
  waited behind.

**What it cuts, and what cuts it**: Under the draft's director it may be
cut by urgent lines and outcome lines (a 60 ms straight fade, the new
line starting as the fade starts), and by a quit or a restart (a 60 ms
straight fade). Its text should make sense cut short.

**How often**: Under the draft's director: once said, no other line of
its family (remarks) for 10 s.

**Where**: Told in a play, a replay, and a playtest.

**Class and sense**: Remark, bad news.

**If a pack lacks it**: gameplay remark rough: nothing in its place;
silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Find your rhythm."
- "Settle in. Take a breath."
- "Listen to the beat."

**Show me**: the study's scenario `draft-remarks`.

#### The evaluation: even (proposed)

Line: `gameplay remark even`.

**Said when**: Proposed, not in the game yet: When the hidden evaluation
returns to Even (about as expected), or every 20 s of no change (today's
heartbeat made slower). Open: O14, and every number.

**What the player just did or saw**: They are playing about as they
usually do on this chart.

**It may not assume**:

- That they are doing well or badly.
- That anything just happened.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, event lines, and remarks it
waits for that line's voice to end, up to 2 s after it is raised, then
it is dropped; behind urgent lines and outcome lines it is dropped.

**What may be heard just before it**:

- Never right after another remark: the remarks share a 10 s cooldown.
- The end of one of the opening lines, event lines, and remarks it
  waited behind.

**What it cuts, and what cuts it**: Under the draft's director it may be
cut by urgent lines and outcome lines (a 60 ms straight fade, the new
line starting as the fade starts), and by a quit or a restart (a 60 ms
straight fade). Its text should make sense cut short.

**How often**: Under the draft's director: once said, no other line of
its family (remarks) for 10 s.

**Where**: Told in a play, a replay, and a playtest.

**Class and sense**: Remark, neutral.

**If a pack lacks it**: gameplay remark even: gameplay comment good,
then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Right on track."
- "Steady as you go."
- "Nice and even."

**Show me**: the study's scenario `draft-remarks`.

#### The evaluation: strong (proposed)

Line: `gameplay remark strong`.

**Said when**: Proposed, not in the game yet: When the hidden evaluation
enters Strong: the trend above what is expected for two bars by at least
2 points. Open: O14, O15, and every number.

**What the player just did or saw**: For a little while they have been
playing better than usual on this chart.

**It may not assume**:

- A full combo, or that the combo is long.
- A best on this chart (there may be none).
- That it lasts: a mistake may follow at once, and draw the retort.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, event lines, and remarks it
waits for that line's voice to end, up to 2 s after it is raised, then
it is dropped; behind urgent lines and outcome lines it is dropped.

**What may be heard just before it**:

- Never right after another remark: the remarks share a 10 s cooldown.
- The end of one of the opening lines, event lines, and remarks it
  waited behind.

**What it cuts, and what cuts it**: Under the draft's director it may be
cut by urgent lines, outcome lines, and the retort, where a mistake
lands while it is said (a 60 ms straight fade, the new line starting as
the fade starts), and by a quit or a restart (a 60 ms straight fade).
Its text should make sense cut short.

**How often**: Under the draft's director: once said, no other line of
its family (remarks) for 10 s.

**Where**: Told in a play, a replay, and a playtest.

**Class and sense**: Remark, praise.

**If a pack lacks it**: gameplay remark strong: gameplay comment hot,
then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Looking sharp!"
- "You're really in the groove!"
- "Strong stuff!"

**Show me**: the study's scenario `draft-remarks`.

#### The evaluation: on fire (proposed)

Line: `gameplay remark on fire`.

**Said when**: Proposed, not in the game yet: When the hidden evaluation
enters On fire: the trend above what is expected by at least 5 points
for two bars, or 98% and up whatever is expected. Open: O14, O15, and
every number.

**What the player just did or saw**: They are playing far above their
usual, or almost perfectly.

**It may not assume**:

- No mistakes at all: 98% is not 100%.
- A best on this chart.
- That it lasts: a mistake may follow at once, and draw the retort.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, event lines, and remarks it
waits for that line's voice to end, up to 2 s after it is raised, then
it is dropped; behind urgent lines and outcome lines it is dropped.

**What may be heard just before it**:

- Never right after another remark: the remarks share a 10 s cooldown.
- The end of one of the opening lines, event lines, and remarks it
  waited behind.

**What it cuts, and what cuts it**: Under the draft's director it may be
cut by urgent lines, outcome lines, and the retort, where a mistake
lands while it is said (a 60 ms straight fade, the new line starting as
the fade starts), and by a quit or a restart (a 60 ms straight fade).
Its text should make sense cut short.

**How often**: Under the draft's director: once said, no other line of
its family (remarks) for 10 s.

**Where**: Told in a play, a replay, and a playtest.

**Class and sense**: Remark, praise.

**If a pack lacks it**: gameplay remark on fire: gameplay comment hot,
then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Spot on, step after step!"
- "Incredible accuracy!"
- "You can't miss right now!"

**Show me**: the study's scenario `draft-remarks`.

#### Song select: chasing a better result (proposed)

Line: `select music comment chasing`.

**Said when**: Proposed, not in the game yet: When a chart is started
(first in the proposed order): at least three comparable plays in the
last 30 days, the best not improved in the last three, and the next
letter close (within 3 points of percent) or the chart a fair stretch or
a stretch. Open: O6 (start only), O10, and every number.

**What the player just did or saw**: They chose a chart they have been
trying to do better on lately.

**It may not assume**:

- That the next letter is close (a fair stretch is enough).
- That they will improve this time.
- That it is a favorite.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, up to 1.5 s after it is raised, then it is dropped.

**What may be heard just before it**: The end of any line it waited
behind.

**What it cuts, and what cuts it**:

- It cuts song select's intro (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by urgent lines and the
  retort, where a mistake lands while it is said (a 60 ms straight fade,
  the new line starting as the fade starts), and by a quit or a restart
  (a 60 ms straight fade). Its text should make sense cut short.

**Where**: Told in song select.

**Class and sense**: Event, praise.

**If a pack lacks it**: select music comment chasing: select music
comment general, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "This could be the one!"
- "Back to chase it again!"
- "Keep at it. It'll come!"

**Show me**: the study's scenario `show-select-comments`.

#### Song select: a favorite (proposed)

Line: `select music comment favorite`.

**Said when**: Proposed, not in the game yet: When a chart is started of
a song marked as a favorite (any of its charts), where chasing does not
apply.

**What the player just did or saw**: They chose a song they have marked
with a heart.

**It may not assume**:

- That this chart is the one they like: favorites are by song.
- That they played it often.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, up to 1.5 s after it is raised, then it is dropped.

**What may be heard just before it**: The end of any line it waited
behind.

**What it cuts, and what cuts it**:

- It cuts song select's intro (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by urgent lines (a 60 ms
  straight fade, the new line starting as the fade starts), and by a
  quit or a restart (a 60 ms straight fade). Its text should make sense
  cut short.

**Where**: Told in song select.

**Class and sense**: Event, neutral.

**If a pack lacks it**: select music comment favorite: select music
comment general, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "One of your favorites!"
- "Ah, a favorite!"
- "I know you love this one!"

**Show me**: the study's scenario `show-select-comments`.

#### Song select: a stretch (proposed)

Line: `select music comment stretch`.

**Said when**: Proposed, not in the game yet: When a chart is started
that the player model (C2) rates A stretch for them, where chasing and
favorite do not apply. The model fits, on each scale the chart has (the
song's meter, MSD, the estimate), the level where the player's best
accuracy falls below a comfortable line (90% under DDI) and a hard line
(75%); a chart's own recent plays decide where it has them. Unknown with
fewer than five charts played on that scale: then today's comments.
Where exactly A stretch begins, and what Out of reach says, is open
(section 2.5), as is every number.

**What the player just did or saw**: They chose a chart above what they
usually play comfortably.

**It may not assume**:

- That they will fail it.
- That they never played it.
- That the chart is hard in itself: it is hard for them.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, up to 1.5 s after it is raised, then it is dropped.

**What may be heard just before it**: The end of any line it waited
behind.

**What it cuts, and what cuts it**:

- It cuts song select's intro (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by urgent lines (a 60 ms
  straight fade, the new line starting as the fade starts), and by a
  quit or a restart (a 60 ms straight fade). Its text should make sense
  cut short.

**Where**: Told in song select.

**Class and sense**: Event, neutral.

**If a pack lacks it**: select music comment stretch: select music
comment general, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "This one's a stretch. Go for it!"
- "Reaching higher today?"
- "A real challenge for you!"

**Show me**: the study's scenario `show-select-comments`.

#### Song select: comfortable (proposed)

Line: `select music comment comfortable`.

**Said when**: Proposed, not in the game yet: When a chart is started
that the player model (C2) rates Comfortable for them (as stretch's
sheet says how), where chasing and favorite do not apply. Open: as
stretch's.

**What the player just did or saw**: They chose a chart well within what
they play comfortably.

**It may not assume**:

- That they played this chart before (the rating may come from the
  chart's level alone).
- That it is boring or too easy for them.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, up to 1.5 s after it is raised, then it is dropped.

**What may be heard just before it**: The end of any line it waited
behind.

**What it cuts, and what cuts it**:

- It cuts song select's intro (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by urgent lines (a 60 ms
  straight fade, the new line starting as the fade starts), and by a
  quit or a restart (a 60 ms straight fade). Its text should make sense
  cut short.

**Where**: Told in song select.

**Class and sense**: Event, neutral.

**If a pack lacks it**: select music comment comfortable: select music
comment general, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "This one should feel good."
- "Right in your comfort zone."
- "A nice one to settle into."

**Show me**: the study's scenario `show-select-comments`.

#### Results: Break Flag (proposed, the lamp)

Line: `evaluation lamp break flag`.

**Said when**: Proposed, not in the game yet: Proposed by the maintainer
on 2026-12-14 (nothing adopted): under DDI, on the results as the grade
lands, the first of the results' lines, the grade's line right after it
(O21: lamp then grade). Only for a lamp above Clear; Absolute Dito, the
top lamp and the top grade at once, is said by the grade's line alone.
Not on a fail's or a quit's results, nor in a battle stage. Under O20's
recommendation the play's end said only cleared, so this is the first
time the full combo is said; where the end said it (O20: both) it is
said a second time, and O20's other answer leaves this line out then.

**What the player just did or saw**: BREAK FLAG has just appeared in
gold beside the grade as it landed: exactly one break in the whole play
(a Good, a Too late or a Miss, a mine stepped on, a hold or roll let go,
or a stray press counted as a Boo); everything else kept the combo.
Nothing on the field said so at the play's end.

**It may not assume**:

- That the combo broke: a hold let go or a Boo counts as the break but
  leaves the combo running, and the play's end may even have said a full
  combo for a Boo.
- Which judgment it was, or where.
- The grade: it is said next.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp break flag: nothing in its
place; silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Break flag! Just one slip."
- "A break flag! So close."

**Show me**: the study's scenario `lamp-break-flag-b`.

#### Results: Full Combo (proposed, the lamp)

Line: `evaluation lamp full combo`.

**Said when**: Proposed, not in the game yet: Proposed by the maintainer
on 2026-12-14 (nothing adopted): under DDI, on the results as the grade
lands, the first of the results' lines, the grade's line right after it
(O21: lamp then grade). Only for a lamp above Clear; Absolute Dito, the
top lamp and the top grade at once, is said by the grade's line alone.
Not on a fail's or a quit's results, nor in a battle stage. Under O20's
recommendation the play's end said only cleared, so this is the first
time the full combo is said; where the end said it (O20: both) it is
said a second time, and O20's other answer leaves this line out then.

**What the player just did or saw**: FULL COMBO has just appeared beside
the grade: no break, the worst judgment a Great, more than one of them.

**It may not assume**:

- A high grade: a full combo of Greats may be an A or lower.
- That it was said before: under O20's recommendation the play's end
  said only cleared.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp full combo: evaluation full
combo w3, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Full combo!"
- "A full combo! Nicely kept."

**Show me**: the study's scenario `lamp-full-combo-a`.

#### Results: Great Flag (proposed, the lamp)

Line: `evaluation lamp great flag`.

**Said when**: Proposed, not in the game yet: Proposed by the maintainer
on 2026-12-14 (nothing adopted): under DDI, on the results as the grade
lands, the first of the results' lines, the grade's line right after it
(O21: lamp then grade). Only for a lamp above Clear; Absolute Dito, the
top lamp and the top grade at once, is said by the grade's line alone.
Not on a fail's or a quit's results, nor in a battle stage. Under O20's
recommendation the play's end said only cleared, so this is the first
time the full combo is said; where the end said it (O20: both) it is
said a second time, and O20's other answer leaves this line out then.

**What the player just did or saw**: GREAT FLAG has just appeared beside
the grade: no break, exactly one Great, every other tap Glorious or
better: one judgment short of a Glorious Full Combo.

**It may not assume**:

- Where the one Great was.
- That they know the flag's name: say what it means (one away from the
  next full combo).

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp great flag: evaluation lamp full
combo, then evaluation full combo w3, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Great flag! Just one great."
- "A great flag!"

**Show me**: the study's scenario `lamp-full-combo-a`.

#### Results: Glorious Full Combo (proposed, the lamp)

Line: `evaluation lamp glorious full combo`.

**Said when**: Proposed, not in the game yet: Proposed by the maintainer
on 2026-12-14 (nothing adopted): under DDI, on the results as the grade
lands, the first of the results' lines, the grade's line right after it
(O21: lamp then grade). Only for a lamp above Clear; Absolute Dito, the
top lamp and the top grade at once, is said by the grade's line alone.
Not on a fail's or a quit's results, nor in a battle stage. Under O20's
recommendation the play's end said only cleared, so this is the first
time the full combo is said; where the end said it (O20: both) it is
said a second time, and O20's other answer leaves this line out then.

**What the player just did or saw**: GLORIOUS FULL COMBO has just
appeared beside the grade: no break, the worst judgment a Glorious, more
than one of them.

**It may not assume**: The grade: SS and SSS both come with it, and it
is said next.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp glorious full combo: evaluation
full combo w2, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "A glorious full combo!"
- "Glorious full combo! Beautiful."

**Show me**: the study's scenario `lamp-glorious-flag-ss`.

#### Results: Glorious Flag (proposed, the lamp)

Line: `evaluation lamp glorious flag`.

**Said when**: Proposed, not in the game yet: Proposed by the maintainer
on 2026-12-14 (nothing adopted): under DDI, on the results as the grade
lands, the first of the results' lines, the grade's line right after it
(O21: lamp then grade). Only for a lamp above Clear; Absolute Dito, the
top lamp and the top grade at once, is said by the grade's line alone.
Not on a fail's or a quit's results, nor in a battle stage. Under O20's
recommendation the play's end said only cleared, so this is the first
time the full combo is said; where the end said it (O20: both) it is
said a second time, and O20's other answer leaves this line out then.

**What the player just did or saw**: GLORIOUS FLAG has just appeared
beside the grade: no break, exactly one Glorious, every other tap
Amazing or better: one judgment short of an Amazing Full Combo.

**It may not assume**:

- Where the one Glorious was.
- The grade: it is said next.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp glorious flag: evaluation lamp
glorious full combo, then evaluation full combo w2, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Glorious flag! Just one short."
- "A glorious flag!"

**Show me**: the study's scenario `lamp-glorious-flag-ss`.

#### Results: Amazing Full Combo (proposed, the lamp)

Line: `evaluation lamp amazing full combo`.

**Said when**: Proposed, not in the game yet: Proposed by the maintainer
on 2026-12-14 (nothing adopted): under DDI, on the results as the grade
lands, the first of the results' lines, the grade's line right after it
(O21: lamp then grade). Only for a lamp above Clear; Absolute Dito, the
top lamp and the top grade at once, is said by the grade's line alone.
Not on a fail's or a quit's results, nor in a battle stage. Under O20's
recommendation the play's end said only cleared, so this is the first
time the full combo is said; where the end said it (O20: both) it is
said a second time, and O20's other answer leaves this line out then.

**What the player just did or saw**: AMAZING FULL COMBO has just
appeared beside the grade: no break, every tap Amazing or better, but
not every one Absolute (that would be Absolute Dito, said by the grade's
line alone).

**It may not assume**:

- That it was perfect: Absolute Dito is the perfect play.
- The grade: it is said next.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp amazing full combo: evaluation
full combo w1, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "An amazing full combo!"
- "Amazing full combo! Every step!"

**Show me**: the study's scenario `lamp-skip`.

#### Results: a D (proposed)

Line: `evaluation grade d`.

**Said when**: Proposed, not in the game yet: Under DDI, on the results
as the grade lands: after the lamp's line where the play earned a lamp
above Clear (the maintainer's proposal of 2026-12-14, O21: lamp then
grade), else first (round AV5's order, O21's other answer); then at most
one of first clear, new record or near the next letter, then the cheer
from SS up, as today. Not on a fail's or a quit's results. A
StepMania-family pack without it says the folder today's game says for
that grade.

**What the player just did or saw**: A D has just landed: they cleared,
under 42 %. The wheel came to rest on the lowest letter.

**It may not assume**:

- That it was close to failing: a D covers every clear under 42 %.
- That it was their first try, or a hard chart.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, neutral.

**If a pack lacks it**: evaluation grade d: evaluation d, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "A D. You made it to the end, and that counts."
- "D. A rough one, but you finished it."

**Show me**: the study's scenario `reveal-low`.

#### Results: a C (proposed)

Line: `evaluation grade c`.

**Said when**: Proposed, not in the game yet: Under DDI, on the results
as the grade lands: after the lamp's line where the play earned a lamp
above Clear (the maintainer's proposal of 2026-12-14, O21: lamp then
grade), else first (round AV5's order, O21's other answer); then at most
one of first clear, new record or near the next letter, then the cheer
from SS up, as today. Not on a fail's or a quit's results. A
StepMania-family pack without it says the folder today's game says for
that grade.

**What the player just did or saw**: A C has just landed: 42 % to under
60 %.

**It may not assume**: That it is better or worse than their last play:
new record says that.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, neutral.

**If a pack lacks it**: evaluation grade c: evaluation d, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "A C. You're getting there."
- "C. A steady run."

**Show me**: the study's scenario `proposal-near`.

#### Results: a B (proposed)

Line: `evaluation grade b`.

**Said when**: Proposed, not in the game yet: Under DDI, on the results
as the grade lands: after the lamp's line where the play earned a lamp
above Clear (the maintainer's proposal of 2026-12-14, O21: lamp then
grade), else first (round AV5's order, O21's other answer); then at most
one of first clear, new record or near the next letter, then the cheer
from SS up, as today. Not on a fail's or a quit's results. A
StepMania-family pack without it says the folder today's game says for
that grade.

**What the player just did or saw**: A B has just landed: 60 % to under
75 %.

**It may not assume**: That it is better or worse than their last play:
new record says that.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, neutral.

**If a pack lacks it**: evaluation grade b: evaluation c, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "A B. Solid work."
- "B. Good, honest dancing."

**Show me**: the study's scenario `proposal-near`.

#### Results: an A (proposed)

Line: `evaluation grade a`.

**Said when**: Proposed, not in the game yet: Under DDI, on the results
as the grade lands: after the lamp's line where the play earned a lamp
above Clear (the maintainer's proposal of 2026-12-14, O21: lamp then
grade), else first (round AV5's order, O21's other answer); then at most
one of first clear, new record or near the next letter, then the cheer
from SS up, as today. Not on a fail's or a quit's results. A
StepMania-family pack without it says the folder today's game says for
that grade.

**What the player just did or saw**: An A has just landed: 75 % to under
89 %.

**It may not assume**:

- A full combo: where there was one, the lamp's line said it just before
  (the end line under round AV5's order).
- That the next letter was near: near the next letter says that.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, neutral.

**If a pack lacks it**: evaluation grade a: evaluation b, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "An A! Very nice."
- "A! Sharp timing out there."

**Show me**: the study's scenario `proposal-near`.

#### Results: an S (proposed)

Line: `evaluation grade s`.

**Said when**: Proposed, not in the game yet: Under DDI, on the results
as the grade lands: after the lamp's line where the play earned a lamp
above Clear (the maintainer's proposal of 2026-12-14, O21: lamp then
grade), else first (round AV5's order, O21's other answer); then at most
one of first clear, new record or near the next letter, then the cheer
from SS up, as today. Not on a fail's or a quit's results. A
StepMania-family pack without it says the folder today's game says for
that grade.

**What the player just did or saw**: An S has just landed: 89 % to under
95 %.

**It may not assume**: A full combo: where there was one, the lamp's
line said it just before (the end line under round AV5's order).

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, neutral.

**If a pack lacks it**: evaluation grade s: evaluation a, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "An S! Excellent!"
- "S! Now we're talking."

**Show me**: the study's scenario `proposal-near`.

#### Results: an SS (proposed)

Line: `evaluation grade ss`.

**Said when**: Proposed, not in the game yet: Under DDI, on the results
as the grade lands: after the lamp's line where the play earned a lamp
above Clear (the maintainer's proposal of 2026-12-14, O21: lamp then
grade), else first (round AV5's order, O21's other answer); then at most
one of first clear, new record or near the next letter, then the cheer
from SS up, as today. Not on a fail's or a quit's results. A
StepMania-family pack without it says the folder today's game says for
that grade.

**What the player just did or saw**: An SS has just landed: 95 % to
under 99 %. The cheer follows it.

**It may not assume**: A full combo: where there was one, the lamp's
line said it just before (the end line under round AV5's order).

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, neutral.

**If a pack lacks it**: evaluation grade ss: evaluation aa, then
silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Double S! Superb!"
- "Double S! Almost flawless."

**Show me**: the study's scenario `proposal-top`.

#### Results: SSS (proposed, a top grade)

Line: `evaluation grade sss`.

**Said when**: Proposed, not in the game yet: Under DDI, on the results
as the grade lands: after the lamp's line where the play earned a lamp
above Clear (the maintainer's proposal of 2026-12-14, O21: lamp then
grade), else first (round AV5's order, O21's other answer); then at most
one of first clear, new record or near the next letter, then the cheer
from SS up, as today. Not on a fail's or a quit's results. A
StepMania-family pack without it says the folder today's game says for
that grade.

**What the player just did or saw**: SSS has just landed: 99 % or more,
after the longest wait the wheel has (5 s). The cheer follows it.

**It may not assume**: That it was perfect: Absolute Dito has its own
line.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, neutral.

**If a pack lacks it**: evaluation grade sss: evaluation aaa, then
silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Triple S! Incredible!"
- "Triple S! That was nearly perfect."

**Show me**: the study's scenario `proposal-top`.

#### Results: Absolute Dito (proposed, the top grade)

Line: `evaluation grade absolute`.

**Said when**: Proposed, not in the game yet: Under DDI, on the results
as the grade lands: after the lamp's line where the play earned a lamp
above Clear (the maintainer's proposal of 2026-12-14, O21: lamp then
grade), else first (round AV5's order, O21's other answer); then at most
one of first clear, new record or near the next letter, then the cheer
from SS up, as today. Not on a fail's or a quit's results. A
StepMania-family pack without it says the folder today's game says for
that grade.

**What the player just did or saw**: Absolute Dito has just landed:
every tap and lift at the best judgment, no mine stepped on, every hold
and roll held. It is the top lamp and the top grade at once (ABSOLUTE
DITO beside it), and this one line says both: under the maintainer's
proposal of 2026-12-14 no lamp line comes before it, and the play's end
said only cleared (O20's recommendation). Also an autoplay's or a CPU's
(Absolute Bot), in a replay.

**It may not assume**:

- That a person played it: an autoplay's replay gets it too.
- That it is their first: first clear and new record say what is new.

**How late it can be heard**:

- Proposed: told as the grade lands 2.16 s to 5 s after the results
  open, by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A
  3.11 s, S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the
  results opening 1 s after the last note's end (1.8 s after a fail).
  Any press lands it at once (a key, a pad's button or a tap only from
  0.6 s on; a mouse's or a finger's press at any time). Nothing is
  revealed, and it is told as the results open, after a fail or a quit
  and on a replay's results. Under reduced motion the grade lands after
  the same waits, its wheel drawn still (D1, decided by the maintainer
  on 2026-12-14, built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, neutral.

**If a pack lacks it**: evaluation grade absolute: evaluation aaaaa,
then evaluation aaaa, then silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Flawless! Every single step, perfect!"
- "Not one step out of place. I have no words. Only beeps."
- "Absolute Dito! Every step, perfect!"

**Show me**: the study's scenario `lamp-absolute`.

#### Results: near the next letter (proposed)

Line: `evaluation near next`.

**Said when**: Proposed, not in the game yet: Under DDI, after the
grade's line, where the results' own next-grade hint (`next-hint-v1`)
says the next letter was one change away (one more note at a tier or
better, one Miss fewer, and so on: the hint's smallest step changes one
note). Never with first clear or new record (the results say at most one
of the three), never after SSS or Absolute Dito, never on a fail's or a
quit's results.

**What the player just did or saw**: The grade has just been said, and
under it the results show one quiet line: the smallest change that would
have given the next letter. Here it was one note.

**It may not assume**:

- Which letter is next, or what the change was: the screen says it.
- That they will play again.

**How late it can be heard**:

- Today: told as the grade lands 2.16 s to 5 s after the results open,
  by the grade earned (under DDI: D 2.16 s, C 2.39 s, B 2.7 s, A 3.11 s,
  S 3.62 s, SS 4.25 s, SSS 5 s, and Absolute Dito 5 s), the results
  opening 1 s after the last note's end (1.8 s after a fail). Any press
  lands it at once (a key, a pad's button or a tap only from 0.6 s on; a
  mouse's or a finger's press at any time). Nothing is revealed, and it
  is told as the results open, after a fail or a quit and on a replay's
  results. Under reduced motion the grade lands after the same waits,
  its wheel drawn still (D1, decided by the maintainer on 2026-12-14,
  built in round RM).
- Under the draft's director: at once where the voice is free; behind
  opening lines, urgent lines, outcome lines, and event lines it waits
  for that line's voice to end, as long as it takes.
- A press that lands the grade early (D3): it is said only if it is the
  landing's first line (O18: first); with Settings opened over the
  results it is not said (D4).

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.
- The play's end line (cleared or failed; under DDI's lamp then grade,
  the full combo's line waits for the lamp's (O20: the lamp waits), and
  today's game says it before cleared), begun at the last note: it may
  still be being said where nothing is revealed (a replay, a fail's
  results). A press that skips the reveal fades it (D3). Today this line
  then plays over it; under the draft's director the two never speak at
  once (D2): it waits for the end line's voice to end where at most 3 s
  is left, else cuts it (O17: cut).

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it is cut only by a quit or a restart (a 60
  ms straight fade).

**Where**: Told in the results.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation near next: nothing in its place;
silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "So close to the next letter!"
- "Just a hair short of the next one."
- "One more try, and the next letter is yours."

**Show me**: the study's scenario `proposal-near`.

<!-- sheets:end -->

### 2.20 The results' reveal and the announcer (round AV4)

The maintainer, 2026-12-14: "For the eval scenarios, are we considering
the "roll" that delays the score reveal and its announcer line?" Only in
part, before this round: the study landed every grade 0.8 s (or 0.5 s)
after the results opened, for any grade, with no press, no play before
it and no results that reveal nothing. It now follows the game.

What the game does (read from `results_reveal.rs`, `results.rs`,
`play.rs`'s `grade_reveal`, `PlaySession::announce_results`,
`say_results_line`, `stage_reported` and `Purpose::reveals_grade`; the
game unchanged):

- A play finishes 1 s after its last note's end (`END_MARGIN`; later
  while a hold's outcome shows), 1.8 s after a fail (`FAIL_HOLD`), and
  its results open then. The play's end line (cleared, or the full
  combo's line then cleared, or failed) was begun at the last note and
  may still be being said.
- The results' line is held (`HeldLine`) until the grade lands: the
  wheel's two laps, then a climb that slows toward the grade earned, a
  landing of 0.5 s, and every number tied to it counted
  (`Schedule::end`), then `Reveal.SayAfter` (0). Under DDI, seconds after
  the results open:

  | Grade | Lands |
  | --- | --- |
  | D | 2.16 |
  | C | 2.39 |
  | B | 2.70 |
  | A | 3.11 |
  | S | 3.62 |
  | SS | 4.25 |
  | SSS | 5.00 |
  | Absolute Dito | 5.00 |

  SSS and Absolute Dito land together: the wheel strains toward the best
  grade at the same instant and either rolls on or falls back.
- Any press lands it at once, and the line is said then. A key, a pad's
  button or a tap's activation in the results' first 0.6 s (`SETTLE`) is
  swallowed and skips nothing; a mouse's or a finger's press skips at any
  time. Settings opened over the results lands it too.
- Nothing is revealed, and the line is said as the results open, under
  reduced motion (today; D1 of 2026-12-14 keeps the waits, 2.21), for a
  failed or quit play (no grade to climb), and on a replay's, a
  calibration test's and a studio scene's results.
- A room's stage reveals its grade as a play does; its battle line
  (`stage_results`) comes once the grade has landed and the room has
  confirmed the stage, whichever is later, and waits for a combo or end
  line still being said. A stage's results say no grade line.
- Today's results line (the first the pack has) does not wait for the
  play's end line: where the grade lands early or nothing is revealed, it
  is said over it.

In the study (`tools/announcer-design/director/study/src/reveal.rs`,
checked natively against the theme's values and the game's own schedule
by `tests/reveal.rs`): a happening `results_open` with the grade earned,
how it is shown (the wheel, reduced motion, none), a press and the lines
raised as it lands; the timeline draws the wheel's laps, each grade
reached, the stop and the landing, and marks where the grade lands. The
scenarios `reveal-low`, `reveal-top`, `reveal-skip`,
`reveal-skip-over-end`, `reveal-replay` and `reveal-stage` run a play's
end into its results on one timeline; `draft-results`, `stress-results`
and `show-results-quit` open their results as the game would.

One timeline spanning a play and its results needed one thing of the
core: the director took one place for a whole run. A moment may now
carry the place the voice goes on to (`Moment::place`), and the trace
names the place an entry was decided in where it is not the run's
(`Entry::place`); a line still being said goes on as it was. This is the
smallest piece; the draft's director, one for every place, will need
the shells to tell it the place as it changes. A stage's results have
no place of their own in the core: the study keeps them in the stage's.

Open questions for the maintainer (none of them adopted):

- Should anything be said during the wheel: the reveal starting as a
  moment of its own?
- Should a long reveal shorten what follows it (the results' queue)?
- Should the play's end line and the grade's line know of each other
  (the end line has already said "cleared")?

### 2.21 The play's end and the results' lines (round AV5)

The maintainer read 2.20 on 2026-12-14: "I think reduced motion should
have the same waits, just with a non-animated or less animated wheel. We
should resolve the overlap between the play's end line and the results
line, what do Stepmania/DDR/etc do in those cases? Maybe we should rework
the results line to bring them up to shape with our grading system (which
diverges from Stepmania's which is what the original announcer format is
based off of). We could make it so a skip also skips any lines that are
playing or would be playing while the wheel spins. Opening the Settings
over the results should be a pretty rare case, we can skip any annoucer
lines in that case."

Decided 2026-12-14:

- **D1.** Under reduced motion the reveal keeps the same waits, its wheel
  not animated or less animated. Round RM is building it in the game; the
  study shows it so (a results opening's `reveal: reduced_motion` lands
  when the wheel would, its phases drawn "still").
- **D2.** The play's end line and the results' line never speak over each
  other.
- **D3.** A press that skips the reveal also skips any line being said or
  that would be said while the wheel spins.
- **D4.** With Settings opened over the results, announcer lines there are
  skipped.

Asked, not decided: what other games do. A maybe: the results' lines
reworked for our grading system (the proposal below; nothing adopted).

#### What StepMania does

Researched in `docs/research/announcers.md`, section 2.5, from StepMania
5.1's code and default theme (commit `825467bc`). In short: the end line
starts with the play's out transition; the evaluation screen is asked for
only when that transition ends and is loaded then; its one line is said
from its `Init`, the cheer 2.5 s later. Nothing checks whether a line is
still playing and a screen change stops none: the two lines are kept apart
only by the transition's length, about 4.3 s after a clear and 3 s after a
fail in the default theme, none in `_fallback`. An end line longer than
that plays under the evaluation's line. ITGmania behaves as 5.1 in its
announcer system (research note, 3.2); its theme's transitions were not
read. What DDR and other arcade games do is not established: no public
source was read.

Our game has no such transition to hide behind: a replay's, a fail's and a
quit's results say their line as they open, 1 s (1.8 s after a fail) after
the play's end line began, and a pack made for StepMania may have end
lines sized to its theme's 4.3 s.

#### The rules, in the core and in the study

New in `crates/voice-director/`: the end lines (`cleared`, `failed`,
`full_combo`) carry `Tag::End`; two moments of the results, `skip` (a
press that landed the grade) and `covered` (Settings opened over the
results); three open choices in `Choices`; and their reasons and cuts in
the trace's words.

- **D2, how (O17, open).** A results line raised while the end line (with
  any end line queued behind it) still has more than the bound to say
  (`end_line_bound`, 3 s recommended):
  - **cut** (recommended): it cuts the end line (the cut's 60 ms fade) and
    any end line waiting behind it goes too; it is said at once. Cost: a
    long end line is faded mid-word. Never more than 3 s late. The bundled
    voice is never cut: its longest end, the full combo's w2 line then
    cleared, leaves at most 2.51 s at a replay's results.
  - **queue**: it waits, however long. Cost: the results' line may be
    4 s late or more with a StepMania pack.
  - **drop**: it is dropped and the end line heard whole. Cost: the
    results say nothing.

  Within the bound every answer waits (the outcome row's Wait, as
  before). Switch: `choices.end_line`, `choices.end_line_bound`.
- **D3.** A skip fades whatever is being said (in practice the end line:
  no results line is said before the grade lands, D1 included, and
  results that reveal nothing have nothing to skip) and drops every line
  waiting. **What is said after the skip (O18, open)**: of the lines the
  landing raises then,
  - **first** (recommended): only the first is said, the rest dropped
    (`Reason::Skipped`): one line, as StepMania's evaluation says one;
    today's order gives the first clear or the record, the proposal below
    the grade.
  - **all**: every one, in a queue, as a landing by itself: the literal
    reading of D3 (only what the wheel would have said is skipped).
  - **nothing**: silence after a skip.

  Switch: `choices.after_skip`. A press after the grade landed is no skip
  (the results' own buttons).
- **D4.** `covered`: whatever is being said fades, everything waiting is
  dropped, and every later moment in the results is dropped
  (`Reason::Silenced`), nothing said on coming back. In the game, opening
  Settings over the results lands the grade (`shown(false)`), so its lines
  are raised then, and dropped.
- **D1.** In the study, reduced motion follows the wheel's schedule.

Scenarios (each with its golden trace):

| Scenario | Shows | Under the recommendations |
| --- | --- | --- |
| `end-replay-long` (O17's card) | a replay's results, a pack's own 4.4 s cleared | cleared cut at 31.0, the grade's line at once; queue: 3.4 s late |
| `end-replay-long-drop` | the same, O17 set to drop | cleared whole, nothing on the results |
| `reveal-replay` | a replay, the bundled cleared | the grade's line waits 0.18 s |
| `end-failed-long` | a fail, a pack's own 3 s failed | `evaluation e` waits 1.2 s (within the bound) |
| `end-quit` | a quit during a milestone | the stop fades it; `evaluation quit` alone |
| `reveal-skip-over-end` (O18's card) | a skip at 0.7 s over cleared | cleared fades; the new record alone |
| `reveal-skip` | a skip mid-climb | the grade's line; the cheer dropped |
| `covered-before-landing` | Settings 1 s into the reveal | cleared fades; every landing line dropped |
| `covered-after-landing` | Settings after an SS landed | its line fades; the cheer dropped |
| `reveal-reduced` | reduced motion, a D | the grade's line at 2.16 s, as with the wheel |

A scenario may now set rules for itself (`sets`: a path and a value),
which the page says above its timeline: a choice's third answer, or the
proposal's O19.

#### The results' lines for our grades (a proposal, nothing adopted)

Today (read from `crates/library/src/announcer.rs`'s `Grade` and
`crates/session/src/announcer.rs`'s `old_grade`, `cheers`; run on every
preset this round):

- `Grade` has ten values, StepMania's seven (`aaaa` to `d`), `e` for a
  fail, and two of Etterna's: `aaaaa` is never raised (only its own
  chain's head), `f` only as `e`'s fallback.
- How each ruleset's ladder reaches them:

  | Ruleset | Grades, best first, to the folder said |
  | --- | --- |
  | DDI | Absolute Dito, Absolute Bot `aaaa`; SSS `aaa`; SS `aa`; S `a`; A `b`; B `c`; C, D `d` |
  | ITG, ITG FA+ | ★★★★, ★★★ `aaaa`; ★★, ★ `aaa`; S+, S, S- `aa`; A+, A, A- `a`; B+, B `b`; B-, C+, C `c`; C-, D `d` |
  | SM5 | AAAA to D, each its own folder |
  | DDR A | AAA `aaa`; AA+, AA, AA- `aa`; A+, A, A- `a`; B+, B, B- `b`; C+, C, C- `c`; D+, D `d` |
  | DDR X, DDR EXTREME | AAA to D, each its own folder |
  | FFR | none: no grade line |

  A failed play is `e` under every ruleset; a quit has `evaluation quit`.
- One line is said, the first the pack has of: first clear, new record,
  the full combo's, the grade; then the cheer 2.5 s after it starts, for
  `aa` or better (under DDI SS or better).
- The grade's line waits for the reveal: 2.16 s (D) to 5 s (SSS) under
  DDI (2.20).

Proposed under DDI:

| Moment | Line | Said | Fallback for a StepMania-family pack |
| --- | --- | --- | --- |
| The grade by our own letters | `evaluation grade d`, `c`, `b`, `a`, `s`, `ss` | first, as it lands | today's folder: `d`, `d`, `c`, `b`, `a`, `aa` |
| The top grades, their own | `evaluation grade sss`, `evaluation grade absolute` | first, as it lands | `aaa`; `aaaaa`, then `aaaa` |
| Near the next letter | `evaluation near next` | after the grade, where `next-hint-v1`'s smallest step changes one note; never after SSS or Absolute Dito | none: silence |
| First clear | `evaluation first clear` (ours) | after the grade, first of the three | none |
| New record | `evaluation new record` | after the grade, where no first clear | none |
| Full combo | none on the results (round AV6 proposes the lamp's line here, below) | the end line said it (`gameplay full combo w1` …), never late in a play of one's own; a stage's results say no such line today either | as today |
| A fail's results | `evaluation e`, as today | as they open, after `gameplay failed` (D2) | `evaluation f` |
| A quit's results | `evaluation quit`, as today | as they open | none |
| A stage's, the match's | the battle's lines, as today (no grade line) | once the grade landed and the room confirmed | as today |
| The cheer | `evaluation cheer`, as today | last, for SS or better | none |

At most three lines after a wheel of up to 5 s: the grade, one of first
clear, new record or near the next letter (in that order of worth; O19,
`results_at_most: 2`, counts the grade and that one and leaves the cheer
apart), then the cheer. With the bundled voice about 1 to 1.4 s for the
grade, 1 to 3 s for the second line and 0.7 s for the cheer: about 5 s at
most after the landing. The end line has said "cleared" or "failed" and
any full combo, so the results' lines say neither again: the grade's text
says how it went, not that it was cleared.

Under the StepMania presets (ITG, FA+, SM5, DDR A, X, EXTREME) nothing
changes but D1 to D4: StepMania's one line by its precedence (first clear
before it, ours), the grade's folder as the table above, the cheer for
`aa` or better. Fidelity to the format the packs are made for.

A StepMania-family pack under DDI therefore keeps speaking: each grade's
new line falls back to the folder today's game says (draft fallbacks in
`rules.rs`). An opt-in pack (ours, or one made in the studio) may add the
`evaluation grade …` folders and `evaluation near next`. Their sheets and
provisional texts are in 2.19, made by the voice tool offline and
pronounced without a dictionary entry; the top grade's texts avoid the
game's name, which Kokoro's dictionary lacks: saying "Absolute Dito"
needs the maintainer's pronunciation in `pack.toml`'s `[kokoro.words]`. Round AV6 made candidates for him to choose from (below).

Scenarios: `proposal-top` (SSS: the grade, the record, the cheer; the
full combo left to the end line), `proposal-near` (an A, then near the
next letter, no cheer), `proposal-skip` (a skip over cleared: the grade's
line alone). Each sets O19 to two for itself; O19's default stays today's
(every line), since with today's order a cap would drop the grade.

#### 2.20's open questions, again

- *Should anything be said during the wheel?* Still open. D3 now drops
  whatever a skip meets, so a line at the reveal's start would often be
  cut by the press that follows it; under D1 the wait is the same for
  everyone, which makes a line there more useful to those who wait.
- *Should a long reveal shorten what follows?* Answered in part by the
  proposal: at most the grade and one more line, then the cheer (O19).
  Open: whether a long wait (SS, SSS) should leave only the grade.
- *Should the end line and the grade's line know of each other?* D2
  settles the overlap; the proposal keeps them from saying the same thing
  (the full combo left to the end line, no "cleared" in the grade's
  lines). Open: whether a pack's grade line should be chosen by what the
  end line said.

New open choices: O17, O18 and O19 (2.13).

#### The lamp's line, then the grade's (round AV6, a proposal)

The maintainer, 2026-12-14: "Are you sure it can't say Dito? We have
lines that say it and it sounds fine. What if we had a line for the
"flag" (I forgot what we call it) like "full combo" or "break flag" etc,
followed by the grade line?"

He proposed it; nothing is adopted. The study builds it as the default
of a new open choice, O21, with round AV5's order kept beside it.

**Saying the game's name.** No bundled English line says "Dito": the
English pack says "DDI" (`select music intro`'s "Welcome to DDI!" and
"This is DDI. Pick a song!"), which the voice tool's dictionary (misaki, the British
lexicon of `bm_george`) reads as three letters, `dˌiːdˌiːˈI`
("dee-dee-EYE"). The Japanese pack says ディトイン. "Dito" and
"Infinito" are not in the dictionary (misaki 0.9.4 marks them unknown),
and the tool stops on a word it cannot read rather than guess
(`kokoro.py`'s `phonemes`), which is why 2.21 kept them out of the
provisional texts. The voice can say them once they are spelled. `pack.toml`'s `[kokoro.words]` gives a word a
pronunciation of its own, and is empty. Candidates for him to listen to
and choose from, made offline with the pack's voice, settings and
stadium effect under `target/announcer-director/kokoro-dito/` (never
bundled, no `[kokoro.words]` entry committed; its `CANDIDATES.txt` lists
every file, its text and phonemes and how to play them):

| Placeholder | Spelling (misaki) | Sounds like |
| --- | --- | --- |
| Dito1 | `dˈiːtQ` | DEE-toh |
| Dito2 | `dˈiːtɔ` | DEE-taw, as in Italian |
| Dito3 | `dˈɪtQ` | DIT-oh, as "ditto" |
| Dito4 | `dˈItQ` | DYE-toh |
| InfinitoA | `ˌɪnfɪnˈiːtQ` | in-fin-EE-toh |
| InfinitoB | `ˌinfinˈiːtɔ` | een-feen-EE-taw |

Each Dito is said alone, as "Absolute Dito" and in "Welcome to Dito Dito
Infinito" with InfinitoA; Dito1 and Dito2 with InfinitoB too: 14 files.
His choice would become one `[kokoro.words]` entry; until then every
provisional text still avoids the name.

**Chosen** (the maintainer, 2026-12-14: "It should sound a bit close to
what it sounds in Italian, so more like DEE-toh and infi-NEE-toh"):
Dito1 and InfinitoA, now `Dito = "dˈiːtQ"` and
`Infinito = "ˌɪnfɪnˈiːtQ"` in `pack.toml`'s `[kokoro.words]`. One
provisional take of the top grade's line says the name ("Absolute Dito!
Every step, perfect!"); no bundled line says it, and none was made again.

**DDI's lamps** (`ddi_engine::rules::ddi::Lamp::of`). A break is a Good,
a Too late or a Miss, a mine or a shock stepped on, a hold or roll let
go, or a Boo; a let-go hold and a Boo leave the combo running but count
as breaks. The results show the lamp's words beside the grade as it
lands (`Lamp::label`), nothing for a plain clear, a fail or a quit.

| Lamp | Earned by | The results show | Its line (proposed) | Today's full combo line at the play's end |
| --- | --- | --- | --- | --- |
| Failed | the play failed | nothing | none (`evaluation e`, the grade's) | none |
| Clear | no taps, or two breaks or more | nothing | none: the end said "cleared" and the grade says how it went | none |
| Break Flag | exactly one break | BREAK FLAG | `evaluation lamp break flag` | none (but see Boos below) |
| Full Combo | no break, more than one Great | FULL COMBO | `evaluation lamp full combo` | `gameplay full combo w3` |
| Great Flag | no break, exactly one Great, the rest Glorious or better | GREAT FLAG | `evaluation lamp great flag` | `w3` |
| Glorious Full Combo | no break, no Great, more than one Glorious | GLORIOUS FULL COMBO | `evaluation lamp glorious full combo` | `w2` |
| Glorious Flag | no break, no Great, exactly one Glorious | GLORIOUS FLAG | `evaluation lamp glorious flag` | `w2` |
| Amazing Full Combo | no break, every tap Amazing or better, not all Absolute | AMAZING FULL COMBO | `evaluation lamp amazing full combo` | `w1` |
| Absolute Dito | every tap Absolute, no shock, nothing let go, no Boo | ABSOLUTE DITO | none of its own: `evaluation grade absolute` says the lamp and the grade at once, one line | `w1` |

Each lamp line falls back, for a StepMania-family pack, to the line
today's results say for that play (draft fallbacks in `rules.rs`): Full
Combo to `evaluation full combo w3`; Great Flag to `evaluation lamp full
combo`, then `w3`; Glorious Full Combo to `w2`; Glorious Flag to
`evaluation lamp glorious full combo`, then `w2`; Amazing Full Combo to
`w1`; Break Flag to nothing (StepMania has no such moment). StepMania's
own chains add nothing here: `evaluation full combo w1` to `w4` each fall
back to nothing, and the play's `gameplay full combo w1` to `w3` fall
back to `gameplay full combo` (`Line::chain`).

A quirk found on the way, the game's, unchanged: the play's end decides
its full combo line by StepMania's rule, which counts no Boo
(`FullCombo::evaluate`), while the lamp counts Boos as breaks. A play
with one Boo and nothing else hears a full combo line at its end and
gets BREAK FLAG; with two Boos, a full combo line and a plain clear.
Under O20's recommendation the end no longer says it, so the question
goes away for DDI's plays.

**Under the other rulesets** nothing changes: StepMania's one results
line by its precedence (first clear, a new record after an earlier play,
`evaluation full combo w1` to `w4` for the full combo's kind, the grade,
a first play's record), then the cheer. That full combo line is their
nearest thing to a lamp line, and said only where nothing ranks before
it. DDR A's LIFE4 clear and single digit perfects and FFR's flags have
no line of their own (not checked further this round).

**What the play shows at its end.** Nothing marks a full combo on the
field: the HUD's combo number changes only by hundreds, and no
full-combo effect is drawn (`crates/render`, `crates/shell`). The end's
full combo line is therefore the only place the full combo is told
before the results, and the lamp's words appear only as the grade lands.
Saying it at the end spoils the lamp the wheel is about to show.

**The end line against the lamp's line (O20, open).** Under the lamp
then the grade, a full combo would be said twice, once at the last note
and again as the grade lands (today's game already does this where a
pack has both, in its bundled voice: "Perfection! Every single step!" at
the end, "A perfect full combo! Incredible!" on the results when no
first clear or record outranks it).

- **The lamp waits** (recommended, `choices.end_full_combo: lamp_waits`):
  the end says only "cleared" (or "failed"); the full combo's line waits
  for the results' lamp line. The wheel stays a reveal, the flag is told
  exactly (a Great Flag is more than "a full combo of Greats"), and the
  Boo quirk above goes. Cost: nothing is said of the full combo for 3 to
  6 s after the last note (the results open 1 s after it, the grade lands
  2.16 s to 5 s later); a replay's and a fail's results reveal nothing,
  so there it is at once.
- **Both** (`both`): the end keeps its line, then cleared; the lamp's
  line says it again. Cost: said twice, the second time 3 to 6 s
  later.
- **The results leave it** (`results_leave`): the end keeps its line;
  the results leave out the lamp's line where the end said a full combo
  (a Break Flag's line kept, the end having said none). Cost: the flags'
  exact words are lost, and the wheel reveals what was already said.

In the study the end's full combo becomes a marker (`full_combo_waits`)
under the first, and the results' lamp a marker (`lamp_told`) under the
third, each explained in the trace's words.

**Order and count after the wheel (O21, open).** As the grade lands:
the lamp's line (where above Clear), the grade's line, at most one of
first clear, new record or near the next letter (in that order of
worth), then the cheer from SS up. Never anything after a fail's `e`.
At most four lines.

Timed in the study with the built-in English voice and the provisional
lines (2.19), the takes the page chose, from the grade's landing to the
last sound's end; "longest" with every line's longest take:

| Case | Lines | Grade lands after opening | Talking after the landing | Longest takes |
| --- | --- | --- | --- | --- |
| Low: a plain Clear, a C, a first clear (`lamp-clear-c`) | grade, first clear | 2.39 s | 3.9 s | 5.2 s |
| Middle: a Full Combo, an A, the S near (`lamp-full-combo-a`) | lamp, grade, near next | 3.11 s | 5.0 s | 7.3 s |
| Top: a Glorious Flag, an SS, a record (`lamp-glorious-flag-ss`) | lamp, grade, record, cheer | 4.25 s | 6.0 s | 7.5 s |
| Top: Absolute Dito, a record (`lamp-absolute`) | grade, record, cheer | 5.00 s | 5.0 s | 7.2 s |

So the results talk for up to about 10 s from opening (5 s of wheel and
up to 5 to 7.5 s of lines). What gives way where it is long, O19
revisited: with a cap of two (`results_at_most: 2`, the cheer apart) the
lamp's and the grade's lines stay and the third (first clear, record or
near) gives way, the top case's talk falling to about 4 s (6.2 s with the
longest takes). The recommendation stays no cap: the results screen does
not move on by itself, and a press skips it all (O18).

**After a skip (O18).** Under "first", the one line said after a press
that skipped the wheel is the lamp's where the play earned one above
Clear, else the grade's (`lamp-skip`: an Amazing Full Combo with SSS,
the lamp's line alone).

**The lines.** Their sheets are in 2.19 and their provisional texts in
`pack.toml`'s `[[provisional]]`, made by the voice tool under
`target/announcer-director/kokoro/` only, short and pronounced without
any dictionary entry (none says "Dito"):

| Line | Provisional texts |
| --- | --- |
| `evaluation lamp break flag` | "Break flag! Just one slip." / "A break flag! So close." |
| `evaluation lamp full combo` | "Full combo!" / "A full combo! Nicely kept." |
| `evaluation lamp great flag` | "Great flag! Just one great." / "A great flag!" |
| `evaluation lamp glorious full combo` | "A glorious full combo!" / "Glorious full combo! Beautiful." |
| `evaluation lamp glorious flag` | "Glorious flag! Just one short." / "A glorious flag!" |
| `evaluation lamp amazing full combo` | "An amazing full combo!" / "Amazing full combo! Every step!" |

The grade lines' sheets now say the full combo was told by the lamp's
line just before (or the end line under AV5's order); Absolute Dito's
says it is one line for the top lamp and the top grade. No existing
provisional text changed.

**In the study.** The core (`crates/voice-director/`): the kinds `lamp`
(Outcome, praise, `Tag::Lamp`), `full_combo_waits` and `lamp_told`
(markers, never said), the lamp lines' fallbacks, and two choices the
caller reads, `choices.results_shape` (`lamp_then_grade` or
`grade_first`) and `choices.end_full_combo` (`lamp_waits`, `both`,
`results_leave`). A results opening may now give what the play came to,
`facts` (`lamp`, `first_clear`, `new_record`, `near_next`), in place of
its lines, and the study raises the lines from them under those two
choices; AV5's scenarios keep their lines written out and are now
titled "Round AV5's order". The Rules tab says both in sentences and has
their cards (O21's Show me: `lamp-glorious-flag-ss`; O20's:
`lamp-full-combo-a`).

| Scenario | Shows | Under the recommendations |
| --- | --- | --- |
| `lamp-break-flag-b` | one break, a B, a record | cleared at the end; the Break Flag's line, the B's, the record |
| `lamp-full-combo-a` (O20's card) | a full combo of Greats, an A, the S near | cleared alone at the end; the Full Combo's line, the A's, near next |
| `lamp-glorious-flag-ss` (O21's card) | one Glorious, an SS, a record | the Glorious Flag's line, the SS's, the record, the cheer |
| `lamp-absolute` | every tap Absolute, a record | one line for the lamp and the grade, the record, the cheer |
| `lamp-clear-c` | two breaks or more, a C, a first clear | no lamp line; the C's, the first clear |
| `lamp-skip` | an Amazing Full Combo, SSS, a skip at 0.7 s | the lamp's line alone (O18) |

New open choices: O20 and O21 (2.13).
