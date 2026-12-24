## Options: rows of settings, each a label on the left (about 24 Latin
## letters wide), its value on the right and a description below when it
## is focused. A row's values are drawn side by side when they fit the
## row (about 30 letters together), else one at a time with arrows. A
## description is a sentence or two, wrapped in the panel under the rows
## (about 90 letters a line, six lines at most).

# The row choosing the UI's language. Keep the English word in
# parentheses after a translation, for someone who cannot read the
# language it is set to.
options-language = Language

# The Language row's first choice: the system's language, named in
# parentheses.
# Variables:
#   $language (String) - the language that gives, written in itself ("English", "日本語")
options-language-system = As the system ({ $language })

options-language-description = The language of the menus. Scores and grades read the same in every language; judgment words are English unless chosen otherwise.


# The switch between the settings most players need (Off, the default)
# and every setting (On), first in General: a row's label,
# its values Off and On, as the other switches' are; also the title of
# the level's tile on Settings' home.
options-show-advanced = Show advanced settings
options-show-advanced-description = On, every setting shows, including those for players who already know rhythm games. Off, only the settings most players need; hidden ones still apply, and each section counts those changed.

# In the More menu: turns Show advanced settings On (shown while it is Off).
options-more-show-advanced = Show advanced settings

# In the More menu: turns Show advanced settings Off (shown while it is On).
options-more-hide-advanced = Hide advanced settings

# The last row of a section while Show advanced settings is Off, where
# settings shown only when it is On are not at their defaults (they still
# apply): a row's label with the count, about 20 letters at most so that
# a phone keeps the count beside the two buttons that follow it.
# Variables:
#   $count (Number) - how many of the section's advanced settings are changed
options-advanced-changed = Advanced changes: { $count }

# The row's button that puts them back (asks first): about 10 letters.
options-advanced-changed-reset = Reset them

# The row's button that turns Show advanced settings On and shows them:
# about 10 letters.
options-advanced-changed-show = Show
# Variables:
#   $count (Number) - how many of the section's advanced settings are changed
options-advanced-changed-description = { $count ->
    [one] One advanced setting of this section is changed from its default and still applies. Show displays the advanced settings; Reset them puts it back.
   *[other] { $count } advanced settings of this section are changed from their defaults and still apply. Show displays the advanced settings; Reset them puts them back.
}

## The screen: its header, the notice beside it, its footer's key hints
## (a word after the keys' caps, about 10 letters) and the field
## preview's parts.

# The screen's name in the header, in small capitals.
options-header = SETTINGS

# The screen's name on a phone's screen, at the top left.
options-title = Settings

# Beside the header while nothing else is said: settings are saved as
# they change (there is no Save button).
options-saved = Saved as you change them

# Key hint: the arrows move between the cards (the settings).
options-hint-option = Setting

# Key hint: minus and plus (a controller's triggers) step the focused
# card's value.
options-hint-change = Change

# Key hint and button: P (or the button) shows the field preview over the
# whole screen, with every setting applied.
options-hint-preview = Preview

# Key hint in the open preview: Left and Right change the layout it shows
# (Single, Double, Pump single…).
options-hint-layout = Layout

# On a card shown in a second place (dashed): the section that is its
# home (about 20 letters).
# Variables:
#   $section (String) - the home section's name ("General")
options-card-home = In { $section }

# Key hint: Tab moves to the next section of rows.
options-hint-section = Section

# The More menu's title (the screen's further actions).
options-more-title = Settings

# In the More menu: changes the layout the field preview shows.
options-more-preview-layout = Change preview layout

# The button above the field preview that changes its layout (about 30
# letters wide, arrows each side).
# Variables:
#   $style (String) - the layout shown, as the style tabs name it ("Single")
options-preview-layout = Preview: { $style }

# Under the field preview, in its line of tags ("Infinito · Single · ×2.5
# · Reverse"): the arrows scroll down.
options-preview-reverse = Reverse

# In the field preview's line of tags: the dancing hand is shown in its
# standing pose.
options-preview-standing-hand = Standing hand

# Under the field preview while it shows the whole play with the dancing
# hand: what it is (a small caption).
options-preview-caption = Standing hand · layout preview

# A scroll speed: the chart's tempo times this.
# Variables:
#   $speed (Number) - the multiplier (2.5)
options-speed-value = ×{ $speed }

# A value in percent (volume, heights, sizes, brightness).
# Variables:
#   $percent (Number) - the percentage (69)
options-percent = { $percent }%

# A value in milliseconds, with its sign (an offset).
# Variables:
#   $ms (String) - the number with its sign ("+12", "-5", "+0")
options-ms = { $ms } ms

# A size in pixels.
# Variables:
#   $px (Number) - the size
options-px = { $px } px

# A time in seconds.
# Variables:
#   $seconds (Number) - the seconds
options-seconds = { $seconds } s

# A loudness in decibels, beside the volume.
# Variables:
#   $db (Number) - the decibels, 0 or below (-10)
options-db = { $db } dB

# Beside a volume at zero: no sound at all.
options-muted = muted

## Sections: tiles on Settings' home (a name about 14 letters, a line of
## what is in it about 60), then the rail on the left of a section (about
## 18 letters) or the tabs on a phone, in this order
## (plan `ui-levels`, section 21). Help elsewhere names them as
## "Settings → General → Show advanced settings".

# Per play: speed, reverse, the easier notes, the twists, the rules.
options-section-gameplay = Gameplay
# The tile's line.
options-about-gameplay = Speed, easier notes and how strict the timing is
# How a play looks: the arrows, what is drawn around them, the
# backgrounds, the dancing hand.
options-section-look = Look
options-about-look = The arrows, what shows during a play, backgrounds and the dancing hand
options-section-sound = Sound
options-about-sound = Volume, game sounds, the announcer and staying in time with the music
options-section-controls = Controls
options-about-controls = Keyboard, touch screens and controllers
# What song select offers, how it starts a song and, on desktop, where its
# songs come from.
options-section-songs = Songs
# Variables:
#   $platform (String) - "web" (songs are imported, no folders) or "desktop"
options-about-songs = { $platform ->
    [web] The countdown before a song and more charts to play
   *[desktop] The countdown before a song, more charts, and where songs come from
}
# Opponents' fields, a room's songs ahead, a host's Twitch chat, and what
# a new room of the player's starts with (When you host).
options-section-multiplayer = Battle
options-about-multiplayer = During a stage, a room's songs, Twitch chat, and your rules when you host
# Round ST3: the first section while the player is in a room (an online
# room or CPU practice): the room's rules and settings as they are now,
# and the player's own part in it. Gone once they leave the room.
options-section-room = This room
# Its tile's line on Settings' home.
options-about-room = The room's rules and settings, and your part in it
# Show advanced settings, the language, the menus, the play history,
# Twitch access, the privacy note, the resets and troubleshooting.
options-section-general = General
options-about-general = Language, menus, your data and privacy, and troubleshooting

## Groups of rows in a section: written over the first row of each, in
## capitals where the script has them (about 30 letters), and named
## beside a setting the find field lists.

options-group-speed = Speed and direction
options-group-easier = Easier
# Turn, Appearance, Lane cover: the notes changed for a challenge.
options-group-twists = Twists
# Timing difficulty, Practice, Boos.
options-group-strict = How strict
# Rulesets other than the game's own and their rows.
options-group-rulesets = Other rulesets
# Song ending and its fade: how a play ends after its last note.
options-group-song-end = End of a song
options-group-danoni = Dancing☆Onigiri rules
options-group-arrows = Arrows
# What is drawn on the lanes during a play: judgment words, the score.
options-group-field = On the field
options-group-background = Background
options-group-hand = Dancing hand
options-group-volume = Volume
# The clap on every note, the mine sound.
options-group-game-sounds = Game sounds
options-group-announcer = Announcer
# Calibration and the default offsets.
options-group-in-time = In time with the music
options-group-known-devices = Known devices
options-group-keyboard = Keyboard
options-group-touch = Touch screens
options-group-controllers = Controllers
# The start countdown, the charts' ratings.
options-group-before-song = Before a song
# Versions of charts the game adds (without onigiri, without center,
# converted).
options-group-more-charts = More charts
# Desktop: the song folders and the song source plugins.
options-group-song-sources = Where songs come from
# Opponents' fields, the dancing hand in multiplayer.
options-group-stage = During a stage
options-group-room-songs = Room songs
options-group-twitch-chat = Twitch chat
# Show advanced settings and the language.
options-group-level-language = Level and language
# Reduced motion, the cursor.
options-group-menus = Menus
# The play history and the resets.
options-group-your-data = Your data
# Twitch access, usage statistics, error reports, the privacy note, the
# terms.
options-group-online-privacy = Online and privacy
# The graphics, the debug overlay and the autoplay demo: for when
# something does not work.
options-group-troubleshooting = Troubleshooting
# The last group of a section: settings whose home is another section,
# shown here too (the same setting: a change shows in both places).
options-group-also = From other sections
# Round ST3, This room: the rules of the room's matches (Stages, Timing
# difficulty, Attacks…), applied together with the bar under them.
options-group-match-rules = Match rules
# This room: what the room does (If the host leaves, Who can add songs,
# Twitch, the audience); each change takes effect at once.
options-group-room-settings = Room settings
# This room: the player's own part (Play or watch, their attack policy).
options-group-you = You
# Under Battle: the match rules a new room of the player's starts with.
options-group-host-rules = When you host: match rules
# Under Battle: the room settings a new room of the player's starts with.
options-group-host-room = When you host: room settings
# This room's last group: what copies the room's rules to the player's
# own defaults (the groups above named "When you host" under Battle).
options-group-host-keep = When you host

## Settings' home: a tile a section, the level's tile, and the find field
## at the top that finds a setting by its name as it is typed.

# A tile's count of its settings changed from their defaults (about 20
# letters).
# Variables:
#   $count (Number) - how many, 1 or more
options-home-changed = { $count ->
    [one] 1 setting changed
   *[other] { $count } settings changed
}

# Under the level's tile while advanced settings are hidden: how many of
# those hidden are changed from their defaults (they still apply).
# Variables:
#   $count (Number) - how many, 1 or more
options-home-hidden-changed = { $count ->
    [one] 1 hidden setting changed
   *[other] { $count } hidden settings changed
}

# The find field's text while nothing is typed in it.
options-find-placeholder = Find a setting…

# Where nothing found matches what is typed.
options-find-none = No setting has that name.

# Beside a found setting shown only with Show advanced settings On (it
# opens all the same): a quiet word, about 10 letters.
options-find-advanced = Advanced

# Under a found setting: its section and its group.
# Variables:
#   $section (String) - the section's name ("Look")
#   $group (String) - the group's name ("Background")
options-find-where = { $section } · { $group }

# Key hint: Enter opens the section focused (or the setting found).
options-hint-open = Open

# Key hint: the slash key starts typing in the find field.
options-hint-find = Find

## Scroll.

options-speed = Speed
options-speed-description = How fast the arrows move. Faster spreads them further apart, which can make busy songs easier to read.
    .advanced = How fast the arrows scroll: the chart's tempo times this.

options-speed-source = Charts with their own speed

# The scroll speed set above.
options-speed-source-mine = Mine

# The chart's own scroll speed.
options-speed-source-chart = The chart's

options-speed-source-description = Some charts set their own scroll speed (Dancing☆Onigiri works): play them at the speed above, or at theirs.

options-reverse = Reverse
options-reverse-description = Arrows move down to the targets at the bottom.
    .advanced = Arrows scroll down to receptors at the bottom.

options-scroll-action = Scroll action
options-scroll-action-normal = Normal
options-scroll-action-boost = Boost
options-scroll-action-brake = Brake
options-scroll-action-wave = Wave
options-scroll-action-description = Boost speeds the arrows up near the receptors, Brake slows them down, Wave sways them.

## Notes: what the chart's notes become.

# Moves the arrows to other lanes.
options-turn = Turn
options-turn-mirror = Mirror
options-turn-left = Left
options-turn-right = Right
options-turn-shuffle = Shuffle
options-turn-description = Moves every arrow to another lane, the same way for the whole chart; Shuffle makes a new lane order each play.

# How the notes show on their way.
options-appearance = Appearance
options-appearance-normal = Normal
options-appearance-hidden = Hidden
options-appearance-sudden = Sudden
options-appearance-both = Both
options-appearance-stealth = Stealth
options-appearance-description = Hidden: notes vanish before the receptors. Sudden: they appear late. Stealth: no notes at all.

# A panel covering part of the lanes.
options-lane-cover = Lane cover
options-lane-cover-sudden = Sudden+
options-lane-cover-hidden = Hidden+
options-lane-cover-both = Both

# The lane cover's description, played on a keyboard.
options-lane-cover-description-keys = A panel over the lanes. Sudden+ covers the end the notes come from, Hidden+ the end they go to. In play, Page Up and Page Down move it and Enter hides or shows it.

# The lane cover's description, played on a controller with a Start
# bound.
# Variables:
#   $start (String) - the controller's Start control, as its button is named ("Menu", "Options")
options-lane-cover-description-pad = A panel over the lanes. Sudden+ covers the end the notes come from, Hidden+ the end they go to. In play, hold { $start } and press an up- or down-arrow lane binding to move it; tap { $start } to hide or show it.

# The lane cover's description, played on a controller with no Start
# bound.
options-lane-cover-description-unbound = A panel over the lanes. Sudden+ covers the end the notes come from, Hidden+ the end they go to. Bind a controller Start control to move or toggle the cover during play.

options-cover-sudden-height = Sudden+ height
options-cover-sudden-description = How much of the lane Sudden+ covers. A play keeps the height you leave it at.
options-cover-hidden-height = Hidden+ height
options-cover-hidden-description = How much of the lane Hidden+ covers. A play keeps the height you leave it at.

# Under SIMPLIFY: which notes are kept.
options-cut = Fewer notes
    .advanced = Notes
options-cut-all = Off
    .advanced = All
options-cut-quarters = Beats only
    .advanced = Quarters
options-cut-eighths = Beats and half-beats
    .advanced = Quarters and eighths
options-cut-description = Leaves out the quicker notes: Beats only keeps the notes on the beat, Beats and half-beats those halfway between too. A play with fewer notes shows ASSIST on its results, and its best is kept apart.
    .advanced = Leaves out the faster notes. Simplified plays are marked as assisted on the results.

# Dancing☆Onigiri charts offered without their onigiri (the middle lane's
# notes).
options-simplify-onigiri = Without onigiri
options-simplify-onigiri-description = Adds separate DanOni charts to Single, Solo, Double and Techno 8-panel, without the onigiri notes. Only these versions are marked as assisted; the original charts stay available.

# Pump charts offered without their center notes.
options-simplify-center = Without center

# Only where the song has no chart of that difficulty.
options-simplify-center-missing = Where missing
options-simplify-center-all = All
options-simplify-center-description = Adds Pump charts to Single and Double without the center notes, each pad turned an eighth clockwise, marked as assisted. Where missing: only at difficulties the song has no chart of there.

# The most panels pressed at once.
options-at-once = Limit jumps
    .advanced = At once
options-at-once-any = Off
    .advanced = Any
options-at-once-two = Only allow pairs
    .advanced = Up to two
options-at-once-one = No jumps
    .advanced = One
options-at-once-description = A jump is two or more notes pressed at the same time. Only allow pairs keeps jumps of two and leaves the extra notes out of bigger ones; No jumps leaves one note at a time. A play with notes left out shows ASSIST on its results, and its best is kept apart.
    .advanced = The most panels pressed at once, holds included: Up to two keeps jumps but leaves out arrows meant for a hand or a keyboard, One leaves out jumps too. The leftmost arrows go first.

# Leaves out combinations too wide to reach.
options-no-stretch = No stretch
options-no-stretch-description = Leaves out wide combinations on Double, Pump half-double/double and DanOni 9A. Existing holds stay; new leftmost notes go first. Marks the play assisted.

options-no-holds = No long notes
    .advanced = No holds
options-no-holds-description = Notes you would hold down become single presses. A play without long notes shows ASSIST on its results, and its best is kept apart.
    .advanced = Holds and rolls become single taps.

# Pump single charts converted to Dancing☆Onigiri's 5 keys.
options-convert-pump-single = Pump on 5 keys
options-convert-pump-single-description = Adds Pump single charts to 5 keys: the center on the onigiri, the corners turned an eighth clockwise. Marked as converted, played by the original's rules.

# Dancing☆Onigiri's 5-key charts converted to Pump single.
options-convert-five-keys = 5 keys on Pump
options-convert-five-keys-description = Adds DanOni 5-key charts to Pump single: the onigiri on the center, the arrows turned onto the corners. Marked as converted, played by the original's rules.

## Rules: how plays are judged.

options-ruleset-mode = Rules for each chart
options-ruleset-mode-ruleset = The ruleset below
options-ruleset-mode-game = The chart's game

# Dancing☆Onigiri's rules for every chart.
options-ruleset-mode-danoni = Dancing☆Onigiri
options-ruleset-mode-description = The ruleset below for every chart, the rules of the game each chart was made for (Dancing☆Onigiri works and FFR levels by theirs, the rest by the ruleset below), or Dancing☆Onigiri rules for every chart.

options-ruleset = Ruleset

# A ruleset this game follows only approximately.
# Variables:
#   $ruleset (String) - its name, as the games name it ("DDR A")
options-ruleset-approximate = { $ruleset } (approximate)
options-ruleset-description = How timing is judged and scored: DDI, this game's own rules, or the rules of the game named.

# DDI, this game's own ruleset: its options show under it when it is the
# ruleset chosen. Its timing difficulty: how wide the timing windows are
# and how much life a mistake costs (not a chart's difficulty). A row's
# label: about 20 letters.
options-ddi-difficulty = Timing difficulty
options-ddi-easy = Easy
options-ddi-normal = Normal
options-ddi-hard = Hard
options-ddi-difficulty-description = Easy gives more room to press early or late and takes a fifth of the life for a mistake; Hard gives less room and takes twice as much. Bests are kept apart for each.
    .advanced = Easy widens every timing window and takes a fifth of the life for a mistake; Hard narrows them and takes twice as much. Bests are kept apart for each.

# Boo: DDI's name for a press that hits no note (a judgment's name, the
# same in every language).
options-ddi-boos = Boos
options-ddi-boos-description = On, a press that hits no note is a Boo: it costs life and points and keeps the play from a full combo's lamp. Never while getting off a mine, readying a lift, in a locked lane or in a long break. Bests are kept apart with Boos on.

options-ddi-practice = Practice
options-ddi-practice-description = On, an empty life does not end the play: it goes on to the end with the life at zero, and still counts as failed.

# What the play and the song list show of a DDI score: the score (points
# that grow with the chart's length, several million on a long chart),
# or the percent. The results show both.
options-ddi-score = Score display
options-ddi-score-score = Score
options-ddi-score-percent = Percent
options-ddi-score-description = What a play and the song list show of the score: the points, which a longer chart gives more of, or the percent. The results show both.

# A row under DDI's rules (its label, then its values, then the note
# under it): which language the judgment words a play shows ("Glorious",
# "Too late") are written in. Its values are each language named in
# itself ("English", "日本語"; not messages), then this one: the
# language chosen for the menus. The values are short buttons, about 16
# letters.
options-ddi-words = Judgment words
options-ddi-words-game = Same as game language
options-ddi-words-description = The words a play shows for each hit: in English, in another language, or in the language of the menus. Only the words change: never how a hit is judged.

# A row with one button: every kept play judged again under the rules
# chosen above. Its note says how many plays are kept.
options-rejudge = Kept plays
options-rejudge-button = Judge again
options-rejudge-description = Judges every kept play again from its presses under the rules chosen now, so that its score counts for the bests here; what it came to as played is kept too. A play judged again did not react to these rules: to a lane locked by a mine, or to Boos.

options-holds = Holds

# Holds as each chart's game has them.
options-holds-by-game = By game

# Holds as dance games have them: one result at their end.
options-holds-dance = Dance

# Holds counted at steady ticks while held (as Pump has them).
options-holds-ticked = Ticked
options-holds-description = Ticked holds count at steady ticks while held, each adding to the combo and the score; dance-style holds give one result at their end. By game: ticked on pump charts. Dancing☆Onigiri charts keep their own.

# When an empty life bar fails the play.
options-fail = Fail
options-fail-immediate = Immediate
options-fail-delayed = Delayed
options-fail-at-end = Fail at end
options-fail-description = When an empty life bar fails the play: at once, ending the song; at once but playing on to the end; only if it is still empty at the end; or never. The results say when the bar emptied. FFR's rules always fail at once.

# Gameplay → End of a song: when a play ends and its results open (a
# choice of two, in a card about 300 px wide).
options-song-ending = Song ending
# The play ends right after its last note (the default).
options-song-ending-after-last-note = After the last note
# The play stays on screen while the rest of the music plays.
options-song-ending-music-ends = When the music ends
options-song-ending-description = When a play ends and its results open: right after the last note, or once the music has played to its end, which Enter or Start skips to after the last note. Battles always end after the last note.

# Gameplay → End of a song, shown with "After the last note": how long the
# music takes to fade to silence after the last note; Off, or a number of
# seconds ("3 s").
options-song-end-fade = Fade out
options-song-end-fade-description = After the last note, the music fades to silence over this long, and the results open a second later. Off ends the play right after the last note, the music playing on under the results.

options-life-difficulty = Life difficulty
options-life-difficulty-description = Higher drains the life bar faster and refills it slower (StepMania's levels; 4 is the ruleset's own). DDR A's gauge and FFR's life keep their own.

options-judge-difficulty = Judge difficulty
options-judge-difficulty-description = Higher narrows every timing window (StepMania's levels; 4 is the ruleset's own, Justice the narrowest). Bests are kept apart for each level. FFR's rules keep their own windows.

options-life-type = Life
options-life-type-bar = Bar
options-life-type-battery = Battery
options-life-type-description = The ruleset's life bar, or a battery of lives: one lost for each step worse than a Great, each mine stepped on and each hold let go. Not under FFR's rules.

options-lives = Battery lives
options-lives-description = How many lives the battery starts with.

# DDR A's life gauge (its other choices keep DDR's names: LIFE4, RISKY, FLARE).
options-ddr-gauge = DDR gauge

# DDR A's normal gauge.
options-ddr-gauge-normal = Normal
options-ddr-gauge-description = DDR A's gauge: LIFE4 has four lives, RISKY one. FLARE never refills and keeps its level as a rank; FLOATING FLARE drops a level when one empties.

# Dancing☆Onigiri's life gauge (its choices keep Dancing☆Onigiri's names:
# Original, Light, NoRecovery…).
options-danoni-gauge = Gauge

# The first gauge the chart offers.
options-danoni-gauge-first = The chart's first

# A Dancing☆Onigiri gauge that fails below a border.
# Variables:
#   $gauge (String) - its name, as Dancing☆Onigiri names it ("Normal", "Easy", "Hard")
options-danoni-gauge-border = { $gauge } (border)
options-danoni-gauge-description = Used for the charts played by Dancing☆Onigiri rules. A chart may offer its own gauges; one it does not offer plays its first.

# How wide Dancing☆Onigiri's timing windows are (its choices keep
# Dancing☆Onigiri's names).
options-danoni-range = Judge range
options-danoni-range-description = How wide the judgment windows are under Dancing☆Onigiri rules.

# Dancing☆Onigiri's Excessive judgment: early stray presses.
options-danoni-excessive = Excessive
options-danoni-excessive-chart = As the chart says
options-danoni-excessive-description = Early stray presses cost life.

## Timing: offsets.

options-calibration = Calibration
options-calibration-description = Finds how late this device's sound and picture are, by playing along, so presses are judged as you meant them.
    .advanced = Measures your audio and display offsets by playing along.

options-audio-offset = Default audio offset
options-audio-offset-description = For audio without a profile. Positive: you hear the music later than the clock says (typical for Bluetooth).

options-visual-offset = Default visual offset
options-visual-offset-description = For displays without a profile. Positive: arrows are drawn as if the song were slightly ahead.

# On the default audio offset's card, and on the default visual offset's
# (about 28 letters): the sound output (the display) in use now has no
# offset of its own yet, so it plays on this default.
options-audio-offset-in-use = In use now (new output)
options-visual-offset-in-use = In use now (new display)

# A row of Settings → Sound on desktop, first under Known devices: which
# of the computer's sound outputs (speakers, headphones, a screen) the
# game plays on.
options-sound-output = Sound output
options-sound-output-description = Where the game's sound plays: the output the system uses, or always the one you choose. While the one you choose is not connected, the system's plays instead, and the game goes back to yours between songs.

# Its first choice: whichever output the system uses. That one's name is
# under it.
options-sound-output-default = System default

# Under the name of the output chosen, while the computer does not have it.
options-sound-output-missing = Not connected

# The name of an output that another one has too: the second one 2.
# Variables:
#   $name (String) - the output's name, as the system gives it ("USB Audio")
#   $number (Number) - its number among those of that name (2, 3…)
options-sound-output-numbered = { $name } ({ $number })

# A sound output the game has met, with its offset.
# Variables:
#   $device (String) - the output, as devices-audio* word it ("48 kHz · ~10 ms output latency")
options-profile-audio = Audio: { $device }

# A display the game has met, with its offset.
# Variables:
#   $device (String) - the display, as devices-display* word it ("1512×982 (2×)")
options-profile-display = Display: { $device }

# Beside a device's offset: measured by calibration.
options-profile-calibrated = calibrated

# Beside a device's offset: the default, not measured.
options-profile-default = default

# The same place on the card of the sound output or the display in use now,
# in a color that stands out among the other devices' cards (about 28
# letters); and, where the game does not know which is in use, on the card
# of the one it used last.
# Variables:
#   $kept (String) - options-profile-calibrated or options-profile-default
options-profile-in-use = In use now · { $kept }
# Variables:
#   $kept (String) - options-profile-calibrated or options-profile-default
options-profile-used-last = Used last · { $kept }
options-profile-description = Offsets are kept per audio path and per display; the game picks the matching one when a song starts.

# Button: forgets a device and its offset.
options-profile-forget = Forget
options-profile-forget-description = Forgets this device and its offset: next time, it plays on the default, and the game suggests calibrating.

# Under the Forget button in Default audio offset's dial (the same word
# as a device's Forget): forgets every sound output the game knows, so
# that each plays on this default next time.
# Variables:
#   $count (Number): how many sound outputs the game knows (1 or more).
options-offset-forget-audio-description = { $count ->
        [one] Forgets the one sound output the game knows and its offset: next time, it plays on this default, and the game suggests calibrating.
       *[other] Forgets the { $count } sound outputs the game knows and their offsets: next time, each plays on this default, and the game suggests calibrating.
    }

# Under the Forget button in Default visual offset's dial: the same for
# the displays.
# Variables:
#   $count (Number): how many displays the game knows (1 or more).
options-offset-forget-display-description = { $count ->
        [one] Forgets the one display the game knows and its offset: next time, it plays on this default, and the game suggests calibrating.
       *[other] Forgets the { $count } displays the game knows and their offsets: next time, each plays on this default, and the game suggests calibrating.
    }

## Sound.

# The game's one volume: the music, the sounds (claps, mines, a song's
# own sounds), the announcer and the previews all play at it.
options-volume = Volume
options-volume-description = How loud the game plays: the music, the sounds and the announcer (equal steps are about equal in loudness).

# Plays a song's preview to hear the volume.
options-sample = Sample
options-sample-play = Play a sample
options-sample-stop = Stop
options-sample-description = Plays a song's preview at this volume.

options-assist-clap = Clap on each note
    .advanced = Assist clap
options-assist-clap-description = A clap sounds right on time with every note, so you hear where the steps fall.
    .advanced = A clap on every row of notes, right on the beat: to hear where the steps fall.

options-mine-sound = Mine sound
options-mine-sound-description = A sound when you step on a mine or a shock arrow.

# A voice that comments on the plays.
options-announcer = Announcer

# Variables:
#   $platform (String) - web or desktop
options-announcer-description = { $platform ->
    [web] A voice that comments on your plays and calls your grade: one that comes with the game, or an announcer pack (StepMania's, or its forks') imported with Add songs.
   *[desktop] A voice that comments on your plays and calls your grade: one that comes with the game, or an announcer pack (StepMania's, or its forks') in a song folder's Announcers folder.
}

# The announcer's description while Announcer lines (below) is None: the
# voice can still be chosen, and stays silent.
options-announcer-description-silent = The voice the announcer speaks with. It stays silent while Announcer lines is set to None; the voice chosen here speaks once you choose another setting there.

# How much the announcer says while one plays: a row beside the announcer
# in Settings → Sound. Its four values follow, each a word or two.
options-announcer-lines = Announcer lines
options-announcer-lines-description = How much the announcer says while you play. None keeps it silent everywhere and keeps the voice chosen for later.
# The announcer says nothing (in plays, in song select, on the results).
options-announcer-lines-none = None
# Fewer comments, with longer quiet stretches.
options-announcer-lines-sparse = Sparse
# As the game has it by default.
options-announcer-lines-normal = Normal
# More comments, closer together.
options-announcer-lines-noisy = Noisy

# The language the chosen announcer speaks in, where it speaks several
# (the built-in one: English and Japanese).
options-announcer-language = Language
# Variables:
#   $language (String) - the language the game's language makes it speak, written in itself ("English", "日本語")
options-announcer-language-game = Same as game language ({ $language })
# Its lines taken from every language it speaks, at random.
options-announcer-language-mixed = Mixed
options-announcer-language-description = The language the announcer speaks: the game's own by default, one of its languages, or all of them mixed.

# Beside the announcer, where its pack's script stopped and the pack's
# folders speak instead (a few words).
options-announcer-script-stopped = Its script stopped
# The description of a switch an announcer's pack offers (its name is the
# pack's own words, such as "Profanity").
options-announcer-tag-description = Whether the announcer says the lines its pack marks so.
# Under the On tile of a tag of an announcer pack (round PN), a list of
# the pack's takes of one line: all of them are said.
options-takes-on = Every take is said.
# Under the Off tile of the same: the takes the pack marks with the tag
# are not said.
#   $tag (String) - the pack's own name for the tag (its words, e.g. "Profanity")
options-takes-off = Takes marked { $tag } are left out.

options-announcer-volume = Announcer volume
options-announcer-volume-description = How loud the announcer speaks, as a share of the volume (muting the volume mutes it too).

# The imported announcer chosen (desktop: one made in the announcer
# studio), to remove.
options-announcer-remove = This announcer
options-announcer-remove-button = Remove
# Variables:
#   $platform (String) - web or desktop
options-announcer-remove-description = { $platform ->
    [web] Removes the imported announcer from this browser.
   *[desktop] Deletes the announcer you made in the announcer studio.
}

# Opens the announcer studio, to make an announcer of one's own voice.
options-announcer-studio = Your own announcer
options-announcer-studio-button = Make one…
options-announcer-studio-description = Opens the announcer studio: bring recordings of your voice, hear each line where the game says it, then use it here or share it.

## Display.

# Where the lanes are on the screen.
options-field-place = Field position
options-field-place-center = Center
options-field-place-left = Left
options-field-place-right = Right
options-field-place-near-left = Near left
options-field-place-near-right = Near right
options-field-place-description = Where the lanes are on the screen: in the middle, or in the middle of its left or right half.

options-show-deltas = Timing error of each hit
options-show-deltas-description = Shows how many milliseconds early or late each hit was.

# A hand that dances the chart beside the field. Its description names
# the styles it plays as common-style-* name them.
options-dancing-hand = Dancing hand
options-dancing-hand-description = A hand dances along to charts in Single, Solo, Pump single, Techno 8-panel, 5 keys, 7 keys and 9B keys (Oni on the center tile). Uses at most two simultaneous presses, including holds.

# Under the dancing hand's row while it is on: whether the hand also
# dances behind the field in a multiplayer stage. On or Off; Off by
# default.
options-dancing-hand-multiplayer = Dancing hand in Battle
options-dancing-hand-multiplayer-description = Whether the hand also dances in a Battle stage, behind your field. Off saves the work of preparing it while the others' fields keep you busy.

# How many of the other players' small fields show beside your own in a
# multiplayer stage: every one that fits at a readable size, or eight at
# most (past eight, those that matter to you now in them).
options-opponent-fields = Opponents' fields
options-opponent-fields-all = As many as fit
options-opponent-fields-eight = Up to eight
options-opponent-fields-description = In a Battle stage, a small field for every opponent the screen has room for, or eight at most: those attacking you or attacked by you and your nearest rivals. Up to eight is lighter for the computer in a large room.

# Round RT: how a Battle stage's results show it: Split, the stage's own
# results and the match's standings on tabs of their own (the view moving
# from the first to the second once everyone's results are in), or
# Combined, one table with both. Split by default.
options-stage-results = Stage results
options-stage-results-split = Split
options-stage-results-combined = Combined
options-stage-results-description = After a Battle stage, how everyone played it and how the match stands: on two tabs, Stage then Standings, or together in one table.

# Options → Multiplayer: how much of a room host's Twitch chat shows behind
# the fields during a play on this device (Off, Emotes, Emotes and
# messages; never more than the room's host allows). Off by default.
options-twitch-chat = Twitch chat in rooms
options-twitch-chat-emotes = Emotes
options-twitch-chat-messages = Emotes and messages
# Its description, for someone who has never seen the feature: what it
# shows, whose chat, that the host chooses and each device chooses for
# itself, the permission on Twitch and where it is disconnected.
options-twitch-chat-description = In an online room whose host shows their Twitch chat, it moves behind the fields during play; never in Freeplay. Reading chat needs your Twitch permission, asked when you turn this on while signed in; Settings → General disconnects it.
# Its description where it is on but this device's Twitch access does not
# allow reading chat (never allowed, disconnected, or ended by Twitch).
options-twitch-chat-no-access = Your Twitch access does not allow reading chat, so no chat shows. Turn this Off and on again to allow it on Twitch.

# How the chat moves behind the fields: crossing the screen from right
# to left or from left to right, falling from the top or rising from the
# bottom.
options-chat-style = Chat style
options-chat-style-across = Across
# Across's mirror: the chat crosses the screen from left to right.
options-chat-style-across-from-left = Across from the left
options-chat-style-falling = Falling
# Falling's mirror: the chat rises from the bottom of the screen.
options-chat-style-rising = Rising
options-chat-style-description = Across: the chat crosses the whole screen from right to left; Across from the left, from left to right. Falling: it falls from the top over the whole screen; Rising, it rises from the bottom. Every way it moves behind your field, opponents' fields and the scores.

# Whether each chat message starts with the name of who wrote it. Off by
# default.
options-chat-names = Chatter names
options-chat-names-description = Each chat message starts with the name of who wrote it.

# Which emote services the chat's emotes are fetched from: Twitch's own
# alone, or also 7TV, BetterTTV and FrankerFaceZ (names of services, kept
# as they are).
options-chat-emotes-from = Emotes from
options-chat-emotes-from-twitch = Twitch
options-chat-emotes-from-others = Twitch and others
options-chat-emotes-from-description = Twitch's own emotes alone, or the channel's 7TV, BetterTTV and FrankerFaceZ emotes too. Each image is fetched from where it is kept, which sees this device's address.

# How strongly the chat shows behind the fields, as a percent.
options-chat-opacity = Chat opacity
options-chat-opacity-description = How strongly the chat shows behind the fields. Within the lanes the field filter darkens it as it darkens the background.

# Options → Multiplayer: how much of an online room's song list this device
# downloads before the songs are picked (about 20 letters).
options-room-ahead = Room songs ahead
# Its choices: every song in the room's list; the likely next ones only;
# none (a song is downloaded when it is picked).
options-room-ahead-everything = Everything
options-room-ahead-likely = Likely next
options-room-ahead-off = Off
# Its description: what each choice downloads and what it costs.
# Variables:
#   $device (String) - this device's default, one of the choices' names
options-room-ahead-description = In an online room, get the room's songs before they're picked so a stage starts at once: all of them (no movies), the likely next eight (128 MB at most), or none. Deleted when you leave the room. Default here: { $device }.

# Where the field and the dancing hand's view go together.
options-hand-layout = Field + hand layout
options-hand-layout-follow = Follow field
options-hand-layout-right-left = Field right / hand left
options-hand-layout-left-right = Field left / hand right
options-hand-layout-center-right = Field center / hand right
options-hand-layout-center-left = Field center / hand left
options-hand-layout-near-right-left = Field near right / hand near left
options-hand-layout-near-left-right = Field near left / hand near right
options-hand-layout-description = Places both views together. Changing Field position returns to Follow field. The preview shows the hand's standing reference pose.

options-hand-frame-width = Hand frame width
options-hand-frame-width-description = Width of the hand's camera frame as a share of the screen. It may extend behind the note band.

options-hand-frame-height = Hand frame height
options-hand-frame-height-description = Height of the hand's camera frame, aligned to the bottom with a small margin.

options-ghost = Compare with your best
    .advanced = Ghost of your best
options-ghost-description = Shows, under the score, how far ahead of your best play of the chart you are, or behind it.

options-receptor-snap = Receptor snap
options-receptor-snap-description = Draws a note exactly on the receptor in its closest frame.

options-lyrics = Lyrics
options-lyrics-description = Shows the lyrics of songs that have them (Dancing☆Onigiri works, songs with a lyrics file).

options-bg-brightness = Background brightness
options-bg-brightness-description = How bright songs' backgrounds are behind the arrows; off shows none.
    .advanced = How bright songs' backgrounds are behind the field; off shows none.

options-video = Background videos
options-video-auto = Automatic
options-video-description = Some songs have a video that plays behind the arrows. Automatic stops a video for the rest of its song when it makes the game stutter. Off is the lightest on a slow device.
    .advanced = Videos play behind the field in time with the music; automatic turns one off for the rest of a song when it costs frames. Off never loads the decoder.

# StepMania's random movies (a RandomMovies folder).
options-random-movies = Random movies
options-random-movies-description = Videos from a RandomMovies folder play behind songs without background changes, a new one every four measures, as StepMania plays them.

# A background drawn in place of a missing song background: a dusk sky
# of the game's own, or one of four drawn from the music.
options-generated-background = Generated background
# The first choice and the default: a calm evening sky over hills, with
# a few soft lights.
options-generated-background-sky = Dusk sky
options-generated-background-bars = Spectrum bars
options-generated-background-kaleidoscope = Kaleidoscope
options-generated-background-field = Field and lines
options-generated-background-rain = Outline rain
options-generated-background-description = Shown in place of a missing song background: a calm dusk sky, or a picture drawn from the music (not for Dancing☆Onigiri works, whose layers are their background).

options-generated-over-pictures = Over song backgrounds
options-generated-over-pictures-description = Draws a picture made from the music over a song's own background picture too (the kaleidoscope folds the picture). The dusk sky never covers a song's picture.

# The generated background's palette, by names of colors.
options-generated-palette = Generated colors
options-generated-palette-ink = Ink
options-generated-palette-dusk = Dusk
options-generated-palette-moss = Moss
options-generated-palette-ember = Ember
options-generated-palette-mono = Mono
options-generated-palette-description = The colors of the pictures drawn from the music (the dusk sky keeps its own).

# The shape backgrounds fill (4:3, 16:9, …).
options-background-frame = Background frame
options-background-frame-auto = Automatic
options-background-frame-screen = Whole screen
options-background-frame-description = Backgrounds and videos fill this shape, as on the screen they were made for (automatic: the song's video, else its background); the rest shows a blur of them.

# Darkens the background behind the lanes.
options-field-filter = Darken behind the arrows
    .advanced = Field filter
options-field-filter-description = Dims the song's background behind the arrows, so they stand out.
    .advanced = Dims the song's background behind the lanes.

options-reduced-motion = Reduced motion

# As the system's accessibility setting says.
options-reduced-motion-system = As the system
# Reduced motion's first value where the game knows the system's setting
# (a browser): what the system says now, On (less motion) or Off.
options-reduced-motion-system-now-on = As the system (now On)
options-reduced-motion-system-now-off = As the system (now Off)
# Reduced motion's first value where the game cannot ask the system (the
# desktop app): it then moves as with Off.
options-reduced-motion-system-unknown = As the system (unknown here, so Off)
options-reduced-motion-description = No slides in the menus, and their art held still.

# The mouse pointer in the menus.
options-cursor = Cursor

# The game's animated pointer, the default (Infinito is the game's own
# art's name: keep it as a name).
options-cursor-pointer = Infinito cursor

# The game's animated arrow, shaped as its notes (Infinito is the game's
# own art's name).
options-cursor-infinito = Infinito arrow
options-cursor-system = System
options-cursor-description = Animated Infinito artwork, or your system cursor. Text and drag cursors keep their system shapes.

options-cursor-size = Cursor size
options-cursor-size-description = Artwork size in logical pixels; the system cursor uses your system's size.

options-start-countdown = Start countdown
options-start-countdown-description = A song chosen in song select starts by itself after this long. Enter (or Start) starts it at once, any other key or a tap waits.

# What a chart's number shows on song select, the start prompt and the
# results (Options → Song list): the number the song's file
# gives it, MSD, a rating the game computes from the chart's notes, or
# the DDI estimate, the game's own estimate (DDI is the game's ruleset's
# name), experimental. "MSD" is the rating's own name (Etterna's
# calculator's): keep it.
options-chart-ratings = Chart ratings
options-chart-ratings-from-song = From the song
options-chart-ratings-msd = MSD
options-chart-ratings-estimate = DDI estimate
options-chart-ratings-description = MSD rates a four-lane chart's patterns for keyboard play, after Etterna's calculator. The DDI estimate is my own, experimental, for Single charts. Both are made in the background; charts without one keep the song's number, fainter.

# Song select's radar of the chart's skills (once Options → Display,
# under Menus; no row since round SLB): MSD's seven, or the DDI estimate's eight where Chart ratings
# shows the estimate. On, it replaces the list of the style's charts on
# song select's left side on wide screens (not on a phone, not in a
# multiplayer room).
options-skill-radar = Skill radar
options-skill-radar-description = On wide screens, song select's list of charts becomes a row of buttons and a radar of the chosen chart's skills with their numbers: MSD's, or the DDI estimate's where Chart ratings shows it.

options-graphics = Graphics
options-graphics-auto = Automatic

# The fallback renderer, by its name.
options-graphics-webgl2 = WebGL2
options-graphics-description = Automatic: WebGPU where it works, else WebGL2. Takes effect when the page is loaded again.

options-debug = Debug overlay
options-debug-description = Shows the backend, frames a second, clock drift and timing error in play.

# Plays a bundled song by itself, to check the game runs well.
options-demo = Autoplay demo
options-demo-play = Play

# Plays it with the fallback renderer (WebGL2 is its name).
options-demo-webgl2 = On WebGL2
options-demo-description = Diagnostics: a bundled song played by itself (WebGL2 forces the fallback renderer).

# A row under Troubleshooting, at the Advanced level alone: its button
# ("Open") shows a dialog with what a bug report needs to know of the
# game's build and this device, and Copy. Nothing is sent or saved.
options-diagnostics = Diagnostics
options-diagnostics-description = The game's version and this device's settings for a bug report, shown before you copy them. Nothing is sent and nothing is saved.

# The dialog's title.
options-diagnostics-title = Diagnostics
# Under the title, wrapped over the dialog's width (about 70 letters a line).
options-diagnostics-note = Copy puts these lines on the clipboard, in English, for you to paste into a report. Nothing is sent. No names, folders or device identifiers are included.
# The dialog's button copying the lines, and its label once it did.
options-diagnostics-copy = Copy
options-diagnostics-copied = Copied

# The dialog's lines, one fact each: a label, then its value after a
# colon. The copied text is English whatever the language; these show
# the same facts in the player's language. Values are data (numbers,
# names of systems and of graphics backends).
# Variables:
#   $version (String) - the game's version ("0.1.0")
options-diagnostics-version = Version: { $version }
# Which build of the game runs: the web's or the desktop app's.
# Variables:
#   $platform (String) - web or desktop
options-diagnostics-build = Build: { $platform ->
    [web] web
   *[desktop] desktop
}
# Variables:
#   $profile (String) - how the desktop app was built ("release", "debug"; a word of the build's, not translated)
options-diagnostics-profile = Build profile: { $profile }
# Variables:
#   $system (String) - the operating system and its version as the system reports them ("macOS 26.1")
options-diagnostics-system = System: { $system }
# Variables:
#   $architecture (String) - the processor's architecture ("aarch64", "x86_64")
options-diagnostics-architecture = Architecture: { $architecture }
# Variables:
#   $browser (String) - the browser and its version ("Firefox 146")
options-diagnostics-browser = Browser: { $browser }
# Variables:
#   $graphics (String) - what draws the game ("Metal", "WebGPU", "WebGL 2")
options-diagnostics-graphics = Graphics: { $graphics }
# The sound output's sample rate.
# Variables:
#   $hz (String) - hertz, a whole number ("48000")
options-diagnostics-rate = Sample rate: { $hz } Hz
# The sound output's channels (2 for stereo).
# Variables:
#   $count (String) - the number ("2")
options-diagnostics-channels = Output channels: { $count }
# How long the sound takes from the game to the speakers or headphones.
# Variables:
#   $ms (String) - milliseconds ("11", "10.7")
options-diagnostics-latency = Output latency: { $ms } ms
# The parts the output latency above is made of, as the browser tells
# them, then how much is really taken off a press's time for them when it
# is judged (all of it, or nothing where a browser's figures do not hold).
# One line, for a bug report: short technical words.
# Variables:
#   $base (String) - milliseconds, the browser's own buffer ("5.3")
#   $output (String) - milliseconds, from the browser to the speakers ("16")
#   $taken (String) - milliseconds taken off a press's time ("17", "0")
options-diagnostics-delay-web = Delay parts: base { $base } ms · output { $output } ms · taken off { $taken } ms
# As above, in the desktop app on macOS.
# Variables:
#   $buffer (String) - milliseconds, the sound buffer ("5.8")
#   $safety (String) - milliseconds, the time the system keeps in hand before the device plays it (its "safety offset"; "1.6")
#   $device (String) - milliseconds, the sound device's own delay ("2")
#   $taken (String) - milliseconds taken off a press's time ("9.4")
options-diagnostics-delay-coreaudio = Delay parts: buffer { $buffer } ms · safety { $safety } ms · device { $device } ms · taken off { $taken } ms
# As above, in the desktop app on other systems, which tell one figure.
# Variables:
#   $output (String) - milliseconds, from the game to the speakers ("21.3")
#   $taken (String) - milliseconds taken off a press's time ("21.3")
options-diagnostics-delay-whole = Delay parts: output { $output } ms · taken off { $taken } ms
# In place of the lines above while the sound output has not played long
# enough to tell.
options-diagnostics-delay-unmeasured = Delay parts: not measured yet
# The display's refresh rate.
# Variables:
#   $hz (String) - hertz ("120")
options-diagnostics-refresh = Refresh rate: { $hz } Hz
# The audio offset in effect on the sound output in use.
# Variables:
#   $ms (String) - milliseconds with a sign ("+12", "-3", "0")
options-diagnostics-audio-offset = Audio offset: { $ms } ms
# The visual offset in effect on the display in use.
# Variables:
#   $ms (String) - milliseconds with a sign ("+12", "-3", "0")
options-diagnostics-visual-offset = Visual offset: { $ms } ms
# Controllers connected now with the standard layout of buttons.
# Variables:
#   $count (String) - the number ("1")
options-diagnostics-gamepads = Standard controllers: { $count }
# Controllers connected now without the standard layout (most dance pads).
# Variables:
#   $count (String) - the number ("1")
options-diagnostics-other-pads = Other controllers: { $count }

# Opens the experimental settings screen (switches for testing the game),
# listed here once that screen was opened on this device or something on
# it is changed; its button is "Open".
options-experimental = Experimental settings

# Beside the row's button, where switches on the screen differ from their
# defaults.
# Variables:
#   $count (Number) - how many differ
options-experimental-changed = { $count ->
    [one] One changed
   *[other] { $count } changed
}
options-experimental-description = Switches for testing the game, on a screen of their own. Nothing there is needed to play.

## Arrows: the noteskin (the arrows' art) and its options.

options-noteskin = Arrows

# A noteskin whose script is switched off for this session.
# Variables:
#   $skin (String) - the noteskin's name ("Infinito")
options-noteskin-lua-off = { $skin } (its Lua is off)

# Variables:
#   $platform (String) - web or desktop
options-noteskin-description = { $platform ->
    [web] How the arrows look: Infinito, the game's own, another that comes with the game, or one you imported.
   *[desktop] How the arrows look: Infinito, the game's own, another that comes with the game, or one in your song folders.
}
    .advanced = { $platform ->
        [web] Infinito: the game's own arrows, its options below. Or a bundled or an imported noteskin.
       *[desktop] Infinito: the game's own arrows, its options below. Or a bundled noteskin, or one from the song folders.
    }

# The web: the imported noteskin chosen, to remove.
options-noteskin-remove = This noteskin
options-noteskin-remove-button = Remove
options-noteskin-remove-description = Removes the imported noteskin from this browser.

# The noteskin for the Pump styles (five panels).
options-pump-noteskin = Pump arrows

# The same noteskin as the Arrows row above.
options-pump-noteskin-same = As above
options-pump-noteskin-description = The noteskin the pump styles are drawn with: as above, or a pump noteskin (its own art for each panel).
# Under Pump arrows' "As above" tile, whose picture shows the noteskin
# chosen for the arrows above (its four panels' receptors beside the
# five panels of a pump chart it draws, turned to point each way).
#   $skin (String) - that noteskin's name ("Infinito")
options-pump-noteskin-turned = Pump charts use { $skin }, turned for each panel
# Under a pump noteskin's tile in the same chooser (about 50 characters,
# two lines): it draws each panel with art of its own, and where it came
# from, as options-chooser-imported says.
#   $platform (String) - web, desktop, or game (one that comes with the game)
options-pump-noteskin-own = { $platform ->
    [web] Its own art for each panel, imported
    [desktop] Its own art for each panel, in your song folders
   *[game] Its own art for each panel
}

options-pump-noteskin-remove = This pump noteskin
options-pump-noteskin-remove-button = Remove
options-pump-noteskin-remove-description = Removes the imported pump noteskin from this browser.

# The layout the field preview shows the arrows on.
options-preview-on = Preview on
options-preview-on-description = The style the preview shows the arrows on (the style chosen until you pick another; not kept).

## Controls: keys and controllers.

# The style whose bindings the rows below show.
options-bind-layout = Bindings for
options-bind-layout-description = Each device keeps its own bindings for each style.

# The same, for a two-pad style (Double) that two controllers can share.
# Variables:
#   $one (String) - the one-pad style each controller plays its half with ("Single")
options-bind-layout-description-pads = Each device keeps its own bindings for each style. With two controllers, each plays one pad of this style with its { $one } bindings (the one connected first on the left), unless it has bindings of its own for this style.

# Binds whichever device presses first.
options-bind-any = Any device
options-bind-any-button = Bind…
options-bind-any-description = Press a key or a controller's button, then each lane in turn. Controllers show up once one of their buttons has been pressed.

options-keyboard = Keyboard
options-keyboard-bind = Bind
options-keyboard-reset = Reset keys

# Beside a device's bindings: the default ones.
options-bindings-defaults = defaults

# Beside a device's bindings: ones the player set.
options-bindings-saved = saved
options-keyboard-description = Bind asks for each lane in turn; Reset keys puts this style's defaults back.

# A lane's row: takes one more key for it.
options-key-add = Add key

# A lane's row: unbinds its keys.
options-key-clear = Clear
options-key-description = Add key takes the next key you press for this lane (Escape cancels); a key plays one lane only.

# A lane's card (a key's or a controller's): what shows in the place of
# its keys where none plays the lane yet. Short: a card is about 150
# pixels wide.
options-lane-keys-none = Nothing set

# A lane's card: the keys or buttons that did not fit beside the others,
# counted (shown as "+2" after two keycaps).
# $count (Number) - how many more
options-lane-keys-more = +{ $count }

options-fast-pad-poll = Poll every millisecond
options-fast-pad-poll-description = Polls controllers every millisecond during play: smoother timing, more CPU.

# Where controllers cannot be read.
options-pads-none = Controllers
options-pads-none-note = not supported here

# Variables:
#   $platform (String) - web or desktop
options-pads-none-description = { $platform ->
    [web] This browser does not read controllers.
   *[desktop] Controllers are not read here.
}

# A controller's state, before whether it is connected ("saved ·
# connected"): it plays one pad of a two-pad style with another
# controller.
# Variables:
#   $style (String) - the one-pad style whose bindings it plays with ("Single")
options-pad-one-pad-each = one pad each, { $style } bindings

# The same, a controller alone playing one pad.
# Variables:
#   $style (String) - the one-pad style whose bindings it plays with ("Single")
options-pad-one-pad = one pad, { $style } bindings

options-pad-nothing-bound = nothing bound
options-pad-not-bound = not bound yet
options-pad-not-connected = not connected

# A controller's name where the system gives none the game can show (only
# numbers): its kind, as its heading and card name it (about 24 letters).
options-pad-name-xbox = Xbox controller
options-pad-name-playstation = PlayStation controller
options-pad-name-switch = Switch controller
options-pad-name-generic = Controller

# A controller named as another one listed is: the name and a number, the
# second one 2, the same while both stay connected.
# Variables:
#   $name (String) - the controller's name ("Xbox Wireless Controller")
#   $number (Number) - its number among those of that name (2, 3…)
options-pad-name-numbered = { $name } { $number }

# Variables:
#   $count (Number) - how many identical controllers are connected
options-pad-connected = { $count ->
    [one] connected
   *[other] { $count } connected
}

# A controller's buttons: bind it, unbind this style, its default
# bindings back, forget it. The description's first sentence: while any
# button of a controller is held, its name and this card light up, so two
# of one kind are told apart in the hand.
options-pad-bind = Bind
options-pad-clear = Clear
options-pad-defaults = Use defaults
options-pad-forget = Forget
options-pad-description = Press any button on a controller to see which one it is: its name lights up. Bind asks for each lane, then Start and Back; Clear unbinds this style; Use defaults puts the standard ones back; Forget drops everything saved for it.

# A controller's button, at the Advanced level alone: opens what the system
# says of it (its whole description, its numbers, its mapping).
options-pad-details = Details

## A controller's Details (Advanced alone; round PC): a dialog headed by
## the controller's name, a line each, about 70 letters.

# Variables:
#   $description (String) - the whole description the system gives ("Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)")
options-pad-details-description = The system calls it “{ $description }”.

# Its USB vendor and product numbers, in hexadecimal.
# Variables:
#   $vendor (String) - the vendor's number ("045E")
#   $product (String) - the product's number ("0B13")
options-pad-details-ids = Vendor { $vendor }, product { $product }.
options-pad-details-no-ids = No vendor or product numbers reported.

# Where the standard layout of its buttons comes from.
options-pad-details-mapping-browser = Standard layout, as the browser maps it.
options-pad-details-mapping-sdl = Standard layout, from SDL's controller mappings.
options-pad-details-mapping-driver = Standard layout, as its driver reports it.
options-pad-details-mapping-standard = Standard layout.
options-pad-details-mapping-none = No standard layout: its buttons, axes and hats are numbered as they come.

# How many buttons and axes the game reads of it.
# Variables:
#   $buttons (Number) - its buttons
#   $axes (Number) - its axes (sticks, triggers)
options-pad-details-controls = { $buttons ->
    [one] { $buttons } button
   *[other] { $buttons } buttons
} and { $axes ->
    [one] { $axes } axis
   *[other] { $axes } axes
} read.
options-pad-details-no-controls = How many buttons and axes it has is not reported.

# How the pictures of its buttons were chosen (Button hints' Auto).
# Variables:
#   $family (String) - the kind of controller ("Xbox", "PlayStation (DualSense)", or the word for generic)
options-pad-details-hints-ids = Button hints: { $family }, known by its vendor and product numbers.
# Variables:
#   $family (String) - the kind of controller, as above
options-pad-details-hints-name = Button hints: { $family }, known by its name.
# Variables:
#   $family (String) - the kind of controller, as above
options-pad-details-hints-unknown = Button hints: { $family }; the game does not know this model.

# Variables:
#   $count (Number) - how many identical controllers are connected now
options-pad-details-connected = { $count ->
    [0] Not connected now.
    [one] Connected now.
   *[other] { $count } of these connected now.
}

# The dialog's button copying its lines as text, and after it did.
options-pad-details-copy = Copy details
options-pad-details-copied = Copied

# Which controller's button pictures the hints show.
options-pad-style = Button hints

# The pictures of the controller detected.
options-pad-style-auto = Auto

# The same, with the kind detected.
# Variables:
#   $family (String) - the kind of controller ("Xbox", "PlayStation (DualSense)", or the word for generic)
options-pad-style-auto-detected = Auto ({ $family })

# A controller of no known brand.
options-pad-style-generic = Generic
options-pad-style-description = Changes artwork only. Unmapped controls retain numbered button/axis labels. Identical controller models share this preference.

# A lane's row of a controller: takes one more control for it.
options-pad-lane-add = Add button
options-pad-lane-clear = Clear
options-pad-lane-description = Add button takes the next button, stick or hat direction you press on this controller for this lane (Escape, its Back or holding a button a second cancels); a control plays one lane only. Clear empties the lane.
options-pad-lane-shared-description = What plays this lane; its bindings for the one-pad style change it.

# A controller's Start (starts a song, confirms in the menus).
options-pad-start = Start

# A controller's Back (leaves a song, goes back in the menus).
options-pad-back = Back
options-pad-start-back-description = Start and Back are shared by every style.

## Songs (desktop): the song folders the game reads in place.

options-folder-remove = Remove
options-folder-description = Songs read in place from this folder (StepMania's Songs folder, its folder, a pack, or a zip). Removing it only takes it off the list: no file is touched.

options-folders = Song folders
options-folders-add = Add…
options-folders-rescan = Read again
options-folders-description = Add a folder of songs (StepMania's, ITGmania's or OutFox's, a Songs folder, a pack) or a pack's zip; nothing is copied. Read again reads every folder whole.

# Beside Song folders, in a line of tags: the songs found.
# Variables:
#   $count (Number) - songs
options-folders-songs = { $count ->
    [one] { $count } song
   *[other] { $count } songs
}

# The same while the folders are still being read.
# Variables:
#   $count (Number) - songs so far
options-folders-songs-reading = { $count ->
    [one] { $count } song, reading…
   *[other] { $count } songs, reading…
}

# Variables:
#   $count (Number) - songs that could not be read
options-folders-failed = { $count } not read

# Variables:
#   $count (Number) - packs found again in a later folder (the earlier one is played)
options-folders-duplicates = { $count ->
    [one] { $count } pack also in an earlier folder
   *[other] { $count } packs also in an earlier folder
}

# Variables:
#   $count (Number) - folders listed that are not there
options-folders-missing = { $count ->
    [one] { $count } folder missing
   *[other] { $count } folders missing
}

## Sharing songs by link (hidden unless switched on).

options-share-token = Upload token
options-share-token-set = Set…
options-share-token-change = Change…
options-share-token-clear = Clear

# Beside Upload token: one is kept.
options-share-token-is-set = set

# Beside Upload token: none is kept.
options-share-token-not-set = not set
options-share-token-description = The token the uploads carry, as whoever runs the server gave it; kept with the settings, so it is only as private as they are on this device.

options-share-shares = Shares
options-share-list = List…

# Beside Shares: the list shows the player's shares, or everyone's for
# an admin.
options-share-shares-note = yours, or every one

# Beside Shares: a token must be set first.
options-share-shares-no-token = a token first
options-share-shares-description = The shares made with your token, with their size and time left, each to copy, open or delete; an admin's token lists everyone's.

# The server shares go to.
options-share-server = Server
options-share-server-description = Where shared songs are uploaded to and read from: the game's own server, unless another address was given to the game where it starts.
# The Server card's quiet word under its address: the game's own server,
# or one the player gave the game (an address set where it starts).
options-share-server-default = Default
options-share-server-custom = Custom

options-share-about = What a share is
options-share-about-note = a link to a copy
options-share-about-description = Share… in a song's or a pack's actions uploads a copy of its files; anyone with the link plays them from there until it expires. Share only what you may.

## Data: the play history and the resets.

options-history = Play history
options-history-export = Export
options-history-import = Import…
options-history-reset = Reset
options-history-importing = importing plays…
options-history-none = no plays kept yet
# The play history's rows while it is still being read at the app's
# start (desktop): nothing is offered until it is in.
options-history-reading = reading the play history…

# Variables:
#   $count (Number) - plays kept
options-history-plays = { $count ->
    [one] { $count } play kept
   *[other] { $count } plays kept
}

# Variables:
#   $platform (String) - web or desktop
options-history-description = { $platform ->
    [web] Every song played is kept (quits and autoplays too), with every press, so its score can be worked out again. Export downloads them as JSON lines; Import (or a drop here) adds a file's plays; Reset deletes them.
   *[desktop] Every song played is kept (quits and autoplays too), with every press, so its score can be worked out again. Export saves them as JSON lines to a file you choose; Import adds a file's plays; Reset deletes them.
}

options-reset-settings = Settings
options-reset-settings-button = Reset

# Variables:
#   $platform (String) - web or desktop
options-reset-settings-description = { $platform ->
    [web] Every setting back to its default; imported songs and per-song offsets are kept.
   *[desktop] Every setting back to its default; the song folders and per-song offsets are kept.
}

# The terms of use (its row's name is pages-terms): a button opening the
# game's site's terms page in the browser.
options-terms-button = Read

# Variables:
#   $platform (String) - web or desktop (desktop's says nothing of a browser or a site)
options-terms-description = { $platform ->
    [web] The rules for the online rooms, and for the songs uploaded to the server. Opens them on the game's site; they are also in the credits.
   *[desktop] The rules for the online rooms, and for the songs uploaded to the server. Opens them on the web; they are also in the credits.
}

# The privacy note (its row's name is pages-privacy): a button opening the
# game's site's privacy page in the browser.
options-privacy-button = Read

# Variables:
#   $platform (String) - web or desktop (desktop's says nothing of a browser or a site)
options-privacy-description = { $platform ->
    [web] What the game and its online server keep about you, and the usage totals the server counts. Opens the note on the game's site; it is also in the credits.
   *[desktop] What the game and its online server keep about you, and the usage totals the server counts. Opens the note on the web; it is also in the credits.
}

# Options → Data and privacy, under Privacy: a switch (Off, On; On by default). In an
# online room the game sends the server what kind of client it is and how
# its last connection to the room went, for the usage totals (the stats
# proposal's step 2); Off, it sends none of this.
options-usage-stats = Send usage statistics

# Variables:
#   $platform (String) - web or desktop (desktop's says nothing of a browser or a site)
options-usage-stats-description = { $platform ->
    [web] In an online room, the game tells my server what kind of device this is and how its last connection went, in fixed ranges, never your name. Off, it sends none of it.
   *[desktop] In an online room, the app tells my server what kind of computer this is and how its last connection went, in fixed ranges, never your name. Off, it sends none of it.
}

# Options → Data and privacy, under Send usage statistics, in the browser only: a
# switch (Off, On; On by default). When the game itself fails (a crash, a
# lost graphics device, a page that cannot start it), it sends our server a
# short report of the kind of error with a cleaned message (the stats
# proposal's step 4); Off, it sends none. The desktop app sends none and
# has no such row.
options-error-reports = Send error reports

# The row's description.
options-error-reports-description = When the game itself goes wrong (a crash, a lost graphics device, a page that cannot start it), it tells my server what kind of error it was, with its message cleaned of paths, addresses, names and ids. Off, it sends none.

# The row's description while the browser sends the Global Privacy Control
# signal (a browser setting, named as browsers name it): no error report is
# sent whatever the row says.
options-error-reports-signal = Your browser sends the Global Privacy Control signal, so the game sends no error reports, whatever this row says.

# Desktop: forgets every song folder.
options-reset-folders = Song folders
options-reset-folders-button = Forget

# Beside Song folders: none is read.
options-reset-folders-none = none

# Variables:
#   $count (Number) - song folders
options-reset-folders-count = { $count ->
    [one] { $count } folder
   *[other] { $count } folders
}
options-reset-folders-description = Stops reading every song folder and forgets the songs taken off the list and their offsets; nothing in the folders is deleted, settings are kept.

# The web: removes every imported song.
options-reset-songs = Imported songs
options-reset-songs-button = Remove

# Beside Imported songs: none.
options-reset-songs-none = none

# Beside Imported songs, or Everything: nothing can be removed meanwhile.
options-reset-importing = an import is running

# Beside Imported songs: the songs (none, while imported noteskins or
# images are there to remove).
# Variables:
#   $count (Number) - imported songs
options-reset-songs-count = { $count ->
    [0] no songs
    [one] { $count } song
   *[other] { $count } songs
}
options-reset-songs-description = Deletes the imported songs, their offsets, the imported noteskins and announcers and the shared background images; settings are kept.

options-reset-everything = Everything
options-reset-everything-button = Reset

# Variables:
#   $platform (String) - web or desktop
options-reset-everything-description = { $platform ->
    [web] The settings, the songs and the play history above, and the offsets of the bundled songs: like a first visit.
   *[desktop] The settings, the song folders and the play history above, and the offsets of the bundled songs: like a first start (nothing in the folders is deleted).
}

## The confirmations: a title (a question), the consequence, and the
## button that does it (about 18 letters); Cancel beside it.

options-confirm-settings = Reset settings?
options-confirm-settings-body = Speed, scroll and note settings, rules, volume, keys, controller bindings, display settings and device calibrations go back to their defaults. Imported songs and per-song offsets are kept.
options-confirm-settings-button = Reset

# Desktop.
options-confirm-folders = Forget the song folders?

# Variables:
#   $count (Number) - song folders read now
options-confirm-folders-body = { $count ->
    [one] The game stops reading { $count } song folder and forgets the songs and packs taken off the list and the offsets of the folders' songs. Nothing in the folders is deleted; settings are kept.
   *[other] The game stops reading { $count } song folders and forgets the songs and packs taken off the list and the offsets of the folders' songs. Nothing in the folders is deleted; settings are kept.
}
options-confirm-folders-button = Forget

# The web.
options-confirm-songs = Remove imported songs?

# Variables:
#   $songs (Number) - songs imported into this browser
#   $images (Number) - background images shared between songs
options-confirm-songs-body = Deletes the songs imported into this browser ({ $songs ->
        [0] no imported songs
        [one] { $songs } imported song
       *[other] { $songs } imported songs
    }) and their offsets, the imported noteskins and announcers and the shared background images ({ $images ->
        [0] no images
        [one] { $images } image
       *[other] { $images } images
    }). Settings are kept.
options-confirm-songs-button = Remove

options-confirm-everything = Reset everything?

# Variables:
#   $platform (String) - web or desktop
#   $plays (Number) - plays kept in the history
options-confirm-everything-body = { $platform ->
    [web] Settings back to their defaults, imported songs, noteskins and announcers removed, { $plays ->
            [0] the play history (empty) cleared
            [one] the { $plays } play kept deleted
           *[other] the { $plays } plays kept deleted
        }, and the offsets of the bundled songs too: like a first visit.
   *[desktop] Settings back to their defaults, the song folders forgotten (nothing in them is deleted), This computer and every plugin switched off, { $plays ->
            [0] the play history (empty) cleared
            [one] the { $plays } play kept deleted
           *[other] the { $plays } plays kept deleted
        }, and the offsets of the bundled songs too: like a first start.
}
options-confirm-everything-button = Reset everything

options-confirm-history = Reset the play history?

# Variables:
#   $plays (Number) - plays kept
options-confirm-history-body = { $plays ->
    [one] Deletes the { $plays } play kept here, and the bests and lamps it gives; songs and settings are kept. Export it first to keep a copy.
   *[other] Deletes the { $plays } plays kept here, and the bests and lamps they give; songs and settings are kept. Export them first to keep a copy.
}
options-confirm-history-button = Delete

# Between Cancel and Delete: saves the history first, the question stays.
options-confirm-history-export = Export first

options-confirm-noteskin = Remove this noteskin?

# Variables:
#   $skin (String) - the noteskin's name
options-confirm-noteskin-body = { $skin } is removed from this browser; songs play with Infinito again.

# The same for a pump noteskin.
# Variables:
#   $skin (String) - the noteskin's name
options-confirm-pump-noteskin-body = { $skin } is removed from this browser; the pump styles are drawn with the arrows above again.
options-confirm-noteskin-button = Remove

# Asked before a section's "Reset them" (its advanced options changed).
options-confirm-advanced = Reset these settings?

# Variables:
#   $count (Number) - how many settings go back to their defaults
#   $section (String) - the section's name as its tab shows it ("Notes")
options-confirm-advanced-body = { $count ->
    [one] The changed advanced setting of { $section } goes back to its default.
   *[other] The { $count } changed advanced settings of { $section } go back to their defaults.
}
options-confirm-advanced-button = Reset

options-confirm-announcer = Remove this announcer?

# Variables:
#   $announcer (String) - the announcer's name
#   $platform (String) - web or desktop
options-confirm-announcer-body = { $platform ->
    [web] { $announcer } is removed from this browser; the announcer that comes with the game speaks instead.
   *[desktop] { $announcer } is deleted; the announcer that comes with the game speaks instead.
}
options-confirm-announcer-button = Remove

## Notices: what the last action did, beside the header (one line,
## about 60 letters).

# Variables:
#   $style (String) - the style ("Single")
options-notice-keys-default = The keyboard's { $style } keys are the defaults again.

# Variables:
#   $style (String) - the style ("Single")
options-notice-keyboard-bound = The keyboard is bound for { $style }.

# Variables:
#   $device (String) - the controller's short name ("Xbox Wireless Controller", "Xbox Wireless Controller 2")
#   $style (String) - the style ("Single")
options-notice-pad-bound = { $device } is bound for { $style }.

# Variables:
#   $device (String) - the controller's short name ("Xbox Wireless Controller", "Xbox Wireless Controller 2")
options-notice-pad-forgotten = { $device } forgotten.

# A key or a control moved to another lane.
# Variables:
#   $control (String) - the key or control, as named ("KeyF", "button 3")
#   $from (String) - the lane it played ("Down")
#   $to (String) - the lane it plays now ("Left")
options-notice-moved = { $control } moved from { $from } to { $to }.

# Variables:
#   $control (String) - the key or control, as named ("KeyF", "button 3")
#   $lane (String) - the lane ("Left")
options-notice-added = { $control } added to { $lane }.

options-notice-token-set = The upload token is set.
options-notice-token-cleared = The upload token is cleared.
options-notice-settings-reset = Settings reset.

# Variables:
#   $count (Number) - how many settings went back to their defaults
options-notice-advanced-reset = { $count ->
    [one] One setting back to its default.
   *[other] { $count } settings back to their defaults.
}
options-notice-announcer-removed = Announcer removed.

# Variables:
#   $error (String) - what went wrong
options-notice-announcer-not-removed = Could not remove the announcer: { $error }

# Web: the announcers to choose from could not be listed (ours not
# fetched, or the browser's storage not read); the announcer chosen is
# kept as it is.
# Variables:
#   $error (String) - what went wrong
options-notice-announcers-not-listed = Could not load the announcers: { $error }
options-notice-noteskin-removed = Noteskin removed.

# Variables:
#   $error (String) - what went wrong
options-notice-noteskin-not-removed = Could not remove the noteskin: { $error }
options-notice-songs-removed = Imported songs removed.
options-notice-everything-removed = Settings reset and imported songs removed.

# Variables:
#   $error (String) - what went wrong
options-notice-songs-not-removed = Could not remove the imported songs: { $error }

# Desktop: everything was reset.
options-notice-everything-reset = Everything reset.
options-notice-history-deleted = Play history deleted.

# Variables:
#   $error (String) - what went wrong
options-notice-history-not-deleted = Could not delete the play history: { $error }

# After the Judge again button: the plays are judged in the background.
# Variables:
#   $count (Number) - plays kept
options-notice-rejudge = { $count ->
    [one] { $count } kept play is being judged again.
   *[other] { $count } kept plays are being judged again.
}

# Variables:
#   $count (Number) - plays exported
options-notice-exported = { $count ->
    [one] { $count } play exported.
   *[other] { $count } plays exported.
}

# Desktop: the export written to a file.
# Variables:
#   $count (Number) - plays exported
#   $path (String) - the file
options-notice-exported-to = { $count ->
    [one] { $count } play exported to { $path }.
   *[other] { $count } plays exported to { $path }.
}

# Variables:
#   $error (String) - what went wrong
options-notice-export-failed = Could not export the plays: { $error }
options-notice-importing = Importing plays…

# Variables:
#   $count (Number) - plays kept so far
options-notice-importing-kept = Importing plays… { $count } kept so far.

# The web: a controller's press cannot open the browser's file picker.
options-notice-import-gesture = Choose Import with a key, a click or a tap (the browser opens its file picker only then), or drop the file on this page.

# Desktop.
options-notice-import-busy = The plays cannot be imported now (an import runs, or the history is not read).

# Desktop: the file picker's filter for play history files.
options-history-file-kind = Play history

## A play history import's report, as a line of tags joined by " · "
## (each a short phrase, no full stop).

# Variables:
#   $count (Number) - plays imported
options-import-imported = { $count ->
    [one] { $count } play imported
   *[other] { $count } plays imported
}

# Variables:
#   $count (Number) - plays that were kept already
options-import-duplicates = { $count ->
    [one] { $count } play already kept
   *[other] { $count } plays already kept
}

# Variables:
#   $count (Number) - plays kept by a newer version of the game
options-import-newer = { $count ->
    [one] { $count } play from a newer version of the game left out
   *[other] { $count } plays from a newer version of the game left out
}

# Variables:
#   $count (Number) - lines of the file that are not plays
options-import-invalid = { $count ->
    [one] { $count } line that is not a play left out
   *[other] { $count } lines that are not plays left out
}

# Variables:
#   $max (Number) - the most plays read from one file
options-import-cut = only the first { $max } plays read: import the rest from another file

# The first problem found, with its line in the file.
# Variables:
#   $line (Number) - the line
#   $problem (String) - what was wrong with it
options-import-problem = line { $line }: { $problem }

# Variables:
#   $error (String) - what went wrong
options-import-not-kept = the plays could not be kept: { $error }

## Dialogs: the upload token, the shares, binding, a key for a lane.

options-token-title = Upload token
options-token-body = The token whoever runs the sharing server gave you. Uploads carry it; the game never shows it again.

# The empty field's hint.
options-token-placeholder = paste the token

# The shares dialog's title, in small capitals: the player's own shares.
options-shares-title-mine = SHARES · YOURS

# The same for an admin: everyone's.
options-shares-title-all = SHARES · ALL
options-shares-loading = Reading the shares…

# Variables:
#   $error (String) - what went wrong
options-shares-failed = The shares could not be read: { $error }
options-shares-none = No share yet.

# Copies the chosen share's link.
options-shares-copy = Copy link
options-shares-delete = Delete

# Delete pressed once: pressed again, it deletes.
options-shares-delete-sure = Sure? Delete

# A share's line of tags ("3 songs · 12 MB · expires in 2 days"): its
# songs.
# Variables:
#   $count (Number) - songs
options-shares-songs = { $count ->
    [one] { $count } song
   *[other] { $count } songs
}

# A share whose upload never ended.
options-shares-unfinished = never finished
options-shares-never-expires = never expires
options-shares-expired = expired

# Variables:
#   $minutes (Number) - minutes left
options-shares-expires-minutes = expires in { $minutes } min

# Variables:
#   $hours (Number) - hours left
options-shares-expires-hours = expires in { $hours } h

# Variables:
#   $days (Number) - days left
options-shares-expires-days = { $days ->
    [one] expires in { $days } day
   *[other] expires in { $days } days
}

# An admin's list: a share someone else made.
options-shares-others = another's

# Variables:
#   $style (String) - the style ("Single")
options-bind-title-keyboard = Bind the keyboard for { $style }

# Variables:
#   $device (String) - the controller's short name ("Xbox Wireless Controller", "Xbox Wireless Controller 2")
#   $style (String) - the style ("Single")
options-bind-title-pad = Bind “{ $device }” for { $style }
options-bind-title = Bind a device

# Records the next control pressed (a controller's button may otherwise
# move between the dialog's buttons).
options-bind-capture = Capture

# Starts the binding again from the first lane.
options-bind-redo = Redo

# Keeps Start's or Back's control as it is.
options-bind-skip = Skip
options-bind-review-pad = Bindings ready. Choose Save, Redo or Cancel.
options-bind-capturing = Recording a control; any button may be bound. Hold to cancel.
options-bind-choose-capture = Choose Capture to record this step. Directions navigate actions.
options-bind-pads-appear = Controllers appear once one of their buttons is pressed.
options-bind-skip-help = Skip keeps the current one; Start and Back are shared by every style.

# Variables:
#   $control (String) - the key or control held
options-bind-waiting = Waiting for { $control } to be released.
options-bind-help-review-pad = Directions choose an action; confirm activates it. Hold a button to cancel.
options-bind-help-review-keys = Enter (or Space) saves; Escape cancels.
options-bind-help-capturing = Escape or holding a controller button cancels.
options-bind-help = Escape, a controller's Back or holding its button cancels.

# A step that may be skipped (Start, Back), in the list of steps.
# Variables:
#   $step (String) - the step ("Start")
options-bind-step-optional = { $step } (optional)

# The steps' names after the lanes: a controller's Start and Back.
options-bind-step-start = Start
options-bind-step-back = Back

# What to press now.
options-bind-press-any = Press any key or controller button on the device you want to bind
options-bind-press-start = Press the button for Start (starts a song)
options-bind-press-back = Press the button for Back (leaves a song)

# Variables:
#   $lane (String) - the lane ("Left")
options-bind-press-lane = Press { $lane }
options-bind-press-review = Press each one to test it: it lights while held.

# A step recorded with nothing.
options-bind-skipped = skipped

# Variables:
#   $control (String) - the key or control still held
options-bind-release-first = Release { $control } first.

# Backspace leaves a song in play, so it cannot play a lane.
options-bind-backspace = Backspace leaves a song; press a different key.

# Variables:
#   $control (String) - the key or control pressed
#   $step (String) - what it is bound to already ("Left", "Start")
options-bind-already = { $control } is already { $step }. Press a different one.

# Variables:
#   $control (String) - the control pressed
options-bind-lane-elsewhere = { $control } plays a lane in another style's bindings. Press a different one.

# Two lanes bound to the two ends of one stick or hat.
# Variables:
#   $first (String) - a lane ("Left")
#   $second (String) - another lane ("Right")
options-bind-opposite = { $first } and { $second } are opposite ends of one axis: they cannot be pressed together.

# The dialog taking one more control for a lane of a controller.
# Variables:
#   $lane (String) - the lane ("Left")
options-key-title-pad = A button for { $lane }

# The dialog taking one more key for a lane.
# Variables:
#   $lane (String) - the lane ("Left")
options-key-title = A key for { $lane }
options-key-prompt-pad = Press a button, a stick or a hat direction on the controller (Escape, its Back or holding a button cancels).
options-key-prompt = Press a key (Escape, a controller's Back or holding its button cancels).

# A key pressed while a controller's control is awaited.
options-key-on-pad = Press it on the controller.

# Variables:
#   $control (String) - the control pressed
options-key-is-start = { $control } is this controller's Start. Press a different one.


## Controls: touch screens (plan `touch-controls`).

# How a touch screen plays: buttons at the bottom left and right under
# the thumbs, a 3×3 pad like the dance mat, or the old full-height
# columns over the field.
options-touch-controls = Touch controls
options-touch-controls-buttons = Buttons
options-touch-controls-pad = Pad
options-touch-controls-columns = Columns (old)
options-touch-controls-description = How you play on a touch screen. Buttons sit under your thumbs at the bottom corners; eight lanes and more play the pad. Pad is a 3×3 pad like the dance mat. Columns is the old way, going away.
# Where a layout with an odd number of lanes (pump's five, the 5-key and
# 7-key modes) puts its extra button, and where a pad goes beside the
# field on a wide screen.
options-touch-hand = Extra button
options-touch-hand-right = Right side
options-touch-hand-left = Left side
options-touch-hand-description = Which side gets the extra button when a layout has an odd number of lanes, and where a single pad sits on a wide screen.
# How large the touch buttons or the pad's tiles are drawn (round DE):
# each group grows or shrinks from its corner at the screen's bottom.
# Shown in Options → Controls under "Touch screens" and in the start
# prompt's play options on a touch screen.
options-touch-size = Touch controls size
options-touch-size-smaller = Smaller
options-touch-size-standard = Standard
options-touch-size-larger = Larger
options-touch-size-description = How large the buttons or the pad are drawn, from their corners at the bottom of the screen. Larger grows them only where the screen has room. Saved on this device.

## Choosers (plan `ui-levels`, stage 5): a row's choices shown
## side by side over Options, each drawn as it looks in the game.

# A chooser's tile whose picture is still being drawn, in its place
# (about 16 characters).
options-chooser-drawing = Drawing…
# Under an Arrows chooser's tile: a noteskin the player brought in
# rather than one that comes with the game (about 20 characters).
# Variables:
#   $platform (String) - web or desktop
options-chooser-imported = { $platform ->
    [web] Imported
   *[desktop] In your song folders
}
# A line over the tiles of Limit jumps, Fewer notes and No long notes,
# whose pictures show the same notes under each choice: the notes the
# choice leaves out are drawn faintly.
options-chooser-left-out = Faint notes are the ones left out.
# The title of the chooser for Background brightness and Darken behind
# the arrows together, opened from either row.
options-chooser-behind = Behind the arrows
# Under that title: what its two strips of tiles choose.
options-chooser-behind-lead = How bright the song's background is, and how much it is darkened behind the arrows.
# In the Cursor chooser's tile for the system's own pointer, which the
# game cannot draw: a plain outline with these words in it (about 24
# characters, on two lines at most).
options-chooser-system-pointer = Your system's pointer

## Round ST3: This room (the first section while the player is in a room)
## and Battle → When you host (what a new room of theirs starts with).
## The rows reuse the room's own words (room.ftl, room-rules-* and
## room-host-*); these are the words they had none for.

# This room, a card: whether the player plays the room's stages or only
# watches them (its values are room-intent-play and room-intent-watch).
options-room-intent = Play or watch
# This room, a card: copies the room's rules and settings to the player's
# defaults (Settings → Battle → When you host). About 24 letters.
options-room-keep = Keep as my defaults
# Its button (about 10 letters).
options-room-keep-button = Keep
# What the card does, in a sentence under the cards.
options-room-keep-description = Copies this room's match rules and room settings to Settings → Battle → When you host, which the next room you make starts with. A rule changed here never becomes your default by itself.
# The header's line once pressed.
options-room-kept = Kept as your defaults for the rooms you host.
# The bar under the room's match rules while changes wait to be applied:
# how many, and from where they apply.
# Variables:
#   $count (Number) - how many rules were changed and not applied yet
#   $number (Number) - the stage they apply from
options-room-pending-from = { $count ->
    [one] 1 change waits · applies from stage { $number }
   *[other] { $count } changes wait · apply from stage { $number }
}
# The same, where they apply to the next match (between matches: the
# match the next song starts).
# Variables:
#   $count (Number) - how many rules were changed and not applied yet
options-room-pending-next = { $count ->
    [one] 1 change waits · applies to the next match
   *[other] { $count } changes wait · apply to the next match
}
# A quiet line under the Apply bar's count (This room in Settings): the
# changes waiting were made for the next match, and a match started
# before they were applied (someone picked its first song); they now
# apply to that match, from its first stage that has not started yet.
# Variables:
#   $count (Number) - how many changes wait (the bar's count)
#   $number (Number) - the stage they apply from now
options-room-moved-started-stage = { $count ->
    [one] The match started before you applied this change. It now applies from stage { $number }.
   *[other] The match started before you applied these changes. They now apply from stage { $number }.
}
# The same, where some of the changes only a new match can take (the
# number of stages, for example): they now apply to the match after this
# one.
# Variables:
#   $count (Number) - how many changes wait (the bar's count)
options-room-moved-started-next = { $count ->
    [one] The match started before you applied this change. It now applies to the next match.
   *[other] The match started before you applied these changes. They now apply to the next match.
}
# The same, for a player who may also restart the match under the
# changes (the bar's "Apply and restart" button, room-rules-apply-restart).
# Variables:
#   $count (Number) - how many changes wait (the bar's count)
options-room-moved-started-restart = { $count ->
    [one] The match started before you applied this change. It now applies to the next match, or to this one with Apply and restart.
   *[other] The match started before you applied these changes. They now apply to the next match, or to this one with Apply and restart.
}
# A quiet line under the Apply bar's count: the changes waiting were to
# apply from a stage of the running match, and that stage started before
# they were applied (its song was picked); they now apply from a later
# stage.
# Variables:
#   $count (Number) - how many changes wait (the bar's count)
#   $was (Number) - the stage they were to apply from
#   $number (Number) - the stage they apply from now
options-room-moved-later = { $count ->
    [one] Stage { $was } started before you applied this change. It now applies from stage { $number }.
   *[other] Stage { $was } started before you applied these changes. They now apply from stage { $number }.
}
# A quiet line under the Apply bar's count: the changes waiting were for
# a later stage of the running match, and no stage of it is left; they
# now apply to the next match.
# Variables:
#   $count (Number) - how many changes wait (the bar's count)
options-room-moved-no-stage = { $count ->
    [one] No stage of this match is left for this change. It now applies to the next match.
   *[other] No stage of this match is left for these changes. They now apply to the next match.
}
# A quiet line under the Apply bar's count while the players' draw of a
# stage's song counts down (Song choice: Group) and the changes waiting
# would apply to that stage: applied before the draw ends, they apply
# from that stage on.
# Variables:
#   $count (Number) - how many changes wait (the bar's count)
#   $number (Number) - the stage whose song is being drawn
options-room-draw-on = { $count ->
    [one] Stage { $number }'s song is being drawn. This change, applied now, applies from that stage.
   *[other] Stage { $number }'s song is being drawn. Changes applied now apply from that stage.
}
# The bar's button that throws the changes away, the room's rules shown
# as they are again (about 10 letters).
options-room-discard = Discard
# A rule card the player may not change (only the room's host and
# co-hosts may): under its value.
options-room-hosts-only = The room's hosts change this.
# A room setting only the room's owner may change: under its value.
options-room-owner-only = The room's host changes this.
# The CPU opponents card's button: opens the list of CPU players, where
# they are added and removed (about 10 letters).
options-room-cpus-change = Change…
# The CPU opponents card's value.
# Variables:
#   $count (Number) - how many CPU players
options-room-cpus-count = { $count ->
    [0] None
    [one] 1 CPU
   *[other] { $count } CPUs
}
# Battle → When you host, the CPU opponents card's sentence: CPU practice
# keeps its own CPU players.
options-host-cpus-about = CPU practice starts with these CPU opponents: the ones its last room was left with.
# The question when Settings is left with changes to the room's rules
# not applied.
options-room-leave-title = Leave without applying?
# Variables:
#   $count (Number) - how many rules were changed and not applied
options-room-leave-body = { $count ->
    [one] The rule you changed is not applied yet. Leaving throws the change away.
   *[other] The { $count } rules you changed are not applied yet. Leaving throws the changes away.
}
# Its button that leaves and throws the changes away.
options-room-leave-confirm = Discard and leave
# Under the cards, what each of these does where the room's own words say
# nothing (This room's and When you host's cards).
options-room-stages-description = How many songs a match has: each song is a stage.
options-room-boos-description = On: a press where there is no note counts against the player who made it, for everyone alike.
options-room-list-size-description = How many songs the room's list holds.
options-room-when-full-description = What adding a song to a full list does: the oldest song not in use goes to make room, or new songs are refused.
options-room-twitch-bans-description = Keeps out of the room the people banned on your Twitch channel (and, with Bans and blocks, those you blocked). It asks Twitch for your permission first.
options-room-intent-description = Play: you play the room's stages. Watch only: you watch them and take no player's place.
options-room-cpus-description = The CPU players who join the room's matches.

options-room-audience-description = The people who watch the room's stages by its audience link. Closing the audience sends everyone watching away and lets nobody in.
# The Apply bar's sentence under the cards (This room): what its buttons
# do.
options-room-apply-description = Apply makes these changes the room's rules for everyone. Discard puts back the rules the room has now.

## Round ST4: a number's chooser (a dial: a large picture, the number,
## a track) and an On/Off row's chooser (two tiles, one a side).

# Under Speed's number in its dial: how long an arrow is on screen at the
# speed shown, with the player's other settings, in a song of 150 beats a
# minute (the field's demo tempo; the plain wording says "average").
# Variables:
#   $seconds (Number) - seconds, one decimal
options-dial-speed = In a song of average tempo, an arrow is on screen for about { $seconds } seconds before you hit it.
    .advanced = At 150 BPM, a note is in view for about { $seconds } s before its beat.
# Under Volume's number in its dial: music with the announcer speaking
# over it plays while it is open (where none can play here, no line: the
# description says what the volume is), and at 0.
options-dial-volume-heard = Music plays at this volume while this is open, the announcer speaking over it.
options-dial-volume-silent = No sound at all.
# Under the announcer's volume in its dial: while it is open, music plays
# and the announcer speaks over it at the share shown.
options-dial-announcer = While this is open, the announcer speaks over the music at this volume.
# Under the announcer's volume in its dial at 0: the voice is silent, the
# music goes on playing.
options-dial-announcer-silent = The announcer says nothing; the music plays on.
# Under an audio offset's number in its dial (Advanced).
# Variables:
#   $ms (Number) - milliseconds, without a sign
options-dial-audio-later = You hear the music { $ms } ms later than the game's clock says.
# Variables:
#   $ms (Number) - milliseconds, without a sign
options-dial-audio-earlier = You hear the music { $ms } ms earlier than the game's clock says.
options-dial-audio-none = You hear the music right on the game's clock.
# Under a visual offset's number in its dial (Advanced).
# Variables:
#   $ms (Number) - milliseconds, without a sign
options-dial-visual-ahead = Arrows are drawn as if the song were { $ms } ms ahead.
# Variables:
#   $ms (Number) - milliseconds, without a sign
options-dial-visual-behind = Arrows are drawn as if the song were { $ms } ms behind.
options-dial-visual-none = Arrows are drawn where the song is.
# Under Start countdown's number in its dial.
options-dial-countdown-off = You start each song yourself.
# Variables:
#   $seconds (Number) - the countdown's seconds
options-dial-countdown = A song you choose starts by itself after { $seconds } seconds.
# Under Fade out's number in its dial (Song ending's fade).
options-dial-song-end-fade-off = The play ends right after the last note.
# Variables:
#   $seconds (Number) - the fade's seconds (1, 2, 3, 5 or 10)
options-dial-song-end-fade = { $seconds ->
    [one] The music fades out over { $seconds } second after the last note.
   *[other] The music fades out over { $seconds } seconds after the last note.
}
# Under a room's Stages in its dial.
options-dial-stages-open = The match goes on until the host ends it.
# Variables:
#   $stages (Number) - stages in a match
options-dial-stages = { $stages ->
    [one] A match of one stage.
   *[other] A match of { $stages } stages.
}
# Under a room's song list's size in its dial.
# Variables:
#   $songs (Number) - songs the list holds at most
options-dial-list-size = The room's list holds at most { $songs } songs.
# Under Shocks per attack in its dial.
# Variables:
#   $shocks (Number) - shocks an attack puts in
options-dial-shocks = Each attack puts { $shocks } shocks into its target's lanes.
# Under Attacks at once in its dial.
# Variables:
#   $attacks (Number) - attacks waiting at most
options-dial-at-once = { $attacks ->
    [one] One attack at a time waits against a player.
   *[other] At most { $attacks } attacks wait against a player at once.
}
options-dial-at-once-any = Any number of attacks may wait against a player.

# Under each tile of an On/Off row's chooser: what that side means (a
# short line, about 50 letters; the tile above it draws it). "-off" is
# the row's first value (Off; Play for Play or watch), "-on" its second.
options-side-dancing-hand-off = No hand beside the field.
options-side-dancing-hand-on = A hand dances the chart beside the field.
options-side-lyrics-off = No lyrics over the play.
options-side-lyrics-on = The song's words show as it plays.
options-side-ghost-off = Your score alone.
options-side-ghost-on = How far ahead of your best you are, or behind.
options-side-reverse-off = Arrows rise to the top.
options-side-reverse-on = Arrows fall to the bottom.
options-side-practice-off = An empty life ends the play.
options-side-practice-on = An empty life does not end the play.
options-side-clap-off = Only the music.
options-side-clap-on = A clap right on time with every note.
options-side-usage-stats-off = Nothing about your device is sent.
options-side-usage-stats-on = In an online room, what kind of device this is is sent.
options-side-error-reports-off = Nothing is sent when something goes wrong.
options-side-error-reports-on = What went wrong is sent, cleaned of names.
options-side-show-advanced-off = Only the settings most players need.
options-side-show-advanced-on = Every setting shows.
options-side-boos-off = A press where there is no note costs nothing.
options-side-boos-on = A press where there is no note costs life and points.
options-side-attacks-off = Nobody sends attacks.
options-side-attacks-on = A full power bar sends shocks into another player's lanes.
options-side-mid-match-off = Newcomers wait for the next match.
options-side-mid-match-on = Newcomers join from the next stage.
options-side-intent-off = You play the room's stages.
options-side-intent-on = You watch the others play.
options-side-deltas-off = No numbers under the hits.
options-side-deltas-on = How early or late each hit was.
options-side-snap-off = Notes drawn where each frame finds them.
options-side-snap-on = A note drawn exactly on its receptor in its closest frame.
options-side-movies-off = Songs keep their own background.
options-side-movies-on = Videos play behind songs without background changes.
options-side-over-pictures-off = A song's own picture shows as it is.
options-side-over-pictures-on = The generated background is drawn over the song's picture.
options-side-mine-sound-off = Mines are silent.
options-side-mine-sound-on = A sound when you step on a mine or a shock.
options-side-fast-poll-off = Controllers read as usual.
options-side-fast-poll-on = Controllers read every millisecond during play.
options-side-pump-on-five-off = Pump single charts stay in Pump.
options-side-pump-on-five-on = Pump single charts also play on 5 keys.
options-side-five-on-pump-off = 5-key charts stay in 5 keys.
options-side-five-on-pump-on = 5-key charts also play on Pump single.
options-side-without-onigiri-off = Charts keep their onigiri notes.
options-side-without-onigiri-on = Extra versions of them without the onigiri notes.
options-side-no-stretch-off = Every combination stays.
options-side-no-stretch-on = Wide combinations are left out.
options-side-hand-in-battle-off = No hand in a Battle stage.
options-side-hand-in-battle-on = The hand also dances in a Battle stage.
options-side-chat-names-off = Messages alone.
options-side-chat-names-on = Each message starts with its writer's name.
options-side-debug-off = Nothing over the play.
options-side-debug-on = Frames a second and timing numbers over the play.
options-side-profanity-off = No coarse words.
options-side-profanity-on = The announcer may use coarse words.
options-side-charge-off = Notes charge on the beat together.
options-side-charge-on = Each note charges up to its own hit.
options-side-onigiri-off = A square on the onigiri lane.
options-side-onigiri-on = A rice ball on the onigiri lane.
options-side-shock-arrows-off = Shocks drawn as spiked mines.
options-side-shock-arrows-on = Shocks drawn as arrows of their lane.
options-side-explosions-off = No flashes for hits.
options-side-explosions-on = A flash on each hit, hold and mine.
options-side-receptor-fill-off = Hollow receptors.
options-side-receptor-fill-on = Receptors faintly filled.
options-side-hit-variation-off = Every burst turned the same.
options-side-hit-variation-on = Each hit's burst turned its own way.

# The footer's keys while a dial is up (round ST4): minus and plus (and a
# pad's triggers) step it by one, finer than Left and Right.
options-hint-finer = Finer
# The footer's keys while a chooser is up: the arrows move between its
# choices, Enter picks one.
options-hint-choice = Choice
options-hint-choose = Choose

## Round ST5: the Explained choosers (`ddi_ui::screens::options_explained`).
## A chooser of tiles, one a choice: its name, a small diagram where it has
## one, and under the name one of these sentences, saying what that choice
## means. Each about 60 letters (up to about 120 where it says two
## things), plain, a whole sentence ending in a full stop. No term of the
## genre's community at the Basic level; the rows they serve are named in
## each group's comment.

# Timing difficulty (yours, a room's match rule, When you host's): Easy,
# Normal, Hard. The diagram draws how wide the windows around the beat are
# and what a miss takes of the life.
options-explain-difficulty-easy = More time around each beat counts as a hit, and a mistake costs a fifth of the life.
options-explain-difficulty-normal = The game's own balance.
options-explain-difficulty-hard = You must be closer to the beat, and a mistake costs twice the life.
# Turn (Advanced): Off, Mirror, Left, Right, Shuffle.
options-explain-turn-off = Every arrow stays in its own lane.
options-explain-turn-mirror = Left and right trade places, and so do down and up.
options-explain-turn-left = The chart turned a quarter to the left: up arrows come on the left.
options-explain-turn-right = The chart turned a quarter to the right: up arrows come on the right.
options-explain-turn-shuffle = The lanes in a new order each play.
# Scroll action (Advanced): Normal, Boost, Brake, Wave.
options-explain-scroll-normal = Arrows move at one steady speed.
options-explain-scroll-boost = Arrows speed up as they near the targets.
options-explain-scroll-brake = Arrows slow down as they near the targets.
options-explain-scroll-wave = Arrows speed up and slow down by turns.
# Charts with their own speed (Advanced): the player's speed, or the
# chart's own.
options-explain-speed-source-mine = Every chart scrolls at your speed.
options-explain-speed-source-chart = A chart that sets its own speed scrolls at it.
# Rules for each chart (Advanced): the ruleset below for every chart, the
# rules of each chart's own game, or Dancing☆Onigiri's for every chart
# (the game's name as written, not translated).
options-explain-ruleset-mode-preset = Every chart by the ruleset below.
options-explain-ruleset-mode-game = Each chart by the rules of the game it was made for; the rest by the ruleset below.
options-explain-ruleset-mode-danoni = Every chart by Dancing☆Onigiri's rules.
# Ruleset (Advanced): one a ruleset. The games' names as written, not
# translated (In The Groove, Simply Love, StepMania, DDR,
# FlashFlashRevolution).
options-explain-ruleset-ddi = This game's own timing, life and score.
options-explain-ruleset-itg = In The Groove's rules, as StepMania's Simply Love theme has them.
options-explain-ruleset-itg-fa = The same, with a narrower best window inside the best judgment.
options-explain-ruleset-sm5 = StepMania 5's own rules.
options-explain-ruleset-ddr = Close to that DDR's rules: its exact numbers are not public.
options-explain-ruleset-ffr = FlashFlashRevolution's rules (R^3).
# Holds (Advanced): By game, Dance, Ticked.
options-explain-holds-game = Ticked on Pump charts, judged at their end elsewhere.
options-explain-holds-dance = One judgment at a hold's end.
options-explain-holds-ticked = Steady ticks while held, each counting toward the combo and the score.
# Fail (Advanced): Immediate, Delayed, Fail at end, Off.
options-explain-fail-immediate = An empty life bar ends the song at once.
options-explain-fail-delayed = An empty life bar fails the play, which goes on to the song's end.
options-explain-fail-end = Failed only if the life bar is still empty at the end.
options-explain-fail-off = Never failed.
# Song ending: After the last note, When the music ends.
options-explain-song-ending-after = The results open right after the last note.
options-explain-song-ending-music = The play stays on screen until the music ends. You can skip to the results after the last note.
# Fail's tiles (Advanced): the names under a tile's two pictures of one
# play, the first a while after the life ran out, the second just after
# the song's end. Short: each sits under a half of a small picture.
options-explain-fail-part-after = After the life runs out
options-explain-fail-part-end = At the song's end
# Judge difficulty and Life difficulty (Advanced): under level 4, the
# ruleset's own; under Justice (Judge difficulty's last), the narrowest.
options-explain-level-own = The ruleset's own.
options-explain-judge-justice = The narrowest windows of all.
# Life (Advanced): Bar, Battery. "Great" is the judgment's name in those
# rules, as written.
options-explain-life-bar = A bar that drains with mistakes and fills with hits.
options-explain-life-battery = A few lives: one goes for each step worse than a Great, each mine and each hold let go.
# DDR gauge (Advanced): Normal; LIFE4; RISKY; each FLARE level (one
# sentence for all of them); FLOATING FLARE.
options-explain-ddr-normal = The usual gauge.
options-explain-ddr-life4 = Four lives.
options-explain-ddr-risky = One life.
options-explain-ddr-flare = Never refills; it keeps its level as a rank.
options-explain-ddr-floating = Drops a level each time one empties.
# Dancing☆Onigiri's Gauge (Advanced): the chart's first, then danoniplus's
# gauges by name (Original, Light, Heavy, NoRecovery, SuddenDeath,
# Practice, and the three with a border: Normal, Easy, Hard). Their
# numbers are danoniplus's own.
options-explain-danoni-first = The first gauge the chart offers.
options-explain-danoni-original = Starts a quarter full; fails only when empty.
options-explain-danoni-light = As Original, filling twice as fast.
options-explain-danoni-heavy = Starts half full, fills slowly, and a miss takes more.
options-explain-danoni-no-recovery = Starts full and never fills.
options-explain-danoni-sudden-death = One miss fails the play.
options-explain-danoni-practice = Nothing takes life: never fails.
options-explain-danoni-border-normal = Must end at least seven tenths full to clear.
options-explain-danoni-border-easy = As Normal (border), filling twice as fast.
options-explain-danoni-border-hard = Starts full, fills little; fails only when empty.
# Dancing☆Onigiri's Excessive (Advanced): As the chart says, Off, On.
options-explain-excessive-chart = As the work says.
options-explain-excessive-off = Stray presses cost nothing.
options-explain-excessive-on = Early stray presses cost life.
# Score display: Score, Percent. The diagram shows the number as a play
# does.
options-explain-score-score = The points: a longer chart gives more of them.
options-explain-score-percent = How near a perfect play you came, out of 100.
# Background videos: Automatic, On, Off.
options-explain-video-auto = Videos play; one that slows the game stops for the rest of its song.
options-explain-video-on = Videos always play.
options-explain-video-off = No videos: the song's picture instead.
# The announcer: under one that comes with the game. (An imported one
# says "Imported" or "In your song folders", as the arrows' tiles do.)
options-explain-announcer-bundled = Comes with the game.
# Announcer lines: under each of its four values (None, Sparse, Normal,
# Noisy), a sentence or two.
options-explain-announcer-lines-none = The announcer says nothing, in plays or anywhere else. The voice you chose is kept.
options-explain-announcer-lines-sparse = Fewer comments, with long quiet stretches between them. It still opens the song, calls your combo, a broken combo and the end.
options-explain-announcer-lines-normal = The announcer as the game has it: comments through the song, and a word when things change.
options-explain-announcer-lines-noisy = More comments, closer together, starting sooner in the song.
# Language: under its first choice, "As the system (English)".
options-explain-language-system = Follows this device's language.
# Graphics (Advanced): Automatic, WebGL2 (the browsers' two ways of
# drawing, named as written).
options-explain-graphics-auto = WebGPU where the browser has it, else WebGL2.
options-explain-graphics-webgl2 = Always WebGL2, for a browser whose WebGPU misbehaves.
# Reduced motion: As the system, On, Off.
options-explain-motion-system = Follows this device's setting.
options-explain-motion-on = Nothing slides, and the art stands still.
options-explain-motion-off = Menus slide in and out, and the art moves.
# As the system's sentence where the game cannot ask the system (the
# desktop app).
options-explain-motion-unknown = This app can't ask the system here, so menus and art move.
# Under Reduced motion's Off picture while the player's own reduced motion
# is in effect: the picture is held still for them. One short line.
options-motion-would-move = Shown still for you; this moves.
# Chart ratings (Advanced): From the song, MSD, DDI estimate. MSD and DDI
# are names, as written.
options-explain-ratings-song = The number the chart's maker gave it.
options-explain-ratings-msd = Worked out from the chart's patterns, for playing on a keyboard.
options-explain-ratings-ddi = This game's own estimate, for Single charts.
# Without center (Advanced): Off, Where missing, All. The diagram draws a
# song's Single charts by difficulty and those added.
options-explain-center-off = No charts added.
options-explain-center-missing = Added only at difficulties the song has no chart of.
options-explain-center-all = Added at every difficulty.
# Room songs ahead: Everything, Likely next, Off.
options-explain-ahead-everything = Every song on the room's list, without movies.
options-explain-ahead-likely = The eight likely to come next, 128 MB at most.
options-explain-ahead-off = Each song only once it is picked.
# Stage results (round RT): Split, Combined.
options-explain-stage-results-split = The stage on one tab, the match's standings on the next, which shows by itself once everyone's results are in.
options-explain-stage-results-combined = One table: each player's stage and their place in the match side by side.
# Twitch chat in rooms: Off, Emotes, Emotes and messages.
options-explain-chat-off = No chat during a stage.
options-explain-chat-emotes = The chat's emotes move behind the fields.
options-explain-chat-messages = Its emotes and messages move behind the fields.
# A room's Show my Twitch chat (and When you host's): Off, Emotes, Emotes
# and messages.
options-explain-host-chat-off = Your chat is not shown.
options-explain-host-chat-emotes = Your channel's emotes move behind the fields.
options-explain-host-chat-messages = Your channel's emotes and messages move behind the fields.
# Emotes from: Twitch, Twitch and others (the services' names as
# written).
options-explain-emotes-twitch = Twitch's own emotes alone.
options-explain-emotes-others = The channel's 7TV, BetterTTV and FrankerFaceZ emotes too.
# A room's When the list is full (and When you host's): Remove the
# oldest, Refuse new songs.
options-explain-full-remove = The oldest song not in use goes to make room.
options-explain-full-refuse = A new song is refused until one is removed.
# A room's Twitch bans (and When you host's): Off, Bans, Bans and blocks.
options-explain-bans-off = Nobody is kept out for Twitch.
options-explain-bans-bans = People banned on your channel are kept out.
options-explain-bans-blocks = People banned on your channel or blocked by you are kept out.
# A room's Points (and When you host's), on each tile's picture (round
# PX-F): the name beside the first, gold bar of the stage's places, the
# most points a stage gives.
options-scene-first-place = 1st place
# Settings → Look → Lyrics, the On tile's picture (round PX-A): a line of
# lyrics invented for the picture, drawn over a small play as a song's
# lyrics are (the words wiping from left to right as it plays). From no
# song: write a line of your own that sounds like a dance song's, about as
# long, and not a translation of these words if another fits better.
options-scene-lyric = Under the neon rain we dance until the morning

# Send usage statistics' picture (rounds PX-J and PX-L): what the game
# sends a room's server for the usage totals, as a short list, each line
# naming one thing sent and, in parentheses, the values it can take
# (ddi_room::client_stats; the privacy note's list, "What the game sends
# for the totals", pages-privacy-stats-game, says the same at length).
# Keep each within about 40 letters and say nothing the note does not.
# Lines with $platform: the web's (a browser) and the desktop app's
# differ as the note's do.
options-stats-slip-client = App type (desktop, web)
# Variables:
#   $platform (String) - web or desktop
options-stats-slip-system = { $platform ->
    [web] Your OS name (Windows, Android, iOS, …)
   *[desktop] Your OS name (Windows, macOS, Linux)
}
# Variables:
#   $platform (String) - web or desktop
options-stats-slip-device = { $platform ->
    [web] Device type (phone, tablet, computer)
   *[desktop] Device type (computer)
}
# How the game draws (the graphics interface it uses).
# Variables:
#   $platform (String) - web or desktop
options-stats-slip-drawing = { $platform ->
    [web] Graphics (WebGPU, WebGL2)
   *[desktop] Graphics (Metal, Vulkan, DirectX 12, OpenGL)
}
# The web's alone: whether the screen is a touch screen.
options-stats-slip-touch = Touch screen (yes, no)
# Variables:
#   $version (String) - the game's version as it is sent, digits and dots ("0.1.0")
options-stats-slip-version = Game version ({ $version })
# How many times it connected to the room, and how many tries this
# connection took, each as a number or a range.
options-stats-slip-connections = Connections and tries (1, 2, 3–4, …)
# Over the lines that follow it, quieter: they are sent only when the game
# connects again, and say how its previous connection to the room went.
options-stats-slip-reconnect = On a reconnect, about the last one:
# How the previous connection ended, and its close code.
options-stats-slip-ended = How it ended (closed, dropped…, code)
options-stats-slip-lasted = How long it lasted (ranges)
# Variables:
#   $platform (String) - web or desktop
options-stats-slip-away = { $platform ->
    [web] Time in the background (ranges)
   *[desktop] Time the window was hidden (ranges)
}
# Keep-alive messages check that a connection still works (the privacy
# note's words); the desktop app's connection keeps itself alive.
# Variables:
#   $platform (String) - web or desktop
options-stats-slip-alive = { $platform ->
    [web] Keep-alive checks (answered or not)
   *[desktop] Keep-alive checks (the app's own)
}
options-stats-slip-round-trip = Round trip to my server (ranges)
# Under the list, quieter: the privacy note's own words.
options-stats-slip-never = Each is one value from a fixed list, or a range: never a name, an account, an address, a room or a song.
# Send error reports' picture (round DA): what the web game sends my server
# when it goes wrong, as a short list as Send usage statistics' picture has
# (ddi_room::error_report; the privacy note's "Error reports",
# pages-privacy-errors, says the same at length). The version, system,
# device and graphics lines are the statistics picture's own
# (options-stats-slip-*). Each line names one thing sent and, in
# parentheses, the values it can take; say nothing the note does not.
options-error-slip-kind = Kind of error (crash, uncaught failure, graphics lost or missing, no start)
# The kind of screen the player was on, never the page's address.
options-error-slip-screen = Kind of screen (start, song select, play, room, watching, Settings, editor, other)
# Over an example in the picture: a made-up error message as the game's
# code raises it (English, as such messages are), then the same message as
# the game sends it, with what it took out marked (<path>, <url>, <text>).
options-error-slip-message = The error's message, cleaned, for example:
# Under the list, quieter: the privacy note's own words.
options-error-slip-never = Never the page's address. Paths, addresses, quoted text, long numbers and IDs are taken out of the message.
# Each of the UI's languages named in the UI's language (round PX-L):
# the Language row's tiles and card show it, quieter, under the
# language's own name where the two differ ("Japanese" under 日本語 in
# English, 英語 under English in Japanese). One message a language of
# locales/languages.toml, by its tag in lowercase
# (options-language-name-<tag>): a language added there needs one here,
# and every language needs one for it (a test fails otherwise).
options-language-name-en = English
options-language-name-ja = Japanese
# The word on the theme's button drawn in each of the Cursor chooser's
# tiles (round PX-L): over that button the pointer takes the form it has
# over anything that can be pressed, beside it its plain form. A sample
# button that does nothing of its own: any short word a button could
# say (about 10 characters).
options-chooser-cursor-button = Button
