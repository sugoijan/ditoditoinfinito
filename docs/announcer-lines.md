# Announcer lines

For people who make announcer packs: what Dito Dito Infinito reads, and
which lines it speaks when. It reads the packs made for StepMania and
its forks as they are, and speaks a few lines of its own. Those use
folder names in StepMania's style, so a pack that has them still works
in StepMania, which passes over folders it does not know.

The plan behind this is the plan named `announcers`; the research,
with sources, is the research note of that name.

## The layout

An announcer is a folder of line folders. Each line folder holds that
line's sounds directly inside it:

```
Announcers/
  My Announcer/
    gameplay ready/
      ready 1.ogg
      ready 2.ogg
    gameplay cleared/
      cleared.mp3
    evaluation aa/
      aa.wav
```

- **Sounds:** `.mp3`, `.wav`, `.ogg` and `.oga` (Ogg Vorbis or Opus),
  `.opus` and `.flac`. StepMania reads the first four with Vorbis inside,
  and passes over the rest. Other files are passed over.
- **Several sounds in one folder** are variants of the line. The game
  says them in rounds over a whole run of the game: each round holds
  every sound of the folder once, in a shuffled order, and the next
  round starts with any but the sound heard last, so no sound comes
  twice in a row and none again before all have (two sounds take
  turns). Plays, the results, a battle's stages and song select share
  the rounds, and only a sound actually heard moves them on (one cut
  short counts; a line not said does not). A play keeps the sounds it
  said and those its results were going to say with it (each by its
  path in the pack and its bytes), so that its replay says the same
  sounds at the same moments. A sound replaced or removed since (since
  2026-12-19): the replay still says every other sound as it was, each
  at its moment, and says another sound of the same line where that one
  was said (as a replay with another announcer would choose it), or
  nothing there where the line has no sound left; a sound that is longer
  than the one it stands for is cut short where the play's next line
  began. Adding sounds changes nothing in a replay. The pack gone, and
  the replay tells the play's moments again with the announcer there
  is.
- **Names** are matched without regard to case. The announcer's name is
  its folder's.
- **A folder with no sound in it is no line.** StepMania treats a folder
  holding only a readme as the line, which then says nothing; the game
  treats it as absent, so its fallback speaks instead.
- **Old names still work:** `gameplay combo 100` is read as
  `gameplay 100 combo`, and StepMania's other aliases as theirs.
- **Folders inside a line folder** are passed over (a copy of the pack
  zipped into itself is common), and so are names no line uses. The
  import's report lists both.
- **Loudness:** a pack is played as it is, at the announcer's volume (a
  share of the music's). Our own announcers sit at about −10.5 LUFS,
  about as loud as the bundled songs' music, with true peaks under
  −1 dBFS; the announcer studio tidies recordings to the same level.

To make one from recordings of your own, the game's announcer studio
(Options → Sound → Your own announcer) puts each recording on its line,
lets you hear it where the game says it and exports the pack, in several
languages, with tags and recordings said for several lines where you
want them ("Made in the studio", below).

To use one on the web, add it with Add songs (a folder, a `.zip` or a
`.smzip`) and choose it under Options, Sound. On desktop, put it in the
`Announcers/` folder of a StepMania folder that Options lists (zips
there are read too), or list its folder itself.

Limits: 2,000 sounds and 128 MB an announcer, 50 announcers an import.
The lines spoken keep their sounds first.

## Several languages in one pack

A pack can speak more than one language: put an `announcer.ini` beside
its folders and a folder of line folders for each language, named by
the language's tag (`en`, `ja`, `pt-BR`):

```
My Announcer/
  announcer.ini
  en/
    gameplay ready/
      ready.ogg
  ja/
    gameplay ready/
      junbi.ogg
  evaluation cheer/
    crowd.ogg
```

```ini
[Announcer]
Name=My Announcer
Name.ja=マイ・アナウンサー

[Parameters]
List=Language

[Parameter Language]
Type=Language
Languages=en,ja
Mixed=1
```

- **A folder with `announcer.ini` is one announcer**, whatever is in it:
  its language folders are its voices, never announcers of their own.
- **The player chooses the language** in Options → Sound → Language
  under the announcer: "Same as game language" by default, each language
  the pack lists in `Languages=` (in that order), and "Mixed" where the
  pack says `Mixed=1` (its lines taken from every language, each sound
  as likely as any other). Where the game's language has no voice, it
  speaks English, else the pack's first language.
- **Line folders beside the language folders** (`evaluation cheer/`
  above) have no language: they are said in every one.
- **`Name.<tag>`** names the pack in that language of the game's menus,
  `Name` in any other; without them its name is its folder's.
- **`Labels=`** names languages the game does not know, in the order of
  `Languages=` (`Labels=,,Deutsch`); a language the game knows is named
  in itself.
- A line one language lacks falls back as in any pack (the lines below);
  it is not taken from another language.

StepMania reads none of this: a pack meant for it too keeps its line
folders at its top.

## A script: one sound for several lines, tags, weights

A pack may also carry `announcer.lua`, run once when the pack is chosen
(never during a play), which says which sounds there are and what each
may be said for. The game still decides when a line is said.

```lua
local pack = Announcer.pack()
-- What a sound says besides its folder's line, by its path in the pack.
local listed = {
  -- One sound for two lines.
  ["shared/awesome.ogg"] = { events = { "gameplay 100 combo", "evaluation cheer" }, lang = "en" },
  -- A sound the player may switch off.
  ["en/gameplay 200 combo/damn.ogg"] = { tags = { "profanity" } },
}
-- Every sound once: of the language folders for its folder's line, or as listed.
for _, file in ipairs(Announcer.files()) do
  if listed[file] or file:sub(1, 7) ~= "shared/" then pack:take(file, listed[file]) end
end
pack:tag("profanity", { label = "Profanity", default = true })
pack:languages({ "en", "ja" }, { mixed = true })
return pack
```

- `pack:take(file, options)`: `file` is the sound's path in the pack.
  `events` lists the lines it may be said for (folder names); without
  them, its folder's line. `lang` is its language; without it, its first
  folder's when that is a language's tag. `tags` are words of your own.
  `weight` is its share when languages are mixed (1 by default).
- `pack:tag(name, { label, default })` shows a switch under the announcer
  in Options (`label` its name there); takes with a tag switched off are
  not said. A line left with none falls back as if the pack lacked it.
- `pack:languages(list, { mixed = true })` says the languages offered, in
  order, and whether Mixed is.
- `Announcer.files()` lists the pack's sounds (`Announcer.files("en/")`
  those under a folder), `Announcer.param(name)` reads a parameter
  declared in `announcer.ini` (as a noteskin's are: `Type=Choice`,
  `Toggle`, `Number`, `Color`, shown as rows under the announcer; the
  Language's value is the language chosen, or `mixed`), and
  `Announcer.language()` is the game's language.
- Sounds outside line folders (`shared/` above) are kept for the script.
- Take each sound once, as above: a sound taken twice for one line with
  the same `tags`, `when` and `sense` (below) is twice as likely. Taken
  a second time with other tags, another `when` or another `sense` (a
  stand-in, say, for a recording you have not made yet), it is two
  takes, each said by its own: each has its own conditions and sense,
  and each is left out only by its own tags (a sound also taken without
  the tag is still said by that take, whatever the switch); where one
  of them has a `when`, a play decodes the sound for each of its takes,
  so each is there when its moment comes. The game
  says so in its log as it reads the pack, and the studio beside the
  line when you import it (since 2026-12-19; until then another `when`
  or `sense` refused the script). A replay names a sound by its file and
  its bytes, so it cannot tell the two takes apart: it says the same
  sound at the same moment, with the first take's sense.
- Limits: the sandboxed Lua 5.1 of noteskins without anything that
  reaches outside the pack, 1,000,000 fuel, 4 MiB, a 64 KB script, 8,000
  takes, 16 tags, 256 lines given a class or sense. A script that
  stops, or names a file the pack lacks or a line the game does not
  know, is refused whole: the pack's folders speak instead, and Options
  says "Its script stopped".

### Conditions, classes and senses (since 2026-12-18)

A script may say a little more about a take or a line. Each is plain
data in the table given; the game checks it as the pack is chosen, and a
wrong word or value refuses the script, naming the key, and Options
says its script stopped.

**`when`: say a take only under conditions.** The game checks them as
the line's moment comes. A take whose conditions are not met is not said
then; a line left with no take to say falls back as if the pack lacked
it.

```lua
local pack = Announcer.pack()
local listed = {
  ["en/gameplay combo stopped/ouch.ogg"] = { when = { broke_at_least = 200 } },
  ["en/gameplay combo stopped/oops.ogg"] = { when = { broke_below = 200 } },
}
for _, file in ipairs(Announcer.files()) do
  pack:take(file, listed[file])
end
return pack
```

The conditions (all must hold; a list means any one of them):

| Condition | Holds when |
|---|---|
| `combo_at_least = n`, `combo_below = n` | the combo is at least `n`, or below it (for a combo count, its count; for `combo stopped` and `retort`, the combo that broke) |
| `broke_at_least = n`, `broke_below = n` | a combo broke from at least `n`, or from below it (`combo stopped`, `retort`) |
| `life = "danger"` (or `"low"`, `"high"`, `"full"`, or a list) | the life is in danger, below half, at least half, or full |
| `form = "rough"` (or `"even"`, `"strong"`, `"on_fire"`, or a list) | the play's form so far, where the game rates it (DDI, a play of your own) |
| `stretch = "comfortable"` (or `"fair"`, `"stretch"`, `"out_of_reach"`, or a list) | how the chart compares with the player's other plays |
| `plays_at_least = n`, `plays_below = n` | the player has played this chart at least `n` times before, or fewer |
| `favorite = true` (or `false`) | the chart is (or is not) one of the player's favorites |

Numbers are whole, from 0 to 1,000,000. The game knows these during a
play and on its results. A condition on something it does not know at
that moment (the life on the results, the stretch in a replay, the
plays before the game has read the player's history) is not met, so give every line at least one take without
conditions where you want it said always: a play gets ready the takes
without conditions it would without any, and up to eight of the line's
others beside them. On song select the game knows none of them yet, so
a take with conditions is never said there.

**`sense` on a take, `class` and `sense` on a line.** Each moment has a
class (see "When two lines meet") and a sense: praise, bad news or
neutral. A praise line can be cut by `retort` when a mistake lands
while it is said; bad news and neutral lines are not, and neither are
`spot clean` and `spot clean first` (since 2026-12-19: the spot was
played through, which a later mistake does not take back), whatever
sense a pack gives them. A pack may change either:

```lua
local pack = Announcer.pack()
local listed = {
  -- This take of a combo count is matter-of-fact, not praise: no retort.
  ["en/gameplay 100 combo/noted.ogg"] = { sense = "neutral" },
}
for _, file in ipairs(Announcer.files()) do
  pack:take(file, listed[file])
end
-- Every take of combo stopped waits like an event instead of cutting.
pack:line("gameplay combo stopped", { class = "event" })
pack:line("gameplay life lost", { sense = "bad_news" })
return pack
```

- `sense` is `"praise"`, `"bad_news"` or `"neutral"`; a take's own comes
  before its line's, which comes before the moment's.
- `class` is `"urgent"`, `"outcome"`, `"event"` or `"remark"` (never
  `"opening"`: that is the play's start's alone). A lower class waits
  where the moment's would cut; a higher one may cut a line the moment's
  would wait behind. `retort` takes its line's class too. `ready`,
  `restart` and `here we go` given a class keep their place at the
  play's start, but can then be cut as that class allows, where an
  opening never is.

The announcer studio warns of what these change, beside the line, and
never refuses the pack for it: a class lower or higher than its
moment's, a sense not its moment's (except a praise line's take made
neutral), an urgent take whose voice is longer than 1.5 s, and an
end-of-play line whose voice is still going when the results' grade
could first land.

## Made in the studio

The announcer studio (Options → Sound → Your own announcer) writes the
plain layout above while it can, and an `announcer.ini` and a script only
where that cannot say what the pack does. What it writes for each thing,
for an announcer named "My Voice":

- **One language, no tags, no recording on two lines:** the line folders
  at the pack's top, as StepMania reads them; no `announcer.ini`, no
  script.

  ```
  Announcers/My Voice/gameplay ready/ready.opus
  Announcers/My Voice/evaluation cheer/cheer.opus
  README.txt
  ```

- **Two languages or more:** a folder a language, and an `announcer.ini`
  declaring them, each named in itself, Mixed where it is turned on (the
  languages with recordings only):

  ```
  Announcers/My Voice/announcer.ini
  Announcers/My Voice/en/gameplay ready/ready.opus
  Announcers/My Voice/ja/gameplay ready/ready.opus
  ```

  ```ini
  ; announcer.ini, written by Dito Dito Infinito's announcer studio.

  [Announcer]
  Name=My Voice

  [Parameters]
  List=Language

  [Parameter Language]
  Type=Language
  Languages=en,ja
  Labels=English,日本語
  Mixed=1
  ```

- **Tags, and a recording said for several lines:** an `announcer.lua`
  besides, listing the recordings that say more of themselves by their
  paths in the pack (every other one is its folder's line, in its
  language folder's language), then the tags players may switch off and
  the languages. A recording on several lines is written once, in
  `shared/`:

  ```lua
  local pack = Announcer.pack()

  local listed = {
    ["en/evaluation cheer/damn.opus"] = { tags = { "rude" } },
    ["shared/awesome.opus"] = { events = { "gameplay 100 combo", "evaluation cheer" }, lang = "en" },
  }

  for _, file in ipairs(Announcer.files()) do
    pack:take(file, listed[file])
  end

  pack:tag("rude", { label = "Rude words", default = true })
  pack:languages({ "en", "ja" }, { mixed = true })
  return pack
  ```

  You may edit it by hand afterwards: it uses only what "A script" above
  describes. The studio writes the same bytes for the same pack, and reads
  a pack like this back into a draft (Advanced → Import a pack), saying
  what it cannot keep (a script of your own is not kept as written; its
  results are).

## The lines

**Who** says where a line comes from: **SM** for StepMania 5.1,
**Etterna** for Etterna, **ours** for this game. **Falls back to** is
the line spoken instead when a pack lacks this one; "nothing" means
silence.

### In play

| Folder | When | Falls back to | Who |
|---|---|---|---|
| `gameplay ready` | As the play begins, if the lead-in has room for it and `here we go` | nothing | SM |
| `gameplay restart` | In place of `ready`, when the play was restarted at once (R or `\` held or pressed twice) | `gameplay ready` | ours |
| `gameplay here we go normal` | Ending half a second before the first note. If the lead-in has room for only one line, this one; if none, neither | nothing | SM |
| `gameplay comment hot` | Now and then during the play (spaced as below), at full life; under DDI (since 2026-12-18) only in place of `remark strong` and `remark on fire` | nothing | SM |
| `gameplay comment good` | The same, otherwise; under DDI only in place of `remark even` | nothing | SM |
| `gameplay remark even` | Under DDI (since 2026-12-18), in place of `comment good`: now and then while the recent steps are fair to good (below) | `gameplay comment good` | ours |
| `gameplay remark strong` | Under DDI, the same while they are very good | `gameplay comment hot` | ours |
| `gameplay remark on fire` | Under DDI, the same while nearly every one is spot on | `gameplay comment hot` | ours |
| `gameplay remark rough` | Under DDI, while many are off or missed: once in each rough stretch (below). Ours has it since 2026-12-18 | nothing | ours |
| `gameplay comment danger` | The same, while the gauge is in danger (never with failing off), spaced by numbers of its own | nothing | SM |
| `gameplay comment oni` | The same, on a gauge of lives (StepMania's battery, DDR's LIFE4 and RISKY) | the life's comment above | SM |
| `gameplay 100 combo` … `gameplay 1000 combo` | The combo reaching each hundred | nothing | SM |
| `gameplay 1100 combo`, `gameplay 1200 combo` … | Each hundred past 1000 | `gameplay combo overflow` | ours |
| `gameplay 64 combo`, `gameplay 222 combo` … (any count) | The combo reaching that count, for a pack that counts its own way (64, 128, 256…) | nothing | ours |
| `gameplay combo overflow` | Each hundred past 1000 | nothing | SM |
| `gameplay combo stopped` | A combo of 50 or more broken (StepMania: above 50) | nothing | SM |
| `gameplay life lost` | A life lost on a gauge of lives | nothing | ours |
| `gameplay last life` | One life left | nothing | ours |
| `gameplay comeback` | Back from nearly failing (since 2026-12-16): the life was below the gauge's danger line for 4 s within 15 s, or fell below 10% at any point (since 2026-12-17), then climbed above half, however long that took, and stayed there for 8 s, counting only while notes are coming (a gap of more than 2 s between two notes stops the counts). At most twice a play; never where the play cannot fail, on a gauge of lives or in a battle | nothing | ours |
| `gameplay retort` | A mistake while praise (a combo count, `comment hot`, `comeback`; never `spot clean` or `spot clean first`, since 2026-12-19) is being said, or within 0.4 s after its voice ends (since 2026-12-17): a step missed or anything else that breaks the combo, and under DDI also a life lost of 10 or more. It cuts the praise and is said in place of `combo stopped` (one mistake, one line), never before half the praise's voice has been heard (since 2026-12-18): a mistake earlier waits till then, and an urgent line or the play's end coming meanwhile takes the praise, the retort left unsaid. At most twice a play, 60 s apart, never in a play's first 10 s; in a battle only against your own combo lines | nothing (`combo stopped` where it is due) | ours |
| `gameplay spot clean` | A trouble spot of the chart gone through with no mistake (since 2026-12-18): a passage where your recent plays of this chart keep going wrong, said at its end. The game works the spots out from your last 20 kept plays of the chart under the same rules (as song select shows the song), each counted up to where it ended: a four-beat part is trouble where at least three plays reached it, two of the last three that did went wrong in it, and it goes wrong at least twice as often as the chart's parts do; a spot is two or more such parts in a row (one clean part between them allowed), 16 beats at most, three spots a chart at most. A mistake is a step judged worse than your usual worst on the chart (the worst judgment still within 90% of the steps of your last five plays of it), a miss, a hold let go or a mine stepped on. Only in a play of your own (not autoplay or a battle); a spot gone wrong says nothing | nothing | ours |
| `gameplay spot clean first` | The same, where none of those plays went through it with no mistake | `gameplay spot clean` | ours |
| `gameplay spot ahead` | Before a trouble spot, timed so that its voice ends four beats before the spot's first step, but never less than 1 s nor more than 2 s before it (since 2026-12-19; until then about 4 s before the step): the beats are counted as the chart has them there, so a stop or a slower tempo among them makes them longer, and a fast tempo shorter. It starts as long before that as your take of it lasts, so a longer take starts earlier. Where another line is being said it waits, and is said only where its voice still ends before the spot's first step (else it is not said); a spot just after the first steps is warned as soon as they begin, where it can still end in time | nothing | ours |
| `gameplay full combo w1`, `w2`, `w3` | As the last note is judged, the full combo of that kind kept (W1: nothing worse than the first judgment, and so on); under rules other than DDI | `gameplay full combo` | ours |
| `gameplay full combo` | As the last note is judged, a full combo kept; under rules other than DDI | nothing | ours |
| `gameplay lamp break flag` | Under DDI, as the play ends: one break from a full combo | `gameplay cleared` | ours |
| `gameplay lamp full combo` | Under DDI, as the play ends: a full combo | `gameplay full combo w3`, `gameplay full combo`, `evaluation full combo w3`, `gameplay cleared` | ours |
| `gameplay lamp great flag` | Under DDI, as the play ends: a full combo with a single Great | `gameplay lamp full combo`, then as it | ours |
| `gameplay lamp glorious full combo` | Under DDI, as the play ends: a full combo of Glorious and better | `gameplay full combo w2`, `gameplay full combo`, `evaluation full combo w2`, `gameplay cleared` | ours |
| `gameplay lamp glorious flag` | Under DDI, as the play ends: a full combo with a single Glorious | `gameplay lamp glorious full combo`, then as it | ours |
| `gameplay lamp amazing full combo` | Under DDI, as the play ends: every step Amazing or better | `gameplay full combo w1`, `gameplay full combo`, `evaluation full combo w1`, `gameplay cleared` | ours |
| `gameplay cleared` | As the last note is judged (after the full combo's line, if one spoke); under DDI, as the play ends, for a plain clear and for Absolute Dito (its grade's line says it) | nothing | SM |
| `gameplay failed` | At the fail (at the end, for a play that fails at its end) | nothing | SM |

A combo line is any count a pack has a folder for: when the combo
reaches one, the highest reached that frame is said. Where a pack has
none for a hundred, nothing is said for it, but past 1000 `combo
overflow` is, as in StepMania (which says only the hundreds to 1000 and
the overflow, and passes over the other counts' folders).

The comments are spaced out (since round S2d; the numbers are
proposed, to be tuned by ear). StepMania says one every 10 s from the
play's start; here the first comes once 15 s of notes have come since
the first, and either 40 notes have been judged or 20 s of notes have
come (a break of more than 2 s between two notes not counting in either
time). After that, none until 5 s after the
voice of the last line said (of any kind) has ended, and 20 s after the
last comment started (10 s where the life is in another state: full,
otherwise, in danger). Nor is one started where its voice and 3 s more
would reach a line the game expects: the next combo count the pack has
a folder for (the time its step comes, if the combo holds), the play's
end line, or `spot ahead` where the pack has it (the time its voice
starts, since 2026-12-19); it waits for that line instead, and says the
life as it is then. Nor is one started from `spot ahead` to the end of
the spot it warns of (since 2026-12-19): one due then waits for the
spot's end. `comment danger` comes sooner: from 5 s of notes and
either 10 notes or 8 s of notes, 2 s after the last line's voice, and neither another comment
nor a line expected holds it back. `combo stopped` and `life lost` are
each not said again within 2 s of the last. Beyond that there is no
shared gap: what happens when two lines meet is below. A quit or a
restart stops what is speaking; a fail does not, so `gameplay failed`
carries into the results.

Under DDI, in a play of your own (since 2026-12-18; the numbers are
provisional), the comments come from how the recent steps went instead
of the life: the points of the last eight bars (four beats each) that
had notes, against the most they could give. Under 60% is rough, from
60% even, from 89% strong, from 98% on fire. The state moves only once
two bars in a row have ended on the same side of it (into the second
one's), and a remark is said only where the last bar ended agrees with
the state; otherwise it waits, and says the state as it is when it
agrees. `comment danger` and `comment oni` stay the life's, and a
battle says none of the remarks.

`remark rough` is said once a rough stretch (since 2026-12-18), in
every pack that has the folder, ours or yours: a stretch runs from the
state settling in rough until it settles in another band (a bar or two
of another band in between, with rough again after it, is the same
stretch). After your rough line has been said once, the rough remarks
raised again in that stretch are not said, and nothing else waits for
them; the next stretch says it again, spaced as above. A rough remark
that was raised and could not be said (held by the spacing and then
replaced, or still held when the play ended) does not use the stretch
up. So write it as one word of encouragement for a long bad passage,
not something to hear again and again. A pack without the folder says
nothing then, as before.

Under DDI (since 2026-12-16) the play's end says its lamp's line alone,
as the end comes (the last note judged, or the song's end where the
song plays on): one line, no `cleared` after it; `cleared` for a plain
clear and for Absolute Dito, `failed` for a fail. Under the other rules
the full combo's line and `cleared` after it, as above.

### When two lines meet (since 2026-12-16)

One line speaks at a time. Each moment has a class:

- **Opening**: `ready`, `restart`, `here we go` (placed by the play's
  start as above, never cut).
- **Urgent**: `combo stopped`, `last life`, and in a battle `attack
  incoming`, `life critical` and `eliminated`.
- **Outcome**: the play's end (`full combo`, the lamps, `cleared`,
  `failed`), the results' lines, a battle's stage and match outcomes,
  `last one standing`, a stage's places and standings, and `song
  finished`.
- **Event**: `life lost`, `comeback`, `retort`, the trouble spots' lines; in a battle the steps, `survivors`, `attack
  launched` and the openings of a match or a stage; song select's
  comments.
- **Remark**: the combo counts, the comments and the remarks; song
  select's intro.

A moment that comes while another line is being said:

| The new line's class | over an opening | over urgent | over an outcome | over an event | over a remark |
|---|---|---|---|---|---|
| Opening | waits | waits | waits | waits | waits |
| Urgent | waits | waits (a battle's urgent line cuts one that matters less: `eliminated` over `attack incoming` over `life critical` over `combo stopped` and `last life`) | waits | cuts | cuts |
| Outcome | waits | waits | waits | waits | cuts |
| Event | waits | waits | waits | waits | waits |
| Remark | waits | not said | not said | waits | waits |

A line that waits is said as the other's voice ends, if that is soon
enough: a combo count, `life lost`, `last life` and a battle's urgent
lines and events within 1 s of their moment, `combo stopped` within
0.6 s, a comment and `comeback` within 2 s, song select's lines and
`spot clean` within 1.5 s, `spot ahead` only where it still ends before
the spot's first step; the
outcomes wait as long as it takes. Otherwise it is not said. An attack
against you is said before its first shock comes into view or not at
all. A line that is cut fades out over 60 ms, the new line starting as the
fade begins. `retort` meets the praise it answers otherwise (since
2026-12-17): it cuts it, whatever their classes, once half its voice
has been heard (since 2026-12-18).

### How much it says (since 2026-12-19)

The player chooses how much the announcer says in Settings → Sound,
"Announcer lines": None, Sparse, Normal (the default) or Noisy. The
level moves how often lines are said in a play and which kinds speak;
it never changes what a line means or when its moment comes, and a pack
needs nothing new for it: the same folders, the same takes, at every
level.

- **None**: nothing is said anywhere (plays, song select, the results,
  a battle), as the announcer turned off was before. The voice chosen
  is kept for when the lines come back.
- **Sparse**: the remarks (the comments and the remarks above) wait
  longer: none before 30 s of notes and 80 notes or 40 s, 10 s after
  any line, 45 s from one remark to the next of the same state and
  30 s to one of another; a remark about failing waits 5 s after a
  line. `retort`, `spot clean` and `spot clean first` are not said, so
  a combo broken after praise says `combo stopped` itself. Everything
  else is said as at Normal: the openings, the combo counts, `combo
  stopped`, `life lost`, `last life`, `spot ahead`, the play's end and
  the results' lines.
- **Normal**: as the rest of this page says.
- **Noisy**: the remarks come sooner and closer: from 8 s of notes and
  20 notes or 12 s, 2.5 s after any line, 10 s apart (5 s where the
  state changed), started as long as they end 2 s before a line
  expected; a remark about failing from 3 s and 6 notes or 5 s, 1 s
  after a line.

Song select's lines, the results' lines and a battle's lines are the
same at Sparse, Normal and Noisy. A replay says what its play said,
whatever the level of whoever watches it, unless that is None.

### On the results

Exactly one of these, the first in this order that applies and that the
pack has; then `evaluation cheer`, once its voice ends. They are said as
the grade lands. The play's last line (`cleared`, `failed`) is let
finish first, unless more than 3 s of it are left, when it fades out. A
press that skips the grade's reveal fades out what is speaking, says
the line at once, and leaves the cheer out; with Settings opened over
the results before the grade lands, nothing is said.

| Folder | When | Who |
|---|---|---|
| `evaluation quit` | The player quit (nothing else then) | ours |
| `evaluation first clear` | The chart's first cleared play under these rules | ours |
| `evaluation new record` | A new best for the chart under these rules, after an earlier play (a first play's best speaks this only where nothing below applies) | SM |
| `evaluation full combo w1` … `w4` | A full combo of that kind (W4 only where the rules keep the combo on the fourth judgment) | SM |
| `evaluation aaaa`, `aaa`, `aa`, `a`, `b`, `c`, `d` | The grade, as one of StepMania's seven | SM |
| `evaluation aaaaa` | Etterna's top Wife grade, which no rules here give: said only in place of DDI's `evaluation grade absolute` (below) | Etterna |
| `evaluation e` | A failed play (falls back to `evaluation f`) | SM |
| `evaluation f` | A failed play, Etterna's name (falls back to `evaluation e`) | Etterna |
| `evaluation cheer` | After the line above (as its voice ends), for AA or better | SM |

Under DDI (since 2026-12-16) they are a queue instead, each said as the
one before it ends: the grade's own line, then `first clear` or `new
record`, then `near next`, then the cheer. No full combo's line (the
play's end said the lamp). A press that skips the reveal says the first
at once and leaves the rest out; a quit says `evaluation quit` alone, a
fail `evaluation e` alone.

| Folder | When | Falls back to |
|---|---|---|
| `evaluation grade absolute` | Under DDI, the grade lands: Absolute Dito | `evaluation aaaaa`, `evaluation aaaa` |
| `evaluation grade sss`, `ss`, `s`, `a`, `b`, `c`, `d` | Under DDI, the grade lands: that letter | `evaluation aaa`, `aa`, `a`, `b`, `c`, `d`, `d` |
| `evaluation first clear` | After the grade's line: the chart's first clear under these rules. A play with an assist counts every clear before it; a play without one only the clears without one | nothing |
| `evaluation new record` | After the grade's line: a new best, after an earlier play of the same kind | nothing |
| `evaluation near next` | After those: the next letter was one note away (as the results' hint under the grade says; never at SSS or Absolute Dito) | nothing |
| `evaluation cheer` | Last, for SS or better | nothing |

Where a pack lacks the full combo's line, the grade speaks (StepMania
says nothing then). Grades become StepMania's seven by letter for
rules whose grades are those letters (SM5's; DDR's, their `+` and `-`
dropped), and by place for the rest, rounded as StepMania 5.1 does (ITG's
★★★★ and ★★★ are `aaaa`, ★★ and ★ `aaa`, and so on). FFR's rules have no
grades, so no grade line. Autoplay, replays, playtests, calibration,
the studio's scenes, the CPU player and a battle stage say neither
`first clear` nor `new record`; nor does a play before the game has read
the player's history (the web page just opened, a history that could not
be read): it cannot tell a first clear from a fifth.

### On song select

| Folder | When | Who |
|---|---|---|
| `select music intro` | Each time song select shows | SM |
| `select music comment chasing` | A chart started that you have been trying to better lately: played at least three times in the last 30 days, the best not improved in the last three, and the next grade close (or the chart a fair stretch for you) | ours |
| `select music comment favorite` | A chart started of a song marked as a favorite | ours |
| `select music comment stretch` | Under DDI, a chart started above what you play comfortably, judged from your own plays | ours |
| `select music comment comfortable` | Under DDI, a chart started well within what you play comfortably | ours |
| `select music comment repeat` | A chart started (Enter or Start) that was played in this run | SM |
| `select music comment new` | A chart started that has never been played under these rules | SM |
| `select music comment hard` | A chart started of meter 10 or more, where how hard it is for you is not known yet | SM |
| `select music comment general` | Any other chart started | SM |

The first that applies is said, in the table's order (since
2026-12-18). The four of ours read your plays once the game has read
its history: before that, in a multiplayer room and in a list of songs
shared with you, the comment is StepMania's. Where a pack lacks one of ours, the comment StepMania's
rule gives that chart (repeat, new, hard or general) is said in its
place, so a pack made for StepMania speaks as it always did. Where how
hard a chart is for you is known, a chart that is neither a stretch nor
comfortable says `general` (or `repeat`, `new`), not `hard`.

A comment cuts the intro (it fades out); a line asked for while another
speaks waits for it up to 1.5 s.

### In battle

Ours, heard only in multiplayer battles (for now the CPU practice of
the multiplayer prototype, plan `multiplayer-prototype-progress`,
M4), never in a play of your own. Each names one moment of a battle as
the local player lives it (plan `multiplayer`, "Announcer events
implied by the mechanism"). During a stage the routine lines of a play
are left out (the comments, `life lost`, `last life` and the results'
grades, records and cheer): the battle's lines speak instead, and a pack
without them is quiet but for its fallbacks (our own announcers have
them all). The combo lines stay (`gameplay <N> combo`,
`gameplay combo overflow`, `gameplay combo stopped`; since 2026-11-15),
and so do `gameplay retort` against them (since 2026-12-17) and the
lines of your own play's end (since 2026-11-15 too), as
a play of your own says them under DDI (since 2026-12-16): the lamp's
line, or `gameplay cleared`, or `gameplay failed`. They meet the
battle's lines as above (since 2026-12-16): an attack against you cuts
a combo count, a combo count is not said over an urgent line, and so
on. None of them begins where a step's line is due before it would
end. `cleared` and
`failed` are not said once a line has told you the stage's outcome (you
are out, with `battle eliminated` or `failed` in its place; you are the
last one standing before the song's end, or `battle mark knockout` said
in its place): that line stands, so a chart's clear is never heard
after a win. A lamp above a plain clear is still said then, at the end
of your own play, and by its own line or one of a full combo's: where a
pack has none of them and would come down to `gameplay cleared`,
nothing is said (since 2026-12-23). A quit stage still says
`evaluation quit`.

On a stage's results (since 2026-12-16) the grade's line is said as the
grade lands (`evaluation e` where you went out), then your place in the
stage as its points come into the standings, then, as the rows slide,
the change in the standings (nothing on the match's first stage or
where your place is unchanged), or on the match's final stage your
place in the match. A shared place is said as that place (a shared
first by its own line). Under reduced motion, or where the room
confirmed the stage after a press, the place and the change are said
in turn at once. A press that skips with the places known leaves them
out; a press during the slide fades what is speaking and says nothing
more. Someone watching the stage hears none of them.

| Folder | When | Falls back to |
|---|---|---|
| `battle match begin` | As the first stage of a match starts (a one-stage match's too), in place of `ready` | `battle stage begin`, then `gameplay ready` |
| `battle stage begin` | As a later stage starts, in place of `ready` | `gameplay ready` |
| `battle final stage` | As the last stage of a match of two or more starts, in place of `ready`: a counted match's last stage, or the song marked as the last of an open match (on the Ready card, More, or by the room's limit on stages; since 2026-11-19) | `battle stage begin`, then `gameplay ready` |
| `battle life critical` | Your life is about to run out while you are still in (the gauge entering danger), once a stage | `gameplay comment danger` |
| `battle attack incoming` | An attack against you is on its way (a battle with attacks): as it is committed, before its shocks can be seen, or not at all; not again for an attack within six seconds of the one before | nothing |
| `battle attack launched` | Your own attack was sent (your attack power was full) | nothing |
| `battle step up` | Under "Charts: Adaptive", you step up to a harder chart: as its notes begin (not when the step is decided); never over a line being said, at most a second late, else shown | nothing |
| `battle step down` | Under "Charts: Adaptive", your life ran out and you step down to an easier chart: as its notes begin; as `battle step up` otherwise | nothing |
| `battle survivors 4`, `battle survivors 2` | The players still in become four, or two, having been more; only the count reached (one passed over in the same moment is not said) | nothing |
| `battle eliminated` | Your life runs out: you are out of the stage | `gameplay failed` |
| `battle last one standing` | Everyone else is out before the song ends: you alone win the stage, as it is decided (the song goes on for you). In a stage of two won by a knockout, `battle mark knockout` is said in its place, or nothing where the end of your play already said that line (since 2026-12-24) | `battle stage won` |
| `battle stage drawn` | You share the stage's first place as it is decided (the last ones out together) | nothing |
| `battle mark knockout` | At the end of your play, in place of `gameplay cleared` (a plain clear or ABSOLUTE DITO; since 2026-12-20): an attack you sent was still on its way or under way when the player it was sent to went out. The highest mark. Also in place of `battle last one standing`, as the stage is decided, in a stage of two (you and one other player) that you win before the song ends by such a knockout (since 2026-12-20), unless the end of your play already said it (since 2026-12-24) | `gameplay cleared` at the end of your play; in place of `battle last one standing`, that line, then `battle stage won` |
| `battle mark climbed back` | The same, where no higher mark was earned: under "Charts: Adaptive" you stepped down, later stepped up, and ended on a chart as hard as the one you started on, or harder | `gameplay cleared` |
| `battle mark every shock dodged` | The same: shocks reached your field and you stepped on none of them (none still to come as your play ended) | `gameplay cleared` |
| `battle mark never in trouble` | The same: an attack reached your field and your life never went under half, no shock still to come | `gameplay cleared` |
| `battle stage first` | On the results, as the points come in: first in the stage | `battle stage won` |
| `battle stage first shared` | The same, first shared | `battle stage first`, `battle stage drawn` |
| `battle stage second`, `third` | The same, second or third | `battle stage not won` |
| `battle stage placed` | The same, fourth or lower | `battle stage not won` |
| `battle standings lead` | On the results, as the rows slide: up into first in the match | `battle standings up` |
| `battle standings up`, `down` | The same: up, or down, in the match | nothing |
| `battle match first` | On a match's final stage, as the rows slide: first in the match | `battle match won` |
| `battle match first shared` | The same, first shared | `battle match first`, `battle match drawn` |
| `battle match second`, `third` | The same, second or third | `battle match not won` |
| `battle match placed` | The same, fourth or lower | `battle match not won` |
| `battle stage won`, `battle stage not won`, `battle match won`, `battle match not won`, `battle match drawn` | No longer said for themselves (since 2026-12-16): said in place of the lines above where a pack lacks them | nothing |
| `battle song finished` | No longer said (since 2026-12-16) | nothing |

A line of this table that tells you the stage's outcome during your
play (`battle eliminated`, `battle last one standing` or `battle mark
knockout` in its place, `battle stage drawn`) is not said, nor another
in its place, where the line it comes to, its own or one it falls back
to, is the very one the end of your play already said (since
2026-12-24).

A stage opens with one line, never two: the match's beginning on its
first stage (a one-stage match's too), the final stage's on its last
(an open match's song marked as its last included), else the stage's.

A stage's marks (since 2026-12-20) are feats of your own in a stage,
read at your play's end from what your own device knows then. Where
the end would say `gameplay cleared` (a plain clear or ABSOLUTE DITO),
the highest mark you earned is said in its place, in the order of the
table above, one only; a pack without that mark's line says `cleared`,
never a lower mark. A lamp above a plain clear says its own line and
no mark; a failed or quit play, and a stage you watch, none. Online a
knockout counts only once the other player's going out has reached
your device by the play's end.

A mark is not said where `cleared` would not be (since 2026-12-20):
after a line that told you the stage's outcome (you are the last one
standing, or the knockout's line was said in its place), or where a
step's line is due before it would end.

The end of your play in a stage (since 2026-12-23) waits for the shocks
sent against you: while one may still be stepped on after your last
note, nothing is said, and the lamp's line, `cleared` or your mark comes
as soon as none may, at the latest as your play is over (up to a second
after the last note). So the lamp said is the one your results show. A
player who goes out after that moment gives no knockout.

In a stage of two (you and one other player, a person or a CPU) that
you win before the song ends because the other went out while an
attack you sent was still on its way or under way, `battle mark
knockout` is said as the stage is decided, in place of `battle last one
standing` (since 2026-12-20); a pack without it says `battle last one
standing` there, as before. Like that line, it tells you the stage's
outcome: nothing more is said for the stage at the end of your play.
Where the stage is decided only after the end of your play, and that end
already said `battle mark knockout` as your mark, the line is not said
again, nor another in its place (since 2026-12-24).
In a stage of three or more, the last one standing is said as before,
whoever knocked the last one out.

`here we go` still ends half a second before the first note. One line
speaks at a time, as "When two lines meet" says; a line about a moment
that has passed is never said late (an attack against you is said
before its first shock comes into view, or shown). The game
never needs these lines: where a pack has no line for a moment in play
(or the announcer is off), the moment shows quietly beside the field
for a few seconds; the stage's and the match's outcomes are on the
results and in the room. The moments the design names that the
prototype cannot have yet (the readiness deadline, a watched stage, a
connection lost) have no lines yet.

### When a line is over (since 2026-11-17)

Wherever these rules say a line "is speaking", "is being said" or
"ends" (a line that waits for another to end, one passed over while
another speaks, `cleared` after the full combo's line, `here we go`
ending half a second before the first note), they mean the line's
voice, not the whole sound: the game finds where each sound's voice
ends and only a fading tail is left (a reverb, an echo), and counts the
line as said until then. The sound still plays to its end, and the next
line may start over its tail, the two heard together. The voice ends
at the end of the last 10 ms that is no more than 20 dB under the
sound's voiced level (the level of its parts within 30 dB of its
loudest); what follows is its tail only if it lasts a quarter of a
second or more (`voice-tail-v0`). A sound with no reverb, cut close to
its last word as most packs' are, has no tail: its line ends with its
sound, as before. A long quiet ending (breath, a held note fading away)
may count as a tail.

### Read, not spoken

These are recognized (and not reported as unknown), but nothing speaks
them: StepMania 3.9's `stage 1` … `stage final`, `stage event`,
`game over`, `caution`; screen lines such as `ScreenSelectStyle intro`
and the `select difficulty comment` family; `gameplay intro`,
`hurry up`, `title menu game name`, the idle comment, the course lines
and StepMania's `gameplay battle …` lines (which are not ours above). Calibration never speaks: nothing may cue the player.
