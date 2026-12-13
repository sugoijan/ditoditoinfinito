# Announcer revamp

Design in progress (round AV, 2026-12-13). The maintainer asked for a map
of the announcer as it is before he designs its revamp, with six
characteristics in mind (C1 to C6, listed in the last section of part 1).
Part 1 is that map: facts only, each with where it is in the code. Where
a document and the code disagree, the code is what the game does, and
part 1 says so (section 1.9). Part 2, the design, is to come; nothing
here is decided.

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

## 2. The design

To come (round AV, part C).
