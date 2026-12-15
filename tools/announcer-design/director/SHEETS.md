# The new lines' sheets

<!-- Made by `cargo run -p ddi-director-study --bin sheets -- --write` from the study's sheets (`study/src/sheets.rs`); `cargo test -p ddi-director-study --test sheets` fails where this file differs. Edit the sheets, not this. -->

The sheets of the provisional lines, for moments the game does not
raise yet, with their provisional texts from
`tools/announcer-design/pack.toml`: placeholders, to be rewritten, never
bundled. The study's Lines tab shows every line's sheet.

#### The retort (proposed)

Line: `gameplay retort`.

**Said when**: Proposed, not in the game yet: Raised by the director
when a mistake (what breaks the combo; under DDI also a life loss of 10
or more) lands while a praise line is being said, or up to 0.4 s after
its voice ends (O5, decided 2026-12-15). Where it is due and the pack
has it, it is said instead of combo stopped (one mistake, one line). It
cuts the praise line (O4, decided 2026-12-15), with the cut's fade.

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
spot of this chart with no error inside it. An error is relative to the
player (O9, decided 2026-12-15): any judgment worse than their usual
floor on this chart (the worst judgment still within about 90% of its
notes over recent comparable plays), and a hold let go or a mine stepped
on always; clean is relative the same way. A four-beat part is a trouble
part where at least three kept plays reached it, two of the last three
that did had an error in it, and its error rate is at least twice the
player's mean part rate on this chart. Every kept play counts up to
where it ended, a clear, a fail or a quit, its last passage included; a
play is left out only as a poor outlier (O8, decided). A spot is two or
more trouble parts in a row (joined across one clean part), at most 16
beats; at most three spots a chart. Before a spot, the warning (O7,
decided: supported, silent where a pack has no line); for a spot failed,
nothing. Every number here is open.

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

#### A trouble spot ahead (decided: supported, silent, later)

Line: `gameplay spot ahead`.

**Said when**: Decided, not in the game yet: Before a trouble spot of
this chart (as spot clean's sheet says how a spot is found), raised a
little ahead of it, and said only where its voice ends before the spot's
first note: it waits behind another line no later than the spot less its
own voice, else it is not said. Its own line, no fallback: silent where
a pack has none, and none of the bundled packs has one. Built with or
after the trouble spots; never raised where a play has none (a battle
stage, a playtest). How far ahead it is raised, and its class (event)
and sense (neutral), are the draft's proposal (plan section 2.14).

**What the player just did or saw**: Nothing yet: they are a few seconds
from a part of this chart where they usually make mistakes. The screen
does not mark it.

**It may not assume**:

- Which part it is, or how long: never name it.
- That they will fail it, or that they know it is coming.
- That they have time to react: it may end just before the spot's first
  note.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, so long as its own voice can still end before the spot's first
note, then it is dropped.

**What may be heard just before it**:

- Often nothing: it is raised in the play's flow, not after a line.
- The end of any line it waited behind.

**What it cuts, and what cuts it**: Under the draft's director it may be
cut by urgent lines (a 60 ms straight fade, the new line starting as the
fade starts), and by a quit or a restart (a 60 ms straight fade). Its
text should make sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Event, neutral.

**If a pack lacks it**: gameplay spot ahead: nothing in its place;
silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Tricky part coming up!"

**Show me**: the study's scenario `spot-ahead`.

#### The comeback (decided)

Line: `gameplay comeback`.

**Said when**: Decided, not in the game yet: The maintainer's rule (O12,
decided 2026-12-15), read from the life gauge: after a near fail, life
below the gauge's danger line (20%) for 4 s in all within the last 15 s,
life held above 50% for 8 s; a fall to 50% or under starts that count
again, and the climb may take as long as it takes. Both counts run only
while notes are coming: a gap of more than 2 s between two notes stops
them. One a near fail, at most two a play. Not where the play cannot
fail, on a gauge with no danger line or a gauge of lives, nor in a
battle stage for now. No danger line need have been said before it. 4,
15 and 8 s are to be tuned by ear, the 2 s gap too.

**What the player just did or saw**: They nearly failed: their gauge sat
near empty for a while. Then they found their pace again, and the gauge
has stayed above half for the last several seconds.

**It may not assume**:

- That they will clear the chart: the gauge may fall again.
- That a danger line was said before it (it may have been dropped, or
  the pack has none).
- That the recovery just happened: it held for 8 s, so the climb was a
  while ago.
- Accuracy: the gauge can climb with middling judgments.

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind any line it waits for that line's voice to
end, up to 2 s after it is raised, then it is dropped.

**What may be heard just before it**: The end of any line it waited
behind.

**What it cuts, and what cuts it**: Under the draft's director it may be
cut by urgent lines and the retort, where a mistake lands while it is
said (a 60 ms straight fade, the new line starting as the fade starts),
and by a quit or a restart (a 60 ms straight fade). Its text should make
sense cut short.

**Where**: Told in a play, a replay, and a playtest.

**Class and sense**: Event, praise.

**If a pack lacks it**: gameplay comeback: nothing in its place;
silence.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "What a comeback!"

**Show me**: the study's scenario `comeback`.

#### The evaluation: rough (proposed)

Line: `gameplay remark rough`.

**Said when**: Proposed, not in the game yet: When the hidden evaluation
enters Rough: the play's accuracy trend over the last bars has been
below what is expected for two bars by at least 3 points (no expectation
known: under 60%). States change only after two bars the other way.
Decided 2026-12-15: DDI's hot and good move to the evaluation at once
(O14), none in a stage (O15). Every number here is open.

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
heartbeat made slower). O14 decided 2026-12-15 (at once, under DDI);
every number open.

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
2 points. O14 and O15 decided 2026-12-15 (at once under DDI; none in a
stage); every number open.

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
for two bars, or 98% and up whatever is expected. O14 and O15 decided
2026-12-15 (at once under DDI; none in a stage); every number open.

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
a stretch. Decided 2026-12-15: on a start only (O6); the plain gap to
the next letter's floor now, the best play's next_hint later (O10).
Every number is open.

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

#### The play's end: Break Flag (the lamp)

Line: `evaluation lamp break flag`.

**Said when**: Decided, not in the game yet: Under DDI, at the play's
end, as the last note is judged, in place of today's full combo line;
cleared follows at its voiced end. Only for a lamp above Clear: a plain
Clear says cleared and a fail failed, as today, and Absolute Dito has no
lamp line there (the end silent, assumed; its own line says it as the
grade lands). It reads the play's own lamp, so a stray press counted as
a Boo makes it the Break Flag's line where today's full combo rule,
which counts no Boo, would say a full combo. Never on the results: a
full combo is said once.

**What the player just did or saw**: The last note has just been judged,
and the play came to exactly one break (a Good, a Too late or a Miss, a
mine stepped on, a hold or roll let go, or a stray press counted as a
Boo); everything else kept the combo. Nothing on the field shows it (no
full-combo effect is drawn): the results show BREAK FLAG in gold beside
the grade as it lands.

**It may not assume**:

- That the combo broke: a hold let go or a Boo counts as the break but
  leaves the combo running, and the combo counter may show no break at
  all.
- Which judgment it was, or where.
- The grade or the score: the grade lands on the results 3 to 6 s later.
- That cleared has been said (it comes after).

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, urgent lines, outcome lines,
and event lines it waits for that line's voice to end, as long as it
takes.

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by the retort, where a
  mistake lands while it is said (a 60 ms straight fade, the new line
  starting as the fade starts), and by a quit or a restart (a 60 ms
  straight fade). Its text should make sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp break flag: nothing in its
place; cleared alone, which follows it anyway.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Break flag! Just one slip."
- "A break flag! So close."

**Show me**: the study's scenario `lamp-break-flag-b`.

#### The play's end: Full Combo (the lamp)

Line: `evaluation lamp full combo`.

**Said when**: Decided, not in the game yet: Under DDI, at the play's
end, as the last note is judged, in place of today's full combo line;
cleared follows at its voiced end. Only for a lamp above Clear: a plain
Clear says cleared and a fail failed, as today, and Absolute Dito has no
lamp line there (the end silent, assumed; its own line says it as the
grade lands). It reads the play's own lamp, so a stray press counted as
a Boo makes it the Break Flag's line where today's full combo rule,
which counts no Boo, would say a full combo. Never on the results: a
full combo is said once.

**What the player just did or saw**: The last note has just been judged:
no break, the worst judgment a Great, more than one of them. Nothing on
the field shows it (no full-combo effect is drawn): the results show
FULL COMBO beside the grade as it lands.

**It may not assume**:

- A high grade: a full combo of Greats may be an A or lower.
- The grade or the score: the grade lands on the results 3 to 6 s later.
- That cleared has been said (it comes after).

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, urgent lines, outcome lines,
and event lines it waits for that line's voice to end, as long as it
takes.

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by the retort, where a
  mistake lands while it is said (a 60 ms straight fade, the new line
  starting as the fade starts), and by a quit or a restart (a 60 ms
  straight fade). Its text should make sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp full combo: evaluation full
combo w3, then cleared alone, which follows it anyway.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Full combo!"
- "A full combo! Nicely kept."

**Show me**: the study's scenario `lamp-full-combo-a`.

#### The play's end: Great Flag (the lamp)

Line: `evaluation lamp great flag`.

**Said when**: Decided, not in the game yet: Under DDI, at the play's
end, as the last note is judged, in place of today's full combo line;
cleared follows at its voiced end. Only for a lamp above Clear: a plain
Clear says cleared and a fail failed, as today, and Absolute Dito has no
lamp line there (the end silent, assumed; its own line says it as the
grade lands). It reads the play's own lamp, so a stray press counted as
a Boo makes it the Break Flag's line where today's full combo rule,
which counts no Boo, would say a full combo. Never on the results: a
full combo is said once.

**What the player just did or saw**: The last note has just been judged:
no break, exactly one Great, every other tap Glorious or better: one
judgment short of a Glorious Full Combo. Nothing on the field shows it
(no full-combo effect is drawn): the results show GREAT FLAG beside the
grade as it lands.

**It may not assume**:

- Where the one Great was.
- That they know the flag's name: say what it means (one away from the
  next full combo).
- The grade or the score: the grade lands on the results 3 to 6 s later.
- That cleared has been said (it comes after).

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, urgent lines, outcome lines,
and event lines it waits for that line's voice to end, as long as it
takes.

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by the retort, where a
  mistake lands while it is said (a 60 ms straight fade, the new line
  starting as the fade starts), and by a quit or a restart (a 60 ms
  straight fade). Its text should make sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp great flag: evaluation lamp full
combo, then evaluation full combo w3, then cleared alone, which follows
it anyway.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Great flag! Just one great."
- "A great flag!"

**Show me**: the study's scenario `lamp-great-flag-s`.

#### The play's end: Glorious Full Combo (the lamp)

Line: `evaluation lamp glorious full combo`.

**Said when**: Decided, not in the game yet: Under DDI, at the play's
end, as the last note is judged, in place of today's full combo line;
cleared follows at its voiced end. Only for a lamp above Clear: a plain
Clear says cleared and a fail failed, as today, and Absolute Dito has no
lamp line there (the end silent, assumed; its own line says it as the
grade lands). It reads the play's own lamp, so a stray press counted as
a Boo makes it the Break Flag's line where today's full combo rule,
which counts no Boo, would say a full combo. Never on the results: a
full combo is said once.

**What the player just did or saw**: The last note has just been judged:
no break, the worst judgment a Glorious, more than one of them. Nothing
on the field shows it (no full-combo effect is drawn): the results show
GLORIOUS FULL COMBO beside the grade as it lands.

**It may not assume**:

- The grade: SS and SSS both come with it.
- The grade or the score: the grade lands on the results 3 to 6 s later.
- That cleared has been said (it comes after).

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, urgent lines, outcome lines,
and event lines it waits for that line's voice to end, as long as it
takes.

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by the retort, where a
  mistake lands while it is said (a 60 ms straight fade, the new line
  starting as the fade starts), and by a quit or a restart (a 60 ms
  straight fade). Its text should make sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp glorious full combo: evaluation
full combo w2, then cleared alone, which follows it anyway.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "A glorious full combo!"
- "Glorious full combo! Beautiful."

**Show me**: the study's scenario `lamp-glorious-full-combo-sss`.

#### The play's end: Glorious Flag (the lamp)

Line: `evaluation lamp glorious flag`.

**Said when**: Decided, not in the game yet: Under DDI, at the play's
end, as the last note is judged, in place of today's full combo line;
cleared follows at its voiced end. Only for a lamp above Clear: a plain
Clear says cleared and a fail failed, as today, and Absolute Dito has no
lamp line there (the end silent, assumed; its own line says it as the
grade lands). It reads the play's own lamp, so a stray press counted as
a Boo makes it the Break Flag's line where today's full combo rule,
which counts no Boo, would say a full combo. Never on the results: a
full combo is said once.

**What the player just did or saw**: The last note has just been judged:
no break, exactly one Glorious, every other tap Amazing or better: one
judgment short of an Amazing Full Combo. Nothing on the field shows it
(no full-combo effect is drawn): the results show GLORIOUS FLAG beside
the grade as it lands.

**It may not assume**:

- Where the one Glorious was.
- The grade or the score: the grade lands on the results 3 to 6 s later.
- That cleared has been said (it comes after).

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, urgent lines, outcome lines,
and event lines it waits for that line's voice to end, as long as it
takes.

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by the retort, where a
  mistake lands while it is said (a 60 ms straight fade, the new line
  starting as the fade starts), and by a quit or a restart (a 60 ms
  straight fade). Its text should make sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp glorious flag: evaluation lamp
glorious full combo, then evaluation full combo w2, then cleared alone,
which follows it anyway.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "Glorious flag! Just one short."
- "A glorious flag!"

**Show me**: the study's scenario `lamp-glorious-flag-ss`.

#### The play's end: Amazing Full Combo (the lamp)

Line: `evaluation lamp amazing full combo`.

**Said when**: Decided, not in the game yet: Under DDI, at the play's
end, as the last note is judged, in place of today's full combo line;
cleared follows at its voiced end. Only for a lamp above Clear: a plain
Clear says cleared and a fail failed, as today, and Absolute Dito has no
lamp line there (the end silent, assumed; its own line says it as the
grade lands). It reads the play's own lamp, so a stray press counted as
a Boo makes it the Break Flag's line where today's full combo rule,
which counts no Boo, would say a full combo. Never on the results: a
full combo is said once.

**What the player just did or saw**: The last note has just been judged:
no break, every tap Amazing or better, but not every one Absolute (that
would be Absolute Dito, which has no line at the play's end). Nothing on
the field shows it (no full-combo effect is drawn): the results show
AMAZING FULL COMBO beside the grade as it lands.

**It may not assume**:

- That it was perfect: Absolute Dito is the perfect play.
- The grade or the score: the grade lands on the results 3 to 6 s later.
- That cleared has been said (it comes after).

**How late it can be heard**: Under the draft's director: at once where
the voice is free; behind opening lines, urgent lines, outcome lines,
and event lines it waits for that line's voice to end, as long as it
takes.

**What may be heard just before it**:

- The end of one of the opening lines, urgent lines, outcome lines, and
  event lines it waited behind.
- One of the remarks cut short by it.

**What it cuts, and what cuts it**:

- It cuts remarks being said (a 60 ms straight fade, the new line
  starting as the fade starts).
- Under the draft's director it may be cut by the retort, where a
  mistake lands while it is said (a 60 ms straight fade, the new line
  starting as the fade starts), and by a quit or a restart (a 60 ms
  straight fade). Its text should make sense cut short.

**Where**: Told in a play, a battle stage, a replay, and a playtest.

**Class and sense**: Outcome, praise.

**If a pack lacks it**: evaluation lamp amazing full combo: evaluation
full combo w1, then cleared alone, which follows it anyway.

**Provisional texts** (Mr. Clank, English, to be rewritten):

- "An amazing full combo!"
- "Amazing full combo! Every step!"

**Show me**: the study's scenario `lamp-amazing-full-combo-sss`.

#### Results: a D

Line: `evaluation grade d`.

**Said when**: Decided, not in the game yet: Under DDI, on the results
as the grade lands, the first of the results' lines: the lamp's line,
where the play earned one above Clear, was said at the play's end, and
none is said on the results. Then at most one of first clear, new record
or near the next letter, then the cheer from SS up, as today; every line
that applies is said (O19: no cap). After a press that skipped the
reveal, it alone is said (O18: the first). Not on a fail's or a quit's
results. A StepMania-family pack without it says the folder today's game
says for that grade.

**What the player just did or saw**: A D has just landed: they cleared,
under 42 %. The wheel came to rest on the lowest letter.

**It may not assume**:

- That it was close to failing: a D covers every clear under 42 %.
- That it was their first try, or a hard chart.

**How late it can be heard**:

- Decided: told as the grade lands 2.16 s to 5 s after the results open,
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

#### Results: a C

Line: `evaluation grade c`.

**Said when**: Decided, not in the game yet: Under DDI, on the results
as the grade lands, the first of the results' lines: the lamp's line,
where the play earned one above Clear, was said at the play's end, and
none is said on the results. Then at most one of first clear, new record
or near the next letter, then the cheer from SS up, as today; every line
that applies is said (O19: no cap). After a press that skipped the
reveal, it alone is said (O18: the first). Not on a fail's or a quit's
results. A StepMania-family pack without it says the folder today's game
says for that grade.

**What the player just did or saw**: A C has just landed: 42 % to under
60 %.

**It may not assume**: That it is better or worse than their last play:
new record says that.

**How late it can be heard**:

- Decided: told as the grade lands 2.16 s to 5 s after the results open,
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

**Show me**: the study's scenario `lamp-clear-c`.

#### Results: a B

Line: `evaluation grade b`.

**Said when**: Decided, not in the game yet: Under DDI, on the results
as the grade lands, the first of the results' lines: the lamp's line,
where the play earned one above Clear, was said at the play's end, and
none is said on the results. Then at most one of first clear, new record
or near the next letter, then the cheer from SS up, as today; every line
that applies is said (O19: no cap). After a press that skipped the
reveal, it alone is said (O18: the first). Not on a fail's or a quit's
results. A StepMania-family pack without it says the folder today's game
says for that grade.

**What the player just did or saw**: A B has just landed: 60 % to under
75 %.

**It may not assume**: That it is better or worse than their last play:
new record says that.

**How late it can be heard**:

- Decided: told as the grade lands 2.16 s to 5 s after the results open,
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

**Show me**: the study's scenario `lamp-break-flag-b`.

#### Results: an A

Line: `evaluation grade a`.

**Said when**: Decided, not in the game yet: Under DDI, on the results
as the grade lands, the first of the results' lines: the lamp's line,
where the play earned one above Clear, was said at the play's end, and
none is said on the results. Then at most one of first clear, new record
or near the next letter, then the cheer from SS up, as today; every line
that applies is said (O19: no cap). After a press that skipped the
reveal, it alone is said (O18: the first). Not on a fail's or a quit's
results. A StepMania-family pack without it says the folder today's game
says for that grade.

**What the player just did or saw**: An A has just landed: 75 % to under
89 %.

**It may not assume**:

- A full combo: where there was one, the lamp's line at the play's end
  said it.
- That the next letter was near: near the next letter says that.

**How late it can be heard**:

- Decided: told as the grade lands 2.16 s to 5 s after the results open,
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

**Show me**: the study's scenario `lamp-full-combo-a`.

#### Results: an S

Line: `evaluation grade s`.

**Said when**: Decided, not in the game yet: Under DDI, on the results
as the grade lands, the first of the results' lines: the lamp's line,
where the play earned one above Clear, was said at the play's end, and
none is said on the results. Then at most one of first clear, new record
or near the next letter, then the cheer from SS up, as today; every line
that applies is said (O19: no cap). After a press that skipped the
reveal, it alone is said (O18: the first). Not on a fail's or a quit's
results. A StepMania-family pack without it says the folder today's game
says for that grade.

**What the player just did or saw**: An S has just landed: 89 % to under
95 %.

**It may not assume**: A full combo: where there was one, the lamp's
line at the play's end said it.

**How late it can be heard**:

- Decided: told as the grade lands 2.16 s to 5 s after the results open,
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

**Show me**: the study's scenario `lamp-great-flag-s`.

#### Results: an SS

Line: `evaluation grade ss`.

**Said when**: Decided, not in the game yet: Under DDI, on the results
as the grade lands, the first of the results' lines: the lamp's line,
where the play earned one above Clear, was said at the play's end, and
none is said on the results. Then at most one of first clear, new record
or near the next letter, then the cheer from SS up, as today; every line
that applies is said (O19: no cap). After a press that skipped the
reveal, it alone is said (O18: the first). Not on a fail's or a quit's
results. A StepMania-family pack without it says the folder today's game
says for that grade.

**What the player just did or saw**: An SS has just landed: 95 % to
under 99 %. The cheer follows it.

**It may not assume**: A full combo: where there was one, the lamp's
line at the play's end said it.

**How late it can be heard**:

- Decided: told as the grade lands 2.16 s to 5 s after the results open,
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

**Show me**: the study's scenario `lamp-glorious-flag-ss`.

#### Results: SSS (a top grade)

Line: `evaluation grade sss`.

**Said when**: Decided, not in the game yet: Under DDI, on the results
as the grade lands, the first of the results' lines: the lamp's line,
where the play earned one above Clear, was said at the play's end, and
none is said on the results. Then at most one of first clear, new record
or near the next letter, then the cheer from SS up, as today; every line
that applies is said (O19: no cap). After a press that skipped the
reveal, it alone is said (O18: the first). Not on a fail's or a quit's
results. A StepMania-family pack without it says the folder today's game
says for that grade.

**What the player just did or saw**: SSS has just landed: 99 % or more,
after the longest wait the wheel has (5 s). The cheer follows it.

**It may not assume**:

- That it was perfect: Absolute Dito has its own line.
- A full combo: where there was one, the lamp's line at the play's end
  said it.

**How late it can be heard**:

- Decided: told as the grade lands 2.16 s to 5 s after the results open,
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

**Show me**: the study's scenario `lamp-amazing-full-combo-sss`.

#### Results: Absolute Dito (the top grade)

Line: `evaluation grade absolute`.

**Said when**: Decided, not in the game yet: Under DDI, on the results
as the grade lands, the first of the results' lines: the lamp's line,
where the play earned one above Clear, was said at the play's end, and
none is said on the results. Then at most one of first clear, new record
or near the next letter, then the cheer from SS up, as today; every line
that applies is said (O19: no cap). After a press that skipped the
reveal, it alone is said (O18: the first). Not on a fail's or a quit's
results. A StepMania-family pack without it says the folder today's game
says for that grade.

**What the player just did or saw**: Absolute Dito has just landed:
every tap and lift at the best judgment, no mine stepped on, every hold
and roll held. It is the top lamp and the top grade at once (ABSOLUTE
DITO beside it), and this one line says both. The play's end said
nothing of it (no lamp line there for Absolute Dito, and its end silent,
assumed: not even cleared), so this is the first word of it, after the
longest wait the wheel has (5 s). Also an autoplay's or a CPU's
(Absolute Bot), in a replay.

**It may not assume**:

- That a person played it: an autoplay's replay gets it too.
- That it is their first: first clear and new record say what is new.
- That cleared was said: under the assumed silent end it was not.

**How late it can be heard**:

- Decided: told as the grade lands 2.16 s to 5 s after the results open,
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

#### Results: near the next letter

Line: `evaluation near next`.

**Said when**: Decided, not in the game yet: Under DDI, after the
grade's line, where the results' own next-grade hint (`next-hint-v1`)
says the next letter was one change away (one more note at a tier or
better, one Miss fewer, and so on: the hint's smallest step changes one
note). In the results' order the maintainer decided on 2026-12-15: the
grade's line, then the record line, then near next. Never with first
clear or new record (the results say at most one of the three, as round
AV5 proposed), never after SSS or Absolute Dito, never on a fail's or a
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
- The play's end line (under DDI the lamp's line then cleared, cleared
  alone for a plain Clear, nothing for Absolute Dito (assumed), or
  failed; today's game says the full combo's line then cleared, cleared,
  or failed), begun at the last note: it may still be being said where
  nothing is revealed (a replay, a fail's results). A press that skips
  the reveal fades it (D3). Today this line then plays over it; under
  the draft's director the two never speak at once (D2): it waits for
  the end line's voice to end where at most 3 s is left, else cuts it
  (O17: cut).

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

**Show me**: the study's scenario `lamp-full-combo-a`.
