## The announcer studio (the web's, from Options → Sound): a page where
## someone records an announcer of their own. Every line the game speaks
## has a zone of its own, by a plain name, with when it speaks, examples
## to say, the recordings on it and buttons. The examples are an
## announcer's words in English or Japanese (data, never translated); the
## recordings' file names are data too.

# The labels of two buttons, as the sentences below name them: write them
# as the buttons are written (studio-add-recording without its "…",
# studio-take-which-line).
-studio-button-add-recording = Add recording
-studio-button-which-line = Which line?

# The page's title beside its back icon on a phone (about 20 letters).
studio-title = Announcer studio

# The page's name in its header, in small capitals: written in capitals
# where the language has them.
studio-heading = ANNOUNCER STUDIO

# The page's first paragraph (wrapped, the page's width).
# Variables:
#   $platform (String) - web or desktop
studio-intro = { $platform ->
    [web] Drop each recording of your voice on its line below, or add it with the line's { -studio-button-add-recording } button. Then use your announcer in the game, or export it to share.
   *[desktop] Add each recording of your voice with its line's { -studio-button-add-recording } button below. Then use your announcer in the game, or export it to share.
}

# Under the intro: what the two icon buttons beside each recording and
# example do (a play triangle; an eye, drawn, not written).
studio-icons-help = ▶ plays a recording or an example. The eye shows it said in the game, on the screen it is said on.

## The fields: a label at the left (about 12 letters), what was typed at
## the right, or a hint while it is empty.

studio-name = Name
studio-name-hint = Your announcer's name

# Who made the announcer, as its README credits them.
studio-author = By
studio-author-hint = Who made it

studio-license = License
studio-license-hint = How others may use it

## The page's buttons, side by side, each as wide as its text.

# Shows the next set of examples (each line's examples change language).
# Variables:
#   $set (String) - the set's name, written in its own language ("English", "日本語")
studio-examples = Examples: { $set }

# Stores the announcer as one the game can choose (Options → Sound).
studio-use-in-game = Use in the game

# Makes the announcer's zip, to save with the next press.
studio-export = Export…

# Saves the zip made (a download).
# Variables:
#   $file (String) - the zip's file name ("My Voice.zip")
studio-save = Save { $file }

# A warning under the buttons: the pack has more sounds, or more bytes,
# than the game keeps of an announcer.
# Variables:
#   $files (Number) - the most sounds an announcer keeps (2000)
#   $megabytes (Number) - the most megabytes it keeps (128)
studio-too-big = The pack is past what the game keeps of an announcer ({ $files } sounds, { $megabytes } MB): the last ones would be left out.

## The draft's languages, under the page's buttons: a sentence, then a
## row of buttons (one a language, each named in its own language, data),
## and where there are two or more a switch with a sentence under it.

# Where no language is named yet.
studio-languages-none = Its recordings are in one language. Name it, or add another, for a pack in several languages.

# Where one is named.
# Variables:
#   $language (String) - the language, named in itself ("English", "日本語")
studio-languages-one = Its recordings are in { $language }. Add another language for a pack in several.

# Where there are two or more: the buttons after it choose the one shown.
studio-languages-many = Each language has recordings of its own: the page shows the one chosen here.

# Buttons (the dialog they open lists the languages).
studio-name-language = Name its language…
studio-add-language = Add a language…

# Takes a language with nothing recorded off the pack.
# Variables:
#   $language (String) - the language, named in itself
studio-remove-language = Remove { $language }

# A switch's button: its name and its state, "on" or "off".
# Variables:
#   $state (String) - "on" or "off"
studio-mixed = { $state ->
    [on] Mixed languages: on
   *[off] Mixed languages: off
}

studio-mixed-description = Lets players choose Mixed too, which takes each line's recordings from every language.

# The language dialog's title and note: naming the language the
# recordings so far are in, or adding one.
studio-language-title-name = Which language are they in?
studio-language-note-name = The language its recordings so far are in.
studio-language-title-add = Add a language
studio-language-note-add = Its lines are recorded apart, and the page shows it next.

# In a line's zone, under when it is said, where the pack has two
# languages or more.
# Variables:
#   $languages (String) - the languages with a recording of it, named in themselves, apart by commas
studio-recorded-in = Recorded in { $languages }.

## Tags: words of the author's own on recordings (data, never translated:
## letters a to z, digits, - and _), in a fold of their own, and each
## recording's.

# Under a recording's name: its tags.
# Variables:
#   $tags (String) - its tags, apart by commas (data)
studio-take-tags = Tags: { $tags }

# A recording's button opening its tags' dialog.
studio-take-tags-button = Tags…

# The fold's label (about 16 letters).
# Variables:
#   $count (Number) - how many tags the pack uses
studio-tags = Tags ({ $count })

studio-tags-help = Tags are words of your own on recordings. A tag players may switch off becomes a row under your announcer in Settings, Sound.

# Under a tag's name.
# Variables:
#   $count (Number) - how many recordings carry it
studio-tag-used = { $count ->
    [one] On one recording.
   *[other] On { $count } recordings.
}

# A switch's button: whether players may switch the tag off.
# Variables:
#   $state (String) - "on" or "off"
studio-tag-switchable = { $state ->
    [on] Players can switch it off: yes
   *[off] Players can switch it off: no
}

# A field: the tag's name in Options (label about 12 letters).
studio-tag-label = In Settings
studio-tag-label-hint = Its name there

# A switch's button: whether the tag's recordings are said until a
# player switches it off (on), or not until switched on (off).
# Variables:
#   $state (String) - "on" or "off"
studio-tag-default = { $state ->
    [on] At first: on
   *[off] At first: off
}

studio-tag-default-description = On: its recordings are said until a player switches it off. Off: not until a player switches it on.

# What switching the tag off would do to a line all of whose recordings
# carry it: what the game says in its place.
# Variables:
#   $line (String) - the line's name
#   $instead (String) - the line said in its place
studio-tag-off-instead = Switched off, “{ $line }” has no recording left: “{ $instead }” is said in its place.
# Variables:
#   $line (String) - the line's name
studio-tag-off-silent = Switched off, “{ $line }” has no recording left: the game says nothing then.
# A multiplayer battle's line.
# Variables:
#   $line (String) - the line's name
studio-tag-off-shown = Switched off, “{ $line }” has no recording left: the game only shows the moment on screen.

# The same, for one of the pack's languages.
# Variables:
#   $line (String) - the line's name
#   $instead (String) - the line said in its place
#   $language (String) - the language, named in itself
studio-tag-off-instead-in = Switched off, “{ $line }” has no recording left in { $language }: “{ $instead }” is said in its place.
# Variables:
#   $line (String) - the line's name
#   $language (String) - the language, named in itself
studio-tag-off-silent-in = Switched off, “{ $line }” has no recording left in { $language }: the game says nothing then.
# Variables:
#   $line (String) - the line's name
#   $language (String) - the language, named in itself
studio-tag-off-shown-in = Switched off, “{ $line }” has no recording left in { $language }: the game only shows the moment on screen.

# The tags dialog's title.
# Variables:
#   $file (String) - the recording's file name
studio-tags-title = Tags of { $file }
studio-tags-note = A press puts a tag on the recording, or takes it off. The words after yours are suggestions.

# A tag the recording has, in the dialog's list (a dot before it, as
# other lists mark what is chosen; keep the dot).
# Variables:
#   $tag (String) - the tag (data)
studio-tag-on = ● { $tag }

studio-tag-new = New tag…
studio-tag-new-title = New tag
studio-tag-new-note = One word: letters a to z, digits, - and _ (24 at most).
studio-tag-not-a-word = Use only letters a to z, digits, - and _ (24 at most).

## A recording said for several lines (kept once, listed under each).

# Under a recording's name: the other lines it is said for.
# Variables:
#   $lines (String) - the lines' names, apart by commas
studio-take-also = Also said for: { $lines }.

# A recording's button opening the list of lines to say it for too.
studio-take-also-button = Also for…

# A recording said for this line besides its own, in this line's zone:
# its name (a file name, data).
# Variables:
#   $file (String) - the recording's file name
studio-take-shared-name = { $file } (shared)

# Under it: the line it was recorded for.
# Variables:
#   $line (String) - that line's name
studio-take-shared = Recorded for “{ $line }”, said for this line too.

# Its button: no longer said for this line.
studio-take-unshare = Not for this line

# The dialog of Also for…: its title and note.
studio-also-title = Also say it for…
# Variables:
#   $file (String) - the recording's file name
studio-also-note = { $file } is kept once and said for each line it is on.

## A pack made before with an announcer.ini or a script, imported: what
## the draft could not carry over, each a note under the page's status.

# Its script stopped (an error, or it named something the pack lacks).
# Variables:
#   $error (String) - why, as the game said it (data)
studio-lost-refused = Its script could not run ({ $error }): its recordings were read from their folders.
studio-lost-script = Its script is not kept as written: the studio writes its own from what it read.
# Variables:
#   $names (String) - the settings' names, as the pack names them (data)
studio-lost-settings = Its own settings ({ $names }) are not kept: its recordings were read as at their defaults.
studio-lost-by-language = Its script chooses recordings by the game's language: they were read as for English.
studio-lost-weights = How likely it makes some recordings is not kept: each is as likely as any other.
# Variables:
#   $count (Number) - how many recordings
#   $language (String) - the language they were put in, named in itself
studio-lost-every-language = { $count ->
    [one] One recording said in every language was put in { $language }.
   *[other] { $count } recordings said in every language were put in { $language }.
}
# Variables:
#   $count (Number) - how many recordings
studio-lost-two-languages = { $count ->
    [one] One recording taken in two languages was kept in the first.
   *[other] { $count } recordings taken in two languages were kept in the first.
}
# Its script gives a recording said for several lines other conditions
# (its "when") or another sense on each line; the draft keeps one of each
# for all its lines (studio-take-conditions, studio-take-sense).
# Variables:
#   $count (Number) - how many recordings
studio-lost-marks = { $count ->
    [one] One recording said for several lines has other moments or another sense on each: it keeps the first for all of them.
   *[other] { $count } recordings said for several lines have other moments or another sense on each: each keeps the first for all of them.
}

## Advanced: a fold (its label about 16 letters) holding the credits, the
## imports and three switches, each a button and a sentence under it.

studio-advanced = Advanced

studio-import-zip = Import a pack from a zip…
studio-import-folder = Import a pack folder…

# Under the two import buttons.
studio-import-description = An announcer pack made before, here or for StepMania: its recordings go on their lines.

# A switch's button: its name and its state, "on" or "off".
# Variables:
#   $state (String) - "on" or "off"
studio-tidy = { $state ->
    [on] Tidy recordings: on
   *[off] Tidy recordings: off
}

studio-tidy-description = Cuts the silence before and after each recording and evens its loudness with the game's own announcers'.

# Variables:
#   $state (String) - "on" or "off"
studio-stadium = { $state ->
    [on] Stadium effect: on
   *[off] Stadium effect: off
}

studio-stadium-description = Adds stadium microphone color, echo and reverb, with even volume in previews and exports.

# Variables:
#   $state (String) - "on" or "off"
studio-stepmania = { $state ->
    [on] Also for StepMania: on
   *[off] Also for StepMania: off
}

studio-stepmania-description = Writes only the sound formats StepMania reads (MP3, WAV and Ogg Vorbis), others as WAV.

# Shows more about each line and recording (their folders, the tidying).
# Variables:
#   $state (String) - "on" or "off"
studio-details = { $state ->
    [on] Details: on
   *[off] Details: off
}

studio-details-description = Shows each line's folder and what tidying did to each recording.

## Recordings no line was found for yet, in a zone at the top.

# The zone's heading.
# Variables:
#   $count (Number) - how many recordings wait
studio-unsorted = Not sorted yet ({ $count })

# Variables:
#   $platform (String) - web or desktop
studio-unsorted-help = { $platform ->
    [web] Press { -studio-button-which-line } to hear a recording and choose its line, or drop it on its line below.
   *[desktop] Press { -studio-button-which-line } to hear a recording and choose its line.
}

## The lines' sections: a heading each, then the zones of the lines the
## game says there.

studio-section-select = On the song select screen
studio-section-play = During gameplay
studio-section-results = On the results screen

# The lines heard only in multiplayer battles (against other players or
# CPUs), then a note under the heading: the studio has no scene for them
# yet, so their Hear buttons are missing.
studio-section-battle = In Battle
studio-section-battle-note = Heard only in Battle. There is no scene to hear them in here yet; where a pack has none of these, the game shows the moment quietly on screen.

## The lines' names: a zone's heading, a choice in the line picker, the
## scene's heading in quotes ("“Ready”"). Short: about 28 letters. Most
## name what the announcer says or the moment it says it.

studio-line-ready = Ready
studio-line-here-we-go = Here we go
studio-line-restart = Restart

# Comments said every 10 seconds of a play, by how it goes.
studio-line-comment-hot = Doing great
studio-line-comment-good = Doing fine
studio-line-comment-danger = In danger

# The comment on a life gauge of lives (a battery).
studio-line-comment-oni = On lives

# Remarks said now and then under DDI's rules, by how well the recent
# steps went (not by the life): in place of Doing great and Doing fine
# there.
studio-line-remark-rough = Going rough
studio-line-remark-even = Going steady
studio-line-remark-strong = Going strong
studio-line-remark-on-fire = On fire

# A combo reached: a count of notes in a row (each hundred, or any other
# count a pack has a line for).
# Variables:
#   $combo (String) - the combo ("100", "1500", "64")
studio-line-combo = { $combo } combo

# Past 1000 notes in a row, each hundred.
studio-line-combo-overflow = More combo

studio-line-combo-stopped = Combo broken
studio-line-full-combo = Full combo

# A full combo with every note at the best judgment.
studio-line-full-combo-w1 = Full combo, all perfect

# A full combo with every note at the second judgment or better.
studio-line-full-combo-w2 = Full combo, nearly perfect

# A full combo with every note at the third judgment or better.
studio-line-full-combo-w3 = Full combo, all good

# The play's end under DDI's rules, said for the words the results show
# beside the grade (never translated).
# Variables:
#   $lamp (String) - those words, in capitals ("GLORIOUS FLAG")
studio-line-lamp = Play's end: { $lamp }

studio-line-last-life = Last life
studio-line-life-lost = Life lost

# Back from nearly failing: the life came close to running out, then
# climbed back and held.
studio-line-comeback = Comeback

# A mistake made just as the announcer praises the player: the announcer
# cuts its praise short and answers the mistake.
studio-line-retort = Retort

# A trouble spot: a passage of a chart where the player's recent plays of
# it keep going wrong (worked out from those plays). Cleared: played
# through with no mistake this time.
studio-line-spot-clean = Trouble spot cleared

# The same, where none of the player's plays got through it with no
# mistake before.
studio-line-spot-clean-first = Trouble spot cleared, first time

# Said just before a trouble spot begins.
studio-line-spot-ahead = Trouble spot ahead
studio-line-cleared = Cleared
studio-line-failed = Failed
studio-line-quit = Quit
studio-line-first-clear = First clear
studio-line-new-record = New record

# The results' line for a grade of DDI's rules, as it lands.
# Variables:
#   $grade (String) - the grade as the results show it, never translated ("SS", "Absolute Dito")
studio-line-letter = DDI grade { $grade }

# Said on the results when one note judged better would have reached the
# next grade.
studio-line-near-next = Near the next grade

# The results' line for a grade.
# Variables:
#   $grade (String) - the grade's letters as StepMania names them ("AAA", "B")
studio-line-grade = Grade { $grade }

# The results' line for a failed play's grade.
# Variables:
#   $grade (String) - the grade's letter as StepMania names it ("E")
studio-line-grade-failed = Failed play ({ $grade })

# Said after the results' line of a play graded well.
studio-line-cheer = Cheer

# Said as song select shows.
studio-line-select-intro = Song select

# Said as a chart is chosen on song select, by the chart.
studio-line-select-new = A new chart
studio-line-select-repeat = Played again
studio-line-select-hard = A hard chart
studio-line-select-general = Any other chart

# Said as a chart is chosen on song select, from what the player's own
# plays say of it (the four above go by the chart alone): a chart they
# have been trying to do better on lately, a song marked as a favorite,
# a chart above or well within what they play comfortably.
studio-line-select-chasing = Chasing a better result
studio-line-select-favorite = A favorite
studio-line-select-stretch = A stretch
studio-line-select-comfortable = Comfortable

# The multiplayer battle's lines (studio-section-battle).
studio-line-battle-match-begin = Match begins
studio-line-battle-stage-begin = Stage begins
studio-line-battle-final-stage = Final stage
studio-line-battle-life-critical = Life critical

# An attack against the player is on its way (a battle with attacks).
studio-line-battle-attack-incoming = Attack incoming

# The player's own attack was sent (their attack power was full).
studio-line-battle-attack-launched = Attack launched

# The player steps up to a harder chart (a match's "Charts: Adaptive").
studio-line-battle-step-up = Step up

# The player steps down to an easier chart (a match's "Charts: Adaptive").
studio-line-battle-step-down = Step down

# The players still in a stage become this many.
# Variables:
#   $count (Number) - how many are left (4 or 2)
studio-line-battle-survivors = { $count } players left

# The player's life ran out: out of this stage.
studio-line-battle-eliminated = Out of the stage
studio-line-battle-stage-won = Stage won
studio-line-battle-stage-not-won = Stage not won
studio-line-battle-stage-drawn = Stage drawn

# The stage's winner played on to the song's end.
studio-line-battle-song-finished = Song finished after winning
studio-line-battle-match-won = Match won
studio-line-battle-match-not-won = Match not won
studio-line-battle-match-drawn = Match drawn

# Everyone else in the stage is out before the song ends.
studio-line-battle-last-one-standing = Last one standing

# A stage's results: the player's place in the stage, as its points come
# in ("placed": fourth or lower).
studio-line-battle-stage-first = Stage: first
studio-line-battle-stage-first-shared = Stage: first, shared
studio-line-battle-stage-second = Stage: second
studio-line-battle-stage-third = Stage: third
studio-line-battle-stage-placed = Stage: fourth or lower

# A stage's results: how the player's place in the match's standings
# changed, as the rows move.
studio-line-battle-standings-lead = Standings: took the lead
studio-line-battle-standings-up = Standings: up
studio-line-battle-standings-down = Standings: down

# A match's last stage's results: the player's place in the match.
studio-line-battle-match-first = Match: first
studio-line-battle-match-first-shared = Match: first, shared
studio-line-battle-match-second = Match: second
studio-line-battle-match-third = Match: third
studio-line-battle-match-placed = Match: fourth or lower

# A battle stage's marks: feats of the player's own in a stage, one of
# which is said at the end of their play in place of Cleared. "Shock":
# what an attack puts in a player's field, to step around.
studio-line-battle-mark-knockout = Mark: knockout
studio-line-battle-mark-climbed-back = Mark: climbed back
studio-line-battle-mark-every-shock-dodged = Mark: every shock dodged
studio-line-battle-mark-never-in-trouble = Mark: never in trouble

## When each line is said: a sentence under the line's name, wrapped.

studio-when-ready = As a song starts.
studio-when-here-we-go = Just before the first note: it ends half a second before it.
studio-when-restart = As a song starts again at once (R held, or pressed twice).
studio-when-comment-hot = Now and then while the life is full. Under DDI's rules, only in place of Going strong or On fire where the announcer lacks them.
studio-when-comment-good = Now and then otherwise. Under DDI's rules, only in place of Going steady where the announcer lacks it.
studio-when-comment-danger = Every 10 seconds while the life is about to run out.
studio-when-comment-oni = Every 10 seconds on a life gauge of lives (a battery).

# The remarks under DDI's rules (studio-line-remark-*): "now and then",
# as the comments are, while the play of one's own goes so; never in a
# battle.
# Rough's is said once in each rough stretch (since 2026-12-18): once,
# then not again until the play has settled in another band (gone
# better for a while) and turned rough again.
studio-when-remark-rough = Under DDI's rules, once while many of the recent steps are off or missed, and not again until the play has gone better for a while and turned rough again.
studio-when-remark-even = Under DDI's rules, now and then while the recent steps are fair to good.
studio-when-remark-strong = Under DDI's rules, now and then while the recent steps are very good.
studio-when-remark-on-fire = Under DDI's rules, now and then while nearly every recent step is spot on.

# A combo line.
# Variables:
#   $count (Number) - the combo (100, 64, 1024)
studio-when-combo = { $count } notes in a row.

# A combo line past 1000: the game says it where it has it, else More
# combo (studio-line-combo-overflow).
# Variables:
#   $count (Number) - the combo (1100, 1500)
studio-when-combo-past-1000 = { $count } notes in a row (in place of More combo).

studio-when-combo-overflow = Each hundred notes in a row past 1000.
studio-when-combo-stopped = When more than 50 notes in a row end with a miss.
studio-when-full-combo = As the last note is hit with no note missed.
studio-when-full-combo-w1 = As the last note is hit, every note at the best judgment.
studio-when-full-combo-w2 = As the last note is hit, every note at the second judgment or better.
studio-when-full-combo-w3 = As the last note is hit, every note at the third judgment or better.
studio-when-last-life = When one life is left on a gauge of lives.
studio-when-life-lost = When a life is lost on a gauge of lives.
studio-when-comeback = When the life, after nearly running out, has climbed back above half and stayed there for a while, with notes coming. At most twice a play; never where the play cannot fail, on a gauge of lives or in a battle.
studio-when-retort = When a mistake, such as a missed step, comes while a line of praise is being said or just after it: the praise is cut short, and this is said in place of the broken combo's line. Never after a trouble spot cleared: the spot was played through all the same. At most twice a play, a while apart, never just as a play begins.
studio-when-cleared = As the last note is judged.

# The trouble spots (studio-line-spot-*): worked out from the player's
# own recent plays of the chart, before the play.
studio-when-spot-clean = At the end of a passage where the player's recent plays of this chart keep going wrong, when it is played through with no mistake. At most three passages a chart, in a play of one's own of a chart played a few times before.
studio-when-spot-clean-first = The same, where none of the player's plays of the chart got through that passage with no mistake before. Where the announcer lacks it, Trouble spot cleared is said.
studio-when-spot-ahead = Just before such a passage begins, timed to end four beats before its first step, but never less than one second nor more than two seconds before it: a longer recording starts earlier. While another line is being said it waits, and is said only where it still ends before that step.

# The play's end under DDI's rules, by the words the results show beside
# the grade (in capitals, never translated). A slip: a Good or worse, a
# miss, a mine stepped on, a hold let go or a stray step. The judgment
# names (Great, Glorious, Amazing, Absolute) are DDI's, never translated.
studio-when-lamp-break-flag = At the end of a play under DDI's rules that slipped once (BREAK FLAG), in place of Cleared.
studio-when-lamp-full-combo = At the end of a play under DDI's rules with no slip (FULL COMBO), in place of Cleared.
studio-when-lamp-great-flag = At the end of a play under DDI's rules with no slip, one step Great and the rest Glorious or better (GREAT FLAG), in place of Cleared.
studio-when-lamp-glorious-full-combo = At the end of a play under DDI's rules with every step Glorious or better (GLORIOUS FULL COMBO), in place of Cleared.
studio-when-lamp-glorious-flag = At the end of a play under DDI's rules with one step Glorious and the rest Amazing or better (GLORIOUS FLAG), in place of Cleared.
studio-when-lamp-amazing-full-combo = At the end of a play under DDI's rules with every step Amazing or better, not all Absolute (AMAZING FULL COMBO), in place of Cleared.
studio-when-failed = When the life runs out.
studio-when-quit = On the results of a song the player quit.
studio-when-first-clear = On the results, the first time a chart is cleared.
studio-when-new-record = On the results, for a new best on a chart played before.
studio-when-evaluation-full-combo-w1 = On the results of a full combo with every note at the best judgment.
studio-when-evaluation-full-combo-w2 = On the results of a full combo with every note at the second judgment or better.
studio-when-evaluation-full-combo-w3 = On the results of a full combo with every note at the third judgment or better.
studio-when-evaluation-full-combo = On the results of any other full combo.

# The best grade there is (AAAAA, Etterna's), which no rules give.
studio-when-grade-aaaaa = Never: no rules give this grade.

# The results' lines for the grades, best first (AAAA, AAA, AA, A, B, C,
# D: StepMania's names for them, whatever the ruleset calls its grades).
studio-when-grade-aaaa = On the results, for the best grade.
studio-when-grade-aaa = On the results, for the second best grade.
studio-when-grade-aa = On the results, for the third best grade.
studio-when-grade-a = On the results, for the fourth grade.
studio-when-grade-b = On the results, for the fifth grade.
studio-when-grade-c = On the results, for the sixth grade.
studio-when-grade-d = On the results, for the lowest passing grade.
studio-when-grade-failed = On the results of a failed song.

# The results' lines for DDI's own grades.
# Variables:
#   $grade (String) - the grade as the results show it, never translated ("SS")
studio-when-letter = On the results under DDI's rules, as the grade { $grade } lands.

# Absolute Dito: DDI's best grade and best lamp at once.
studio-when-letter-absolute = On the results under DDI's rules, as Absolute Dito lands: every step Absolute.

studio-when-near-next = On the results under DDI's rules, after the grade and a record's line, where one note judged better would have reached the next grade. Never after SSS or Absolute Dito, nor in a battle.

studio-when-cheer = 2.5 seconds after the results' line, for the third best grade or better.
studio-when-select-intro = Each time the song list shows, after a song too.
studio-when-select-new = When a chart is chosen that was never played under these rules.
studio-when-select-repeat = When a chart is chosen that was played earlier this session.
studio-when-select-hard = When a chart of level 10 or more is chosen, where how hard it is for the player is not known yet.
studio-when-select-general = When any other chart is chosen.

# Song select's lines from the player's own plays
# (studio-line-select-chasing and the three after it), each said in
# place of the four above, in this order. "Grade": the letter a play is
# graded with.
studio-when-select-chasing = When a chart is chosen that was played at least three times in the last 30 days with no better result in the last three, where the next grade is close or the chart is a fair stretch for the player.
studio-when-select-favorite = When a chart of a song marked as a favorite is chosen, where the one above does not apply.
studio-when-select-stretch = Under DDI's rules, when a chart is chosen that is above what the player plays comfortably, judged from their own plays, where neither of the above applies.
studio-when-select-comfortable = Under DDI's rules, when a chart is chosen that is well within what the player plays comfortably, judged from their own plays, where none of the above applies.

# The multiplayer battle's lines (studio-section-battle).
studio-when-battle-match-begin = As the first stage of a match starts, in place of Ready.
studio-when-battle-stage-begin = As a later stage starts, in place of Ready.
studio-when-battle-final-stage = As the last stage of a match starts (a counted match's last stage, or the song marked as the last of an open match), in place of Ready.
studio-when-battle-life-critical = When the player's life is about to run out, once a stage.
studio-when-battle-attack-incoming = When an attack against the player is on its way, before its shocks can be seen.
studio-when-battle-attack-launched = When the player's full attack power is spent on an attack of their own.
studio-when-battle-step-up = When the player steps up to a harder chart, as its notes begin.
studio-when-battle-step-down = When the player steps down to an easier chart, as its notes begin.

# Variables:
#   $count (Number) - how many are left (4 or 2)
studio-when-battle-survivors = When the players still in the stage become { $count }.

studio-when-battle-eliminated = When the player's life runs out: out of the stage.
studio-when-battle-stage-won = In place of Last one standing and Stage: first, where a pack lacks them.
studio-when-battle-stage-not-won = In place of Stage: second, Stage: third and Stage: fourth or lower, where a pack lacks them.
studio-when-battle-stage-drawn = In place of Stage: first, shared, where a pack lacks it and Stage: first.

# The line is no longer said: the play's end says the play's own line.
studio-when-battle-song-finished = No longer said: the end of the winner's play says how the play went.
studio-when-battle-match-won = In place of Match: first, where a pack lacks it.
studio-when-battle-match-not-won = In place of Match: second, Match: third and Match: fourth or lower, where a pack lacks them.
studio-when-battle-match-drawn = In place of Match: first, shared, where a pack lacks it and Match: first.
studio-when-battle-last-one-standing = As everyone else in the stage is out before the song ends. In a stage of two that the player wins by a knockout, Mark: knockout is said in its place, unless the end of their play already said it. After either, the end of the player's own play still says a lamp above a plain clear (such as FULL COMBO), never Cleared or a mark.
studio-when-battle-stage-first = On a stage's results, as its points come in: the player is first, alone.
studio-when-battle-stage-first-shared = On a stage's results, as its points come in: the player shares first place.
studio-when-battle-stage-second = On a stage's results, as its points come in: the player is second.
studio-when-battle-stage-third = On a stage's results, as its points come in: the player is third.
studio-when-battle-stage-placed = On a stage's results, as its points come in: the player is fourth or lower.
studio-when-battle-standings-lead = On a stage's results, as the match's standings move: the player takes first place. Not on the match's first or last stage.
studio-when-battle-standings-up = On a stage's results, as the match's standings move: the player moves up, not to first. Not on the match's first or last stage.
studio-when-battle-standings-down = On a stage's results, as the match's standings move: the player moves down. Not on the match's first or last stage.
studio-when-battle-match-first = On the results of a match's last stage, as the standings move: the player is first in the match, alone.
studio-when-battle-match-first-shared = On the results of a match's last stage, as the standings move: the player shares first place in the match.
studio-when-battle-match-second = On the results of a match's last stage, as the standings move: the player is second in the match.
studio-when-battle-match-third = On the results of a match's last stage, as the standings move: the player is third in the match.
studio-when-battle-match-placed = On the results of a match's last stage, as the standings move: the player is fourth or lower in the match.

# The marks (studio-line-battle-mark-*), in their order, highest first:
# only the highest the play earned is said. ABSOLUTE DITO: the top lamp,
# in capitals, never translated. "Charts: Adaptive": a match's rule, by
# its name in Settings.
studio-when-battle-mark-knockout = At the end of the player's play in a stage where Cleared would be said (a plain clear, or ABSOLUTE DITO), in its place: an attack they sent was still on its way or under way when the one it was sent to went out. The highest mark. Also in place of Last one standing, as the stage is decided, in a stage of two that the player wins by such a knockout before the song ends, unless the end of their play already said it.
studio-when-battle-mark-climbed-back = As the marks above, where none higher was earned: under "Charts: Adaptive", the player stepped down, later stepped up, and ended on a chart as hard as the one they started on, or harder.
studio-when-battle-mark-every-shock-dodged = As the marks above, where none higher was earned: shocks reached the player's field and they stepped on none of them.
studio-when-battle-mark-never-in-trouble = As the marks above, where none higher was earned: an attack reached the player's field and their life never went under half, with no shock still to come.

## A line's zone, under its name and when it is said.

# With the details on: the folder a pack keeps the line's sounds in.
# Variables:
#   $folder (String) - the folder, as StepMania names it ("gameplay ready")
studio-line-folder = Folder: { $folder }

# The headings of the zone's two columns, side by side on a wide
# screen (one after the other on a narrow one): the line's recordings,
# with their buttons, then its examples (about 20 letters each).
studio-recordings-heading = Your recordings
studio-examples-heading = Examples

# An example: what an announcer might say, in quotes; where our
# announcer's sound of it can be heard, a play button and an eye button
# (studio-icons-help) beside it.
# Variables:
#   $words (String) - the example's words, in its set's language
studio-example = “{ $words }”

# Where the line has no recording: what the game says instead.
# Variables:
#   $line (String) - the line said in its place, by its name (studio-line-…)
studio-missing-instead = Nothing yet: “{ $line }” is said instead.

studio-missing-next-line = Nothing yet: the results' next line is said instead.
studio-missing-silent = Nothing yet: the game says nothing then.

# Song select's lines from the player's own plays with no recording: the
# line the chart would get otherwise (studio-line-select-new,
# -repeat, -hard or -general, by their names) is said.
studio-missing-select-other = Nothing yet: the chart's other comment (A new chart, Played again, A hard chart or Any other chart) is said instead.

# A multiplayer battle's line with no recording.
studio-missing-shown = Nothing yet: the game only shows the moment on screen.

# Under Here we go: Ready's recordings (or Restart's) and Here we go's,
# the longest of each, take this long together, so a chart whose first
# note comes sooner gets only Here we go (the lines' names, as above).
# Variables:
#   $seconds (String) - seconds, one decimal ("4.3")
studio-opening-long = Ready and here we go take { $seconds } s together: a song whose first note comes sooner says only here we go.

# The line's buttons, as wide as their texts.
studio-add-recording = { -studio-button-add-recording }…

# Adds a text line to the line's recordings: a field to write what it
# will say, to record it later (it then gets its own Add recording…).
studio-add-text = Add a text line

# A text line's own button, under its field: picks the recording of
# what it says, which takes its place.
studio-add-text-recording = Add its recording…

# The hint in a text line's field, and in a recording's made for one.
studio-words-hint = What it says

# On a combo line with no recording: takes the line off the page (Add a
# combo line… brings it back).
studio-remove-combo = Remove this line

# Below the combo lines: a button adding a combo line for a count typed in
# a dialog, then what it is for.
studio-add-combo = Add a combo line…
studio-add-combo-help = For a pack that counts its own way (64, 128, 256…): the game says a combo line as the combo reaches its count.

## The dialog of Add a combo line…: a field for the count, then OK and
## Cancel.

studio-combo-title = Add a combo line
studio-combo-note = The combo it is said at: a whole number from 1.

# Under the field, when what was typed is not a count.
studio-combo-not-a-count = Type a whole number from 1.

# Under the field, when the page lists that combo line already.
# Variables:
#   $count (Number) - the count typed (64)
studio-combo-listed = There is a line for { $count } already.

## A recording on a line: its file's name and length, with a play
## button and an eye button beside it (studio-icons-help), then buttons
## to move or remove it.

# Variables:
#   $file (String) - its file's name ("ready 2.m4a")
#   $seconds (String) - its length in seconds, one decimal ("1.4")
studio-take = { $file } · { $seconds } s

# Variables:
#   $file (String) - its file's name
studio-take-unplayable = { $file } · cannot be played

# Its length is not known yet: it is being decoded.
# Variables:
#   $file (String) - its file's name
studio-take-reading = { $file } · reading…

# Puts it on another line (opens the line picker).
studio-take-move = Move…

# On a recording not sorted yet: hears it and chooses its line.
studio-take-which-line = { -studio-button-which-line }

studio-take-remove = Remove

## A recording's notes (warnings, in the theme's gold, wrapped).

# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
studio-note-unreadable = This file cannot be played here ({ $error }).

studio-note-clipped = It was recorded too loud: it crackles where it peaks.

# Variables:
#   $seconds (String) - its length in seconds, one decimal ("3.1")
#   $limit (String) - what its moment allows, seconds, one decimal ("2.0")
studio-note-too-long = At { $seconds } s it runs past what comes next in the game ({ $limit } s).

## How the game treats a line's moment, and what a pack's script
## changes in it (round S7b). A line's class is how pressing it is: whether
## it cuts short another line being said or waits for it. Its sense is
## whether it is praise, bad news or neither: a mistake while praise is
## said brings the retort ("Retort", studio-line-retort). Shown with the
## details on, or always where the pack's script changes them; one
## muted line each, under the line's "when".

# The class of the line's moment, with what it means in a play.
# Variables:
#   $class (String) - "opening", "urgent", "outcome", "event" or "remark"
studio-line-class = { $class ->
    [opening] Opening line: said as the play starts, never cut short.
    [urgent] Urgent line: it cuts short an event or a remark being said, and waits for the rest.
    [outcome] Outcome line: it cuts short a remark being said, and waits for the rest as long as it takes.
    [event] Event line: it waits for any line being said, and is left out if that takes too long.
   *[remark] Remark: it waits for an event or another remark, and is left out behind an urgent line or an outcome.
}

# The class the pack's script gives the line instead of its moment's.
# Variables:
#   $class (String) - "urgent", "outcome", "event" or "remark"
studio-line-class-yours = { $class ->
    [urgent] Your pack's script makes it an urgent line.
    [outcome] Your pack's script makes it an outcome line.
    [event] Your pack's script makes it an event line.
   *[remark] Your pack's script makes it a remark.
}

# The sense of the line's moment.
# Variables:
#   $sense (String) - "praise", "done" (praise for a part gone through, which the retort never answers), "bad_news" or "neutral"
studio-line-sense = { $sense ->
    [praise] Said as praise: a mistake while it is said brings the retort.
    [done] Said as praise for a part played through: a mistake after it does not take that back, so it never brings the retort.
    [bad_news] Said as bad news.
   *[neutral] Said as neither praise nor bad news.
}

# The sense the pack's script gives the whole line instead.
# Variables:
#   $sense (String) - "praise", "bad_news" or "neutral"
studio-line-sense-yours = { $sense ->
    [praise] Your pack's script has it said as praise.
    [bad_news] Your pack's script has it said as bad news.
   *[neutral] Your pack's script has it said as neither praise nor bad news.
}

# With the details on, under studio-line-class where a class other than
# its moment's is chosen for the line (studio-choose-class): that
# studio-line-class now says the chosen class, and this says the
# moment's own. One muted line.
# Variables:
#   $class (String) - the moment's class: "opening", "urgent", "outcome", "event" or "remark"
studio-line-class-moment = { $class ->
    [opening] Chosen for your pack: as its moment it is an opening line.
    [urgent] Chosen for your pack: as its moment it is an urgent line.
    [outcome] Chosen for your pack: as its moment it is an outcome line.
    [event] Chosen for your pack: as its moment it is an event line.
   *[remark] Chosen for your pack: as its moment it is a remark.
}

# With the details on, under studio-line-sense where another tone is
# chosen for the line (studio-choose-sense): that studio-line-sense now
# says the chosen tone, and this says the moment's own. One muted line.
# Variables:
#   $sense (String) - the moment's: "praise", "bad_news" or "neutral"
studio-line-sense-moment = { $sense ->
    [praise] Chosen for your pack: as its moment it is said as praise.
    [bad_news] Chosen for your pack: as its moment it is said as bad news.
   *[neutral] Chosen for your pack: as its moment it is said as neither praise nor bad news.
}

# Under a recording the pack's script gives a sense of its own.
# Variables:
#   $sense (String) - "praise", "bad_news" or "neutral"
studio-take-sense = { $sense ->
    [praise] This recording is said as praise.
    [bad_news] This recording is said as bad news.
   *[neutral] This recording is said as neither praise nor bad news.
}

# Under a recording the pack's script says only at some moments (its
# "when": a combo of so many, the life's level, a favorite song…).
studio-take-conditions = It is said only at the moments your pack's script names.

## With the details on (the Advanced fold's Details): choosing a line's
## class and sense, and a recording's sense, which go in the pack's
## script. The class and sense names are those of studio-line-class and
## studio-line-sense above.

# A button under a line's class and sense sentences: the class chosen for
# the line, which opens a list to choose another ("moment": none chosen,
# the line keeps its moment's class). Beside studio-choose-sense, about
# 30 letters.
# Variables:
#   $class (String) - "moment", "urgent", "outcome", "event" or "remark"
studio-choose-class = { $class ->
    [urgent] Kind: urgent line
    [outcome] Kind: outcome line
    [event] Kind: event line
    [remark] Kind: remark
   *[moment] Kind: as its moment
}

# A button beside studio-choose-class: how the line is said (praise, bad
# news or neither), which opens a list to choose another ("moment": none
# chosen, as its moment says it). About 40 letters.
# Variables:
#   $sense (String) - "moment", "praise", "bad_news" or "neutral"
studio-choose-sense = { $sense ->
    [praise] Tone: praise
    [bad_news] Tone: bad news
    [neutral] Tone: neither praise nor bad news
   *[moment] Tone: as its moment
}

# The title of the list of a line's classes.
# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-class-title = { $line }: kind of line

# Under that title, one line (about 80 letters): the class the line has
# when none is chosen.
# Variables:
#   $class (String) - the moment's class: "opening", "urgent", "outcome", "event" or "remark"
studio-class-note = { $class ->
    [opening] As its moment: an opening line. Your choice goes in your pack's script.
    [urgent] As its moment: an urgent line. Your choice goes in your pack's script.
    [outcome] As its moment: an outcome line. Your choice goes in your pack's script.
    [event] As its moment: an event line. Your choice goes in your pack's script.
   *[remark] As its moment: a remark. Your choice goes in your pack's script.
}

# A choice in that list (a button about 30 letters wide).
# Variables:
#   $class (String) - "moment" (as its moment), "urgent", "outcome", "event" or "remark"
studio-class-choice = { $class ->
    [urgent] Urgent line
    [outcome] Outcome line
    [event] Event line
    [remark] Remark
   *[moment] As its moment
}

# The same choice where it is the one chosen now (a dot before it, as
# the tags' list marks a tag the recording has; keep the dot).
# Variables:
#   $class (String) - "moment", "urgent", "outcome", "event" or "remark"
studio-class-choice-chosen = { $class ->
    [urgent] ● Urgent line
    [outcome] ● Outcome line
    [event] ● Event line
    [remark] ● Remark
   *[moment] ● As its moment
}

# The title of the list of how a line is said.
# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-sense-title = { $line }: tone

# Under that title, one line (about 80 letters): how the line is said
# when nothing is chosen.
# Variables:
#   $sense (String) - the moment's: "praise", "bad_news" or "neutral"
studio-sense-note = { $sense ->
    [praise] As its moment: praise. Your choice goes in your pack's script.
    [bad_news] As its moment: bad news. Your choice goes in your pack's script.
   *[neutral] As its moment: neither. Your choice goes in your pack's script.
}

# A choice in that list (a button about 30 letters wide).
# Variables:
#   $sense (String) - "moment" (as its moment), "praise", "bad_news" or "neutral"
studio-sense-choice = { $sense ->
    [praise] Praise
    [bad_news] Bad news
    [neutral] Neither praise nor bad news
   *[moment] As its moment
}

# The same choice where it is the one chosen now (keep the dot).
# Variables:
#   $sense (String) - "moment", "praise", "bad_news" or "neutral"
studio-sense-choice-chosen = { $sense ->
    [praise] ● Praise
    [bad_news] ● Bad news
    [neutral] ● Neither praise nor bad news
   *[moment] ● As its moment
}

# In a recording's Tags list, after its tags: how this recording is said
# ("line": as its line is said, nothing of its own). A button about 30
# letters wide.
# Variables:
#   $sense (String) - "line", "praise", "bad_news" or "neutral"
studio-take-sense-choice = { $sense ->
    [praise] Tone: praise
    [bad_news] Tone: bad news
    [neutral] Tone: neither
   *[line] Tone: as its line
}

# The same choice where it is the one chosen now (keep the dot).
# Variables:
#   $sense (String) - "line", "praise", "bad_news" or "neutral"
studio-take-sense-choice-chosen = { $sense ->
    [praise] ● Tone: praise
    [bad_news] ● Tone: bad news
    [neutral] ● Tone: neither
   *[line] ● Tone: as its line
}

## What a pack's script changes in a play, or a recording too long for
## its line, in the theme's gold beside the line or the recording (like
## the notes above). None stops the pack from being used or exported.

# The pack's class for the line is lower than its moment's.
studio-warn-class-lower = Less pressing than its moment: it now waits where it would have cut in, and may be left out.

# The pack's class for the line is higher than its moment's.
studio-warn-class-higher = More pressing than its moment: it now cuts short lines it would have waited for, and is still left out if it comes too late.

# A sense the pack's script gives the line or this recording, other than
# its moment's: what that changes.
# Variables:
#   $change (String) - "retort" (a mistake now brings the retort), "no-retort" (no longer brings it), "done" (nothing changes: a line the retort never answers) or "same" (nothing changes)
studio-warn-sense = { $change ->
    [retort] A mistake while this is said now brings the retort, which cuts it short.
    [no-retort] A mistake while this is said no longer brings the retort.
    [done] This changes nothing in a play: a mistake after this line never brings the retort.
   *[same] This changes nothing in a play: only praise brings the retort.
}

# A recording of an urgent line that speaks for long.
# Variables:
#   $seconds (String) - how long its voice lasts, seconds, one decimal ("1.8")
#   $limit (String) - the most an urgent line should take, seconds, one decimal ("1.5")
studio-warn-long-urgent = At { $seconds } s this is long for an urgent line (over { $limit } s): lines that come while it is said wait for it or are left out.

# A recording of a line said as a play ends that is still speaking when
# the results' grade can first appear.
# Variables:
#   $seconds (String) - how long its voice lasts, seconds, one decimal ("3.4")
#   $landing (String) - when the grade can first appear after the play ends, seconds, one decimal ("3.2")
studio-warn-reaches-landing = At { $seconds } s it is still being said when the results' grade can first appear ({ $landing } s after the play ends): the grade's line waits for it, or cuts it short if it runs on much longer.

# Beside a line, after a pack made before was imported: its script used
# one recording twice for this line, the two told apart by other tags,
# other moments (its script's "when") or another way of being said
# (praise, bad news or neither). Allowed (a stand-in for a recording not
# made yet, say): the game says each as its own; the draft keeps the
# recording once, with the first moments and the first way of being
# said either take gives.
# Variables:
#   $file (String) - the recording's path in the pack (data)
#   $differ (String) - how the two differ: "tags", "when", "sense", "tags-when", "tags-sense", "when-sense" or "all"
studio-warn-taken-twice = { $differ ->
    [tags] The pack uses { $file } twice for this line, with other tags. The game says each as a recording of its own; the draft keeps it as one recording, with the tags of both.
    [when] The pack uses { $file } twice for this line, at other moments. The game says each as a recording of its own; the draft keeps it as one recording, with the first moments and the first news either gives.
    [sense] The pack uses { $file } twice for this line, said as other news. The game says each as a recording of its own; the draft keeps it as one recording, with the first moments and the first news either gives.
    [tags-when] The pack uses { $file } twice for this line, with other tags and at other moments. The game says each as a recording of its own; the draft keeps it as one recording, with the first moments and the first news either gives.
    [tags-sense] The pack uses { $file } twice for this line, with other tags and said as other news. The game says each as a recording of its own; the draft keeps it as one recording, with the first moments and the first news either gives.
    [when-sense] The pack uses { $file } twice for this line, at other moments and said as other news. The game says each as a recording of its own; the draft keeps it as one recording, with the first moments and the first news either gives.
   *[all] The pack uses { $file } twice for this line, with other tags, at other moments and said as other news. The game says each as a recording of its own; the draft keeps it as one recording, with the first moments and the first news either gives.
}

## With the details on: what tidying did to a recording (one line, muted).

studio-tidied-as-recorded = As recorded
studio-tidied-nothing = Tidy: nothing to change

# What tidying changed: the silence cut at the ends, the loudness evened.
# Variables:
#   $change (String) - "cut", "louder", "quieter", "cut-louder" or "cut-quieter"
#   $seconds (String) - the silence cut, seconds, one decimal ("0.6")
#   $db (Number) - by how many decibels it was made louder or quieter
studio-tidied = { $change ->
    [cut] Tidied: { $seconds } s of silence cut
    [louder] Tidied: louder by { $db } dB
    [quieter] Tidied: quieter by { $db } dB
    [cut-louder] Tidied: { $seconds } s of silence cut, louder by { $db } dB
   *[cut-quieter] Tidied: { $seconds } s of silence cut, quieter by { $db } dB
}

## The line picker: a dialog listing every line, from Which line? and
## Move…; the recording plays meanwhile.

studio-picker-title = Which line is it?

# Its first choice, on a recording on a line: back to the unsorted.
studio-picker-unsorted = Not sorted yet

# A choice: a line's name, then the screen it is said on.
# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-picker-line-select = { $line } · Song select screen

# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-picker-line-play = { $line } · Gameplay

# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-picker-line-results = { $line } · Results screen

# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-picker-line-battle = { $line } · Battle

# Under the title.
# Variables:
#   $file (String) - the recording's file name
studio-picker-note = { $file } plays as you choose.

## The frame's caption while a line other than the one asked for is said
## first in a scene: why the game says it there (one line, about 80
## letters, beside the frame's Back button).

# Ready, Here we go or Restart.
# Variables:
#   $line (String) - the line said (its name, as studio-line-…)
studio-why-opening = “{ $line }” comes first: a play opens with it.

# Variables:
#   $line (String) - the line said (its name, as studio-line-…)
studio-why-comment = “{ $line }” comes first: the announcer comments when it has been quiet for a while.

# Variables:
#   $line (String) - the line said (its name, as studio-line-…)
studio-why-combo = “{ $line }” comes first: the combo got there on the way.

# Any other line.
# Variables:
#   $line (String) - the line said (its name, as studio-line-…)
studio-why-on-the-way = “{ $line }” comes first: the game says it on the way.

# The line asked for has no recording, and another stands in for it.
# Variables:
#   $asked (String) - the line asked for (its name, as studio-line-…)
#   $line (String) - the line said instead (its name, as studio-line-…)
studio-why-in-its-place = “{ $asked }” has no recording yet: “{ $line }” speaks in its place.

## The status line under the page's buttons: what the studio is doing, or
## did (a sentence or two, wrapped). Errors are as the browser says them.

# Variables:
#   $count (Number) - how many files were picked or dropped
studio-status-adding = { $count ->
    [one] Adding { $count } file…
   *[other] Adding { $count } files…
}

# Variables:
#   $added (Number) - recordings added
#   $passed (Number) - files passed over, which were no sounds (0: none)
studio-status-added = { $added ->
    [one] Added { $added } recording.
   *[other] Added { $added } recordings.
}{ $passed ->
    [0] {""}
    [one] {" "}{ $passed } file was passed over: not sounds.
   *[other] {" "}{ $passed } files were passed over: not sounds.
}

# Some of what was picked was left out: a file too large to be a
# recording, or more than a draft holds (a folder that is no announcer,
# picked by mistake). The status line.
# Variables:
#   $added (Number) - recordings added (0: none)
#   $left (Number) - recordings left out (1 or more)
#   $files (Number) - recordings a draft holds at most (2000)
#   $take (Number) - megabytes a recording is at most (32)
#   $megabytes (Number) - megabytes a draft's recordings are at most (512)
studio-status-added-some = { $added ->
    [one] Added { $added } recording.
   *[other] Added { $added } recordings.
} { $left ->
    [one] { $left } was left out
   *[other] { $left } were left out
}: a recording is at most { $take } MB, and a draft holds { $files } recordings and { $megabytes } MB.

# The same, where they could not be stored (they are gone next time).
# Variables:
#   $added (Number) - recordings added
#   $passed (Number) - files passed over, which were no sounds (0: none)
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
#   $platform (String) - web or desktop
studio-status-added-unkept = { $added ->
    [one] Added { $added } recording.
   *[other] Added { $added } recordings.
}{ $passed ->
    [0] {""}
    [one] {" "}{ $passed } file was passed over: not sounds.
   *[other] {" "}{ $passed } files were passed over: not sounds.
} { $platform ->
    [web] They could not be kept in the browser: { $error }
   *[desktop] They could not be kept: { $error }
}

# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
studio-status-files-unreadable = The files could not be read: { $error }

# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
studio-status-draft-unreadable = The draft could not be read: { $error }

# The draft kept from before could not be read (a damaged file, one
# made by a newer game): it is kept under another name and an empty
# draft begun. The status line, one line.
# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
#   $file (String) - the name the old draft is kept under ("draft.unreadable.json")
studio-status-draft-set-aside = The draft could not be read ({ $error }). It is kept as { $file }; this is a new draft.

# The draft (its recordings' lines, the pack's name) could not be
# stored: reloading would show it as it was before. The status line.
# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
studio-status-draft-unkept = The draft could not be kept: { $error }

# The web only: the draft was changed while its pack was being made, so
# the pack made is not offered. The status line.
studio-status-export-stale = The draft changed while the pack was being made. Export it again.

# The web only.
studio-status-no-decoder = This browser cannot decode sounds here.

# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
studio-status-no-sound = No sound: { $error }

# A recording could not be played.
# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
studio-status-unplayable = It could not be played: { $error }

# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
studio-status-example-unplayable = The example could not be played: { $error }

# Our announcer's example could not be fetched or decoded for a scene.
# Variables:
#   $error (String) - why: its kind as errors-* say it, then the system's own words (untranslated)
studio-status-example-unreadable = The example could not be read: { $error }

studio-status-exporting = Making the pack…

# The zip is made: the Save button saves it (studio-save, as written there).
# Variables:
#   $file (String) - the zip's file name ("My Voice.zip")
#   $count (Number) - the sounds in it
studio-status-exported = { $count ->
    [one] { $file } is ready, with { $count } sound: press Save { $file }.
   *[other] { $file } is ready, with { $count } sounds: press Save { $file }.
}

# Variables:
#   $error (String) - why
studio-status-not-exported = The pack could not be made: { $error }

# Variables:
#   $file (String) - the zip's file name
#   $platform (String) - web or desktop
studio-status-saved = { $platform ->
    [web] { $file } saved to your downloads.
   *[desktop] { $file } saved.
}

studio-status-not-saved = The pack could not be saved.

studio-status-using = Adding it to the game…

# Use in the game is done: where to choose it (Options' section and row,
# as Options names them).
# Variables:
#   $name (String) - the announcer's name
studio-status-used = { $name } is in the game: choose it under Settings, Sound, Announcer.

# Variables:
#   $error (String) - why
studio-status-not-used = It could not be added: { $error }

# The pack made was read back as the game reads a pack, and came out other
# than the studio made it: a mistake in the game, not the author's.
# Variables:
#   $error (String) - what differed (data, in English)
studio-status-unread = The game would not read this pack as the studio made it ({ $error }). This is a mistake in the studio, not yours: nothing was saved. Please report it.

# A scene could not show its screen.
studio-status-no-select = Song select could not be shown.
studio-status-no-results = The results could not be shown.

# A line's scene in play could not be staged: the song it plays is not there.
studio-status-no-play = The play could not be staged.

# After a scene: nothing was said (the line and what speaks in its place
# have no recording).
studio-status-heard-nothing = Nothing was said in the game.

# After the cheer's scene with nothing said: why.
studio-status-heard-nothing-cheer = Nothing was said in the game: the cheer follows the results' line of a play graded AA or better, and none of those lines is recorded.

# After a scene: the line heard, by its name, said by the recordings.
# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-status-heard = Heard in the game: “{ $line }”.

# Two lines heard, one after the other (song select's welcome then a
# comment; a results line then the cheer).
# Variables:
#   $first (String) - the first line's name (studio-line-…)
#   $then (String) - the second's
studio-status-heard-two = Heard in the game: “{ $first }”, then “{ $then }”.

# The same, said by our announcer's examples.
# Variables:
#   $pack (String) - our announcer's name ("Mr. Clank")
#   $line (String) - the line's name (studio-line-…)
studio-status-heard-example = Heard in the game, an example by { $pack }: “{ $line }”.

# Variables:
#   $pack (String) - our announcer's name ("Mr. Clank")
#   $first (String) - the first line's name (studio-line-…)
#   $then (String) - the second's
studio-status-heard-example-two = Heard in the game, an example by { $pack }: “{ $first }”, then “{ $then }”.

# A scene in play: the line asked for was said with others.
# Variables:
#   $line (String) - the line's name (studio-line-…)
#   $others (Number) - how many other lines were said
studio-status-heard-with = { $others ->
    [one] Heard in the game: “{ $line }”, and one other line.
   *[other] Heard in the game: “{ $line }”, and { $others } other lines.
}

# Variables:
#   $pack (String) - our announcer's name ("Mr. Clank")
#   $line (String) - the line's name (studio-line-…)
#   $others (Number) - how many other lines were said
studio-status-heard-example-with = { $others ->
    [one] Heard in the game, an example by { $pack }: “{ $line }”, and one other line.
   *[other] Heard in the game, an example by { $pack }: “{ $line }”, and { $others } other lines.
}

## A line's scene: the game's own screens shown smaller in a frame over
## the studio. Above the picture: a kicker, the line heard and whose voice
## says it; below: what happens (the caption) and the way back.

# The kicker above the line's name: small, in capitals where the
# language has them, tracked (about 16 letters).
studio-stage-kicker = IN THE GAME

# The line heard, in quotes (a heading, cut with "…" where it runs long).
# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-stage-line = “{ $line }”

# Whose voice says it, at the heading's right.
studio-stage-voice-recording = Your recording

# Variables:
#   $pack (String) - our announcer's name ("Mr. Clank")
studio-stage-voice-example = An example by { $pack }

# A button 190 px wide (150 on a phone): about 18 letters.
studio-stage-back = Back to the studio

# The words shown over the picture as a recording is said, whose words
# are not known: the line's name in brackets, as subtitles mark a sound.
# Variables:
#   $line (String) - the line's name (studio-line-…)
studio-stage-said = [{ $line }]

## The scenes' captions: what happens on the screen shown, a sentence under
## the picture (one line, cut with "…" where it runs long).

studio-caption-start = The start menu: Freeplay is chosen.
studio-caption-select-intro = Song select comes in.
studio-caption-select-new = A chart never played (no best on it) is chosen.
studio-caption-select-hard = A chart of level 10 or more, played before, is chosen.
studio-caption-select-repeat = A chart played earlier this session is chosen.
studio-caption-select-general = A chart played before, below level 10, is chosen.

# Song select's scenes from the player's own plays
# (studio-line-select-chasing and the three after it).
studio-caption-select-chasing = A chart played three times lately, its best close to the next grade, is chosen.
studio-caption-select-favorite = A chart of a song marked as a favorite is chosen.
studio-caption-select-stretch = Under DDI's rules, a chart above what the player plays comfortably is chosen.
studio-caption-select-comfortable = Under DDI's rules, a chart well within what the player plays comfortably is chosen.
studio-caption-quit = The player quits partway through the song.
studio-caption-first-clear = After the play: the chart is cleared for the first time.

# Variables:
#   $score (String) - the play's score as the results show it ("92.40%")
studio-caption-new-record = After the play: { $score }, better than ever on this chart.

# A full combo with every note at the best judgment.
# Variables:
#   $judgment (String) - the judgment as the ruleset names it ("Fantastic")
studio-caption-full-combo-best = A full combo: every note { $judgment }.

# Variables:
#   $judgment (String) - the judgment as the ruleset names it ("Excellent")
studio-caption-full-combo = A full combo: every note { $judgment } or better.

studio-caption-failed = The life runs out: the song is failed.

# Variables:
#   $grade (String) - the grade as the ruleset names it ("AA", "S+")
studio-caption-graded = A play graded { $grade }.

# Variables:
#   $grade (String) - the grade as the ruleset names it ("AA", "S+")
studio-caption-cheer = A play graded { $grade }: the cheer follows its line.

# The cheer after a new record's line.
# Variables:
#   $grade (String) - the grade as the ruleset names it ("AA", "S+")
studio-caption-cheer-record = A play graded { $grade }, a better score than ever: the cheer follows its line.

# The cheer after a first clear's line.
# Variables:
#   $grade (String) - the grade as the ruleset names it ("AA", "S+")
studio-caption-cheer-first-clear = A play graded { $grade }, cleared for the first time: the cheer follows its line.

## The captions of a line's scene in play: the real play, autoplayed from
## a few seconds before the moment.

# A play begins a few seconds before its first note.
studio-caption-play-begins = The play begins, a few seconds before its first note.

# A play begins just before its first note (no room for "ready").
studio-caption-first-note = The play begins just before its first note.

# R pressed twice restarts the song at once.
studio-caption-restart = The player restarts the song (R twice).

studio-caption-full-life = The play goes on at full life.
studio-caption-below-full = The play goes on below full life.
studio-caption-danger = The play goes on with the life in danger.

# The remarks' scenes, played under DDI's rules (studio-line-remark-*).
studio-caption-remark-rough = Under DDI's rules, the play goes on with many steps off.
studio-caption-remark-even = Under DDI's rules, the play goes on with fair to good steps.
studio-caption-remark-strong = Under DDI's rules, the play goes on with very good steps.
studio-caption-remark-on-fire = Under DDI's rules, the play goes on with nearly every step spot on.

# A battery gauge counts lives (misses take one each) in place of a bar.
studio-caption-battery = The play goes on, on a battery gauge.

# Variables:
#   $count (Number) - the combo reached, a hundred (300)
studio-caption-combo = The combo reaches { $count }.

# The combo past 1000, each hundred.
# Variables:
#   $count (Number) - the combo reached, a hundred past 1000 (1100)
studio-caption-combo-past = The combo reaches { $count }, past 1000.

studio-caption-combo-broken = A combo of more than 50 is broken.
studio-caption-life-lost = A life is lost on a battery gauge.
studio-caption-last-life = One life is left on a battery gauge.

# The comeback's scene: the life close to running out for a while, then
# back above half and held there.
studio-caption-comeback = The life nearly runs out, then climbs back above half and stays there.

# The retort's scene: the combo reaches a count, and a step is missed
# while the announcer is saying it.
studio-caption-retort = The combo reaches a count, and a step is missed while it is being said.

# The trouble spots' scenes (studio-line-spot-*): a passage of the song is
# staged as one where the player's plays keep going wrong.
studio-caption-spot-clean = A passage the player's plays keep going wrong in is played through with no mistake.
studio-caption-spot-clean-first = A passage no play got through with no mistake before is played through with no mistake.
studio-caption-spot-ahead = A passage the player's plays keep going wrong in is coming.

# The song's last note keeps a full combo with every note at the best judgment.
# Variables:
#   $judgment (String) - the judgment as the ruleset names it ("Fantastic")
studio-caption-ends-full-combo-best = The song ends on a full combo: every note { $judgment }.

# Variables:
#   $judgment (String) - the judgment as the ruleset names it ("Excellent")
studio-caption-ends-full-combo = The song ends on a full combo: every note { $judgment } or better.

studio-caption-cleared = The last note is judged: the song is cleared.
