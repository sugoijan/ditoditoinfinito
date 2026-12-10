## The play history screen (song select's More → Play history, and the
## start menu's Play history): every kept play of every song, newest
## first, a heading a day; the chosen play's actions under the list.

# The screen's name, in the header beside the game's name, in small
# capitals as every screen's.
history-title = PLAY HISTORY

# The search field's hint, inside it while it is empty: searches the
# songs' titles and artists. About 24 letters.
history-search = Search songs

# A switch over the list: only the plays judged under the rules each
# chart is played by now (Settings' rules). A pill about 20 letters wide.
history-filter-rules = These rules only
    .advanced = This ruleset only

# A switch over the list: only each chart's best play under each rules.
history-filter-bests = Bests only

# A switch over the list: no play the player quit and no play the game
# played by itself.
history-filter-quits = Hide quits and autoplay

# A day's heading: the plays of today, by the device's clock.
history-day-today = Today

# A day's heading: the plays of the day before today.
history-day-yesterday = Yesterday

# A day's heading for any other day: its date, written in full.
# Variables:
#   $year (String) - the year, "2026"
#   $month (Number) - the month, 1 to 12
#   $day (Number) - the day of the month, 1 to 31
history-day-date = { $month ->
    [1] January
    [2] February
    [3] March
    [4] April
    [5] May
    [6] June
    [7] July
    [8] August
    [9] September
    [10] October
    [11] November
   *[12] December
} { $day }, { $year }

# A day's heading, at its right: how many plays of the day are listed.
# Variables:
#   $count (Number) - how many
history-day-plays = { $count ->
    [one] One play
   *[other] { $count } plays
}

# A row's title where the song is not in the library any more and
# nothing says what it was.
history-song-gone = A song no longer in your library

# A row's tag for a play whose song a song source found: which source.
# Variables:
#   $source (String) - the source's name ("This computer", a plugin's own name)
history-found-by = Found by { $source }

# A row's tag for a play judged again under rules other than those it
# was played by.
history-rejudged = judged again

# A row's tag for a play the game played by itself: as the results mark
# it (never translated, as REPLAY and ASSIST).
history-autoplay = AUTOPLAY

# A row's tag for a chart's best play under its rules.
history-best = ★ best

# The chosen play's actions, buttons under the list sized to their words.
# Opens the play's results screen.
history-results = Results

# Watches the play's replay.
history-watch = Watch replay

# Opens song select on the play's song and chart.
history-go-to-song = Go to the song

# Fetches the play's song again from the source that found it, then
# lists it to play (desktop's song sources).
history-play = Play

# Forgets the play (pressed twice: the second time it reads as below).
history-remove = Remove

# The same button once pressed: pressing it again removes the play.
history-remove-confirm = Sure? Remove

# In the list's place when no play is kept at all.
history-empty = No play is kept yet. Every song you play shows here, newest first.

# In the list's place when the search and the switches leave no play.
history-none-match = No play matches the search and the switches above.

# Under the list, for a chosen play whose song is not in the library any
# more: why it offers only Remove.
history-gone = This song is not in your library any more, so its results and replay cannot open.

# A row's title where the library's songs could not be read, so that
# what the play's song was is not known now (never that it is gone).
history-song-unread = A song not known: your songs could not be read

# Under the list, for a chosen play whose song the library would name
# but whose songs could not be read: why it offers only Remove now.
history-songs-unread = Your songs could not be read, so this play's song is not known now and its results and replay cannot open. Open the play history again to try again.

# Under the list, for a chosen play whose song is still in the library
# but whose chart was changed since (saved in the chart editor, or its
# pack updated): why its results and replay cannot open.
history-chart-changed = This song's chart has changed since this play, so its results and replay cannot open.

# Round DW: under the list, for a chosen play whose song is not in the
# library any more but whose results were kept: its Results opens what
# was kept of them; its replay cannot open.
history-gone-kept = This song is not in your library any more, so its replay cannot open. Its results open with what was kept of them.

# The same for a play whose song is still in the library but whose chart
# was changed since (saved in the chart editor, or its pack updated).
history-chart-changed-kept = This song's chart has changed since this play, so its replay cannot open. Its results open with what was kept of them.

# Round DW: on the results of such a play (opened from the play history),
# one quiet line in the graphs' place: why only the numbers kept show.
history-summary-gone = This song is no longer in your library, so only what was kept of this play shows here, without its graphs or replay.

# The same for a play whose chart was changed since.
history-summary-chart-changed = This song's chart has changed since this play, so only what was kept of it shows here, without its graphs or replay.

# In the list's place when the play history itself could not be read
# (the game reads it again by itself a while later).
history-unread = The play history could not be read. The game will try again in a moment.

# Under the list, for a chosen play found by a song source that is
# switched off now.
# Variables:
#   $source (String) - the source's name
history-source-off = { $source } is switched off. Switch it on in Settings → Songs to play this song again.

# Under the list, for a chosen play found by a plugin that is not
# installed any more.
# Variables:
#   $source (String) - the plugin's name, or its id where nothing else is known
history-not-installed = { $source } is not installed any more, so this song cannot be fetched again.

# The footer's hints, a word or two each.
# Moves through the plays.
history-hint-move = Move

# Chooses the play under the focus: its actions under the list.
history-hint-choose = Choose

# Starts typing a search.
history-hint-search = Search

# A controller's shoulders: a day at a time.
history-hint-day = Day

# The More menu's title (a controller's West, a phone's More button).
history-more-title = Play history
